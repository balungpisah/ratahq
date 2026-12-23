/**
 * The canonical evidence JSON rules: which members each content has, in which order, and how
 * the signed bytes are written. Matches `engine/ratahq-consumer-client/src/evidence.rs`
 * byte-for-byte.
 *
 * Plain ECMAScript with no Node import, because the browser console signs with it too.
 */

const MAX_U64_BIGINT = (1n << 64n) - 1n;
const MAX_SAFE_U64 = Number.MAX_SAFE_INTEGER;
const utf8 = (text) => new TextEncoder().encode(text);

export class InvalidEvidenceError extends Error {
  constructor(message) {
    super(message);
    this.name = 'InvalidEvidenceError';
  }
}

const required = (name, shape) => ({ name, shape, optional: false });
const optional = (name, shape) => ({ name, shape, optional: true });
const scalar = (name) => required(name, { kind: 'scalar' });

const CONTEXT_REF = [
  scalar('context_id'),
  scalar('vocabulary_pack_id'),
  scalar('vocabulary_pack_version'),
];

const ENVELOPE = [
  scalar('tenant_id'),
  scalar('application_id'),
  scalar('actor_handle'),
  scalar('idempotency_key'),
  scalar('key_epoch'),
  required('contexts', { kind: 'set', members: CONTEXT_REF }),
  scalar('visibility'),
  scalar('portability'),
  scalar('occurred_at'),
  scalar('expires_at'),
];

const RECORD_REF = [scalar('kind'), scalar('id')];

const SUCCESSOR = [
  required('record', { kind: 'object', members: RECORD_REF }),
  scalar('content_digest'),
];

const CORROBORATION = [scalar('source_handle'), scalar('evidence_sha256')];

const envelopeMember = () => required('envelope', { kind: 'object', members: ENVELOPE });

const RECORD_WIRES = new Map([
  ['event', {
    kind: 'event',
    schemaVersion: 'ratahq-typed-interaction-event/1',
    content: [
      scalar('event_id'),
      envelopeMember(),
      scalar('subject_handle'),
      scalar('room_id'),
      scalar('event_type'),
      scalar('upstream_fact'),
    ],
  }],
  ['assessment', {
    kind: 'assessment',
    schemaVersion: 'ratahq-assessment/1',
    content: [
      scalar('assessment_id'),
      envelopeMember(),
      scalar('subject_handle'),
      scalar('meaning'),
      scalar('direction'),
      scalar('upstream_fact'),
    ],
  }],
  ['outcome', {
    kind: 'outcome',
    schemaVersion: 'ratahq-outcome/1',
    content: [
      scalar('outcome_id'),
      envelopeMember(),
      scalar('subject_handle'),
      scalar('outcome_type'),
      scalar('upstream_fact'),
      optional('assessed_record', { kind: 'scalar' }),
    ],
  }],
  ['resolution', {
    kind: 'resolution',
    schemaVersion: 'ratahq-resolution/1',
    content: [
      scalar('resolution_id'),
      envelopeMember(),
      scalar('assessment_id'),
      scalar('outcome_id'),
      scalar('bearing'),
      scalar('finding_justification'),
    ],
  }],
  ['boundary-action', {
    kind: 'boundary-action',
    schemaVersion: 'ratahq-boundary-action/1',
    content: [
      scalar('boundary_action_id'),
      envelopeMember(),
      scalar('target_handle'),
      scalar('action'),
    ],
  }],
  ['safety-report', {
    kind: 'safety-report',
    schemaVersion: 'ratahq-safety-report/1',
    content: [
      scalar('safety_report_id'),
      envelopeMember(),
      scalar('subject_handle'),
      scalar('justification'),
      required('corroborations', { kind: 'list', members: CORROBORATION }),
    ],
  }],
  ['portable-claim', {
    kind: 'portable-claim',
    schemaVersion: 'ratahq-portable-claim/1',
    content: [
      scalar('portable_claim_id'),
      envelopeMember(),
      scalar('subject_handle'),
      scalar('purpose'),
      scalar('meaning'),
      optional('registered_meaning_id', { kind: 'scalar' }),
    ],
  }],
]);

const TRANSITION_WIRE = {
  kind: 'transition',
  schemaVersion: 'ratahq-evidence-lifecycle-transition/1',
  content: [
    scalar('transition_id'),
    scalar('actor_handle'),
    scalar('idempotency_key'),
    scalar('key_epoch'),
    required('target', { kind: 'object', members: RECORD_REF }),
    scalar('kind'),
    scalar('predecessor_digest'),
    optional('justification', { kind: 'scalar' }),
    optional('successor', { kind: 'object', members: SUCCESSOR }),
    scalar('occurred_at'),
    scalar('expires_at'),
  ],
};

export function isPlainObject(value) {
  return value !== null && typeof value === 'object' && !Array.isArray(value);
}

function escapeCanonicalString(str) {
  let out = '"';
  for (let i = 0; i < str.length; i += 1) {
    const code = str.charCodeAt(i);
    if (code === 0x22) {
      out += '\\"';
    } else if (code === 0x5c) {
      out += '\\\\';
    } else if (code === 0x08) {
      out += '\\b';
    } else if (code === 0x0c) {
      out += '\\f';
    } else if (code === 0x0a) {
      out += '\\n';
    } else if (code === 0x0d) {
      out += '\\r';
    } else if (code === 0x09) {
      out += '\\t';
    } else if (code < 0x20) {
      out += `\\u${code.toString(16).padStart(4, '0')}`;
    } else {
      out += str[i];
    }
  }
  out += '"';
  return out;
}

function nodeRank(node) {
  switch (node.type) {
    case 'null': return 0;
    case 'unsigned': return 1;
    case 'text': return 2;
    case 'array': return 3;
    case 'object': return 4;
    default: return 5;
  }
}

