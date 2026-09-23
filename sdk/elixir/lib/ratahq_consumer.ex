defmodule RatahqConsumer do
  @moduledoc """
  Thin first-party client for the RataHQ `production-consumer-v1` API.

  The authoritative contract lives in `api/production-consumer-v1/` —
  `openapi.json` for shapes, `problem-types.json` for the closed error
  registry. This library implements the parts that are easy to get wrong:
  the Ed25519 client-assertion ceremony, token caching with early refresh,
  bounded responses, typed `problem+json` errors, and idempotency keys.

  ## Quick start

      {:ok, credentials} = RatahqConsumer.Credentials.load("consumer.json")
      {:ok, session} =
        RatahqConsumer.Session.start_link(
          origin: "https://ratahq.internal",
          credentials: credentials,
          cacertfile: "edge-root.crt"
        )

      {:ok, page} =
        RatahqConsumer.Session.projection(session, subject,
          owner_presentation_grant_id: grant_id,
          purpose: "living_record",
          recipient: recipient_id,
          period_starts_at_unix_seconds: start,
          period_ends_at_unix_seconds: end_
        )

  See `api/production-consumer-v1/GETTING-STARTED.md` for the full
  credential-to-first-call walkthrough.
  """
end
