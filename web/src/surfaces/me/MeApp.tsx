import { useCallback, useEffect, useRef, useState } from "react";
import { AgentStatusPill } from "../../lib/agent-bridge";
import { apiFetch, formatProblemSummary } from "../../lib/api";
import {
  MADE_WHEN_SENT,
  named,
  pathSegment,
  type PreparedRequest,
  type PrepareRequest,
  type UnpreparedRequest,
} from "../../lib/confirmed-request";
import { newIdempotencyKey } from "../../crypto/signing";
import {
  Badge,
  Button,
  Field,
  FieldDescription,
  FieldLabel,
  Input,
  Notice,
  SimpleSelect,
  Tabs,
  TabsList,
  TabsPanel,
  TabsTab,
} from "../../lib/ui";
import {
  type CeremonyEnd,
  type DeviceEnd,
  type SubjectPasskey,
  PasskeysPanel,
  type PasskeysPanelProps,
  addPasskey,
  confirmWithPasskey,
  formatPasskeyTime,
  validName,
} from "./passkeys";
import {
  type AccountReturnNotice,
  type OpenLeave,
  LostAccess,
  OpenLeaves,
  StopReturn,
  describeReturn,
  readRequestCode,
} from "./returning";
import {
  type AccountDecision,
  AccountsPanel,
  type AccountsPanelProps,
  ComingBack,
  LinkedAccountDecisions,
  type SubjectAccount,
  type UnlinkPreview,
} from "./accounts";

interface SubjectSession {
  application: string;
  membership_handle: string;
  class: string;
  csrf_token: string;
  absolute_expires_at_unix_seconds: number;
  step_up_action?: string | null;
  step_up_expires_at_unix_seconds?: number | null;
  /** The account the confirmation is for; absent where it can be only this session's own. */
  step_up_account?: string | null;
  recovery_code_session?: boolean;
  recovery?: {
    quarantine_until_unix_seconds: number;
    contested: boolean;
  } | null;
  account_return?: AccountReturnNotice | null;
  /** The account came back, and its person has made no recovery codes since. */
  account_returned?: boolean;
}

interface SubjectClaim {
  claim_id: string;
  signal_type: string;
  state: string;
  finalized?: boolean;
  /** This claim, or one that it replaces, was disputed. It stays true after the claim changed. */
  disputed?: boolean;
  confidential?: boolean;
  contest_path: string;
}

interface SubjectMembershipRecord {
  application: string;
  membership_handle: string;
  state: string;
  current_session?: boolean;
  leave_cancelled?: boolean;
  projection?: {
    claims: SubjectClaim[];
    truncated?: boolean;
    next_cursor?: string | null;
  } | null;
}

interface SubjectGrant {
  grant_id: string;
  purpose: string;
  recipient: string;
  period_starts_at_unix_seconds: number;
  period_ends_at_unix_seconds: number;
}

/** What a confirmation is about, if it is not the account the session signed in to. */
type About = { claim_token: string } | { account: string };

/** What a claim link would link, as the service told the person before they agree. */
interface ClaimLink {
  token: string;
  application: string;
  recovery_codes_saved: boolean;
}

interface SubjectBinding {
  binding_ref: string;
  issuer: string;
  current_session?: boolean;
  /** The person removed it, and a restore of the service made it work again. */
  removed_before_restore?: boolean;
  unlink_consequence: string;
}

const DEVICE_OUTCOMES: Record<DeviceEnd, string> = {
  "not-used": "The passkey was not used. Nothing was changed.",
  "already-there": "This device already has a passkey of this account. Use another device.",
  unsupported: "This browser cannot use passkeys. Nothing was changed.",
};

const ALREADY_HELD =
  "You already have an account in that application, and RataHQ keeps one for each. Nothing was changed.";

const URL_OUTCOMES: Record<string, Record<string, string>> = {
  signin: {
    ok: "Signed in.",
    redeemed: "Invitation redeemed. Sign in once more to open your session.",
    failed: "Sign-in could not be completed.",
  },
  stepup: {
    leave: "Confirmed. You can now leave (for five minutes).",
    link: "Confirmed. You can now add a sign-in (for five minutes).",
    "link-account": "Confirmed. You can now link this account (for five minutes).",
    unlink: "Confirmed. You can now remove a sign-in method (for five minutes).",
    "recovery-codes": "Confirmed. You can now create recovery codes (for five minutes).",
    "add-passkey": "Confirmed. Name the new passkey and create it (for five minutes).",
    "remove-passkey": "Confirmed. You can now remove a passkey (for five minutes).",
    "cancel-passkey-removal": "Confirmed. You can now keep the passkey (for five minutes).",
    "create-grant": "Confirmed. You can now create one presentation grant (for five minutes).",
    "open-account": "Confirmed. The record of this account is open (for five minutes).",
    "unlink-account": "Confirmed. You can now unlink this account (for five minutes).",
    failed: "Confirmation could not be completed. Nothing was changed.",
  },
  link: {
    ok: "The account is linked.",
    conflict: "That account is already linked elsewhere. Nothing was changed.",
    failed: "Linking could not be completed. Nothing was changed.",
  },
  return: {
    code: "Signed in for a request code. Nothing was opened.",
    "no-code":
      "You got no request code. Try again with an account that you never used for RataHQ.",
    // Whether an account came back is for the session to say, and not for an address.
    ok: "Signed in.",
    done: "Sign in with your new account now.",
    failed:
      "This did not work. Your account may still be waiting, or the return was stopped. Ask the people who check it.",
  },
};

const PURPOSE_OPTIONS = [
  { value: "living_record", label: "living_record" },
  { value: "standing_evidence", label: "standing_evidence" },
  { value: "safety", label: "safety" },
];

function readInitialOutcome(): string {
  if (typeof window === "undefined") return "";
  const params = new URLSearchParams(window.location.search);
  for (const [flow, messages] of Object.entries(URL_OUTCOMES)) {
    const val = params.get(flow);
    if (val && Object.hasOwn(messages, val)) {
      return messages[val];
    }
  }
  return "";
}

function readStored(key: string, fallback: string): string {
  try {
    return window.localStorage.getItem(key) || fallback;
  } catch {
    return fallback;
  }
}

/** Where the record goes on after these memberships, if any of them has older claims. */
function cursorAfter(loaded: SubjectMembershipRecord[]): string | null {
  return (
    loaded.find((m) => m.projection?.truncated && m.projection.next_cursor)?.projection
      ?.next_cursor ?? null
  );
}

/** Add a page of older claims to the memberships they belong to. */
function withOlderClaims(
  loaded: SubjectMembershipRecord[],
  older: SubjectMembershipRecord[],
): SubjectMembershipRecord[] {
  return loaded.map((m) => {
    const page = older.find((o) => o.membership_handle === m.membership_handle)?.projection;
    if (!page) return m;
    return { ...m, projection: { ...page, claims: [...(m.projection?.claims ?? []), ...page.claims] } };
  });
}

const ofAccount = (account: string | null) =>
  account ? `?account=${encodeURIComponent(account)}` : "";

