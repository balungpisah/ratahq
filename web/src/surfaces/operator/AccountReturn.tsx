import { useRef, useState } from "react";
import {
  named,
  pathSegment,
  type PreparedRequest,
  type PrepareRequest,
  type UnpreparedRequest,
} from "../../lib/confirmed-request";
import {
  Button,
  Field,
  FieldDescription,
  FieldLabel,
  Input,
  Notice,
  SimpleSelect,
} from "../../lib/ui";

interface StoppedReturn {
  return_id: string;
  stopped_at: number;
  expired?: boolean;
  by: string;
  code_shown_to?: Record<string, number>;
}

/** What there is to return of one person's account. */
export interface ReturnCandidate {
  ground: string | null;
  needs_both_checks: boolean;
  returnable: Array<{
    membership: string;
    application: string;
    ratahq_account: boolean;
    linked: boolean;
    holds: string[];
    names_held?: string[];
  }>;
  superseded_alone: string[];
  last_stopped: StoppedReturn | null;
  /** In the way of another filing. */
  open_proposal_id: string | null;
  open_return_id: string | null;
}

/** One approved return. The parts of an open one are absent after its end. */
interface AccountReturnView {
  return_id: string;
  state: string;
  proposed_by_client_id?: string | null;
  approved_by_client_id?: string;
  approved_without_contact?: boolean;
  notice_recorded_by_client_id?: string | null;
  notice_recorded_at_unix_seconds?: number | null;
  wait_until_unix_seconds?: number | null;
  use_until_unix_seconds?: number | null;
  overrules?: string | null;
  sign_in_taken?: boolean;
  code_shown_to?: Record<string, number>;
  stopped: StoppedReturn | null;
}

const GROUNDS: Record<string, string> = {
  compromised: "The account was recorded as compromised.",
  split: "A split left this person without a sign-in.",
  "no-core-sign-in": "The person has no sign-in to RataHQ itself.",
  "no-sign-in": "The person never had a sign-in.",
};

const STOPPED_BY: Record<string, string> = {
  "sign-in": "a sign-in of this person that still worked",
  "somebody-with-objection-code":
    "somebody with the objection code. That can be the person, or an adjudicator who was shown it",
  adjudicator: "an adjudicator",
  compromise: "a compromise that was recorded meanwhile",
  "removals-list": "a restore: it was over already",
};

const CONTACTS = [
  { value: "application-record", label: "An application has a contact" },
  { value: "adjudicator-record", label: "We have a contact ourselves" },
  { value: "none-on-record", label: "There is no contact" },
  { value: "contact-disputed", label: "The contact may not be the person's" },
];

export const PERSON_CHECKS = [
  { value: "", label: "Not checked by me" },
  { value: "known-in-person", label: "I know the person" },
  { value: "video-with-document", label: "Video call with a document" },
  { value: "document-and-account-history", label: "Document and questions about the account" },
  { value: "other-recorded-offline", label: "Another way, recorded offline" },
];

const labelOf = (options: Array<{ value: string; label: string }>, value: string) =>
  options.find((option) => option.value === value)?.label ?? value;

/** What going on after a stopped return does besides opening the next one. */
export const OVERRULING_CLOSES =
  "The approval closes every sign-in the person has left. They stay closed when this return is stopped or runs out, and no command opens them again: the person then needs a new return.";

export const NOT_YET =
  "No deployment can finish a return yet: it needs a sign-in to RataHQ itself, which does not exist yet.";

const at = (seconds: number) => new Date(seconds * 1000).toISOString();

function shownTo(codes?: Record<string, number>): string {
  const entries = Object.entries(codes ?? {});
  return entries.length
    ? entries.map(([client, seconds]) => `${client} (${at(seconds)})`).join(", ")
    : "nobody";
}

