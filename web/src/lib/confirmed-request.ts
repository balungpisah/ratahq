// Ties what a person confirms to what is sent: one function builds the request, the confirmation is
// written from it, and an agent's press sends that same request.

/** One write, ready to send. */
export interface PreparedRequest {
  /** One sentence saying what this request does, written from the request itself. */
  summary: string;
  path: string;
  /** What `send` posts. Values made while sending, such as signatures, are named and not shown. */
  body?: unknown;
  send: () => unknown;
}

/** Why there is nothing to send yet, and how the page says so. */
export interface UnpreparedRequest {
  problem: string;
  show: () => void;
}

export type PrepareRequest = () => PreparedRequest | UnpreparedRequest;

/** Stands in the shown body for a value that is only made while sending. */
export const MADE_WHEN_SENT = "(made when sent)";

/** A value from the request, quoted so that it cannot read as part of the sentence. */
export const named = (value: unknown): string =>
  value === undefined || value === null || value === "" ? "(not given)" : JSON.stringify(value);

/** One path segment. Half a character pair cannot be encoded, and requests are built while typing. */
export const pathSegment = (value: string): string =>
  encodeURIComponent(value.replace(/[\ud800-\udfff]/gu, "\ufffd"));

/** A button that sends a request. `mark` is its `data-agent-confirm` text. */
export interface RequestControl {
  mark: string;
  prepare: PrepareRequest | null;
  approved: PreparedRequest | null;
}

export const createRequestControl = (): RequestControl => ({
  mark: "",
  prepare: null,
  approved: null,
});

const controls = new Set<RequestControl>();

export function registerRequestControl(control: RequestControl): () => void {
  controls.add(control);
  return () => {
    controls.delete(control);
  };
}

export function markOf(request: PreparedRequest | UnpreparedRequest): string {
  return "problem" in request ? `Nothing to send yet: ${request.problem}` : request.summary;
}

/**
 * The control an agent's step is about. The agent bridge passes on only the first 200 characters of
 * the mark, so a step that fits no control, or more than one, gets none and must be refused.
 */
export function controlMarked(confirm: string): RequestControl | null {
  const found = [...controls].filter(
    (control) => control.prepare && control.mark.trim().slice(0, 200) === confirm,
  );
  return found.length === 1 ? found[0] : null;
}

/** A person's press sends what the page holds now; an agent's press only what a person approved. */
export function pressRequestControl(control: RequestControl, byAgent: boolean): void {
  const { approved } = control;
  control.approved = null;
  const request = byAgent ? approved : control.prepare?.();
  if (!request) return;
  if ("problem" in request) request.show();
  else void request.send();
}