function compareBytes(left, right) {
  const shared = Math.min(left.length, right.length);
  for (let i = 0; i < shared; i += 1) {
    if (left[i] !== right[i]) return left[i] - right[i];
  }
  return left.length - right.length;
}

function compareNodes(left, right) {
  if (left.type === 'text' && right.type === 'text') {
    return compareBytes(utf8(left.value), utf8(right.value));
  }
  if (left.type === 'unsigned' && right.type === 'unsigned') {
    return left.value < right.value ? -1 : left.value > right.value ? 1 : 0;
  }
  if (left.type === 'object' && right.type === 'object') {
    const len = Math.min(left.entries.length, right.entries.length);
    for (let i = 0; i < len; i += 1) {
      const cmp = compareNodes(left.entries[i][1], right.entries[i][1]);
      if (cmp !== 0) return cmp;
    }
    return 0;
  }
  return nodeRank(left) - nodeRank(right);
}

function canonicalObject(value, members, path) {
  if (!isPlainObject(value)) {
    throw new InvalidEvidenceError(`\`${path}\` must be an object`);
  }
  const at = (name) => (path ? `${path}.${name}` : name);
  const allowedNames = new Set(members.map((m) => m.name));
  for (const key of Object.keys(value)) {
    if (!allowedNames.has(key)) {
      throw new InvalidEvidenceError(`unknown member \`${at(key)}\``);
    }
  }
  const entries = [];
  for (const member of members) {
    const hasKey = Object.prototype.hasOwnProperty.call(value, member.name);
    const raw = hasKey ? value[member.name] : undefined;
    let node;
    if ((raw === undefined || raw === null) && member.optional) {
      node = { type: 'null' };
    } else if (raw === undefined) {
      throw new InvalidEvidenceError(`missing member \`${at(member.name)}\``);
    } else if (raw === null) {
      throw new InvalidEvidenceError(`\`${at(member.name)}\` must not be null`);
    } else {
      node = canonicalValue(raw, member.shape, at(member.name));
    }
    entries.push([member.name, node]);
  }
  return { type: 'object', entries };
}

function canonicalValue(value, shape, path) {
  if (shape.kind === 'scalar') {
    if (typeof value === 'string') {
      return { type: 'text', value };
    }
    if (typeof value === 'number') {
      if (!Number.isInteger(value) || value < 0 || value > MAX_SAFE_U64) {
        throw new InvalidEvidenceError(`\`${path}\` must be an unsigned 64-bit integer`);
      }
      return { type: 'unsigned', value: BigInt(value) };
    }
    if (typeof value === 'bigint') {
      if (value < 0n || value > MAX_U64_BIGINT) {
        throw new InvalidEvidenceError(`\`${path}\` must be an unsigned 64-bit integer`);
      }
      return { type: 'unsigned', value };
    }
    throw new InvalidEvidenceError(`\`${path}\` must be a string or an unsigned integer`);
  }
  if (shape.kind === 'object') {
    return canonicalObject(value, shape.members, path);
  }
  if (shape.kind === 'list' || shape.kind === 'set') {
    if (!Array.isArray(value)) {
      throw new InvalidEvidenceError(`\`${path}\` must be an array`);
    }
    const items = value.map((item, idx) => canonicalObject(item, shape.members, `${path}[${idx}]`));
    if (shape.kind === 'set') {
      items.sort(compareNodes);
      for (let i = 1; i < items.length; i += 1) {
        if (compareNodes(items[i - 1], items[i]) === 0) {
          throw new InvalidEvidenceError(`\`${path}\` holds a duplicate entry`);
        }
      }
    }
    return { type: 'array', items };
  }
  throw new InvalidEvidenceError(`unsupported shape at \`${path}\``);
}

function serializeNode(node) {
  switch (node.type) {
    case 'null':
      return 'null';
    case 'text':
      return escapeCanonicalString(node.value);
    case 'unsigned':
      return node.value.toString(10);
    case 'array':
      return `[${node.items.map(serializeNode).join(',')}]`;
    case 'object':
      return `{${node.entries.map(([k, v]) => `${escapeCanonicalString(k)}:${serializeNode(v)}`).join(',')}}`;
    default:
      throw new InvalidEvidenceError('unknown canonical node');
  }
}

function nodeToPlainJs(node) {
  switch (node.type) {
    case 'null':
      return null;
    case 'text':
      return node.value;
    case 'unsigned':
      return node.value > BigInt(MAX_SAFE_U64) ? node.value : Number(node.value);
    case 'array':
      return node.items.map(nodeToPlainJs);
    case 'object': {
      const obj = {};
      for (const [k, v] of node.entries) {
        obj[k] = nodeToPlainJs(v);
      }
      return obj;
    }
    default:
      throw new InvalidEvidenceError('unknown canonical node');
  }
}

function getRecordWire(kind) {
  const wire = RECORD_WIRES.get(kind);
  if (!wire) {
    throw new InvalidEvidenceError('`kind` is not one of the seven evidence record kinds');
  }
  return wire;
}

function canonicalContent(wire, content) {
  const node = canonicalObject(content, wire.content, 'content');
  return {
    schemaVersion: wire.schemaVersion,
    bytes: utf8(serializeNode(node)),
    content: nodeToPlainJs(node),
  };
}

/** One record's canonical content: its schema version, signed bytes, and the same value to send. */
export function canonicalRecord(kind, content) {
  return canonicalContent(getRecordWire(kind), content);
}

/** One lifecycle transition's canonical content, as `canonicalRecord`. */
export function canonicalTransition(content) {
  return canonicalContent(TRANSITION_WIRE, content);
}
