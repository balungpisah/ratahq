# Raya fixture support record

This directory is a worked consumer corpus for one platform mapping into RataHQ. It is not the
public contract example set; `openapi.json` examples are platform-agnostic.

The F1–F8 corpus covers authenticated typed-signal admission, lifecycle transitions, an upstream no-submission case, and an owner-presented Passport read. Request bodies use the canonical `signal_type` and `category` fields. The Passport fixture contains lossless `signals`, full-selection `counts_by_type`, and `next_cursor`.

The checker validates request and response JSON against the published schemas, checks that every fixture artifact is referenced by test metadata, and checks lifecycle targets plus subject, context, purpose, period, recipient, and owner-grant bindings. It treats signal types and contextual values as platform-owned data rather than a Raya ontology.

F4 and F6 remain isolated lifecycle journeys because Finality is terminal. F7 contains no RataHQ request or response; its authenticated absence probe only establishes that no matching claim exists in the fresh RataHQ authority context.
