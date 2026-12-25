import { useCallback, useEffect, useState } from "react";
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

interface SubjectSession {
  application: string;
  membership_handle: string;
  class: string;
  csrf_token: string;
  absolute_expires_at_unix_seconds: number;
  step_up_action?: string | null;
  step_up_expires_at_unix_seconds?: number | null;
  recovery_code_session?: boolean;
  recovery?: {
    quarantine_until_unix_seconds: number;
    contested: boolean;
  } | null;
}

interface SubjectClaim {
  claim_id: string;
  signal_type: string;
  state: string;
  finalized?: boolean;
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
    failed: "Confirmation could not be completed. Nothing was changed.",
  },
  link: {
    ok: "The account is linked.",
    conflict: "That account is already linked elsewhere. Nothing was changed.",
    failed: "Linking could not be completed. Nothing was changed.",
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

  // Where the account to link signs in; often not the route of this session.
  const [linkRouteId, setLinkRouteId] = useState(routeId);

  // Claim link form
  const [claimToken, setClaimToken] = useState("");
  const [claimLink, setClaimLink] = useState<ClaimLink | null>(null);
  // The token of the account the person confirmed linking: the confirmation counts for no other.
  const [confirmedToken, setConfirmedToken] = useState<string | null>(null);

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

  const steppedUpFor = (action: string): boolean => {
    if (!session || session.step_up_action !== action) return false;
    return (session.step_up_expires_at_unix_seconds ?? 0) * 1000 > Date.now();
  };

  const refresh = useCallback(async () => {
    const res = await apiFetch<SubjectSession>("/api/v1/subject/session");
    const s = res.ok ? res.data : null;
    // Only a refusal says that nobody is signed in; any other failure leaves that open.
    const unread = !s && res.status !== 401;
    setSessionUnread(unread);
    if (unread) return;
    const ordinary = s?.class === "ordinary";
    const readsRecord = ordinary || s?.class === "rights-recovery";
    // The session appears together with its passkeys: they decide how it confirms an action.
    const passkeyRes = ordinary
      ? await apiFetch<NonNullable<typeof passkeyList>>("/api/v1/subject/passkeys")
      : null;
    setSession(s);
    setPasskeyList(passkeyRes?.ok ? passkeyRes.data ?? null : null);
    // A refusal means the session has none; any other failure leaves that open.
    setPasskeysUnread(!!passkeyRes && (passkeyRes.networkError || passkeyRes.status >= 500));
    if (!readsRecord) {
      setMemberships([]);
      setNextCursor(null);
      setGrants([]);
    }
    if (!ordinary) setBindings([]);
    if (readsRecord) {
      const [recRes, grantRes] = await Promise.all([
        apiFetch<{ memberships: SubjectMembershipRecord[] }>("/api/v1/subject/record"),
        apiFetch<{ grants?: SubjectGrant[]; consent_revision?: number }>("/api/v1/subject/grants"),
      ]);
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
      if (bindRes.ok && bindRes.data) {
        setBindings(bindRes.data.bindings ?? []);
      }
    }
  }, []);

  useEffect(() => {
    void refresh();
  }, [refresh]);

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
  const finishCeremony = async (end: CeremonyEnd): Promise<boolean> => {
    await refresh();
    if (end.ended !== "answered") {
      say(DEVICE_OUTCOMES[end.ended], "warn");
      return false;
    }
    if (end.response.problem?.code === "subject-account-already-held") say(ALREADY_HELD, "warn");
    else if (!end.response.ok) say(formatProblemSummary(end.response), "danger");
    return end.response.ok;
  };

  /** Confirm it is the person: with a passkey once the account has one, else by signing in. */
  const confirm = async (action: string, link?: ClaimLink) => {
    if (!session) return;
    if (passkeysUnread) {
      say("Your passkeys could not be read. Reload the page and try again.", "warn");
      return;
    }
    if (!passkeys?.length) {
      await confirmBySignIn(action);
      return;
    }
    const confirmed = await confirmWithPasskey(action, session.csrf_token, link?.token);
    if (await finishCeremony(confirmed)) {
      setConfirmedToken(link?.token ?? null);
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
      } else if (code === "subject-session-class-insufficient") {
        say("This session cannot perform that action.", "danger");
      } else {
        say(formatProblemSummary(res), "danger");
      }
      await refresh();
      return null;
    }
    await refresh();
    return res.data;
  };

  const handleLoadNextPage = async () => {
    if (!nextCursor) return;
    const res = await apiFetch<{ memberships: SubjectMembershipRecord[] }>(
      `/api/v1/subject/record?after_claim_id=${encodeURIComponent(nextCursor)}`,
    );
    if (res.ok && res.data) {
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
    link?: ClaimLink,
  ): PreparedRequest | UnpreparedRequest => {
    if (passkeysUnread) {
      return cannotSend("Your passkeys could not be read. Reload the page and try again.");
    }
    if (passkeys?.length) {
      return {
        summary: `Asks for your passkey first; it does not yet ${before}`,
        path: "/api/v1/subject/passkeys/confirmation/start",
        body: link ? { action, claim_token: link.token } : { action },
        send: () => confirm(action, link),
      };
    }
    return signInRequest(action, before);
  };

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
      if (!steppedUpFor("link-account") || confirmedToken !== link.token) {
        return stepUpRequest("link-account", does, link);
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
    if (!steppedUpFor("create-grant")) {
      return stepUpRequest("create-grant", "create a presentation grant");
    }
    const start = Number.parseInt(grantStart, 10);
    const end = Number.parseInt(grantEnd, 10);
    const id = grantId.trim();
    const recipient = grantRecipient.trim();
    if (!id || !recipient || !Number.isFinite(start) || !Number.isFinite(end)) {
      return cannotSend("Complete Grant ID, Recipient, and valid Unix period bounds.");
    }
    return subjectRequest(
      `Creates presentation grant ${named(id)} for recipient ${named(recipient)} and purpose ${named(grantPurpose)}`,
      "/api/v1/subject/grants",
      {
        owner_presentation_grant_id: id,
        purpose: grantPurpose,
        recipient,
        period: { starts_at_unix_seconds: start, ends_at_unix_seconds: end },
        expected_consent_revision: consentRevision,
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
        `Revokes owner presentation grant ${id}`,
        `/api/v1/subject/grants/${encodeURIComponent(id)}/withdraw`,
        { expected_consent_revision: consentRevision },
        () => say(`Withdrew presentation grant ${id}.`, "ok"),
      );

  const contestRequest =
    (id: string, reasonText = "subject-direct-contestation"): PrepareRequest =>
    () => {
      const target = id.trim();
      if (!target) return cannotSend("Enter a claim ID to contest.");
      return subjectRequest(
        `Files a formal dispute on claim ${named(target)}`,
        `/api/v1/subject/claims/${pathSegment(target)}/contest`,
        { reason: reasonText.trim() || "subject-direct-contestation" },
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

  const leaveRequest: PrepareRequest = () =>
    steppedUpFor("leave")
      ? subjectRequest(
          "Ends every session and sign-in method of this membership",
          "/api/v1/subject/memberships/current/leave",
        )
      : stepUpRequest("leave", "leave this membership");

  const closeDepartureRequest: PrepareRequest = () =>
    steppedUpFor("leave")
      ? subjectRequest(
          "Permanently terminates this membership (cannot be undone)",
          "/api/v1/subject/memberships/current/close-departure",
        )
      : stepUpRequest("leave", "close this departure permanently");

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
    await refresh();
  };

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
                    await refresh();
                  }}
                >
                  Start recovery
                </Button>
              </div>
            </div>
          </section>
        )}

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
                  {session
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
                            {!claim.finalized && claim.state.toLowerCase() !== "disputed" ? (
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
                    <li>You sign in through RataHQ from then on. This cannot be undone yet.</li>
                    <li>You cannot see or leave this account from RataHQ yet.</li>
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
                File a formal dispute directly on any non-finalized claim in your record.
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
