// Typed same-origin fetch helper for RataHQ BFF and subject API endpoints.
// Handles `application/problem+json`, `x-request-id`, `Idempotency-Key`, and CSRF headers.

export interface ProblemDetails {
  type?: string;
  title?: string;
  status?: number;
  code?: string;
  detail?: string;
  request_id?: string;
  [key: string]: unknown;
}

export interface ApiResponse<T = unknown> {
  ok: boolean;
  status: number;
  networkError: boolean;
  aborted: boolean;
  data: T | null;
  problem: ProblemDetails | null;
  requestId: string | null;
  idempotencyKey: string | null;
  retryAfterSeconds: number | null;
}

export interface ApiFetchOptions {
  method?: "GET" | "POST" | "PUT" | "DELETE";
  body?: unknown;
  idempotencyKey?: string;
  csrfToken?: string;
  headers?: Record<string, string>;
  signal?: AbortSignal;
}

function parseRetryAfter(header: string | null, data: unknown): number | null {
  if (header) {
    const trimmed = header.trim();
    if (/^\d+$/.test(trimmed)) {
      return Math.max(1, Math.min(86_400, Number(trimmed)));
    }
    const parsedDate = Date.parse(trimmed);
    if (Number.isFinite(parsedDate)) {
      return Math.max(1, Math.min(86_400, Math.ceil((parsedDate - Date.now()) / 1000)));
    }
  }
  if (data && typeof data === "object") {
    const record = data as Record<string, unknown>;
    const inner =
      record.result && typeof record.result === "object"
        ? (record.result as Record<string, unknown>)
        : record;
    const raw = inner.retry_after_seconds ?? inner.retry_after;
    if (typeof raw === "number" && Number.isFinite(raw)) {
      return Math.max(1, Math.min(86_400, Math.ceil(raw)));
    }
  }
  return null;
}

export async function apiFetch<T = unknown>(
  path: string,
  options: ApiFetchOptions = {},
): Promise<ApiResponse<T>> {
  const headers: Record<string, string> = {
    accept: "application/json, application/problem+json",
    ...(options.headers ?? {}),
  };
  if (options.idempotencyKey) {
    headers["idempotency-key"] = options.idempotencyKey;
  }
  if (options.csrfToken) {
    headers["x-csrf-token"] = options.csrfToken;
  }
  let encodedBody: string | undefined;
  if (options.body !== undefined) {
    headers["content-type"] = "application/json";
    encodedBody = JSON.stringify(options.body);
  }

  let response: Response;
  try {
    response = await fetch(path, {
      method: options.method ?? (encodedBody !== undefined ? "POST" : "GET"),
      headers,
      body: encodedBody,
      credentials: "same-origin",
      cache: "no-store",
      redirect: "error",
      signal: options.signal,
    });
  } catch (error) {
    const aborted = error instanceof Error && error.name === "AbortError";
    return {
      ok: false,
      status: 0,
      networkError: !aborted,
      aborted,
      data: null,
      problem: null,
      requestId: null,
      idempotencyKey: options.idempotencyKey ?? null,
      retryAfterSeconds: null,
    };
  }

  let parsed: unknown = null;
  try {
    const text = await response.text();
    parsed = text === "" ? null : JSON.parse(text);
  } catch {
    parsed = null;
  }

  const requestId =
    response.headers.get("x-request-id") ??
    (parsed && typeof parsed === "object" && typeof (parsed as ProblemDetails).request_id === "string"
      ? (parsed as ProblemDetails).request_id ?? null
      : null);

  const echoedKey =
    response.headers.get("idempotency-key") ?? options.idempotencyKey ?? null;

  const isProblem =
    !response.ok &&
    parsed !== null &&
    typeof parsed === "object" &&
    !Array.isArray(parsed);

  return {
    ok: response.ok,
    status: response.status,
    networkError: false,
    aborted: false,
    data: response.ok ? (parsed as T) : null,
    problem: isProblem ? (parsed as ProblemDetails) : null,
    requestId,
    idempotencyKey: echoedKey,
    retryAfterSeconds: parseRetryAfter(response.headers.get("retry-after"), parsed),
  };
}

export function formatProblemSummary(res: ApiResponse<unknown>): string {
  if (res.networkError) {
    return "Network error — the server could not be reached.";
  }
  if (res.problem) {
    const code = res.problem.code ? `[${res.problem.code}] ` : "";
    const detail = res.problem.detail || res.problem.title || `HTTP ${res.status}`;
    return `${code}${detail}`;
  }
  return `Request failed with HTTP ${res.status}.`;
}
