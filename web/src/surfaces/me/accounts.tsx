import { type ReactNode, useEffect, useRef, useState } from "react";
import type { PrepareRequest } from "../../lib/confirmed-request";
import { Badge, Button, SimpleSelect } from "../../lib/ui";

export interface AccountPermission {
  grant_id: string;
  purpose: string;
  recipient: string;
  period_starts_at_unix_seconds: number;
  period_ends_at_unix_seconds: number;
}

/** A permission that ends with an account or its link, and the account it is on. */
export interface EndingPermission {
  application: string;
  membership_handle: string;
  permission: AccountPermission;
}

export interface SubjectAccount {
  application: string;
  membership_handle: string;
  state: string;
  current_session: boolean;
  linked: boolean;
  linked_since_unix_seconds?: number;
  permissions: AccountPermission[];
  permissions_elsewhere: EndingPermission[];
}

/** What the service says unlinking one account ends. */
export interface UnlinkPreview {
  application: string;
  membership_handle: string;
  application_sign_in_opens: boolean;
  permissions_end: EndingPermission[];
  consequence: string;
}

export type AccountDecision = "unlink" | "leave";

const day = (seconds: number) => new Date(seconds * 1000).toLocaleDateString();

/** The facts it covers. A product can still read those after the last day. */
const period = (permission: AccountPermission) =>
  `facts from ${day(permission.period_starts_at_unix_seconds)} to ${day(permission.period_ends_at_unix_seconds)}`;

function EndingPermissions({ permissions }: { permissions: EndingPermission[] }) {
  return permissions.map(({ application, permission }) => (
    <li key={`${application} ${permission.grant_id}`}>
      This permission ends: {permission.grant_id} on your account at {application}, for{" "}
      {permission.recipient} ({permission.purpose}, {period(permission)}).
    </li>
  ));
}

/** Before anything is unlinked: all of what ends, what stays, and who can read it then. */
export function UnlinkConsequences({
  preview,
  leavingRatahq = false,
}: {
  preview: UnlinkPreview;
  leavingRatahq?: boolean;
}) {
  const { application } = preview;
  const elsewhere = preview.permissions_end.some(
    (one) => one.membership_handle !== preview.membership_handle,
  );
  return (
    <ul>
      <li>
        {preview.application_sign_in_opens
          ? `${application}: its own sign-in opens this account again, and RataHQ no longer does.`
          : `${application}: nobody can open this account until ${application} gives you a new claim link.`}
      </li>
      <li>
        The records and disputes of this account stay with it. Whoever has the sign-in of{" "}
        {application} can then read them, also what you wrote in a dispute.
      </li>
      <li>
        Opinions no longer use records across this link. Answers that were already given cannot be
        called back.
      </li>
      <EndingPermissions permissions={preview.permissions_end} />
      <li>If you link the account again, you give each permission again.</li>
      {leavingRatahq ? null : (
        <li>
          {elsewhere ? "Apart from the permissions above, your" : "Your"} RataHQ account and your
          other accounts stay as they are.
        </li>
      )}
    </ul>
  );
}

/** Before an account is left: that it is final, what ends with it and what stays. */
function LeaveConsequences({ account }: { account: SubjectAccount }) {
  const { application, membership_handle, permissions, permissions_elsewhere } = account;
  const here = permissions.map((permission) => ({ application, membership_handle, permission }));
  return (
    <ul>
      <li>
        This account closes for good. It cannot be opened or linked again, by you or by{" "}
        {application}.
      </li>
      <li>
        Its records and disputes stay with {application}, and you can no longer read or contest
        them.
      </li>
      <EndingPermissions permissions={[...here, ...permissions_elsewhere]} />
    </ul>
  );
}

/** What was asked for, read out and in reach of the keyboard as soon as it is there. */
function Shown({ label, children }: { label: string; children: ReactNode }) {
  const group = useRef<HTMLDivElement>(null);
  useEffect(() => group.current?.focus(), []);
  return (
    <div ref={group} tabIndex={-1} className="stack-xs" role="group" aria-label={label}>
      {children}
    </div>
  );
}

