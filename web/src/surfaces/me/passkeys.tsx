import { useRef, useState } from "react";
import { type ApiResponse, apiFetch } from "../../lib/api";
import type { PrepareRequest } from "../../lib/confirmed-request";
import { newIdempotencyKey } from "../../crypto/signing";
import { Badge, Button, Field, FieldDescription, FieldLabel, Input } from "../../lib/ui";

export interface SubjectPasskey {
  passkey: string;
  name: string;
  added_at_unix_seconds: number;
  last_used_at_unix_seconds?: number;
  synced: boolean;
  manages_from_unix_seconds: number;
  removal_requested_at_unix_seconds?: number;
  removal_effective_at_unix_seconds?: number;
  removal_requested_by_this_sign_in?: boolean;
  removal_held_back?: boolean;
  split_notice?: "restored" | "removal-dropped" | "removal-reinstated";
}

interface StartedCeremony<Options> {
  ceremony: string;
  options: { publicKey: Options };
}

/** Why the device gave no passkey; in each case nothing was sent to the service for it. */
export type DeviceEnd = "not-used" | "already-there" | "unsupported";

/** How one ceremony ended: with the service's answer, or on the device before that. */
export type CeremonyEnd =
  | { ended: "answered"; response: ApiResponse<unknown> }
  | { ended: DeviceEnd };

const supported = () =>
  typeof PublicKeyCredential !== "undefined" &&
  "parseRequestOptionsFromJSON" in PublicKeyCredential &&
  "parseCreationOptionsFromJSON" in PublicKeyCredential;

const MAX_NAME = 64;
/** What the service accepts, checked before the device makes a passkey. */
export const validName = (name: string) =>
  name !== "" && [...name].length <= MAX_NAME && !/\p{Cc}/u.test(name);

const PATH = "/api/v1/subject/passkeys";

function post<T>(path: string, csrfToken: string, body?: unknown, idempotencyKey?: string) {
  return apiFetch<T>(path, { method: "POST", csrfToken, body, idempotencyKey });
}

/**
 * Confirm one action with a passkey of the account. The service rotates the session.
 * `about` names the account to link, by its claim link, or the linked account it is for.
 */
export async function confirmWithPasskey(
  action: string,
  csrfToken: string,
  about?: { claim_token: string } | { account: string },
): Promise<CeremonyEnd> {
  if (!supported()) return { ended: "unsupported" };
  const started = await post<StartedCeremony<PublicKeyCredentialRequestOptionsJSON>>(
    `${PATH}/confirmation/start`,
    csrfToken,
    { action, ...about },
  );
  if (!started.ok || !started.data) return { ended: "answered", response: started };
  let credential: Credential | null;
  try {
    credential = await navigator.credentials.get({
      publicKey: PublicKeyCredential.parseRequestOptionsFromJSON(started.data.options.publicKey),
    });
  } catch {
    return { ended: "not-used" };
  }
  if (!(credential instanceof PublicKeyCredential)) return { ended: "not-used" };
  return {
    ended: "answered",
    response: await post(`${PATH}/confirmation`, csrfToken, {
      ceremony: started.data.ceremony,
      credential: credential.toJSON(),
    }),
  };
}

/** Add a passkey on this device. The session must be confirmed for `add-passkey`. */
export async function addPasskey(name: string, csrfToken: string): Promise<CeremonyEnd> {
  if (!supported()) return { ended: "unsupported" };
  const started = await post<StartedCeremony<PublicKeyCredentialCreationOptionsJSON>>(
    `${PATH}/start`,
    csrfToken,
  );
  if (!started.ok || !started.data) return { ended: "answered", response: started };
  let credential: Credential | null;
  try {
    credential = await navigator.credentials.create({
      publicKey: PublicKeyCredential.parseCreationOptionsFromJSON(started.data.options.publicKey),
    });
  } catch (error) {
    // The browser's answer when the device holds one of the account's passkeys.
    const already = error instanceof DOMException && error.name === "InvalidStateError";
    return { ended: already ? "already-there" : "not-used" };
  }
  if (!(credential instanceof PublicKeyCredential)) return { ended: "not-used" };
  return {
    ended: "answered",
    response: await post(
      PATH,
      csrfToken,
      { ceremony: started.data.ceremony, name, credential: credential.toJSON() },
      newIdempotencyKey(),
    ),
  };
}

export const formatPasskeyTime = (seconds: number) => new Date(seconds * 1000).toLocaleString();
const when = formatPasskeyTime;

export interface PasskeysPanelProps {
  passkeys: SubjectPasskey[];
  replaceAfterRecovery: boolean;
  confirmedFor: (action: string) => boolean;
  /** What each press sends now: the change itself, or first the confirmation it needs. */
  requests: {
    addAnother: PrepareRequest;
    create: (name: string, onAdded: () => void) => PrepareRequest;
    remove: (passkey: SubjectPasskey) => PrepareRequest;
    keep: (passkey: SubjectPasskey) => PrepareRequest;
  };
}

