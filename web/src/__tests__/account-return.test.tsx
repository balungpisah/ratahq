import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { MeApp } from "../surfaces/me/MeApp";
import { OperatorApp } from "../surfaces/operator/OperatorApp";

const SUBJECT = "/api/v1/subject";
const IDENTITY = "/operator/identity";
const RETURN = "b".repeat(64);
const DIGEST = `sha256:${"a".repeat(64)}`;
const HANDLE = "0123456789abcdef0123456789abcdef";
const SESSION = {
  application: "ratahq",
  membership_handle: HANDLE,
  class: "ordinary",
  csrf_token: "csrf-1",
  absolute_expires_at_unix_seconds: 1_900_000_000,
};
const CONFIRMED = {
  ...SESSION,
  step_up_action: "leave",
  step_up_expires_at_unix_seconds: 1_900_000_000,
};
const CANDIDATE = {
  ground: "compromised",
  needs_both_checks: true,
  returnable: [
    { membership: "mem-core", application: "ratahq", ratahq_account: true, linked: false, holds: ["leaving", "suspended"] },
    { membership: "mem-shop", application: "shop", ratahq_account: false, linked: false, holds: ["leaving", "restricted"] },
    { membership: "mem-club", application: "club", ratahq_account: false, linked: true, holds: [] },
  ],
  superseded_alone: ["mem-old"],
  last_stopped: { return_id: RETURN, stopped_at: 1_799_000_000, by: "somebody-with-objection-code" },
  open_proposal_id: null,
  open_return_id: null,
};
const WAITING = {
  return_id: RETURN,
  subject: "subject-kim",
  state: "waiting",
  proposed_by_client_id: "adjudicator-one",
  approved_by_client_id: "adjudicator-two",
  approved_without_contact: false,
  notice_recorded_by_client_id: "adjudicator-two",
  notice_recorded_at_unix_seconds: 1_799_000_000,
  wait_until_unix_seconds: 1_799_259_200,
  use_until_unix_seconds: 1_801_851_200,
  overrules: null,
  sign_in_taken: false,
  code_shown_to: { "adjudicator-two": 1_799_000_000 },
  stopped: null,
};

/** What a GET answers, by path; anything else answers an empty object. */
let reads: Record<string, unknown>;
/** What a POST answers, by path; a number is a refusal with that status. */
let replies: Record<string, unknown>;
let writes: Array<{ path: string; body: Record<string, unknown> }>;

