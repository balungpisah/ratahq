---
type: Decision Record
title: Person control decisions (2026-12-23)
description: The owner's five decisions on passkeys, the person's page, facts that travel between products, disputes, and leaving, with what each one replaces and what is not built.
tags:
  - passport
  - person-control
  - disputes
  - erasure
  - decision
status: draft
normative_stability: agreed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Person control decisions (2026-12-23)

The owner answered five questions about how a person controls their own record when trust earned in one product helps them begin in another. This card records the answers in plain words. A "product" is an application that uses RataHQ. A "fact" is a signed record a product sent about a person.

**All five are decided. Only part of the fourth is built:** a product cannot end a dispute about its own record. The person's own action and the reviewer are not built. Each section says what exists today. Until the code changes, the public contract (`api/production-consumer-v1/README.md`) still describes what the service does.

## 1. A passkey before sensitive actions, from the start

A person signs in to RataHQ through an independent outside provider and creates a RataHQ passkey the first time. Linking an account, sharing, disputing, and leaving each need the passkey. The person saves recovery codes before linking the first account.

- **Replaces:** "Passkeys (WebAuthn L3) come later" in `docs/plans/end-person-authentication.md` §6. It confirms the direction of the [authentication stack decision](../architecture/authentication-and-cryptographic-stack-decision.md).
- **Today:** there are no passkeys. Linking, sharing, and leaving ask for a fresh sign-in at the provider. Contesting a claim needs only an ordinary session. A person cannot yet create a RataHQ account alone.

## 2. All linked accounts on one page

After a RataHQ sign-in, the person sees every account they have linked on one page. The facts open only after a fresh check. A sign-in through a product never shows accounts at other products, and no product ever sees the list.

- **Replaces:** the 2026-10-26 decision "Scope: the signed-in membership only" in `docs/plans/end-person-authentication.md`, for a RataHQ sign-in. That decision still holds for a sign-in through a product.
- **Today:** the page shows only the membership the person signed in through.

## 3. A product cannot stop facts from travelling once the person agrees

If the person agrees to share, facts about them can count in another product. The other product receives an opinion, never the facts. Two limits stand:

- Safety reports never travel.
- RataHQ, not the product, sets a narrow rule for facts that would expose another person.

Products are told this before they join. A fact already sent as staying in its own product stays there.

- **Replaces, in policy:** the part of the derivation veto in [decision rights](../governance/decision-rights.md) and [visibility and derivation authority](../trust/visibility-and-derivation-authority.md) that would let a product keep its facts out of an opinion the person agreed to share. A product may still refuse to disclose the facts themselves.
- **Replaces, in the contract:** two rules of the `sources` selection on the passport projection. It returns another application's claims, where the decision allows only an opinion. It also needs a grant registered by each source application, so a product can stop sharing by not registering one.
- **Today:** a person cannot link accounts at two products themselves, so they cannot make this choice yet. Until sharing is published, the projection's `sources` selection refuses every other application. How it works after that is not decided. The narrow rule is not written.

## 4. A disputed fact is set aside at once, and an independent reviewer decides

- The fact stops counting at once. Every reader sees how many disputed facts were left out.
- A person can have at most three open disputes per product. One dispute can cover several facts from the same event or mistake.
- The product has 14 days to answer. If it stays silent, the fact stays out and that dispute no longer counts towards the three.
- The person can take back their own dispute. Otherwise only the independent reviewer can end it and let the fact count again.
- An upheld fact counts again. If nobody can know, the dispute ends as unresolved: the fact stays out and the note stays.
- The reviewer does not work for, own, or control the product or RataHQ's operation.

**No reviewer is named yet.** Tests use a made-up one. The person's dispute action stays closed until the owner names a person.

- **Replaces:** the contract rule that an appeal by another member lifts a dispute. It also narrows [dispute due process](../evidence/dispute-due-process.md) and the [claim lifecycle](../evidence/claim-lifecycle.md): interim treatment was proportional to the risk in each case, and now every disputed fact is set aside. Setting it aside is still not a finding of error.
- **Decided on 2026-12-24:** a product can still correct its own disputed record. The correction is stored, but the record that replaces the disputed one does not count, and is reported as left out, until the dispute ends.
- **Not settled:** today a product can also withdraw its own disputed record, and another member can revoke or erase one. The decision does not say whether they stay.
- **Today:** a disputed record stops counting at once and the opinion reports the number left out. A new appeal is refused, and so is entering a record again that was withdrawn while disputed. A corrected record follows the rule above. The person cannot take back their dispute and there is no reviewer, so nobody can end a dispute yet. There is no limit and no deadline. A person can contest a typed claim from their page, but not an evidence record. This decision does not close the existing typed-claim action.
- **Decided on 2026-12-24:** filing by the person and taking back their own dispute are built together, once the reviewer is named, because both need the same proof of who the person is. Until then a dispute filed by mistake stays open. A product never gets a way to withdraw a dispute, because it could then silence a person.

## 5. Leaving erases, and coming back needs consent

