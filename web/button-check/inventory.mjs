// Every control written in the page sources, so a button nobody presses cannot go unnoticed.

import { readFileSync, readdirSync } from "node:fs";
import { basename, relative, resolve } from "node:path";
import ts from "typescript";

// What each element from src/lib/ui.tsx (or HTML) is. A new one must be classified here first.
const CONTROLS = {
  Button: "button",
  button: "button",
  AccordionTrigger: "button",
  AlertDialogClose: "button",
  AlertDialogTrigger: "button",
  DialogClose: "button",
  DialogTrigger: "button",
  PopoverClose: "button",
  PopoverTrigger: "button",
  SegmentedControlItem: "radio",
  SelectTrigger: "combobox",
  SimpleSelect: "combobox",
  Switch: "switch",
  TabsTab: "tab",
};
const PASSIVE = new Set(
  `Accordion AccordionHeader AccordionItem AccordionPanel AlertDialog AlertDialogBackdrop
  AlertDialogContent AlertDialogDescription AlertDialogTitle Badge Dialog DialogBackdrop
  DialogContent DialogDescription DialogTitle Field FieldDescription FieldError FieldLabel Input
  Notice Popover PopoverContent PopoverDescription PopoverTitle SegmentedControl Select
  SelectContent SelectItem SelectItemText SelectList SelectValue SwitchThumb Tabs TabsList
  TabsPanel Textarea`.split(/\s+/),
);
const ACTIONS = /^on(Click|Press|Submit|PointerDown|MouseDown|KeyDown|DoubleClick)$/;
const ENTITIES = { "&amp;": "&", "&lt;": "<", "&gt;": ">", "&nbsp;": " ", "&quot;": '"' };

const escape = (value) => value.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");

function jsxText(raw) {
  const joined = raw
    .split("\n")
    .map((line, index, lines) => {
      let part = line;
      if (index > 0) part = part.trimStart();
      if (index < lines.length - 1) part = part.trimEnd();
      return part;
    })
    .filter(Boolean)
    .join(" ");
  return joined.replace(/&[a-z#0-9]+;/g, (entity) => {
    if (!(entity in ENTITIES)) throw new Error(`unknown entity ${entity} in a control label`);
    return ENTITIES[entity];
  });
}

/** The texts an expression can render, as a regular expression source. */
function expressionPattern(expression) {
  if (ts.isStringLiteralLike(expression)) return escape(expression.text);
  if (ts.isParenthesizedExpression(expression)) return expressionPattern(expression.expression);
  if (ts.isConditionalExpression(expression)) {
    const branches = [expression.whenTrue, expression.whenFalse].map(expressionPattern);
    return `(?:${branches.join("|")})`;
  }
  return ".*";
}

function childrenPattern(children) {
  return children
    .map((child) => {
      if (ts.isJsxText(child)) return escape(jsxText(child.text));
      if (ts.isJsxExpression(child)) {
        return child.expression ? expressionPattern(child.expression) : "";
      }
      if (ts.isJsxElement(child)) return childrenPattern(child.children);
      return "";
    })
    .join("");
}

function attribute(opening, name) {
  const found = opening.attributes.properties.find(
    (property) => ts.isJsxAttribute(property) && property.name.getText() === name,
  );
  if (!found) return null;
  const value = found.initializer;
  if (value && ts.isStringLiteral(value)) return escape(value.text);
  return value?.expression ? expressionPattern(value.expression) : "";
}

export function listControls(webRoot) {
  const source = resolve(webRoot, "src");
  const files = readdirSync(source, { recursive: true })
    .map((file) => resolve(source, file))
    .filter((file) => file.endsWith(".tsx") && !file.includes("__tests__"));
  const controls = [];
  const problems = [];

  const ui = resolve(source, "lib/ui.tsx");
  for (const [, name] of readFileSync(ui, "utf8").matchAll(/^\s+Sdk\w+ as (\w+),$/gm)) {
    if (!(name in CONTROLS) && !PASSIVE.has(name)) {
      problems.push(`src/lib/ui.tsx exports ${name}, which button-check/inventory.mjs must classify`);
    }
  }

  for (const file of files) {
    if (file === ui) continue;
    const tree = ts.createSourceFile(
      file,
      readFileSync(file, "utf8"),
      ts.ScriptTarget.Latest,
      true,
      ts.ScriptKind.TSX,
    );
    const surface = /surfaces\/([^/]+)\//.exec(file)?.[1] ?? null;
    const visit = (node) => {
      if (ts.isImportDeclaration(node) && node.moduleSpecifier.text.startsWith("@ui-sdk/")) {
        const allowed = basename(file) === "agent-bridge.tsx";
        if (!allowed) problems.push(`${relative(webRoot, file)}: import controls from lib/ui`);
      }
      const element = ts.isJsxElement(node)
        ? node.openingElement
        : ts.isJsxSelfClosingElement(node)
          ? node
          : null;
      if (element) {
        const tag = element.tagName.getText();
        const line = tree.getLineAndCharacterOfPosition(node.getStart()).line + 1;
        const at = `${relative(webRoot, file)}:${line}`;
        const type = attribute(element, "type");
        const kind =
          CONTROLS[tag] ??
          (tag === "input" && ["submit", "button", "image"].includes(type) ? "button" : null);
        const acts = element.attributes.properties.some(
          (property) => ts.isJsxAttribute(property) && ACTIONS.test(property.name.getText()),
        );
        // A mark without a request behind it is one the agent bridge always refuses.
        if (attribute(element, "data-agent-confirm") !== null) {
          problems.push(`${at}: <${tag}> writes its own data-agent-confirm; give it a request`);
        }
        if (kind) {
          const label =
            attribute(element, "aria-label") ??
            (tag === "SimpleSelect" ? attribute(element, "label") : null) ??
            (ts.isJsxElement(node) ? childrenPattern(node.children) : "");
          controls.push({ at, surface, kind, pattern: `^${label.trim()}$` });
        } else if (acts || ["form", "select", "summary"].includes(tag)) {
          problems.push(`${at}: <${tag}> acts on a click but is not a control this check knows`);
        }
      }
      ts.forEachChild(node, visit);
    };
    visit(tree);
  }

  const surfaces = readdirSync(resolve(source, "surfaces"), { withFileTypes: true })
    .filter((entry) => entry.isDirectory())
    .map((entry) => entry.name);
  return { controls, problems, surfaces };
}

