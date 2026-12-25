import { useState } from "react";
import { apiFetch } from "../../lib/api";
import type { PrepareRequest } from "../../lib/confirmed-request";
import { Button, Field, FieldDescription, FieldLabel, Input, Notice } from "../../lib/ui";

export interface AccountReturnNotice {
  state: string;
  wait_until_unix_seconds?: number;
}

export interface OpenLeave {
  application: string;
  membership_handle: string;
}

type Say = (message: string, tone: "ok" | "warn" | "danger") => void;

const at = (seconds: number) => new Date(seconds * 1000).toISOString();

/** What an open return means for the person whose sign-in still works. */
export function describeReturn({ state, wait_until_unix_seconds: until }: AccountReturnNotice) {
  const what =
    state === "waiting" && until
      ? `can be finished from ${at(until)} on`
      : state === "ready"
        ? "can be finished now"
        : state === "expired"
          ? "ran out of time"
          : "was approved";
  const ends =
    state === "expired"
      ? "You can only read here until it is closed. If it was not you, stop it. If it was you, ask the people who checked you to close it."
      : "You can only read here until it ends. If it was not you, stop it.";
  return `Somebody asked for your RataHQ account to come back with another sign-in. This return ${what}. ${ends}`;
}

/** Until when the service shows this browser its request code again. No code is kept here. */
const REQUEST_CODE_UNTIL = "ratahq-me-request-code-until";
const REQUEST_CODE_SHOWN_MS = 3_600_000;

/** The request code of this browser, or null when it has none (any more). */
export async function readRequestCode(): Promise<string | null> {
  const now = Date.now();
  try {
    if (new URLSearchParams(window.location.search).get("return") === "code") {
      window.localStorage.setItem(REQUEST_CODE_UNTIL, String(now + REQUEST_CODE_SHOWN_MS));
    } else if (!(now < Number(window.localStorage.getItem(REQUEST_CODE_UNTIL)))) {
      return null;
    }
  } catch {
    // Without storage the address alone says it.
    if (new URLSearchParams(window.location.search).get("return") !== "code") return null;
  }
  const res = await apiFetch<{ request_code?: string }>("/api/v1/subject/returns/request-code");
  return (res.ok && res.data?.request_code) || null;
}

export function LostAccess({
  signedIn,
  requestCode,
  onRequest,
  onFinish,
}: {
  signedIn: boolean;
  requestCode: string | null;
  onRequest: () => unknown;
  onFinish: () => unknown;
}) {
  return (
    <section className="card stack-md" aria-label="I lost access">
      <h2 className="card-title">I Lost Access to My RataHQ Account</h2>
      <p className="card-subtitle">
        If you still have a recovery code, use it above. If you have none, two people at RataHQ check
        who you are. Then your account comes back with a new sign-in. They tell you which application
        ID and provider route of RataHQ itself you enter in the fields above.
      </p>
      <Notice tone="warn">
        No deployment can finish a return yet: it needs a sign-in to RataHQ itself, which does not
        exist yet. Until then neither step below works.
      </Notice>
      {signedIn ? (
        <p className="card-subtitle">
          Sign out first. Then you can ask for your account here, and finish the return.
        </p>
      ) : null}
      <div className="grid-2">
        <div className="card-subtle stack-sm">
          <h3 className="card-title">1. Ask for your account</h3>
          <p className="card-subtitle">
            Sign in with an account that you never used for RataHQ and that only you can use. This
            opens nothing yet. You get a request code.
          </p>
          {signedIn ? null : (
            <Button size="sm" onPress={onRequest}>
              Sign in for a request code
            </Button>
          )}
          {requestCode ? (
            <Notice tone="ok">
              <strong>Your request code:</strong> <code data-agent-secret="">{requestCode}</code>
              <br />
              Give it to each of the two people yourself. Do not let one of them pass it on. It says
              which account you signed in with, and it lets nobody in. It is valid for seven days, and
              this page can show it for one hour.
            </Notice>
          ) : null}
        </div>
        <div className="card-subtle stack-sm">
          <h3 className="card-title">2. Finish</h3>
          <p className="card-subtitle">
            Both people have to agree. Then you are told, and you wait 72 hours. After that you have 30
            days to sign in here with the same new account.
          </p>
          {signedIn ? null : (
            <Button size="sm" onPress={onFinish}>
              Finish the return
            </Button>
          )}
        </div>
      </div>
    </section>
  );
}

/** For whoever got a notice about a return they did not ask for. Needs no sign-in. */
export function StopReturn({ say }: { say: Say }) {
  const [code, setCode] = useState("");
  const stop = async () => {
    const objection_code = code.trim();
    if (!objection_code) return say("Enter the objection code from the notice.", "warn");
    const res = await apiFetch("/api/v1/subject/returns/object", {
      method: "POST",
      body: { objection_code },
    });
    if (res.ok) {
      setCode("");
      say("The return is stopped. Nobody got into your account.", "ok");
    } else {
      say(
        "This code stopped nothing. Check it, wait a few minutes and try again. If that does not help, answer the notice.",
        "danger",
      );
    }
  };
  return (
    <section className="card stack-sm" aria-label="Stop a return">
      <h2 className="card-title">I Did Not Ask for a New Sign-In</h2>
      <p className="card-subtitle">
        Did you get a notice that your RataHQ account comes back with a new sign-in, and it was not
        you? Stop it here. You need no sign-in, only the code from the notice.
      </p>
      <Field>
        <FieldLabel>Objection code</FieldLabel>
        <Input data-agent-secret="" value={code} onValueChange={setCode} placeholder="ob1_…" />
        <FieldDescription>Whoever has this code can stop the return, and nothing else.</FieldDescription>
      </Field>
      <div>
        <Button size="sm" variant="danger" onPress={() => void stop()}>
          Stop the return with this code
        </Button>
      </div>
    </section>
  );
}

/** Leaves that were begun before the account came back, maybe by somebody else. */
export function OpenLeaves({
  leaves,
  confirmed,
  request,
}: {
  leaves: OpenLeave[];
  confirmed: boolean;
  request: (leave: OpenLeave, decision: "finish" | "cancel") => PrepareRequest;
}) {
  if (!leaves.length) return null;
  return (
    <section className="card stack-sm" aria-label="Begun leaves">
      <h2 className="card-title">Did You Want to Leave?</h2>
      <p className="card-subtitle">
        Somebody began to leave these memberships before your account came back. That may not have been
        you. Nothing happens until you decide. Each decision needs its own confirmation.
      </p>
      {leaves.map((leave) => (
        <div key={leave.membership_handle} className="card-subtle row-between">
          <strong>{leave.application}</strong>
          <div className="row">
            <Button size="sm" request={request(leave, "cancel")}>
              {confirmed ? "Stay in" : "Confirm to stay in"} {leave.application}
            </Button>
            <Button size="sm" variant="danger" request={request(leave, "finish")}>
              {confirmed ? "Leave" : "Confirm to leave"} {leave.application}
            </Button>
          </div>
        </div>
      ))}
    </section>
  );
}