/** What an adjudicator does next with a return, in its state. */
function nextStep(view: AccountReturnView): string {
  switch (view.state) {
    case "notice-due":
      return "Approved. The person was not told yet. The wait begins only after the notice is recorded.";
    case "waiting":
      return `Waiting until ${at(view.wait_until_unix_seconds ?? 0)}. The person can stop the return until they finish it.`;
    case "ready":
      return `The wait is over. The person can finish the return until ${at(view.use_until_unix_seconds ?? 0)}.`;
    case "expired":
      return "The time to finish it is over. Close it. A new return needs two adjudicators again.";
    case "stopped":
      return view.stopped
        ? `Stopped on ${at(view.stopped.stopped_at)} by ${STOPPED_BY[view.stopped.by] ?? view.stopped.by}. Nobody got access.`
        : "Stopped. Nobody got access.";
    default:
      return "This return is over.";
  }
}

/** The request code and the check, which each adjudicator gives for themselves. */
export function ReturnConfirmation({
  code,
  onCode,
  check,
  onCheck,
}: {
  code: string;
  onCode: (code: string) => void;
  check: string;
  onCheck: (check: string) => void;
}) {
  return (
    <>
      <Field>
        <FieldLabel>Request code from the person</FieldLabel>
        <Input data-agent-secret="" value={code} onValueChange={onCode} placeholder="rr1_…" />
        <FieldDescription>
          Get it from the person yourself. Do not take it from the other adjudicator: two codes that
          came separately show that nobody swapped the account.
        </FieldDescription>
      </Field>
      <SimpleSelect
        label="How I checked the person"
        value={check}
        options={PERSON_CHECKS}
        onValueChange={onCheck}
        placeholder="Not checked by me"
      />
    </>
  );
}

export interface AccountReturnProps {
  busy: boolean;
  reasonClass: string;
  get: <T>(path: string) => Promise<T | null>;
  request: (
    summary: string,
    path: string,
    input: Record<string, unknown>,
    onDone: (answer: unknown) => unknown,
  ) => PreparedRequest;
  cannotSend: (problem: string) => UnpreparedRequest;
}

const STAYS = "stays";

