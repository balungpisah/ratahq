# Live end-to-end smoke: real assertion ceremony + token mint + an
# authenticated call against a deployed edge. Run on (or against) the
# deployment host:
#
#   docker run --rm --add-host ratahq.internal:host-gateway \
#     -v "$PWD:/app" -v /opt/sabrang/ratahq/deploy/development/runtime:/creds:ro \
#     -w /app elixir:1.18 mix run live_smoke.exs
#
# Asserts the full ceremony is accepted server-side (signature, audience,
# jti) and that an authenticated read returns a typed response — not a
# 401, which would mean the bearer was rejected.

alias RatahqConsumer.{Credentials, Error, Session}

creds_dir = System.get_env("RATAHQ_CREDS_DIR", "/creds")

{:ok, credentials} = Credentials.load(Path.join(creds_dir, "demo-credential.json"))

{:ok, session} =
  Session.start_link(
    origin: "https://ratahq.internal",
    credentials: credentials,
    cacertfile: Path.join(creds_dir, "edge-root.crt")
  )

{:ok, token} = Session.token(session)

unless String.match?(token, ~r/^rt1_[0-9a-f]{64}$/) do
  raise "token shape invalid"
end

IO.puts("TOKEN_MINT_OK")

# A claim that does not exist: the service must answer with a typed
# problem (or an empty-state 200), never a 401 — 401 would mean the
# bearer token was rejected and the ceremony silently failed.
case Session.dispute_state(session, "smoke-nonexistent-claim") do
  {:ok, body} ->
    IO.puts("AUTH_READ_OK status=200 body_keys=#{inspect(Map.keys(body))}")

  {:error, %Error{status: 401} = error} ->
    raise "AUTH_READ_REJECTED: #{inspect(error)} — bearer was not accepted"

  {:error, %Error{status: status, code: code, request_id: rid}} ->
    IO.puts("AUTH_READ_OK status=#{status} code=#{code} request_id=#{rid}")
end

IO.puts("LIVE_SMOKE_OK")