| What | When the person leaves RataHQ |
| --- | --- |
| What the person wrote, and the links between their accounts | Erased |
| Facts products sent about the linked accounts | Text erased. They no longer count or show |
| Facts the person gave about other people | The person's name is removed. The fact stops counting |
| A protected marker that this person left | Kept. It only recognises the same sign-in or product account, so a returning person is the same person and not a second one |
| An item in an open dispute or under a legal duty | Hidden until that ends. The person is told |

- A product cannot add the person again unless the person agrees.
- Products that received a shared opinion are told it is no longer valid.
- A returning person starts with no record. Old facts do not come back.
- Leaving one product does this for that product only.
- Backups keep old data until they expire. The list of erasures is kept apart from them and applied again after a restore.

- **Replaces:** the open choice of erasure outcome in [retention, erasure, and exit](retention-erasure-and-exit.md), for these items. It also replaces the reuse of surviving claims in [re-entry after exit](../trust/re-entry-after-exit.md), for facts about the person's linked accounts. Facts a product sent about a linked account are erased, not kept as independent claims.
- **Today:** leaving ends the membership and its sessions. Typed claims are not erased. Evidence records can be erased, on the product's or operator's signature.

**The law has not been checked.** No real person's data may be stored until it has.

## Conditions before real people's data

1. The law on erasure and retention is checked.
2. The owner names the independent reviewer.
3. A person can dispute a fact and take back their own dispute.

## Two follow-ups, approved 2026-12-24 under the owner's delegation

- Until people can share between linked accounts, a read that draws on another product's facts is refused. This switches off the published `sources` selection for now.
- The operator's own access is renewed with a command on the server, `ratahq-api operator-access renew`, never over HTTP. After a renewal an older release does not work with the same database. This does not approve running it on a live server.

## Implementation note for section 1 (2026-12-24)

RataHQ now supports passkeys. An ordinary session signed in to RataHQ can list them with
`GET /api/v1/subject/passkeys`. Once the account has a passkey, it confirms linking, unlinking,
sharing, generating recovery codes and leaving. A provider sign-in still confirms closing a
departure or cancelling a passkey removal. Product sessions continue to use their provider.
The public contract (`api/production-consumer-v1/README.md`) describes the current flows.

## Implementation note for section 5 (2026-12-24)

Closing a departure after a restore completes the earlier decision to leave.
The removals list (`ratahq-removals-list/5`) records whether the service had
replayed the departure before it was closed. When two people are separated
again, such a closure adds no evidence about which person left. If the earlier
entries cannot identify that person, neither person receives a new membership
from the disputed relation. Anyone who wants to return must join again.

## Recovery and replacement passkeys (2026-12-24)

The planned recovery rule is now implemented. Completing a code recovery ends
all the person's old passkeys in the same decision. They still work according
to their normal rules while the review is pending or if the person objects.
A recovery code never confirms a new passkey. The person signs in to RataHQ
again and confirms one replacement with a fresh RataHQ sign-in. This permission
has no time limit and ends when the first new passkey is added. Further additions
require an existing passkey. An account that has never had a passkey gains
no permission to add one through recovery.

## Implementation note for section 2 (2026-12-25)

After a RataHQ sign-in the person sees all accounts they linked. The record of a linked account
opens for five minutes after a passkey confirmation that names it. From there the person gives and
withdraws permissions, contests a typed claim, leaves the account or unlinks it. An unlinked
account keeps its handle, its facts and its disputes and goes on by itself. Every permission that
used the link ends, and a later link brings none of them back. Leaving RataHQ takes a decision for
every linked account. Evidence records are not on the page yet.

## A removed sign-in after a restore (2026-12-26)

The removals list (`ratahq-removals-list/9`) also records each sign-in that a person removed. A
service restored from an older backup closes it again. What the person did last counts: once the
same sign-in came to that account again, by whatever command, no older copy closes it.

Closing a sign-in must not lock out somebody who did nothing wrong. Where the older backup has no
other sign-in that works for the account, because the person added theirs later, the removed one
stays open. A sign-in works only while its provider's route is live. Another sign-in that was itself
removed does not count, so more than one removed sign-in can stay open: otherwise the order of two
removals would decide who gets in. The person sees that on their page and can remove it, an
adjudicator sees it in the view of the person, and an alert says that there is one. The next start
after another sign-in works closes it. Only a person who had knowingly removed the last one too
finds them all closed. That counts for their own account and its earlier and later stages, not for
an account that it was merged with by mistake.

## Whom a split leaves without an account (2026-12-26)

A split gives an account back to the person whose it was. If that was the last account of the person
who continues, they may ask for a return, like the person whom the split separates, and two
adjudicators decide. Removing a sign-in is not leaving, so correcting somebody else's mistake must
not take the way back from them. Whoever had left their own accounts gets nothing from this, and
leaving again after the return ends it.

An account that somebody held only because of a mistaken merge ends when the split gives it back to
its owner, also where a later split had made a new account of it for somebody else. No order of the
splits leaves two people with it.

A split that was decided before a restore may be repeated while one of its people is compromised.
The decision is not new, and waiting could keep the other person merged for good. The compromise
stays.