export function MeApp() {
  const [outcome, setOutcome] = useState<string>(() => readInitialOutcome());
  const [outcomeTone, setOutcomeTone] = useState<"info" | "ok" | "warn" | "danger">("info");
  const [application, setApplication] = useState<string>(() =>
    readStored("ratahq-me-application", ""),
  );
  const [routeId, setRouteId] = useState<string>(() =>
    readStored("ratahq-me-route", "primary"),
  );
  const [invitation, setInvitation] = useState("");
  const [recoveryCodeInput, setRecoveryCodeInput] = useState("");

  const [session, setSession] = useState<SubjectSession | null>(null);
  const [sessionUnread, setSessionUnread] = useState(false);
  const [memberships, setMemberships] = useState<SubjectMembershipRecord[]>([]);
  const [nextCursor, setNextCursor] = useState<string | null>(null);
  const [grants, setGrants] = useState<SubjectGrant[]>([]);
  const [consentRevision, setConsentRevision] = useState(0);
  const [bindings, setBindings] = useState<SubjectBinding[]>([]);
  // Only a session signed in to RataHQ itself has passkeys; for any other this stays null.
  const [passkeyList, setPasskeyList] = useState<{
    passkeys: SubjectPasskey[];
    replacement_after_recovery: boolean;
  } | null>(null);
  const passkeys = passkeyList?.passkeys ?? null;
  const replaceAfterRecovery = passkeyList?.replacement_after_recovery === true && passkeys?.length === 0;
  const [passkeysUnread, setPasskeysUnread] = useState(false);
  const [generatedCodes, setGeneratedCodes] = useState<string[]>([]);
  const [requestCode, setRequestCode] = useState<string | null>(null);
  const [openLeaves, setOpenLeaves] = useState<OpenLeave[]>([]);
  // Kept while the page shows the new codes: after that the session does not say it any more.
  const [returned, setReturned] = useState(false);

  // Where the account to link signs in; often not the route of this session.
  const [linkRouteId, setLinkRouteId] = useState(routeId);

  // Claim link form
  const [claimToken, setClaimToken] = useState("");
  const [claimLink, setClaimLink] = useState<ClaimLink | null>(null);
  // The claim token the person confirmed for: the confirmation counts for no other.
  const [confirmedToken, setConfirmedToken] = useState<string | null>(null);

  // The accounts this session may see; more than its own one only after signing in to RataHQ.
  const [accounts, setAccounts] = useState<SubjectAccount[]>([]);
  // The linked account the page shows and acts on; null for the session's own.
  const [account, setAccount] = useState<string | null>(null);
  const [recordClosed, setRecordClosed] = useState(false);
  const [previews, setPreviews] = useState<Record<string, UnlinkPreview>>({});
  const [decisions, setDecisions] = useState<Record<string, AccountDecision>>({});
  const accountsRef = useRef<HTMLDivElement>(null);
  // Only the latest reading of the data may fill the page; an older answer can come after it.
  const reading = useRef(0);

  // Grant creation form
  const [grantId, setGrantId] = useState("");
  const [grantRecipient, setGrantRecipient] = useState("");
  const [grantPurpose, setGrantPurpose] = useState("living_record");
  const [grantStart, setGrantStart] = useState(() =>
    String(Math.floor(Date.now() / 1000) - 86_400 * 30),
  );
  const [grantEnd, setGrantEnd] = useState(() =>
    String(Math.floor(Date.now() / 1000) + 86_400 * 365),
  );

  // Direct contestation form
  const [contestClaimId, setContestClaimId] = useState("");
  const [contestReason, setContestReason] = useState("subject-direct-contestation");

  const say = useCallback((msg: string, tone: "info" | "ok" | "warn" | "danger" = "info") => {
    setOutcome(msg);
    setOutcomeTone(tone);
  }, []);

  const persistCoordinates = () => {
    const app = application.trim();
    const rt = routeId.trim();
    try {
      window.localStorage.setItem("ratahq-me-application", app);
      window.localStorage.setItem("ratahq-me-route", rt);
    } catch {
      // ignore storage errors
    }
    return { application: app, route: rt };
  };

  /** `about` is a linked account, or for `link-account` the claim token. */
  const steppedUpFor = (action: string, about: string | null = null): boolean => {
    if (!session || session.step_up_action !== action) return false;
    const own = session.membership_handle;
    const same =
      action === "link-account"
        ? confirmedToken === about
        : (session.step_up_account ?? own) === (about ?? own);
    if (!same) return false;
    return (session.step_up_expires_at_unix_seconds ?? 0) * 1000 > Date.now();
  };

  /** The accounts it read, or null when they are not known now. */
  const refresh = useCallback(async (shown: string | null): Promise<SubjectAccount[] | null> => {
    const mine = ++reading.current;
    const late = () => mine !== reading.current;
    const res = await apiFetch<SubjectSession>("/api/v1/subject/session");
    if (late()) return null;
    const s = res.ok ? res.data : null;
    // Only a refusal says that nobody is signed in; any other failure leaves that open.
    const unread = !s && res.status !== 401;
    setSessionUnread(unread);
    if (unread) return null;
    const ordinary = s?.class === "ordinary";
    const readsRecord = ordinary || s?.class === "rights-recovery";
    // The session appears together with its passkeys: they decide how it confirms an action.
    const passkeyRes = ordinary
      ? await apiFetch<NonNullable<typeof passkeyList>>("/api/v1/subject/passkeys")
      : null;
    if (late()) return null;
    setSession(s);
    setReturned((before) => s?.account_returned === true || (s !== null && before));
    setPasskeyList(passkeyRes?.ok ? passkeyRes.data ?? null : null);
    // A refusal means the session has none; any other failure leaves that open.
    setPasskeysUnread(!!passkeyRes && (passkeyRes.networkError || passkeyRes.status >= 500));
    // While leaving RataHQ too: a merge may have brought an account to decide about.
    const accountRes =
      s && (ordinary || s.class === "departure")
        ? await apiFetch<{ accounts?: SubjectAccount[] }>("/api/v1/subject/accounts")
        : null;
    if (late()) return null;
    const held = accountRes?.ok ? accountRes.data?.accounts ?? [] : [];
    setAccounts(held);
    const open = held.some((one) => one.membership_handle === shown) ? shown : null;
    setAccount(open);
    if (!readsRecord) {
      setMemberships([]);
      setNextCursor(null);
      setGrants([]);
    }
    if (!ordinary) {
      setBindings([]);
      setOpenLeaves([]);
    }
    if (readsRecord) {
      const [recRes, grantRes] = await Promise.all([
        apiFetch<{ memberships: SubjectMembershipRecord[] }>(`/api/v1/subject/record${ofAccount(open)}`),
        apiFetch<{ grants?: SubjectGrant[]; consent_revision?: number }>(
          `/api/v1/subject/grants${ofAccount(open)}`,
        ),
      ]);
      if (late()) return null;
      // The record of a linked account closes again after five minutes or the next confirmation.
      setRecordClosed(open !== null && !recRes.ok);
      if (open && !recRes.ok) {
        setMemberships([]);
        setNextCursor(null);
      }
      if (open && !grantRes.ok) setGrants([]);
      if (recRes.ok && recRes.data) {
        const loaded = recRes.data.memberships ?? [];
        setMemberships(loaded);
        setNextCursor(cursorAfter(loaded));
      }
      if (grantRes.ok && grantRes.data) {
        setGrants(grantRes.data.grants ?? []);
        setConsentRevision(grantRes.data.consent_revision ?? 0);
      }
    }
    if (ordinary) {
      const bindRes = await apiFetch<{ bindings: SubjectBinding[] }>("/api/v1/subject/bindings");
      if (late()) return null;
      if (bindRes.ok && bindRes.data) {
        setBindings(bindRes.data.bindings ?? []);
      }
      // Only a session signed in to RataHQ itself has any.
      const leaves = await apiFetch<{ leaves?: OpenLeave[] }>("/api/v1/subject/open-leaves");
      if (late()) return null;
      setOpenLeaves((leaves.ok && leaves.data?.leaves) || []);
    }
    return accountRes?.ok ? held : null;
  }, []);

  useEffect(() => {
    void readRequestCode().then(setRequestCode);
  }, []);

  useEffect(() => {
    void refresh(null);
  }, [refresh]);

  // The record of a linked account is open for as long as its confirmation, also on the screen.
  const recordEnds = session?.step_up_expires_at_unix_seconds ?? 0;
  useEffect(() => {
    if (!account || recordClosed) return;
    const timer = setTimeout(
      () => {
        setRecordClosed(true);
        setMemberships([]);
        setNextCursor(null);
      },
      Math.max(0, recordEnds * 1000 - Date.now()),
    );
    return () => clearTimeout(timer);
  }, [account, recordClosed, recordEnds, memberships]);

  const beginRedirectFlow = async (
    path: string,
    body: Record<string, unknown>,
    withCsrf = false,
  ) => {
    const res = await apiFetch<{ authorization_url?: string }>(path, {
      method: "POST",
      body,
      csrfToken: withCsrf ? session?.csrf_token : undefined,
    });
    if (!res.ok || !res.data?.authorization_url) {
      if (res.problem?.code === "subject-step-up-required") {
        say("Please confirm it is you first (step-up required).", "warn");
      } else if (res.problem?.code === "passkey-refused" && !passkeys) {
        say("Your account has a passkey. Sign in to RataHQ to confirm this.", "warn");
      } else {
        say(formatProblemSummary(res), "danger");
      }
      return;
    }
    window.location.assign(res.data.authorization_url);
  };

  const confirmBySignIn = (action: string) =>
    beginRedirectFlow("/api/v1/subject/step-up", { route: routeId.trim(), action }, true);

  /** Whether the ceremony succeeded; says so when it did not. The session is read again. */
  const finishCeremony = async (end: CeremonyEnd, shown = account): Promise<boolean> => {
    const answered = end.ended === "answered" && end.response.ok;
    await refresh(answered ? shown : account);
    if (end.ended !== "answered") {
      say(DEVICE_OUTCOMES[end.ended], "warn");
      return false;
    }
    if (end.response.problem?.code === "subject-account-already-held") say(ALREADY_HELD, "warn");
    else if (!end.response.ok) say(formatProblemSummary(end.response), "danger");
    return end.response.ok;
  };

  /** Confirm it is the person: with a passkey once the account has one, else by signing in. */
  const confirm = async (action: string, about?: About) => {
    if (!session) return;
    if (passkeysUnread) {
      say("Your passkeys could not be read. Reload the page and try again.", "warn");
      return;
    }
    if (!passkeys?.length) {
      await confirmBySignIn(action);
      return;
    }
    const confirmed = await confirmWithPasskey(action, session.csrf_token, about);
    const opened = action === "open-account" && about && "account" in about ? about.account : account;
    if (await finishCeremony(confirmed, opened)) {
      setConfirmedToken(about && "claim_token" in about ? about.claim_token : null);
      say(URL_OUTCOMES.stepup[action], "ok");
    }
  };

  const handleAddPasskey = async (name: string): Promise<boolean> => {
    if (!session) return false;
    const heldBack = passkeys?.find((p) => p.removal_held_back);
    const added = await finishCeremony(await addPasskey(name, session.csrf_token));
    if (added) {
      say(
        heldBack
          ? `Passkey ${name} was added. The held-back removal of ${thePasskey(heldBack)} now waits 72 hours; until then you can keep it.`
          : `Passkey ${name} was added.`,
        "ok",
      );
    }
    return added;
  };

  /** What unlinking `handle` ends now. Without an answer nothing is decided about it either. */
  const loadPreview = async (handle: string) => {
    const res = await apiFetch<UnlinkPreview>(
      `/api/v1/subject/accounts/${pathSegment(handle)}/unlink`,
    );
    const seen = res.ok ? res.data : null;
    if (!seen) {
      say(formatProblemSummary(res), "danger");
      setDecisions(({ [handle]: decision, ...others }) =>
        decision === "leave" ? { ...others, [handle]: decision } : others,
      );
    }
    setPreviews(({ [handle]: _old, ...others }) => (seen ? { ...others, [handle]: seen } : others));
  };

  /** Any change can change what an unlink ends, so what the page says of that is read again. */
  const refreshWithPreviews = async () => {
    const held = await refresh(account);
    if (!held) return;
    const open = held
      .filter((one) => one.linked && one.state !== "leaving")
      .map((one) => one.membership_handle);
    const known = (one: [string, unknown]) => open.includes(one[0]);
    setDecisions((old) => Object.fromEntries(Object.entries(old).filter(known)));
    setPreviews((old) => Object.fromEntries(Object.entries(old).filter(known)));
    await Promise.all(Object.keys(previews).filter((one) => open.includes(one)).map(loadPreview));
  };

  const act = async <T = Record<string, unknown>>(
    path: string,
    body?: Record<string, unknown>,
  ): Promise<T | null> => {
    if (!session) return null;
    const res = await apiFetch<T>(path, {
      method: "POST",
      body,
      csrfToken: session.csrf_token,
      idempotencyKey: newIdempotencyKey(),
    });
    if (!res.ok) {
      const code = res.problem?.code;
      if (code === "subject-step-up-required") {
        say("Please confirm it is you again first (step-up required).", "warn");
      } else if (code === "subject-confirmation-required") {
        say("What this does has changed. Review it and confirm again.", "warn");
      } else if (code === "subject-account-already-held") {
        say(ALREADY_HELD, "warn");
      } else if (code === "subject-linked-accounts-undecided") {
        // The service names the account; what the person saw of the others may be old as well.
        setDecisions({});
        say(formatProblemSummary(res), "warn");
      } else if (code === "subject-session-class-insufficient") {
        say("This session cannot perform that action.", "danger");
      } else {
        say(formatProblemSummary(res), "danger");
      }
      await refreshWithPreviews();
      return null;
    }
    await refreshWithPreviews();
    return res.data;
  };

  const handleLoadNextPage = async () => {
    if (!nextCursor) return;
    const mine = reading.current;
    const res = await apiFetch<{ memberships: SubjectMembershipRecord[] }>(
      `/api/v1/subject/record?after_claim_id=${encodeURIComponent(nextCursor)}${account ? `&account=${encodeURIComponent(account)}` : ""}`,
    );
    if (res.ok && res.data && mine === reading.current) {
      const older = res.data.memberships ?? [];
      setMemberships((prev) => withOlderClaims(prev, older));
      setNextCursor(cursorAfter(older));
    }
  };

  const cannotSend = (problem: string): UnpreparedRequest => ({
    problem,
    show: () => say(problem, "warn"),
  });

  const subjectRequest = (
    summary: string,
    path: string,
    body?: Record<string, unknown>,
    onDone?: (answer: Record<string, unknown>) => void,
  ): PreparedRequest => ({
    summary,
    path,
    body,
    send: async () => {
      const answer = await act(path, body);
      if (answer) onDone?.(answer);
    },
  });

  /** Confirms with the sign-in provider, and does nothing else. */
  const signInRequest = (action: string, before: string): PreparedRequest => {
    const path = "/api/v1/subject/step-up";
    const body = { route: routeId.trim(), action };
    return {
      summary: `Sends you to sign in again first; it does not yet ${before}`,
      path,
      body,
      send: () => beginRedirectFlow(path, body, true),
    };
  };

  /** A protected action is confirmed first, the way [`confirm`] does it, and does nothing else. */
  const stepUpRequest = (
    action: string,
    before: string,
    about?: About,
  ): PreparedRequest | UnpreparedRequest => {
    if (passkeysUnread) {
      return cannotSend("Your passkeys could not be read. Reload the page and try again.");
    }
    if (passkeys?.length) {
      return {
        summary: `Asks for your passkey first; it does not yet ${before}`,
        path: "/api/v1/subject/passkeys/confirmation/start",
        body: { action, ...about },
        send: () => confirm(action, about),
      };
    }
    if (about) return cannotSend("This needs a passkey, and this account has none.");
    return signInRequest(action, before);
  };

  /** Names the linked account the page shows, in a request about it. */
  const onAccount = account ? { account } : {};
  const shownAccount = accounts.find((one) => one.membership_handle === account);
  const atShown = shownAccount ? ` on your account at ${named(shownAccount.application)}` : "";

  // Two passkeys may have one name, so the question also says the id.
  const thePasskey = ({ passkey, name }: SubjectPasskey) => `passkey ${passkey}, ${named(name)}`;
  const heldBackPasskey = passkeys?.find((p) => p.removal_held_back);
  const passkeyRequests: PasskeysPanelProps["requests"] = {
    addAnother: () => stepUpRequest("add-passkey", "add a passkey"),
    create: (name, onAdded) => () =>
      validName(name)
        ? {
            summary: heldBackPasskey
              ? `Makes passkey ${named(name)} on this device and adds it to this account. This also starts the held-back 72-hour removal of ${thePasskey(heldBackPasskey)}.`
              : `Makes passkey ${named(name)} on this device and adds it to this account`,
            path: "/api/v1/subject/passkeys",
            body: { ceremony: MADE_WHEN_SENT, name, credential: MADE_WHEN_SENT },
            send: async () => {
              if (await handleAddPasskey(name)) onAdded();
            },
          }
        : cannotSend("Enter a name for the new passkey, at most 64 characters."),
    remove: (passkey) => () =>
      steppedUpFor("remove-passkey")
        ? subjectRequest(
            passkey.removal_effective_at_unix_seconds
              ? `Records your request to remove ${thePasskey(passkey)}, set to be removed on ${formatPasskeyTime(passkey.removal_effective_at_unix_seconds)}; until then you can keep it`
              : `Removes ${thePasskey(passkey)}, in 72 hours; until then you can keep it`,
            `/api/v1/subject/passkeys/${passkey.passkey}/removal`,
            undefined,
            (answer) => {
              const result = answer.result as
                | {
                    removal_effective_at_unix_seconds?: number;
                    removal_requested_at_unix_seconds?: number;
                  }
                | undefined;
              const effectiveAt = result?.removal_effective_at_unix_seconds;
              const requestedAt = result?.removal_requested_at_unix_seconds;
              if (typeof effectiveAt === "number") {
                const since =
                  typeof requestedAt === "number"
                    ? ` (waiting since ${formatPasskeyTime(requestedAt)})`
                    : "";
                say(
                  `The passkey will be removed on ${formatPasskeyTime(effectiveAt)}${since}. Until then you can keep it.`,
                  "ok",
                );
              } else {
                say("The passkey will be removed in 72 hours. Until then you can keep it.", "ok");
              }
            },
          )
        : stepUpRequest("remove-passkey", `remove ${thePasskey(passkey)}`),
    // A passkey cannot save another one: this is confirmed by signing in.
    keep: (passkey) => () => {
      const releasesHeldBack =
        heldBackPasskey && heldBackPasskey.passkey !== passkey.passkey
          ? heldBackPasskey
          : undefined;
      return steppedUpFor("cancel-passkey-removal")
        ? subjectRequest(
            releasesHeldBack
              ? `Cancels the removal of ${thePasskey(passkey)}. This also starts the held-back 72-hour removal of ${thePasskey(releasesHeldBack)}.`
              : `Cancels the removal of ${thePasskey(passkey)}`,
            `/api/v1/subject/passkeys/${passkey.passkey}/removal/cancel`,
            undefined,
            () =>
              say(
                releasesHeldBack
                  ? `The passkey stays. The held-back removal of ${thePasskey(releasesHeldBack)} now waits 72 hours; until then you can keep it.`
                  : "The passkey stays.",
                "ok",
              ),
          )
        : signInRequest("cancel-passkey-removal", `cancel the removal of ${thePasskey(passkey)}`);
    },
  };

  const previewClaimLink = async () => {
    const token = claimToken.trim();
    if (!token) {
      say("Enter a claim token issued by the platform.", "warn");
      return;
    }
    const link = await act<Omit<ClaimLink, "token">>("/api/v1/subject/claims/preview", {
      claim_token: token,
    });
    if (link) setClaimLink({ ...link, token });
  };

  /** Only for a link the person has seen: which product it is, and what linking ends. */
  const acceptClaimRequest =
    (link: ClaimLink): PrepareRequest =>
    () => {
      if (!link.recovery_codes_saved) {
        return cannotSend("Create your recovery codes first, then check the claim link again.");
      }
      if (!passkeysUnread && !passkeys?.length) {
        return cannotSend("Linking needs a passkey, and this account has none.");
      }
      const does = `link your account at ${named(link.application)}`;
      if (!steppedUpFor("link-account", link.token)) {
        return stepUpRequest("link-account", does, { claim_token: link.token });
      }
      return subjectRequest(
        `Links your account at ${named(link.application)} to RataHQ: its own sign-in stops working for this account, and its permission to use its facts about you ends`,
        "/api/v1/subject/claims/accept",
        { claim_token: link.token },
        () => {
          setClaimToken("");
          setClaimLink(null);
          say(`Your account at ${link.application} is linked. Sign in through RataHQ.`, "ok");
        },
      );
    };

  const createGrantRequest: PrepareRequest = () => {
    if (!steppedUpFor("create-grant", account)) {
      return stepUpRequest(
        "create-grant",
        `create a presentation grant${atShown}`,
        account ? { account } : undefined,
      );
    }
    const start = Number.parseInt(grantStart, 10);
    const end = Number.parseInt(grantEnd, 10);
    const id = grantId.trim();
    const recipient = grantRecipient.trim();
    if (!id || !recipient || !Number.isFinite(start) || !Number.isFinite(end)) {
      return cannotSend("Complete Grant ID, Recipient, and valid Unix period bounds.");
    }
    return subjectRequest(
      `Creates presentation grant ${named(id)} for recipient ${named(recipient)} and purpose ${named(grantPurpose)}${atShown}`,
      "/api/v1/subject/grants",
      {
        owner_presentation_grant_id: id,
        purpose: grantPurpose,
        recipient,
        period: { starts_at_unix_seconds: start, ends_at_unix_seconds: end },
        expected_consent_revision: consentRevision,
        ...onAccount,
      },
      () => {
        say(`Created presentation grant ${id}.`, "ok");
        setGrantId("");
        setGrantRecipient("");
      },
    );
  };

  const withdrawGrantRequest =
    (id: string): PrepareRequest =>
    () =>
      subjectRequest(
        `Revokes owner presentation grant ${id}${atShown}`,
        `/api/v1/subject/grants/${encodeURIComponent(id)}/withdraw`,
        { expected_consent_revision: consentRevision, ...onAccount },
        () => say(`Withdrew presentation grant ${id}.`, "ok"),
      );

  const contestRequest =
    (id: string, reasonText = "subject-direct-contestation"): PrepareRequest =>
    () => {
      const target = id.trim();
      if (!target) return cannotSend("Enter a claim ID to contest.");
      return subjectRequest(
        `Files a formal dispute on claim ${named(target)}${atShown}`,
        `/api/v1/subject/claims/${pathSegment(target)}/contest`,
        { reason: reasonText.trim() || "subject-direct-contestation", ...onAccount },
        () => {
          say(`Dispute recorded directly for claim ${target}.`, "ok");
          setContestClaimId("");
        },
      );
    };

  const recoveryCodesRequest: PrepareRequest = () => {
    if (!steppedUpFor("recovery-codes")) {
      return stepUpRequest("recovery-codes", "generate new recovery codes");
    }
    return subjectRequest(
      "Generates new one-time recovery codes (replaces any previous set)",
      "/api/v1/subject/recovery-codes",
      undefined,
      (answer) => {
        const codes = (answer.result as { codes?: string[] } | undefined)?.codes ?? [];
        setGeneratedCodes(codes);
        if (codes.length > 0) {
          say("New recovery codes generated. Store them safely — they are shown only once.", "ok");
        }
      },
    );
  };

  const unlinkRequest =
    (binding: SubjectBinding): PrepareRequest =>
    () =>
      steppedUpFor("unlink")
        ? subjectRequest(
            `Removes sign-in method ${binding.issuer}, ${named(binding.binding_ref)} (${binding.unlink_consequence})`,
            "/api/v1/subject/bindings/unlink",
            {
              binding_ref: binding.binding_ref,
              acknowledged_consequence: binding.unlink_consequence,
            },
          )
        : stepUpRequest("unlink", `remove sign-in method ${binding.issuer}, ${named(binding.binding_ref)}`);

  const accountPath = (one: SubjectAccount, action: string) =>
    `/api/v1/subject/accounts/${pathSegment(one.membership_handle)}/${action}`;
  const theAccount = (one: SubjectAccount) => `your account at ${named(one.application)}`;
  /** The change itself once it is confirmed for this very account, else its confirmation. */
  const onceConfirmed = (
    action: string,
    one: SubjectAccount,
    before: string,
    request: () => PreparedRequest,
  ) =>
    steppedUpFor(action, one.membership_handle)
      ? request()
      : stepUpRequest(action, before, { account: one.membership_handle });

  /** The button that did it is gone, so the keyboard goes on from the list. */
  const accountDone = (message: string) => {
    say(message, "ok");
    accountsRef.current?.focus();
  };

  const accountRequests: AccountsPanelProps["requests"] = {
    open: (one) => () =>
      stepUpRequest("open-account", `show the record of ${theAccount(one)}`, {
        account: one.membership_handle,
      }),
    unlink: (one, preview) => () =>
      onceConfirmed("unlink-account", one, `unlink ${theAccount(one)}`, () =>
        subjectRequest(
          `Unlinks ${theAccount(one)} from RataHQ and ends ${preview.permissions_end.length} permission(s); the account goes on by itself`,
          accountPath(one, "unlink"),
          { consequence: preview.consequence },
          () => accountDone(`Your account at ${one.application} is unlinked.`),
        ),
      ),
    leave: (one) => () =>
      onceConfirmed("leave", one, `leave ${theAccount(one)}`, () =>
        subjectRequest(
          `Leaves ${theAccount(one)}, which then closes for good, and ends ${one.permissions.length + one.permissions_elsewhere.length} permission(s); your RataHQ account stays`,
          accountPath(one, "leave"),
          undefined,
          () => accountDone(`You left ${one.application}. Finish leaving to close the account.`),
        ),
      ),
    finishLeaving: (one) => () =>
      onceConfirmed("leave", one, `close ${theAccount(one)} for good`, () =>
        subjectRequest(
          `Closes ${theAccount(one)} for good (cannot be undone)`,
          accountPath(one, "close-departure"),
          undefined,
          () => accountDone(`Your account at ${one.application} is closed.`),
        ),
      ),
  };

  // The accounts that nobody could open once this session's own account is left.
  const toDecide = accounts.filter((one) => one.linked && one.state !== "leaving");
  const decide = (one: SubjectAccount, decision: AccountDecision | null) => {
    setDecisions(({ [one.membership_handle]: _old, ...others }) =>
      decision ? { ...others, [one.membership_handle]: decision } : others,
    );
    if (decision === "unlink") void loadPreview(one.membership_handle);
  };

  /** Leaving, or its end, with the decision for every linked account in the same request. */
  const leavingRequest = (summary: string, path: string): PreparedRequest | UnpreparedRequest => {
    const decided = [];
    const said = [];
    for (const one of toDecide) {
      const handle = one.membership_handle;
      const decision = decisions[handle];
      const preview = previews[handle];
      if (!decision || (decision === "unlink" && !preview)) {
        return cannotSend(`Decide first what happens to ${theAccount(one)}.`);
      }
      decided.push({
        membership_handle: handle,
        decision,
        ...(decision === "unlink" ? { consequence: preview.consequence } : {}),
      });
      said.push(`${decision === "unlink" ? "unlinks" : "also leaves"} ${theAccount(one)}`);
    }
    return subjectRequest(
      [summary, ...said].join("; "),
      path,
      decided.length ? { linked_accounts: decided } : undefined,
    );
  };

  const leaveRequest: PrepareRequest = () =>
    steppedUpFor("leave")
      ? leavingRequest(
          "Ends every session and sign-in method of this membership",
          "/api/v1/subject/memberships/current/leave",
        )
      : stepUpRequest("leave", "leave this membership");

  const closeDepartureRequest: PrepareRequest = () =>
    steppedUpFor("leave")
      ? leavingRequest(
          "Permanently terminates this membership (cannot be undone)",
          "/api/v1/subject/memberships/current/close-departure",
        )
      : stepUpRequest("leave", "close this departure permanently");

  const openLeaveRequest =
    (leave: OpenLeave, decision: "finish" | "cancel"): PrepareRequest =>
    () => {
      const what =
        decision === "finish"
          ? `leave ${leave.application} for good`
          : `stay in ${leave.application} and cancel the leave`;
      return steppedUpFor("leave")
        ? subjectRequest(
            `Decides to ${what}`,
            `/api/v1/subject/open-leaves/${pathSegment(leave.membership_handle)}/decision`,
            { decision },
            () =>
              say(
                decision === "finish"
                  ? `You left ${leave.application}.`
                  : `You stay in ${leave.application}.`,
                "ok",
              ),
          )
        : stepUpRequest("leave", what);
    };

  const stopReturnRequest: PrepareRequest = () =>
    subjectRequest(
      "Stops the return of this account to another sign-in",
      "/api/v1/subject/recovery/contest",
      undefined,
      () => say("The return is stopped. Nobody got into your account.", "ok"),
    );

  const stopRecoveryRequest: PrepareRequest = () =>
    subjectRequest(
      "Stops the active account recovery so it can never complete",
      "/api/v1/subject/recovery/contest",
    );

  const handleSignOut = async () => {
    if (!session) return;
    await apiFetch("/api/v1/subject/logout", {
      method: "POST",
      csrfToken: session.csrf_token,
    });
    setGeneratedCodes([]);
    say("Signed out.", "info");
    await refresh(account);
  };

  const linkedAccounts = accounts.some((one) => !one.current_session);

  // Summary counters across loaded claims
  const allClaims = memberships.flatMap((m) => m.projection?.claims ?? []);
  const finalCount = allClaims.filter((c) => c.finalized).length;
  const disputedCount = allClaims.filter((c) => c.state.toLowerCase() === "disputed").length;

  const passkeyPanel = passkeys ? (
    <PasskeysPanel
      passkeys={passkeys}
      replaceAfterRecovery={replaceAfterRecovery}
      confirmedFor={steppedUpFor}
      requests={passkeyRequests}
    />
  ) : null;

  return (
    <div className="app-shell">
      <header className="surface-header">
        <div className="surface-header-inner">
          <div className="brand-group">
            <span className="brand-mark" aria-hidden="true">
              R
            </span>
            <span className="brand-name">RataHQ</span>
            <span className="brand-tag">Subject Portal</span>
          </div>
          <nav className="surface-nav" aria-label="Subject surface">
            <span aria-current="page">Me</span>
          </nav>
          <div className="surface-header-right">
            <AgentStatusPill />
          </div>
        </div>
      </header>
      <main className="main-container is-narrow stack-lg">
        <div className="page-header">
          <p className="page-eyebrow">End-Subject Portal · Origin Isolated</p>
          <h1 className="page-title">Your Personal Trust Ledger</h1>
          <p className="page-lead">
            Inspect contribution claims recorded about you, claim platform memberships, control
            presentation grants, and contest records directly.
          </p>
        </div>

        {outcome ? <Notice tone={outcomeTone}>{outcome}</Notice> : null}

        {sessionUnread ? (
          <Notice tone="warn">
            Your session could not be read. Reload the page and try again.
          </Notice>
        ) : null}

        {session ? (
          <section className="card stack-sm" aria-label="Active session">
            <div className="row-between">
              <div className="row">
                <Badge tone="ok">Signed in</Badge>
                <Badge tone="neutral">Class: {session.class}</Badge>
              </div>
              <Button size="sm" onPress={() => void handleSignOut()}>
                Sign out
              </Button>
            </div>
            <dl className="kv-list">
              <dt>Application</dt>
              <dd>{session.application}</dd>
              <dt>Membership handle</dt>
              <dd>
                <code>{session.membership_handle}</code>
              </dd>
              <dt>Session expires</dt>
              <dd className="num">
                {new Date(session.absolute_expires_at_unix_seconds * 1000).toISOString()}
              </dd>
              <dt>Step-up confirmation</dt>
              <dd>
                {session.step_up_action && session.step_up_expires_at_unix_seconds
                  ? `${session.step_up_action} until ${new Date(session.step_up_expires_at_unix_seconds * 1000).toISOString()}`
                  : "None active"}
              </dd>
            </dl>
            {session.recovery ? (
              <Notice tone={session.recovery.contested ? "info" : "warn"}>
                <div className="row-between">
                  <span>
                    {session.recovery.contested
                      ? "A recovery of your account was stopped."
                      : `A recovery of your account is waiting until ${new Date(session.recovery.quarantine_until_unix_seconds * 1000).toISOString()}.`}
                  </span>
                  {!session.recovery.contested && !session.recovery_code_session ? (
                    <Button
                      variant="danger"
                      size="sm"
                      request={stopRecoveryRequest}
                    >
                      Stop recovery
                    </Button>
                  ) : null}
                </div>
              </Notice>
            ) : null}
            {session.account_return ? (
              <Notice tone="danger">
                <div className="row-between">
                  <span>{describeReturn(session.account_return)}</span>
                  <Button variant="danger" size="sm" request={stopReturnRequest}>
                    Stop the return
                  </Button>
                </div>
              </Notice>
            ) : null}
            {returned && session.class === "ordinary" ? (
              generatedCodes.length ? (
                <Notice tone="ok">
                  Keep these new recovery codes somewhere safe. They are shown only once.
                  <ul className="mono">
                    {generatedCodes.map((code) => (
                      <li key={code}>{code}</li>
                    ))}
                  </ul>
                  {replaceAfterRecovery ? "Then add a new passkey below." : null}
                </Notice>
              ) : session.account_returned ? (
                <Notice tone="warn">
                  <div className="row-between">
                    <span>
                      Your account came back, and your old recovery codes and passkeys are gone. Make
                      new recovery codes now and keep them somewhere safe.
                      {replaceAfterRecovery ? " Then add a new passkey below." : ""}
                    </span>
                    <Button size="sm" request={recoveryCodesRequest}>
                      {steppedUpFor("recovery-codes")
                        ? "Make new codes"
                        : "Confirm to make new codes"}
                    </Button>
                  </div>
                </Notice>
              ) : null
            ) : null}
          </section>
        ) : sessionUnread ? null : (
          <section className="card stack-md" aria-label="Sign in">
            <h2 className="card-title">Sign In With Your Application Provider</h2>
            <p className="card-subtitle">
              Enter your application ID and provider route to authenticate via OpenID Connect.
            </p>
            <div className="grid-2">
              <Field>
                <FieldLabel>Application ID</FieldLabel>
                <Input
                  value={application}
                  onValueChange={setApplication}
                  placeholder="e.g. community-app"
                />
              </Field>
              <Field>
                <FieldLabel>Provider route</FieldLabel>
                <Input value={routeId} onValueChange={setRouteId} placeholder="primary" />
              </Field>
            </div>
            <div className="row">
              <Button
                variant="primary"
                onPress={() =>
                  void beginRedirectFlow("/api/v1/subject/login", persistCoordinates())
                }
              >
                Sign in with OIDC
              </Button>
            </div>

            <div className="grid-2">
              <div className="card-subtle stack-sm">
                <h3 className="card-title">Redeem an Invitation</h3>
                <Field>
                  <FieldLabel>Invitation token</FieldLabel>
                  <Input
                    data-agent-secret=""
                    value={invitation}
                    onValueChange={setInvitation}
                    placeholder="Paste invitation token"
                  />
                </Field>
                <Button
                  size="sm"
                  onPress={() => {
                    const tok = invitation.trim();
                    setInvitation("");
                    void beginRedirectFlow("/api/v1/subject/invitations/redeem", {
                      ...persistCoordinates(),
                      invitation: tok,
                    });
                  }}
                >
                  Redeem invitation
                </Button>
              </div>

              <div className="card-subtle stack-sm">
                <h3 className="card-title">Use a Recovery Code</h3>
                <Field>
                  <FieldLabel>One-time recovery code</FieldLabel>
                  <Input
                    data-agent-secret=""
                    value={recoveryCodeInput}
                    onValueChange={setRecoveryCodeInput}
                    placeholder="Paste recovery code"
                  />
                </Field>
                <Button
                  size="sm"
                  onPress={async () => {
                    const code = recoveryCodeInput.trim();
                    setRecoveryCodeInput("");
                    const res = await apiFetch("/api/v1/subject/recovery/attempts", {
                      method: "POST",
                      body: { application: persistCoordinates().application, code },
                    });
                    say(
                      res.ok
                        ? "Recovery has begun. An adjudicator can complete it after the waiting period."
                        : "That recovery code could not be used.",
                      res.ok ? "ok" : "danger",
                    );
                    await refresh(account);
                  }}
                >
                  Start recovery
                </Button>
              </div>
            </div>
          </section>
        )}

        {sessionUnread ? null : (
          <LostAccess
            signedIn={session !== null}
            requestCode={requestCode}
            onRequest={() =>
              void beginRedirectFlow("/api/v1/subject/returns/request", persistCoordinates())
            }
            onFinish={() =>
              void beginRedirectFlow("/api/v1/subject/returns/complete", persistCoordinates())
            }
          />
        )}
        <StopReturn say={say} />

        <OpenLeaves
          leaves={openLeaves}
          confirmed={steppedUpFor("leave")}
          request={openLeaveRequest}
        />

        {shownAccount ? (
          <Notice tone="info">
            <div className="row-between">
              <span>
                You see your account at {shownAccount.application}: its record, permissions and
                disputes.
              </span>
              <Button size="sm" onPress={() => void refresh(null)}>
                Back to {session?.application}
              </Button>
            </div>
          </Notice>
        ) : null}

        {replaceAfterRecovery ? passkeyPanel : null}
        <Tabs defaultValue="record">
          <TabsList aria-label="Personal ledger sections">
            <TabsTab value="record">My Record</TabsTab>
            <TabsTab value="memberships">Memberships &amp; Claim Link</TabsTab>
            <TabsTab value="grants">Presentation Grants</TabsTab>
            <TabsTab value="contest">Contest a Record</TabsTab>
            <TabsTab value="recovery">Recovery Codes</TabsTab>
          </TabsList>

          <TabsPanel value="record" className="stack-md">
            <div className="grid-3">
              <div className="card-subtle stack-xs">
                <span className="field-description">Loaded claims</span>
                <strong className="num">{allClaims.length}</strong>
              </div>
              <div className="card-subtle stack-xs">
                <span className="field-description">Final claims</span>
                <strong className="num">{finalCount}</strong>
              </div>
              <div className="card-subtle stack-xs">
                <span className="field-description">Disputed claims</span>
                <strong className="num">{disputedCount}</strong>
              </div>
            </div>

            {memberships.length === 0 ? (
              <div className="card">
                <p className="card-subtitle">
                  {recordClosed && shownAccount
                    ? `Open ${shownAccount.application} again to see its record.`
                    : session
                    ? "No contribution records are loaded yet."
                    : "Sign in above to view your contribution record."}
                </p>
              </div>
            ) : (
              memberships.map((m) => (
                <article key={m.membership_handle} className="card stack-sm">
                  <div className="row-between">
                    <h2 className="card-title">
                      {m.application} {m.current_session ? "(this session)" : ""}
                    </h2>
                    <Badge tone="neutral">{m.state}</Badge>
                  </div>
                  <p className="field-description">
                    Membership handle: <code>{m.membership_handle}</code>
                  </p>
                  {m.leave_cancelled && (
                    <p className="card-subtitle" role="status">
                      A request to leave this application was cancelled because an account merge
                      was undone. To leave, choose “Leave this membership” and confirm your identity.
                    </p>
                  )}
                  {!m.projection ? (
                    <p className="card-subtitle">Ended: no live record is shown.</p>
                  ) : m.projection.claims.length === 0 ? (
                    <p className="card-subtitle">Nothing recorded yet.</p>
                  ) : (
                    <div className="stack-sm">
                      {m.projection.claims.map((claim) => (
                        <div key={claim.claim_id} className="card-subtle stack-xs">
                          <div className="row-between">
                            <strong>{claim.signal_type}</strong>
                            <div className="row">
                              <Badge
                                tone={
                                  claim.state.toLowerCase() === "disputed"
                                    ? "warn"
                                    : claim.finalized
                                      ? "info"
                                      : "ok"
                                }
                              >
                                Current state: {claim.state}
                                {claim.finalized ? " (Final)" : ""}
                              </Badge>
                              {claim.disputed && claim.state.toLowerCase() !== "disputed" ? (
                                <Badge tone="warn">Was disputed</Badge>
                              ) : null}
                              {claim.confidential ? (
                                <Badge tone="accent">Confidential</Badge>
                              ) : null}
                            </div>
                          </div>
                          <div className="row-between">
                            <span className="field-description">
                              Claim <code>{claim.claim_id}</code> ·{" "}
                              {/^https:\/\//.test(claim.contest_path) ? (
                                <a
                                  href={claim.contest_path}
                                  rel="noopener noreferrer"
                                >
                                  Contest at platform
                                </a>
                              ) : (
                                <>Contest path: {claim.contest_path}</>
                              )}
                            </span>
                            {["active", "final"].includes(claim.state.toLowerCase()) ? (
                              <Button
                                size="sm"
                                variant="danger"
                                request={contestRequest(claim.claim_id)}
                              >
                                Contest claim {claim.claim_id.slice(0, 8)}
                              </Button>
                            ) : null}
                          </div>
                        </div>
                      ))}
                    </div>
                  )}
                </article>
              ))
            )}
            {nextCursor ? (
              <div>
                <Button onPress={() => void handleLoadNextPage()}>Load older records</Button>
              </div>
            ) : null}
          </TabsPanel>

          <TabsPanel value="memberships" className="stack-md">
            <div
              ref={accountsRef}
              tabIndex={-1}
              className="stack-md"
              role="group"
              aria-label="Accounts and links"
            >
              {linkedAccounts ? (
                <AccountsPanel
                  accounts={accounts}
                  shown={account ?? session?.membership_handle ?? ""}
                  previews={previews}
                  departing={session?.class === "departure"}
                  undecided={openLeaves.map((leave) => leave.membership_handle)}
                  onPreview={(one) => void loadPreview(one.membership_handle)}
                  onShowOwn={() => void refresh(null)}
                  requests={accountRequests}
                />
              ) : null}
              <section className="card stack-sm">
                <h2 className="card-title">Link an Account</h2>
                <p className="card-subtitle">
                  Paste the claim token an application gave you to link your account there to RataHQ.
                  It works until it expires or the account is linked. Checking it changes nothing.
                </p>
                <Field>
                  <FieldLabel>Claim link token</FieldLabel>
                  <Input
                    data-agent-secret=""
                    value={claimToken}
                    onValueChange={(value) => {
                      setClaimToken(value);
                      setClaimLink(null);
                    }}
                    placeholder="Paste claim token"
                  />
                </Field>
                <div>
                  <Button disabled={!session} onPress={() => void previewClaimLink()}>
                    Check claim link
                  </Button>
                </div>
                {claimLink ? (
                  <div className="card-subtle stack-sm" role="group" aria-label="What linking does">
                    <strong>Linking your account at {claimLink.application} to RataHQ:</strong>
                    <ul>
                      <li>
                        {claimLink.application}: its own sign-in stops working for this account, and
                        so do its recovery codes and invitations.
                      </li>
                      <li>
                        {claimLink.application}: its permission to use its facts about you ends.
                      </li>
                      <li>
                        You sign in through RataHQ from then on. There you see this account, control
                        it, leave it or unlink it again.
                      </li>
                      <li>It needs your passkey and saved recovery codes.</li>
                      {passkeys?.some((passkey) => passkey.removal_effective_at_unix_seconds) ? (
                        <li>A passkey that is being removed cannot link it. Use another one.</li>
                      ) : null}
                    </ul>
                    {claimLink.recovery_codes_saved ? null : (
                      <p className="card-subtitle">
                        You have no recovery codes yet. Create them under Recovery Codes.
                      </p>
                    )}
                    <div>
                      <Button
                        variant="primary"
                        disabled={!session}
                        request={acceptClaimRequest(claimLink)}
                      >
                        Link this account
                      </Button>
                    </div>
                  </div>
                ) : null}
              </section>
            </div>

            <section className="card stack-sm">
              <div className="row-between">
                <h2 className="card-title">Connected Sign-In Methods</h2>
                <Button size="sm" disabled={!session} onPress={() => void confirm("link")}>
                  Link another account
                </Button>
              </div>
              {steppedUpFor("link") ? (
                <div className="card-subtle stack-sm">
                  <Field>
                    <FieldLabel>Provider route of the account to link</FieldLabel>
                    <Input
                      value={linkRouteId}
                      onValueChange={setLinkRouteId}
                      placeholder="primary"
                    />
                  </Field>
                  <div>
                    <Button
                      size="sm"
                      variant="primary"
                      onPress={() =>
                        void beginRedirectFlow(
                          "/api/v1/subject/bindings/link",
                          { route: linkRouteId.trim() },
                          true,
                        )
                      }
                    >
                      Continue account link
                    </Button>
                  </div>
                </div>
              ) : null}
              {bindings.length === 0 ? (
                <p className="card-subtitle">No sign-in methods loaded.</p>
              ) : (
                <div className="stack-xs">
                  {bindings.map((b) => (
                    <div key={b.binding_ref} className="card-subtle row-between">
                      <div>
                        <strong>{b.issuer}</strong>{" "}
                        {b.current_session ? <Badge tone="accent">This session</Badge> : null}
                        {b.removed_before_restore ? (
                          <>
                            {" "}
                            <Badge tone="warn">Works again</Badge>
                            <p className="card-subtitle">
                              You removed this sign-in method before. RataHQ was restored from an
                              older backup. It has no working method for this account that you had
                              kept, so this one works again. Link another one, then remove this one
                              again.
                            </p>
                          </>
                        ) : null}
                      </div>
                      <Button
                        size="sm"
                        variant="danger"
                        request={unlinkRequest(b)}
                      >
                        Remove {b.issuer}
                      </Button>
                    </div>
                  ))}
                </div>
              )}
            </section>

            {passkeysUnread ? (
              <p className="card-subtitle">
                Your passkeys could not be read. Reload the page and try again.
              </p>
            ) : null}
            {replaceAfterRecovery ? null : passkeyPanel}
          </TabsPanel>

          <TabsPanel value="grants" className="stack-md">
            <section className="card stack-sm">
              <div className="row-between">
                <h2 className="card-title">Create Presentation Grant</h2>
                <Badge tone="neutral">Consent revision: {consentRevision}</Badge>
              </div>
              <div className="grid-2">
                <Field>
                  <FieldLabel>Grant ID</FieldLabel>
                  <Input
                    value={grantId}
                    onValueChange={setGrantId}
                    placeholder="owner-grant-..."
                  />
                </Field>
                <Field>
                  <FieldLabel>Recipient</FieldLabel>
                  <Input
                    value={grantRecipient}
                    onValueChange={setGrantRecipient}
                    placeholder="context-..."
                  />
                </Field>
                <SimpleSelect
                  label="Purpose"
                  value={grantPurpose}
                  options={PURPOSE_OPTIONS}
                  onValueChange={setGrantPurpose}
                />
                <Field>
                  <FieldLabel>Period start (Unix seconds)</FieldLabel>
                  <Input value={grantStart} onValueChange={setGrantStart} />
                </Field>
                <Field>
                  <FieldLabel>Period end (Unix seconds)</FieldLabel>
                  <Input value={grantEnd} onValueChange={setGrantEnd} />
                </Field>
              </div>
              <div>
                <Button
                  variant="primary"
                  disabled={!session}
                  request={createGrantRequest}
                >
                  Create presentation grant
                </Button>
              </div>
            </section>

            <section className="card stack-sm">
              <h2 className="card-title">Active Presentation Grants</h2>
              {grants.length === 0 ? (
                <p className="card-subtitle">No active presentation grants.</p>
              ) : (
                <div className="stack-xs">
                  {grants.map((g) => (
                    <div key={g.grant_id} className="card-subtle row-between">
                      <div className="stack-xs">
                        <strong>
                          <code>{g.grant_id}</code> · {g.purpose}
                        </strong>
                        <span className="field-description num">
                          Recipient: {g.recipient} · {g.period_starts_at_unix_seconds}..
                          {g.period_ends_at_unix_seconds}
                        </span>
                      </div>
                      <Button
                        size="sm"
                        variant="danger"
                        request={withdrawGrantRequest(g.grant_id)}
                      >
                        Revoke {g.grant_id}
                      </Button>
                    </div>
                  ))}
                </div>
              )}
            </section>
          </TabsPanel>

          <TabsPanel value="contest" className="stack-md">
            <section className="card stack-sm">
              <h2 className="card-title">Direct Claim Contestation</h2>
              <p className="card-subtitle">
                File a formal dispute directly on any active or final claim in your record. “Final”
                only means that the application no longer changes the claim. While you dispute it, the
                application can still take it back. A claim that replaces a
                disputed one stays disputed too.
              </p>
              <Field>
                <FieldLabel>Claim ID to contest</FieldLabel>
                <Input
                  value={contestClaimId}
                  onValueChange={setContestClaimId}
                  placeholder="claim-..."
                />
              </Field>
              <Field>
                <FieldLabel>Contestation reason</FieldLabel>
                <Input
                  value={contestReason}
                  onValueChange={setContestReason}
                  placeholder="subject-direct-contestation"
                />
                <FieldDescription>
                  Recorded verbatim as part of the append-only dispute event.
                </FieldDescription>
              </Field>
              <div>
                <Button
                  variant="danger"
                  disabled={!session}
                  request={contestRequest(contestClaimId, contestReason)}
                >
                  File direct dispute
                </Button>
              </div>
            </section>
          </TabsPanel>

          <TabsPanel value="recovery" className="stack-md">
            <section className="card stack-sm">
              <h2 className="card-title">Step-Up Recovery Codes</h2>
              <p className="card-subtitle">
                Generate one-time recovery codes after step-up confirmation. Recovery codes are
                protected with <code>data-agent-hidden</code> so browser agents can never read them.
              </p>
              <div>
                <Button
                  variant="primary"
                  disabled={!session}
                  request={recoveryCodesRequest}
                >
                  Generate recovery codes
                </Button>
              </div>
              <div data-agent-hidden="" className="card-subtle stack-xs">
                <span className="field-label">Recovery codes (hidden from browser agents)</span>
                {generatedCodes.length === 0 ? (
                  <p className="field-description">
                    No recovery codes generated in this session yet.
                  </p>
                ) : (
                  <ul className="mono">
                    {generatedCodes.map((code) => (
                      <li key={code}>{code}</li>
                    ))}
                  </ul>
                )}
              </div>
            </section>

            {session ? (
              <section className="card stack-sm">
                <h2 className="card-title">Leave Membership</h2>
                <p className="card-subtitle">
                  Leaving ends every session and sign-in method for this membership after step-up
                  confirmation.
                </p>
                {toDecide.length ? (
                  <LinkedAccountDecisions
                    accounts={toDecide}
                    decisions={decisions}
                    previews={previews}
                    canUnlink={session.class === "ordinary"}
                    onDecide={decide}
                  />
                ) : null}
                {passkeys ? <ComingBack /> : null}
                <div className="row">
                  <Button
                    variant="danger"
                    request={leaveRequest}
                  >
                    Leave this membership
                  </Button>
                  {session.class === "departure" ? (
                    <Button
                      variant="danger"
                      request={closeDepartureRequest}
                    >
                      Close departure permanently
                    </Button>
                  ) : null}
                </div>
              </section>
            ) : null}
          </TabsPanel>
        </Tabs>
      </main>
    </div>
  );
}