export interface AccountsPanelProps {
  accounts: SubjectAccount[];
  /** The account whose record and permissions the page shows, by its handle. */
  shown: string;
  previews: Record<string, UnlinkPreview>;
  /** The person has left RataHQ. Here they only see what becomes of the accounts. */
  departing: boolean;
  /** Leaves that somebody began before the account came back; the person decides elsewhere. */
  undecided: string[];
  onPreview: (account: SubjectAccount) => void;
  onShowOwn: () => void;
  requests: {
    open: (account: SubjectAccount) => PrepareRequest;
    unlink: (account: SubjectAccount, preview: UnlinkPreview) => PrepareRequest;
    leave: (account: SubjectAccount) => PrepareRequest;
    finishLeaving: (account: SubjectAccount) => PrepareRequest;
  };
}

export function AccountsPanel({
  accounts,
  shown,
  previews,
  departing,
  undecided,
  onPreview,
  onShowOwn,
  requests,
}: AccountsPanelProps) {
  const [asked, setAsked] = useState<{ handle: string; about: AccountDecision } | null>(null);
  return (
    <section className="card stack-sm" aria-label="Your accounts">
      <h2 className="card-title">Your Accounts</h2>
      <p className="card-subtitle">
        The accounts you linked open from here only. No application sees the others.
      </p>
      {accounts.map((account) => {
        const { application, membership_handle: handle } = account;
        const preview = previews[handle];
        const leaving = account.state === "leaving";
        const about = asked?.handle === handle && !leaving && !departing ? asked.about : null;
        return (
          <div key={handle} className="card-subtle stack-xs" role="group" aria-label={application}>
            <div className="row-between">
              <strong>{application}</strong>
              <div className="row">
                {account.current_session ? <Badge tone="accent">This session</Badge> : null}
                {shown === handle ? <Badge tone="info">Shown on this page</Badge> : null}
                <Badge tone="neutral">{account.state}</Badge>
              </div>
            </div>
            <span className="field-description">
              {account.linked_since_unix_seconds
                ? `Linked since ${day(account.linked_since_unix_seconds)} · `
                : ""}
              Handle <code>{handle}</code>
            </span>
            {account.permissions.length === 0 ? (
              <span className="field-description">You gave no permission on this account.</span>
            ) : (
              <ul>
                {account.permissions.map((permission) => (
                  <li key={permission.grant_id}>
                    Permission {permission.grant_id}: {permission.recipient} ({permission.purpose},{" "}
                    {period(permission)})
                  </li>
                ))}
              </ul>
            )}
            {account.current_session ? (
              shown === handle ? null : (
                <div>
                  <Button size="sm" onPress={onShowOwn}>
                    Show {application}
                  </Button>
                </div>
              )
            ) : departing ? (
              <p className="card-subtitle">
                {leaving
                  ? "It closes together with your RataHQ account."
                  : "Decide what happens to it under Recovery Codes, where you finish leaving."}
              </p>
            ) : undecided.includes(handle) ? (
              <p className="card-subtitle">
                Somebody began to leave it before your account came back. That may not have been you.
                Decide about it above.
              </p>
            ) : leaving ? (
              <>
                <p className="card-subtitle">
                  You left this account. Finishing closes it for good: it cannot be opened or
                  linked again.
                </p>
                <div>
                  <Button size="sm" variant="danger" request={requests.finishLeaving(account)}>
                    Finish leaving {application}
                  </Button>
                </div>
              </>
            ) : (
              <>
                {account.state === "suspended" ? (
                  <p className="card-subtitle">
                    This account is suspended. Until that ends you cannot leave it by itself
                    {account.linked ? ", but you can unlink it" : ""}.
                  </p>
                ) : null}
                <div className="row">
                  <Button size="sm" request={requests.open(account)}>
                    Open {application}
                  </Button>
                  {account.linked ? (
                    <Button
                      size="sm"
                      onPress={() => {
                        setAsked({ handle, about: "unlink" });
                        onPreview(account);
                      }}
                    >
                      See what unlinking {application} ends
                    </Button>
                  ) : null}
                  {account.state === "suspended" ? null : (
                    <Button size="sm" onPress={() => setAsked({ handle, about: "leave" })}>
                      See what leaving {application} ends
                    </Button>
                  )}
                </div>
              </>
            )}
            {about === "leave" && account.state !== "suspended" ? (
              <Shown label="What leaving does">
                <strong>Leaving your account at {application}:</strong>
                <LeaveConsequences account={account} />
                {account.linked ? (
                  <p className="card-subtitle">
                    To keep the account and only take it off RataHQ, unlink it instead.
                  </p>
                ) : null}
                <div>
                  <Button variant="danger" request={requests.leave(account)}>
                    Leave {application}
                  </Button>
                </div>
              </Shown>
            ) : null}
            {about === "unlink" && preview && account.linked ? (
              <Shown label="What unlinking does">
                <strong>Unlinking your account at {application}:</strong>
                <UnlinkConsequences preview={preview} />
                <div>
                  <Button variant="danger" request={requests.unlink(account, preview)}>
                    Unlink {application}
                  </Button>
                </div>
              </Shown>
            ) : null}
          </div>
        );
      })}
    </section>
  );
}

