// The published consumer contract, as an executable check: which operation a request reaches,
// and whether its path, query, headers and body are what that operation declares.

import { readFileSync, readdirSync } from "node:fs";
import { resolve } from "node:path";
import Ajv2020 from "ajv/dist/2020.js";

const URN = "urn:ratahq:production-consumer-v1:";

// Rules the contract states only in prose, so no schema can carry them.
const PROSE_RULES = {
  refuseRegistrationRequest: (body) =>
    typeof body?.reason === "string" ? [] : ["body.reason is required on refusal"],
};

// Operations whose published request body is a bare `object`: the field list below mirrors the
// request structs in engine/ratahq-api/src/subject.rs. An entry is used only while the contract
// publishes no fields of its own.
const revision = { type: "integer", minimum: 0 };
const closed = (properties, optional = []) => ({
  type: "object",
  additionalProperties: false,
  properties,
  required: Object.keys(properties).filter((name) => !optional.includes(name)),
});
const UNPUBLISHED_BODIES = {
  acceptSubjectClaimLink: closed({ claim_token: { type: "string", minLength: 1, maxLength: 128 } }),
  contestSubjectClaim: closed({ reason: { type: "string", maxLength: 512 } }, ["reason"]),
  createSubjectGrant: closed({
    owner_presentation_grant_id: { type: "string", pattern: "^[A-Za-z0-9_-]{22,128}$" },
    purpose: { $ref: `${URN}contribution-common#/$defs/purpose` },
    recipient: { $ref: `${URN}contribution-common#/$defs/text512` },
    period: { $ref: `${URN}contribution-common#/$defs/period` },
    expected_consent_revision: revision,
  }),
  narrowSubjectGrant: closed({
    period: { $ref: `${URN}contribution-common#/$defs/period` },
    expected_consent_revision: revision,
  }),
  withdrawSubjectGrant: closed({ expected_consent_revision: revision }),
};

// Query parameters the server reads but the contract does not list yet.
const UNPUBLISHED_QUERY = { getSubjectRecord: ["after_claim_id", "limit"] };

const isBareObject = (schema) =>
  schema && Object.keys(schema).every((key) => key === "type") && schema.type === "object";

/** Schema files refer to each other by file name and by URN; use the URN everywhere. */
function absoluteRefs(value) {
  if (Array.isArray(value)) return value.map(absoluteRefs);
  if (value === null || typeof value !== "object") return value;
  return Object.fromEntries(
    Object.entries(value).map(([key, child]) => {
      if (key === "$ref" && typeof child === "string") {
        return [key, child.replace(/^(?:schemas\/)?([a-z0-9-]+)\.schema\.json/, `${URN}$1`)];
      }
      return [key, absoluteRefs(child)];
    }),
  );
}

export function loadContract(root) {
  const readJson = (path) => JSON.parse(readFileSync(path, "utf8"));
  const ajv = new Ajv2020({ strict: false, allErrors: true, validateFormats: false });
  ajv.addKeyword({
    keyword: "x-maxUtf8Bytes",
    type: "string",
    validate: (maximum, text) => Buffer.byteLength(text, "utf8") <= maximum,
  });
  for (const file of readdirSync(resolve(root, "schemas"))) {
    ajv.addSchema(absoluteRefs(readJson(resolve(root, "schemas", file))));
  }
  const openapi = absoluteRefs(readJson(resolve(root, "openapi.json")));
  const component = (value) =>
    value?.$ref?.startsWith("#/")
      ? value.$ref.slice(2).split("/").reduce((node, key) => node[key], openapi)
      : value;

  const explain = (validate, label) =>
    (validate.errors ?? []).map(
      (error) =>
        `${label}${error.instancePath.replaceAll("/", ".")} ${error.message}` +
        (error.params?.additionalProperty ? ` (${error.params.additionalProperty})` : ""),
    );
  const compiled = new Map();
  const check = (schema, value, label) => {
    let validate = compiled.get(schema);
    if (!validate) {
      validate = ajv.compile(schema);
      compiled.set(schema, validate);
    }
    return validate(value) ? [] : explain(validate, label);
  };

  const operations = [];
  for (const [path, methods] of Object.entries(openapi.paths)) {
    for (const [method, operation] of Object.entries(methods)) {
      if (!operation.operationId) continue;
      const names = [];
      const pattern = path.replace(/\{([a-z_]+)\}/g, (_, name) => {
        names.push(name);
        return "([^/]+)";
      });
      const success = Object.keys(operation.responses).find((code) => /^2/.test(code));
      operations.push({
        id: operation.operationId,
        method: method.toUpperCase(),
        path,
        literal: names.length === 0,
        names,
        pattern: new RegExp(`^${pattern}$`),
        parameters: (operation.parameters ?? []).map(component),
        body: operation.requestBody?.content?.["application/json"]?.schema ?? null,
        success: success ? Number(success) : 302,
        reply:
          component(operation.responses[success])?.content?.["application/json"]?.schema ?? null,
      });
    }
  }
  operations.sort((a, b) => Number(b.literal) - Number(a.literal));

  const typed = (schema, text) =>
    schema?.type === "integer" && /^-?\d+$/.test(text) ? Number(text) : text;

  return {
    fixture: (name) => readJson(resolve(root, "fixtures/positive", `${name}.json`)),

    /** The operation a request reaches, or null when the contract declares no such route. */
    find(method, path) {
      for (const operation of operations) {
        const match = operation.method === method ? operation.pattern.exec(path) : null;
        if (match) {
          const params = Object.fromEntries(
            operation.names.map((name, index) => [name, decodeURIComponent(match[index + 1])]),
          );
          return { operation, params };
        }
      }
      return null;
    },

    /** Everything the contract would refuse about one request. */
    requestProblems({ operation, params }, { query, headers, body }) {
      const problems = [];
      const known = new Set(UNPUBLISHED_QUERY[operation.id] ?? []);
      for (const parameter of operation.parameters) {
        const { name, schema } = parameter;
        if (parameter.in === "query") known.add(name);
        const value = {
          path: params[name],
          query: query.get(name) ?? undefined,
          header: headers[name.toLowerCase()],
        }[parameter.in];
        if (value === undefined) {
          if (parameter.required) problems.push(`${parameter.in} ${name} is required`);
        } else {
          problems.push(...check(schema, typed(schema, value), `${parameter.in} ${name}`));
        }
      }
      for (const name of query.keys()) {
        if (!known.has(name)) problems.push(`query ${name} is not declared`);
      }
      if (operation.body) {
        const schema = isBareObject(operation.body)
          ? (UNPUBLISHED_BODIES[operation.id] ?? null)
          : operation.body;
        if (!schema) problems.push("the contract publishes no request fields for this operation");
        else if (body === undefined) problems.push("a JSON body is required");
        else problems.push(...check(schema, body, "body"));
        problems.push(...(PROSE_RULES[operation.id]?.(body) ?? []));
      } else if (body !== undefined) {
        problems.push("this operation takes no body");
      }
      return problems;
    },

    /** Why a stand-in reply is not something the real service could answer. */
    replyProblems(operation, reply) {
      return operation.reply ? check(operation.reply, reply, "reply") : [];
    },
  };
}