beforeEach(() => {
  window.localStorage.clear();
  window.history.replaceState(null, "", "/");
  reads = { "/operator/session": { csrf_token: "csrf", authenticated: true } };
  replies = {};
  writes = [];
  // jsdom has no animations, which the tab panels wait for.
  Element.prototype.getAnimations = () => [];
  vi.stubGlobal("fetch", async (path: string, init?: RequestInit) => {
    const posted = init?.method === "POST";
    if (posted) writes.push({ path, body: init.body ? JSON.parse(String(init.body)) : undefined });
    const signedOut = path === `${SUBJECT}/session` && !reads[path];
    const answer = signedOut ? 401 : ((posted ? replies : reads)[path] ?? {});
    const refused = typeof answer === "number";
    return new Response(JSON.stringify(refused ? { code: "invalid-token" } : answer), {
      status: refused ? answer : 200,
      headers: { "content-type": "application/json" },
    });
  });
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const button = (name: string) => screen.getByRole<HTMLButtonElement>("button", { name });
const press = (name: string) => fireEvent.click(button(name));
const isDisabled = (name: string) =>
  button(name).disabled || button(name).getAttribute("aria-disabled") === "true";
const type = (label: string, value: string) =>
  fireEvent.input(screen.getByLabelText(label), { target: { value } });
const confirms = (name: string) => button(name).getAttribute("data-agent-confirm");

async function choose(label: string, option: string) {
  fireEvent.click(screen.getByRole("combobox", { name: label }));
  fireEvent.click(await screen.findByRole("option", { name: option }));
}

describe("a person who lost access", () => {
  it("shows the request code once this browser signed in for it", async () => {
    window.history.replaceState(null, "", "/me?return=code");
    reads[`${SUBJECT}/returns/request-code`] = { request_code: "rr1_mine" };
    render(<MeApp />);
    expect(await screen.findByText("rr1_mine")).toBeTruthy();
    // An agent that reads the page does not get it.
    expect(screen.getByText("rr1_mine").hasAttribute("data-agent-secret")).toBe(true);
    expect(screen.getByText(/each of the two people yourself/)).toBeTruthy();
    // For the hour in which the service still shows it, also without that address.
    cleanup();
    window.history.replaceState(null, "", "/me");
    render(<MeApp />);
    expect(await screen.findByText("rr1_mine")).toBeTruthy();
    cleanup();
    vi.spyOn(Date, "now").mockReturnValue(Date.now() + 3_600_000);
    render(<MeApp />);
    await screen.findByText("I Lost Access to My RataHQ Account");
    vi.mocked(Date.now).mockRestore();
    expect(screen.queryByText("rr1_mine")).toBeNull();
  });

  it("says that nobody can finish a return yet", async () => {
    render(<MeApp />);
    expect(await screen.findByText(/No deployment can finish a return yet/)).toBeTruthy();
  });

  it("says what to do when a request code could not be made", async () => {
    window.history.replaceState(null, "", "/me?return=no-code");
    render(<MeApp />);
    expect(await screen.findByText(/You got no request code/)).toBeTruthy();
    expect(screen.getAllByText(/account that you never used for RataHQ/).length).toBe(2);
  });

  it("takes an objection from somebody who is signed in, and tells them to sign out first", async () => {
    reads[`${SUBJECT}/session`] = { ...SESSION, application: "shop" };
    replies[`${SUBJECT}/returns/object`] = { state: "stopped" };
    render(<MeApp />);
    await screen.findByText("Signed in");
    expect(screen.getByText(/Sign out first/)).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Finish the return" })).toBeNull();
    type("Objection code", "ob1_right");
    press("Stop the return with this code");
    expect(await screen.findByText(/The return is stopped/)).toBeTruthy();
  });

  it("says that the account can only be read until an expired return is closed", async () => {
    reads[`${SUBJECT}/session`] = {
      ...SESSION,
      class: "rights-recovery",
      account_return: { state: "expired" },
    };
    render(<MeApp />);
    expect(await screen.findByText(/You can only read here until it is closed/)).toBeTruthy();
  });

  it("asks for nothing without that sign-in", async () => {
    const asked = vi.fn(fetch);
    vi.stubGlobal("fetch", asked);
    render(<MeApp />);
    await screen.findByText("I Lost Access to My RataHQ Account");
    expect(asked.mock.calls.map(([path]) => path)).not.toContain(`${SUBJECT}/returns/request-code`);
  });

  it("stops a return with the code from the notice, and never says why a code failed", async () => {
    render(<MeApp />);
    await screen.findByText("I Did Not Ask for a New Sign-In");
    press("Stop the return with this code");
    expect(await screen.findByText("Enter the objection code from the notice.")).toBeTruthy();
    expect(writes).toEqual([]);

    replies[`${SUBJECT}/returns/object`] = 401;
    type("Objection code", " ob1_wrong ");
    press("Stop the return with this code");
    expect(await screen.findByText(/This code stopped nothing/)).toBeTruthy();
    // To check it, as the page says.
    expect(screen.getByLabelText<HTMLInputElement>("Objection code").value).toBe(" ob1_wrong ");
    replies[`${SUBJECT}/returns/object`] = { state: "stopped" };
    type("Objection code", "ob1_right");
    press("Stop the return with this code");
    expect(await screen.findByText(/The return is stopped/)).toBeTruthy();
    expect(writes).toEqual([
      { path: `${SUBJECT}/returns/object`, body: { objection_code: "ob1_wrong" } },
      { path: `${SUBJECT}/returns/object`, body: { objection_code: "ob1_right" } },
    ]);
  });

  it("lets a sign-in that still works stop the return", async () => {
    reads[`${SUBJECT}/session`] = {
      ...SESSION,
      account_return: { state: "waiting", wait_until_unix_seconds: 1_799_259_200 },
    };
    render(<MeApp />);
    expect(await screen.findByText(/If it was not you, stop it/)).toBeTruthy();
    press("Stop the return");
    await waitFor(() => expect(writes[0]?.path).toBe(`${SUBJECT}/recovery/contest`));
  });

  it("asks a returned person for new codes until the session says that they have some", async () => {
    const own = { ...CONFIRMED, step_up_action: "recovery-codes" };
    reads[`${SUBJECT}/session`] = { ...own, account_returned: true };
    replies[`${SUBJECT}/recovery-codes`] = { result: { codes: ["rc1_new"] } };
    render(<MeApp />);
    await screen.findByText(/your old recovery codes and passkeys are gone/);
    reads[`${SUBJECT}/session`] = own;
    press("Make new codes");
    expect(await screen.findByText("rc1_new")).toBeTruthy();
    await waitFor(() =>
      expect(screen.queryByText(/your old recovery codes and passkeys are gone/)).toBeNull(),
    );
    expect(screen.getByText("rc1_new")).toBeTruthy();
  });

  it("does not believe an address that somebody came back", async () => {
    reads[`${SUBJECT}/session`] = SESSION;
    for (const address of ["/me?return=ok", "/me?return=done", "/me"]) {
      window.history.replaceState(null, "", address);
      render(<MeApp />);
      await screen.findByText("Signed in");
      expect(document.body.textContent).not.toMatch(/are gone|is back|is closed/);
      cleanup();
    }
  });

  it("decides about a begun leave only after its own confirmation", async () => {
    reads[`${SUBJECT}/session`] = SESSION;
    reads[`${SUBJECT}/open-leaves`] = {
      leaves: [{ application: "shop", membership_handle: HANDLE }],
    };
    render(<MeApp />);
    await screen.findByText("Did You Want to Leave?");
    expect(confirms("Confirm to leave shop")).toContain("does not yet leave shop for good");
    press("Confirm to stay in shop");
    await waitFor(() =>
      expect(writes).toEqual([
        { path: `${SUBJECT}/step-up`, body: { route: "primary", action: "leave" } },
      ]),
    );
    cleanup();
    writes = [];
    reads[`${SUBJECT}/session`] = CONFIRMED;
    render(<MeApp />);
    await screen.findByText("Did You Want to Leave?");
    press("Stay in shop");
    await waitFor(() =>
      expect(writes).toEqual([
        { path: `${SUBJECT}/open-leaves/${HANDLE}/decision`, body: { decision: "cancel" } },
      ]),
    );
  });
});

describe("the adjudicators of a return", () => {
  async function openIdentity() {
    render(<OperatorApp />);
    await screen.findByText("Session active");
    fireEvent.click(screen.getByRole("tab", { name: "Identity & Recovery" }));
    type("Reason class", "account-return");
  }

  it("files what the adjudicator chose, and names what always comes with it", async () => {
    reads[`${IDENTITY}/persons/subject-kim/return`] = CANDIDATE;
    replies[`${IDENTITY}/return-proposals`] = { result: { proposal: { proposal_id: RETURN } } };
    await openIdentity();
    type("Person whose account comes back", "subject-kim");
    press("Read what can come back");
    await screen.findByText("The account was recorded as compromised.", { exact: false });
    expect(screen.getByText("mem-old")).toBeTruthy();
    expect(isDisabled("File the return")).toBe(true);
    // An account that the person linked is opened by nothing else, so the page says it is one.
    expect(screen.getAllByText(/The person linked this account/)).toHaveLength(1);
    await choose("club, linked by the person, membership mem-club", "Comes back");
    expect(screen.queryByText(/The person linked this account/)).toBeNull();
    await choose("club, linked by the person, membership mem-club", "Does not come back");
    await choose("shop, membership mem-shop", "Comes back");
    await choose('State "restricted" of mem-shop', "Ends with the return");
    // Only the returned person decides about leaving the product.
    expect(screen.queryByLabelText('State "leaving" of mem-shop')).toBeNull();
    await choose("How I checked the person", "Video call with a document");
    await choose("Go on although the last return was stopped", "Yes, the person was checked again");
    type("Request code from the person", "rr1_mine");
    const said = confirms("File the return");
    expect(said).toContain("mem-shop");
    expect(said).toContain("leaving on mem-core");
    expect(said).not.toContain("rr1_mine");
    expect(said).toContain("An application has a contact");
    expect(said).toContain("Video call with a document");
    // Both adjudicators must know this before the approval.
    expect(said).toContain("closes every sign-in the person has left");
    expect(screen.getByText(/The approval closes every sign-in the person has left/)).toBeTruthy();
    press("File the return");
    await screen.findByText(/Give this proposal ID to the second adjudicator/);
    expect(writes[0].path).toBe(`${IDENTITY}/return-proposals`);
    expect(writes[0].body).toMatchObject({
      subject: "subject-kim",
      reason_class: "account-return",
      request_code: "rr1_mine",
      memberships: ["mem-shop"],
      superseded: ["mem-old"],
      lifted: { "mem-core": ["leaving"], "mem-shop": ["restricted"] },
      contact: "application-record",
      person_check: "video-with-document",
      overrules: RETURN,
    });
  });

  it("carries nothing about one person over to the next filing", async () => {
    const lee = { ...CANDIDATE, last_stopped: null };
    reads[`${IDENTITY}/persons/subject-kim/return`] = lee;
    reads[`${IDENTITY}/persons/subject-lee/return`] = lee;
    replies[`${IDENTITY}/return-proposals`] = { result: { proposal: { proposal_id: RETURN } } };
    await openIdentity();
    const read = async (subject: string) => {
      type("Person whose account comes back", subject);
      press("Read what can come back");
      await screen.findByText("mem-old");
    };
    await read("subject-kim");
    await choose("How I checked the person", "I know the person");
    await choose("How the person can be told", "There is no contact");
    type("Request code from the person", "rr1_kim");
    await read("subject-lee");
    expect(isDisabled("File the return")).toBe(true);
    type("Request code from the person", "rr1_lee");
    press("File the return");
    await waitFor(() => expect(writes).toHaveLength(1));
    expect(writes[0].body).toMatchObject({ request_code: "rr1_lee", contact: "application-record" });
    expect(writes[0].body.person_check).toBeUndefined();

    // Nor over a filing.
    await screen.findByText(/Give this proposal ID to the second adjudicator/);
    await choose("How I checked the person", "I know the person");
    await choose("How the person can be told", "There is no contact");
    type("Request code from the person", "rr1_again");
    press("File the return");
    await waitFor(() => expect(writes).toHaveLength(2));
    await waitFor(() => expect(isDisabled("File the return")).toBe(true));
    type("Request code from the person", "rr1_third");
    press("File the return");
    await waitFor(() => expect(writes).toHaveLength(3));
    expect(writes[2].body).toMatchObject({ contact: "application-record" });
    expect(writes[2].body.person_check).toBeUndefined();
  });

  it("names the open proposal and the open return of a person", async () => {
    const [proposal, open] = ["d".repeat(64), "e".repeat(64)];
    const path = `${IDENTITY}/persons/subject-kim/return`;
    reads[path] = { ...CANDIDATE, open_proposal_id: proposal };
    await openIdentity();
    type("Person whose account comes back", "subject-kim");
    press("Read what can come back");
    expect(await screen.findByText(proposal)).toBeTruthy();
    type("Request code from the person", "rr1_mine");
    expect(isDisabled("File the return")).toBe(true);
    reads[path] = { ...CANDIDATE, ground: null, open_return_id: open };
    press("Read what can come back");
    expect(await screen.findByText(open)).toBeTruthy();
    expect(screen.queryByText(proposal)).toBeNull();
  });

  it("tells the approver that going on after an objection closes the sign-ins", async () => {
    reads[`${IDENTITY}/return-proposals/${RETURN}`] = {
      proposal_id: RETURN,
      payload_digest: DIGEST,
      payload: { kind: "return", payload: { overrules: "c".repeat(64) } },
    };
    await openIdentity();
    await choose("Proposal type", "Return proposal");
    type("Proposal ID", RETURN);
    press("Read proposal");
    expect(
      await screen.findByText(/The approval closes every sign-in the person has left/),
    ).toBeTruthy();
    type("Request code from the person", "rr1_mine");
    expect(confirms("Approve proposal")).toContain("closes every sign-in the person has left");
  });

  it("tells the approver which accounts were linked and stay closed", async () => {
    const proposal = (memberships: string[]) => ({
      proposal_id: RETURN,
      payload_digest: DIGEST,
      payload: { kind: "return", payload: { memberships } },
      account: { returnable: CANDIDATE.returnable },
    });
    reads[`${IDENTITY}/return-proposals/${RETURN}`] = proposal(["mem-shop"]);
    await openIdentity();
    await choose("Proposal type", "Return proposal");
    type("Proposal ID", RETURN);
    press("Read proposal");
    const warning = await screen.findByText(/does not bring back accounts that the person linked/);
    expect(warning.parentElement?.textContent).toContain("club, membership mem-club");
    expect(warning.parentElement?.textContent).toContain("nobody opens them");
    reads[`${IDENTITY}/return-proposals/${RETURN}`] = proposal(["mem-shop", "mem-club"]);
    press("Read proposal");
    const said = await screen.findByText(/brings back accounts that the person linked/);
    expect(said.parentElement?.textContent).toContain("club, membership mem-club");
    expect(screen.queryByText(/does not bring back accounts/)).toBeNull();
  });

  it("says before a split that nobody can finish a return yet", async () => {
    reads[`${IDENTITY}/split-proposals/${RETURN}`] = {
      proposal_id: RETURN,
      payload_digest: DIGEST,
      left_without_sign_in: ["subject-kim"],
    };
    await openIdentity();
    await choose("Proposal type", "Split proposal");
    type("Proposal ID", RETURN);
    press("Read proposal");
    const warning = await screen.findByText(/leaves people without any sign-in/);
    expect(warning.parentElement?.textContent).toContain(
      "No deployment can finish a return yet",
    );
  });

  it("shows an objection code only beside the return it is for", async () => {
    const path = `${IDENTITY}/returns/${RETURN}`;
    reads[path] = { ...WAITING, state: "notice-due" };
    await openIdentity();
    type("Return ID", RETURN);
    press("Read return");
    await screen.findByText(/The person was not told yet/);
    const inner = fetch;
    let go = () => {};
    const gate = new Promise<void>((resolve) => {
      go = resolve;
    });
    vi.stubGlobal("fetch", async (asked: string, init?: RequestInit) => {
      if (asked === `${path}/notice`) await gate;
      return inner(asked, init);
    });
    replies[`${path}/notice`] = { result: {}, objection_code: "ob1_of_b" };
    press("Make the notice");
    type("Return ID", "c".repeat(64));
    go();
    await waitFor(() => expect(writes).toHaveLength(1));
    await new Promise((resolve) => setTimeout(resolve, 50));
    expect(screen.queryByText("ob1_of_b")).toBeNull();
    // Named again, it can be made again, and says which return it is for.
    type("Return ID", RETURN);
    press("Read return");
    await screen.findByText(/The person was not told yet/);
    press("Make the notice");
    const code = await screen.findByText("ob1_of_b");
    expect(code.parentElement?.textContent).toContain(RETURN);
  });

  it("approves a return only with the code the person gave this adjudicator", async () => {
    reads[`${IDENTITY}/return-proposals/${RETURN}`] = {
      proposal_id: RETURN,
      payload_digest: DIGEST,
    };
    await openIdentity();
    await choose("Proposal type", "Return proposal");
    type("Proposal ID", RETURN);
    press("Read proposal");
    await waitFor(() => expect(screen.getByText(/enter the request code/)).toBeTruthy());
    expect(isDisabled("Approve proposal")).toBe(true);
    type("Request code from the person", "rr1_mine");
    await choose("How I checked the person", "I know the person");
    press("Approve proposal");
    await waitFor(() => expect(writes).toHaveLength(1));
    expect(writes[0]).toMatchObject({
      path: `${IDENTITY}/return-proposals/${RETURN}/approve`,
      body: {
        expected_payload_digest: DIGEST,
        request_code: "rr1_mine",
        person_check: "known-in-person",
      },
    });
  });

  it("makes the notice, records it and stops the return", async () => {
    const path = `${IDENTITY}/returns/${RETURN}`;
    reads[path] = { ...WAITING, state: "notice-due", notice_recorded_by_client_id: null };
    replies[`${path}/notice`] = { result: {}, objection_code: "ob1_once" };
    await openIdentity();
    expect(isDisabled("Make the notice")).toBe(true);
    type("Return ID", RETURN);
    press("Read return");
    await screen.findByText(/The person was not told yet/);
    press("Make the notice");
    const code = await screen.findByText("ob1_once");
    expect(code.hasAttribute("data-agent-secret")).toBe(true);
    reads[path] = WAITING;
    await waitFor(() => expect(isDisabled("Record that the person was told")).toBe(false));
    press("Record that the person was told");
    await screen.findByText(/Waiting until/);
    // The code stays on the page only until the next step.
    expect(screen.queryByText("ob1_once")).toBeNull();
    expect(screen.getByText(/adjudicator-two, /)).toBeTruthy();
    expect(isDisabled("Record that the person was told")).toBe(true);
    press("Stop this return");
    await waitFor(() => expect(writes).toHaveLength(3));
    expect(writes.map((write) => write.path)).toEqual([
      `${path}/notice`,
      `${path}/notice/recorded`,
      `${path}/stop`,
    ]);
    expect(writes[2].body.reason_class).toBe("account-return");
  });

  it("closes an expired return without an objection", async () => {
    const path = `${IDENTITY}/returns/${RETURN}`;
    reads[path] = { ...WAITING, state: "expired" };
    await openIdentity();
    type("Return ID", RETURN);
    press("Read return");
    await screen.findByText(/The time to finish it is over/);
    press("Close the expired return");
    await waitFor(() => expect(writes[0]?.body.reason_class).toBe("return-expired"));
    expect(writes[0].path).toBe(`${path}/stop`);
  });
});