/** Records what was on screen, what was pressed and what failed, and compares it with the list. */
export function createCoverage() {
  const seen = new Map();
  const pressed = new Map();
  const failures = [];
  const offered = new Map();
  const selected = new Map();
  const sent = new Set();
  let client = 0;
  let presses = 0;
  const id = (control) => `${control.kind} ${control.key}`;

  return {
    failures,
    presses: () => presses,
    // Each request comes from its own address, so the shell's per-client limits stay out of it.
    nextClientAddress: () => {
      client += 1;
      return `10.0.${Math.floor(client / 250)}.${(client % 250) + 1}`;
    },
    seen: (control) => seen.set(id(control), control),
    pressed(control) {
      presses += 1;
      pressed.set(id(control), control);
    },
    options: (control, options) => offered.set(control.key, options),
    chosen: (control, option) => {
      selected.set(control.key, option);
      sent.delete(`${control.key} = ${option}`);
    },
    // A request was sent: every option selected on that page has now been part of one.
    sent(surface) {
      for (const [key, option] of selected) {
        if (key.startsWith(`${surface} ›`)) sent.add(`${key} = ${option}`);
      }
    },
    failed: (control, problems, context) =>
      failures.push({ control: control.key + (context ? ` [${context}]` : ""), problems }),

    /** What this run did not press. */
    gaps({ controls, problems, surfaces }, surfacePaths) {
      const gaps = [...problems];
      for (const surface of surfaces) {
        if (!(surface in surfacePaths)) gaps.push(`src/surfaces/${surface} has no scenario`);
      }
      const rowButtons = controls.filter((item) => item.pattern.includes(".*"));
      for (const [key, control] of seen) {
        // "Check 1a2b…" repeats per row; pressing one of them counts for its siblings.
        const siblingPressed = rowButtons.some((item) => {
          const expression = new RegExp(item.pattern);
          return (
            expression.test(control.label) &&
            [...pressed.values()].some(
              (other) => other.surface === control.surface && expression.test(other.label),
            )
          );
        });
        if (!pressed.has(key) && !siblingPressed) {
          gaps.push(`never pressed: ${control.kind} ${control.key}`);
        }
      }
      for (const [key, options] of offered) {
        for (const option of options) {
          if (!sent.has(`${key} = ${option}`)) gaps.push(`never sent a request with ${key} = ${option}`);
        }
      }
      const groups = new Map();
      for (const control of controls) {
        const key = `${control.surface} ${control.kind} ${control.pattern}`;
        groups.set(key, [...(groups.get(key) ?? []), control]);
      }
      for (const group of groups.values()) {
        const [{ surface, kind, pattern }] = group;
        const expression = new RegExp(pattern);
        const hits = [...pressed.values()].filter(
          (control) =>
            control.kind === kind &&
            expression.test(control.label) &&
            (surface === null || control.surface === surfacePaths[surface]),
        );
        const wanted = surface === null ? 1 : group.length;
        if (hits.length < wanted) {
          const places = group.map((control) => control.at).join(", ");
          gaps.push(`${places}: ${kind} ${pattern} was pressed ${hits.length} of ${wanted} times`);
        }
      }
      for (const control of seen.values()) {
        const known = controls.some(
          (item) =>
            item.kind === control.kind &&
            new RegExp(item.pattern).test(control.label) &&
            (item.surface === null || surfacePaths[item.surface] === control.surface),
        );
        if (!known) gaps.push(`on screen but not in the sources: ${control.kind} ${control.key}`);
      }
      return [...new Set(gaps)];
    },
  };
}
