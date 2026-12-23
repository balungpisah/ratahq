import { useState } from "react";
import { type ApiResponse, apiFetch } from "../../lib/api";
import { newIdempotencyKey } from "../../crypto/signing";
import { Badge, Button, Field, FieldDescription, FieldLabel, Input } from "../../lib/ui";

export interface SubjectPasskey {
  passkey: string;
  name: string;
  added_at_unix_seconds: number;
  last_used_at_unix_seconds?: number;
  synced: boolean;
  manages_from_unix_seconds: number;
  removal_effective_at_unix_seconds?: number;
}

interface StartedCeremony<Options> {
  ceremony: string;
  options: { publicKey: Options };
}

/** How one ceremony ended: with the service's answer, or on the device before that. */
export type CeremonyEnd =
  | { ended: "answered"; response: ApiResponse<unknown> }
  | { ended: "device" };

const PATH = "/api/v1/subject/passkeys";

function post<T>(path: string, csrfToken: string, body?: unknown, idempotencyKey?: string) {
  return apiFetch<T>(path, { method: "POST", csrfToken, body, idempotencyKey });
}

/** Confirm one action with a passkey of the account. The service rotates the session. */
export async function confirmWithPasskey(action: string, csrfToken: string): Promise<CeremonyEnd> {
  const started = await post<StartedCeremony<PublicKeyCredentialRequestOptionsJSON>>(
    `${PATH}/confirmation/start`,
    csrfToken,
    { action },
  );
  if (!started.ok || !started.data) return { ended: "answered", response: started };
  let credential: Credential | null;
  try {
    credential = await navigator.credentials.get({
      publicKey: PublicKeyCredential.parseRequestOptionsFromJSON(started.data.options.publicKey),
    });
  } catch {
    return { ended: "device" };
  }
  if (!(credential instanceof PublicKeyCredential)) return { ended: "device" };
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
  } catch {
    return { ended: "device" };
  }
  if (!(credential instanceof PublicKeyCredential)) return { ended: "device" };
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

const when = (seconds: number) => new Date(seconds * 1000).toLocaleString();

export interface PasskeysPanelProps {
  passkeys: SubjectPasskey[];
  confirmedFor: (action: string) => boolean;
  /** Confirm with a passkey. */
  confirm: (action: string) => Promise<void>;
  /** Confirm with the sign-in provider: another method than a passkey. */
  confirmBySignIn: (action: string) => Promise<void>;
  add: (name: string) => Promise<boolean>;
  remove: (passkey: string) => Promise<void>;
  cancelRemoval: (passkey: string) => Promise<void>;
}

export function PasskeysPanel(props: PasskeysPanelProps) {
  const [name, setName] = useState("");
  const { passkeys, confirmedFor } = props;
  const now = Date.now() / 1000;
  return (
    <section className="card stack-sm" aria-label="Passkeys">
      <h2 className="card-title">Passkeys</h2>
      <p className="card-subtitle">
        {passkeys.length === 0
          ? "This account has no passkey. The first one is added when an account is created."
          : "A passkey confirms it is you with your fingerprint, face or PIN. Keep at least two, on different devices."}
      </p>
      {passkeys.map((passkey) => (
        <div key={passkey.passkey} className="card-subtle row-between">
          <div className="stack-xs">
            <div className="row">
              <strong>{passkey.name}</strong>
              {passkey.synced ? <Badge tone="neutral">Synced between devices</Badge> : null}
              {passkey.removal_effective_at_unix_seconds ? (
                <Badge tone="warn">
                  Will be removed on {when(passkey.removal_effective_at_unix_seconds)}
                </Badge>
              ) : null}
            </div>
            <span className="field-description">
              Added {when(passkey.added_at_unix_seconds)}
              {passkey.last_used_at_unix_seconds
                ? ` · Last used ${when(passkey.last_used_at_unix_seconds)}`
                : " · Not used yet"}
              {passkey.manages_from_unix_seconds > now
                ? ` · Can remove other passkeys from ${when(passkey.manages_from_unix_seconds)}`
                : ""}
            </span>
          </div>
          {passkey.removal_effective_at_unix_seconds ? (
            <Button
              size="sm"
              data-agent-confirm={`Keeps passkey ${passkey.name}`}
              onPress={() =>
                void (confirmedFor("cancel-passkey-removal")
                  ? props.cancelRemoval(passkey.passkey)
                  : props.confirmBySignIn("cancel-passkey-removal"))
              }
            >
              Keep {passkey.name}
            </Button>
          ) : passkeys.length > 1 ? (
            <Button
              size="sm"
              variant="danger"
              data-agent-confirm={`Removes passkey ${passkey.name} after 72 hours`}
              onPress={() =>
                void (confirmedFor("remove-passkey")
                  ? props.remove(passkey.passkey)
                  : props.confirm("remove-passkey"))
              }
            >
              Remove {passkey.name}
            </Button>
          ) : null}
        </div>
      ))}
      {passkeys.length === 0 ? null : confirmedFor("add-passkey") ? (
        <div className="stack-xs">
          <Field>
            <FieldLabel>Name of the new passkey</FieldLabel>
            <Input value={name} onValueChange={setName} placeholder="e.g. Laptop" />
            <FieldDescription>Only you see this name.</FieldDescription>
          </Field>
          <div>
            <Button
              variant="primary"
              disabled={!name.trim()}
              data-agent-confirm="Adds a passkey to this account"
              onPress={async () => {
                if (await props.add(name.trim())) setName("");
              }}
            >
              Create passkey
            </Button>
          </div>
        </div>
      ) : (
        <div>
          <Button onPress={() => void props.confirm("add-passkey")}>Add another passkey</Button>
        </div>
      )}
    </section>
  );
}