export function AccountReturn({ busy, reasonClass, get, request, cannotSend }: AccountReturnProps) {
  const [subject, setSubject] = useState("");
  const [candidate, setCandidate] = useState<ReturnCandidate | null>(null);
  const [chosen, setChosen] = useState<Record<string, boolean>>({});
  const [code, setCode] = useState("");
  const [contact, setContact] = useState("application-record");
  const [check, setCheck] = useState("");
  const [overrule, setOverrule] = useState(false);
  const [filed, setFiled] = useState("");

  const [returnId, setReturnId] = useState("");
  const [view, setView] = useState<AccountReturnView | null>(null);
  /** The code and the return it is for. */
  const [objection, setObjection] = useState<{ code: string; of: string } | null>(null);

  const namedSubject = useRef(subject);
  namedSubject.current = subject;
  const namedReturn = useRef(returnId);
  namedReturn.current = returnId;

  /** What an adjudicator got from one person and found out about them. */
  const forgetPerson = () => {
    setCode("");
    setCheck("");
    setContact(CONTACTS[0].value);
  };

  const nameSubject = (value: string) => {
    setSubject(value);
    forgetPerson();
    setCandidate(null);
    setChosen({});
    setOverrule(false);
    setFiled("");
  };

  const nameReturn = (value: string) => {
    setReturnId(value);
    setView(null);
    setObjection(null);
  };

  const readCandidate = async () => {
    const answer = await get<ReturnCandidate>(
      `/operator/identity/persons/${pathSegment(subject.trim())}/return`,
    );
    // Another person may have been named while this one was being read.
    if (answer && namedSubject.current === subject) setCandidate(answer);
  };

  const returnPath = `/operator/identity/returns/${pathSegment(returnId.trim())}`;
  const readReturn = async () => {
    const answer = await get<AccountReturnView>(returnPath);
    if (answer && namedReturn.current === returnId) setView(answer);
  };

  /** A leave of the account itself cannot go on beside its return. */
  const alwaysEnds = (entry: { ratahq_account: boolean }, hold: string) =>
    entry.ratahq_account && hold === "leaving";
  const comesBack = (membership: string) => chosen[membership] === true;
  const holdKey = (membership: string, hold: string) => `${membership}/${hold}`;
  const reason = reasonClass.trim();
  // An expired one is closed without anything to overrule.
  const stopped = candidate?.last_stopped && !candidate.last_stopped.expired;

  const fileRequest: PrepareRequest = () => {
    if (!candidate) return cannotSend("Read what can come back first.");
    const back = candidate.returnable.filter(
      (entry) => entry.ratahq_account || comesBack(entry.membership),
    );
    const lifted = Object.fromEntries(
      back
        .map((entry) => [
          entry.membership,
          entry.holds.filter(
            (hold) => alwaysEnds(entry, hold) || chosen[holdKey(entry.membership, hold)],
          ),
        ])
        .filter(([, holds]) => holds.length > 0),
    ) as Record<string, string[]>;
    const memberships = back
      .filter((entry) => !entry.ratahq_account)
      .map((entry) => entry.membership);
    const ends = Object.entries(lifted).map(([id, holds]) => `${holds.join(" and ")} on ${id}`);
    return request(
      `Files the return of the RataHQ account of ${named(subject.trim())}${
        memberships.length ? `, with ${memberships.join(", ")}` : ", with no other membership"
      }${ends.length ? `, ending ${ends.join(", ")}` : ""}${
        overrule
          ? `, although return ${candidate.last_stopped?.return_id} was stopped; the approval then closes every sign-in the person has left`
          : ""
      }. How the person can be told: "${labelOf(CONTACTS, contact)}". My check: "${labelOf(PERSON_CHECKS, check)}". A second adjudicator must approve it`,
      "/operator/identity/return-proposals",
      {
        reason_class: reason,
        subject: subject.trim(),
        request_code: code.trim(),
        memberships,
        superseded: candidate.superseded_alone,
        lifted,
        contact,
        person_check: check || undefined,
        overrules: overrule ? candidate.last_stopped?.return_id : undefined,
      },
      (answer) => {
        // Another person may have been named meanwhile. Their view names the open proposal.
        if (namedSubject.current !== subject) return;
        const proposal = (answer as { result?: { proposal?: { proposal_id?: string } } }).result
          ?.proposal;
        setFiled(proposal?.proposal_id ?? "");
        forgetPerson();
      },
    );
  };

  const step =
    (summary: string, path: string, reasonForIt = reason, ends = false): PrepareRequest =>
    () =>
      request(
        `${summary} ${named(returnId.trim())}${ends && view?.overrules ? ". The sign-ins that its approval closed stay closed" : ""}`,
        `${returnPath}/${path}`,
        { reason_class: reasonForIt },
        async (answer) => {
          // Another return may have been named meanwhile, and this code stops the earlier one.
          if (namedReturn.current !== returnId) return;
          const shown = (answer as { objection_code?: string }).objection_code;
          setObjection(shown ? { code: shown, of: returnId.trim() } : null);
          await readReturn();
        },
      );

  const open = view !== null && !["stopped", "ended"].includes(view.state);

  return (
    <div className="grid-2">
      <div className="card-subtle stack-sm">
        <h3 className="card-title">Return an Account: File</h3>
        <p className="card-subtitle">
          For a person who lost every way to sign in. Two adjudicators check the person, somebody
          tells the person, and the person signs in after a wait. None of you can finish it alone.{" "}
          {NOT_YET}
        </p>
        <Field>
          <FieldLabel>Person whose account comes back</FieldLabel>
          <Input value={subject} onValueChange={nameSubject} />
        </Field>
        <Button size="sm" disabled={busy || !subject.trim()} onPress={() => void readCandidate()}>
          Read what can come back
        </Button>
        {candidate ? (
          <>
            <Notice tone={candidate.ground ? "info" : "warn"}>
              {candidate.ground
                ? (GROUNDS[candidate.ground] ?? candidate.ground)
                : "This account cannot be returned now: the person can still sign in, or a recovery or return is open."}
              {candidate.needs_both_checks
                ? " Both adjudicators must record how they checked the person."
                : ""}
            </Notice>
            {candidate.open_proposal_id ? (
              <Notice tone="warn">
                A proposal to return this account waits for a second adjudicator:{" "}
                <code>{candidate.open_proposal_id}</code>. Read it under Proposal Decision. If it is
                wrong, refuse it there. Then another one can be filed.
              </Notice>
            ) : null}
            {candidate.open_return_id ? (
              <Notice tone="warn">
                A return of this account is open: <code>{candidate.open_return_id}</code>. Read it by
                this return ID.
              </Notice>
            ) : null}
            {candidate.last_stopped ? (
              <Notice tone="warn">
                The last return, <code>{candidate.last_stopped.return_id}</code>, ended on{" "}
                {at(candidate.last_stopped.stopped_at)}. It was stopped by{" "}
                {STOPPED_BY[candidate.last_stopped.by] ?? candidate.last_stopped.by}. The objection
                code was shown to: {shownTo(candidate.last_stopped.code_shown_to)}.
              </Notice>
            ) : null}
            {candidate.superseded_alone.length ? (
              <Notice tone="warn">
                One person alone ended these memberships. They do not come back:{" "}
                <code>{candidate.superseded_alone.join(", ")}</code>
              </Notice>
            ) : null}
            {candidate.returnable.map((entry) => (
              <div key={entry.membership} className="stack-xs">
                {entry.ratahq_account ? (
                  <p className="card-subtitle">
                    The RataHQ account <code>{entry.membership}</code> always comes back.
                    {entry.holds.includes("leaving") ? " The leave that was begun for it ends." : ""}
                  </p>
                ) : (
                  <SimpleSelect
                    label={`${entry.application}, ${entry.linked ? "linked by the person, " : ""}membership ${entry.membership}`}
                    value={comesBack(entry.membership) ? "back" : STAYS}
                    options={[
                      { value: STAYS, label: "Does not come back" },
                      { value: "back", label: "Comes back" },
                    ]}
                    onValueChange={(value) =>
                      setChosen((now) => ({ ...now, [entry.membership]: value === "back" }))
                    }
                  />
                )}
                {entry.linked && !comesBack(entry.membership) ? (
                  <p className="card-subtitle">
                    The person linked this account, which ended its product’s sign-in. If it does not
                    come back, nobody opens it.
                  </p>
                ) : null}
                {entry.names_held?.length ? (
                  <p className="card-subtitle">
                    These account names stay held: <code>{entry.names_held.join(", ")}</code>
                  </p>
                ) : null}
                {entry.ratahq_account || comesBack(entry.membership)
                  ? entry.holds
                      // Only the returned person decides about leaving a product.
                      .filter((hold) => hold !== "leaving")
                      .map((hold) => (
                        <SimpleSelect
                          key={hold}
                          label={`State "${hold}" of ${entry.membership}`}
                          value={chosen[holdKey(entry.membership, hold)] ? "ends" : STAYS}
                          options={[
                            { value: STAYS, label: "Stays" },
                            { value: "ends", label: "Ends with the return" },
                          ]}
                          onValueChange={(value) =>
                            setChosen((now) => ({
                              ...now,
                              [holdKey(entry.membership, hold)]: value === "ends",
                            }))
                          }
                        />
                      ))
                  : null}
              </div>
            ))}
            <SimpleSelect
              label="How the person can be told"
              value={contact}
              options={CONTACTS}
              onValueChange={setContact}
            />
            <ReturnConfirmation code={code} onCode={setCode} check={check} onCheck={setCheck} />
            {stopped ? (
              <SimpleSelect
                label="Go on although the last return was stopped"
                value={overrule ? "yes" : "no"}
                options={[
                  { value: "no", label: "No" },
                  { value: "yes", label: "Yes, the person was checked again" },
                ]}
                onValueChange={(value) => setOverrule(value === "yes")}
              />
            ) : null}
            {stopped && overrule ? <Notice tone="warn">{OVERRULING_CLOSES}</Notice> : null}
            <Button
              size="sm"
              variant="primary"
              disabled={
                busy ||
                !candidate.ground ||
                candidate.open_proposal_id !== null ||
                !reason ||
                !code.trim()
              }
              request={fileRequest}
            >
              File the return
            </Button>
          </>
        ) : null}
        {filed ? (
          <Notice tone="ok">
            Filed. Give this proposal ID to the second adjudicator: <code>{filed}</code>. Do not give
            them the request code.
          </Notice>
        ) : null}
      </div>

      <div className="card-subtle stack-sm">
        <h3 className="card-title">Return an Account: Notice and Stop</h3>
        <Field>
          <FieldLabel>Return ID</FieldLabel>
          <Input value={returnId} onValueChange={nameReturn} />
          <FieldDescription>The ID of the approved proposal.</FieldDescription>
        </Field>
        <Button size="sm" disabled={busy || !returnId.trim()} onPress={() => void readReturn()}>
          Read return
        </Button>
        {view ? (
          <>
            <Notice tone={view.state === "expired" || view.sign_in_taken ? "warn" : "info"}>
              {view.sign_in_taken
                ? "This return cannot be finished any more: a sign-in of the person was taken away, or the new account is already in use. Stop it and file a new one."
                : nextStep(view)}
            </Notice>
            {open ? (
              <dl className="kv-list">
                <dt>Filed by</dt>
                <dd>{view.proposed_by_client_id ?? "no longer known"}</dd>
                <dt>Approved by</dt>
                <dd>{view.approved_by_client_id}</dd>
                <dt>Notice recorded by</dt>
                <dd>
                  {view.notice_recorded_by_client_id
                    ? `${view.notice_recorded_by_client_id}, ${at(view.notice_recorded_at_unix_seconds ?? 0)}`
                    : view.approved_without_contact
                      ? "nobody: there was no contact"
                      : "nobody yet"}
                </dd>
                <dt>Objection code shown to</dt>
                <dd>{shownTo(view.code_shown_to)}</dd>
                {view.overrules ? (
                  <>
                    <dt>Goes on after the stopped return</dt>
                    <dd>
                      <code>{view.overrules}</code>. Its approval closed every sign-in the person had
                      left. They stay closed if you stop it: the person then needs a new return.
                    </dd>
                  </>
                ) : null}
              </dl>
            ) : null}
          </>
        ) : null}
        {objection ? (
          <Notice tone="warn">
            <strong>Objection code for the notice of return {objection.of}:</strong>{" "}
            <code data-agent-secret="">{objection.code}</code>. Put it into the notice and nowhere
            else. Whoever has it can stop this return. It is on record that you saw it.
          </Notice>
        ) : null}
        <p className="card-subtitle">
          The adjudicator who did not file the return should send the notice, over the contact on
          record and not over one that the person gave you now.
        </p>
        <div className="row">
          <Button
            size="sm"
            disabled={busy || !open || !reason}
            request={step("Shows you the objection code and records that you make the notice of return", "notice")}
          >
            Make the notice
          </Button>
          <Button
            size="sm"
            variant="primary"
            disabled={busy || view?.state !== "notice-due" || !reason}
            request={step("Records that the person was told, which begins the wait of return", "notice/recorded")}
          >
            Record that the person was told
          </Button>
          {view?.state === "expired" ? (
            <Button
              size="sm"
              disabled={busy}
              request={step("Closes the expired return", "stop", "return-expired", true)}
            >
              Close the expired return
            </Button>
          ) : (
            <Button
              size="sm"
              variant="danger"
              disabled={busy || !open || !reason}
              request={step("Stops return", "stop", reason, true)}
            >
              Stop this return
            </Button>
          )}
        </div>
      </div>
    </div>
  );
}