export function PasskeysPanel({ passkeys, replaceAfterRecovery, confirmedFor, requests }: PasskeysPanelProps) {
  const [name, setName] = useState("");
  const pending = useRef(new Set<string>());
  const [busy, setBusy] = useState(new Set<string>());

  // A second press can arrive before React has rendered the disabled button.
  const once = (action: string, prepare: PrepareRequest): PrepareRequest => () => {
    const request = prepare();
    if ("problem" in request) return request;
    return {
      ...request,
      send: async () => {
        if (pending.current.has(action)) return;
        pending.current.add(action);
        setBusy(new Set(pending.current));
        try {
          await request.send();
        } finally {
          pending.current.delete(action);
          setBusy(new Set(pending.current));
        }
      },
    };
  };
  const now = Date.now() / 1000;
  return (
    <section className="card stack-sm" aria-label="Passkeys">
      <h2 className="card-title">Passkeys</h2>
      {replaceAfterRecovery ? (
        <p className="card-subtitle" role="status">
          Recovery is complete. Your old passkeys no longer work. Add a new passkey on this device.
        </p>
      ) : (
        <p className="card-subtitle">
          {passkeys.length === 0
            ? "This account has no passkey. The first one is added when an account is created."
            : "A passkey confirms it is you with your fingerprint, face or PIN. Keep at least two, on different devices."}
        </p>
      )}
      {passkeys.map((passkey) => (
        <div key={passkey.passkey} className="card-subtle row-between">
          <div className="stack-xs">
            <div className="row">
              <strong>{passkey.name}</strong>
              {passkey.synced ? <Badge tone="neutral">Synced between devices</Badge> : null}
              {passkey.split_notice === "restored" ? (
                <Badge tone="ok">Works again after a separation</Badge>
              ) : null}
              {passkey.split_notice === "removal-dropped" ? (
                <Badge tone="ok">Removal dropped after a separation</Badge>
              ) : null}
              {passkey.removal_effective_at_unix_seconds ? (
                <Badge tone="warn">
                  Will be removed on {when(passkey.removal_effective_at_unix_seconds)}
                </Badge>
              ) : null}
              {passkey.removal_effective_at_unix_seconds &&
              passkey.split_notice === "removal-reinstated" ? (
                <Badge tone="warn">Waiting again after a separation</Badge>
              ) : null}
              {passkey.removal_held_back ? <Badge tone="warn">Removal held back</Badge> : null}
            </div>
            <span className="field-description">
              Added {when(passkey.added_at_unix_seconds)}
              {passkey.last_used_at_unix_seconds
                ? ` · Last used ${when(passkey.last_used_at_unix_seconds)}`
                : " · Not used yet"}
              {passkey.removal_effective_at_unix_seconds &&
              passkey.removal_requested_at_unix_seconds
                ? ` · Removal requested ${when(passkey.removal_requested_at_unix_seconds)}`
                : ""}
              {passkey.removal_effective_at_unix_seconds &&
              passkey.removal_requested_by_this_sign_in
                ? " · Requested from this sign-in"
                : ""}
              {passkey.manages_from_unix_seconds > now
                ? ` · Can remove other passkeys from ${when(passkey.manages_from_unix_seconds)}`
                : ""}
            </span>
            {passkey.removal_held_back ? (
              <span className="field-description">
                {passkeys.length > 1
                  ? "All your other passkeys are being removed, so this one stays for now. Add another passkey or keep another one to start its 72-hour removal."
                  : "This is your only passkey, so it stays for now. Add another passkey to start its 72-hour removal."}
              </span>
            ) : null}
          </div>
          {passkey.removal_effective_at_unix_seconds ? (
            <div className="row">
              <Button size="sm"
                disabled={busy.has("keep")}
                request={once("keep", requests.keep(passkey))}
              >
                {confirmedFor("cancel-passkey-removal") ? "Keep" : "Sign in to keep"} {passkey.name}
              </Button>
              {!passkey.removal_requested_by_this_sign_in ? (
                <Button size="sm" variant="danger"
                  disabled={busy.has("remove")}
                  request={once("remove", requests.remove(passkey))}
                >
                  {confirmedFor("remove-passkey") ? "Remove" : "Confirm to remove"} {passkey.name}
                </Button>
              ) : null}
            </div>
          ) : passkey.removal_held_back ? (
            <Button size="sm"
              disabled={busy.has("keep")}
              request={once("keep", requests.keep(passkey))}
            >
              {confirmedFor("cancel-passkey-removal") ? "Keep" : "Sign in to keep"} {passkey.name}
            </Button>
          ) : passkeys.some(
              (other) =>
                other.passkey !== passkey.passkey &&
                !other.removal_effective_at_unix_seconds &&
                !other.removal_held_back,
            ) ? (
            <Button size="sm" variant="danger"
              disabled={busy.has("remove")}
              request={once("remove", requests.remove(passkey))}
            >
              {confirmedFor("remove-passkey") ? "Remove" : "Confirm to remove"} {passkey.name}
            </Button>
          ) : null}
        </div>
      ))}
      {!replaceAfterRecovery && passkeys.length === 0 ? null : confirmedFor("add-passkey") ? (
        <div className="stack-xs">
          <Field>
            <FieldLabel>Name of the new passkey</FieldLabel>
            <Input value={name} onValueChange={setName} placeholder="e.g. Laptop" />
            <FieldDescription>Only you see this name. At most 64 characters.</FieldDescription>
          </Field>
          <div>
            <Button
              variant="primary"
              disabled={busy.has("add") || !validName(name.trim())}
              request={once("add", requests.create(name.trim(), () => setName("")))}
            >
              Create passkey
            </Button>
          </div>
        </div>
      ) : (
        <div>
          <Button disabled={busy.has("add")} request={once("add", requests.addAnother)}>
            {replaceAfterRecovery ? "Sign in to add a new passkey" : "Confirm to add another passkey"}
          </Button>
        </div>
      )}
    </section>
  );
}