const DECISIONS = [
  { value: "", label: "Choose" },
  { value: "unlink", label: "Unlink it first" },
  { value: "leave", label: "Leave it too" },
];

/** Leaving RataHQ: every linked account by name, and what the person wants for it. */
export function LinkedAccountDecisions({
  accounts,
  decisions,
  previews,
  canUnlink,
  onDecide,
}: {
  accounts: SubjectAccount[];
  decisions: Record<string, AccountDecision>;
  previews: Record<string, UnlinkPreview>;
  /** Unlinking needs a passkey, which is gone once the person has left RataHQ. */
  canUnlink: boolean;
  onDecide: (account: SubjectAccount, decision: AccountDecision | null) => void;
}) {
  return (
    <div className="stack-sm" role="group" aria-label="Linked accounts when you leave">
      <p className="card-subtitle">
        Nobody could open your linked accounts after you left RataHQ. Decide for each one.
      </p>
      {accounts.map((account) => {
        const { application, membership_handle: handle } = account;
        const decision = decisions[handle];
        const preview = previews[handle];
        return (
          <div key={handle} className="card-subtle stack-xs">
            <SimpleSelect
              label={`Your account at ${application}`}
              value={decision ?? ""}
              options={canUnlink ? DECISIONS : DECISIONS.filter((one) => one.value !== "unlink")}
              onValueChange={(value) =>
                onDecide(account, value === "unlink" || value === "leave" ? value : null)
              }
            />
            {decision === "leave" ? (
              <>
                <p className="card-subtitle">You leave {application} together with RataHQ.</p>
                <LeaveConsequences account={account} />
              </>
            ) : null}
            {decision === "unlink" && preview ? (
              <UnlinkConsequences preview={preview} leavingRatahq />
            ) : null}
          </div>
        );
      })}
    </div>
  );
}

/** What somebody who left RataHQ finds when they sign up again. */
export function ComingBack() {
  return (
    <div className="card-subtle stack-xs">
      <strong>If you sign up to RataHQ again later</strong>
      <ul>
        <li>You start with a new, empty RataHQ account.</li>
        <li>
          An account you unlinked can be linked again: ask that application for a new claim link.
        </li>
        <li>
          An account you left stays closed. It cannot be opened or linked again, and neither can
          your old RataHQ account.
        </li>
        <li>Your old passkeys, recovery codes and permissions do not come back.</li>
      </ul>
    </div>
  );
}
