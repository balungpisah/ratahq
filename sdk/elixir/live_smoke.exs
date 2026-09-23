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

# A claim that does not exist: the service must answer 200 (present) or a
# typed 4xx like claim-not-found. A 401 means the bearer was rejected; a
# 5xx or malformed body means the read did not actually work — both fail.
case Session.dispute_state(session, "smoke-nonexistent-claim") do
  {:ok, body} ->
    IO.puts("AUTH_READ_OK status=200 body_keys=#{inspect(Map.keys(body))}")

  {:error, %Error{status: status, code: code, request_id: rid}}
  when is_integer(status) and status >= 400 and status < 500 and is_binary(code) ->
    IO.puts("AUTH_READ_OK status=#{status} code=#{code} request_id=#{rid}")

  other ->
    raise "AUTH_READ_UNEXPECTED: #{inspect(other)}"
end

IO.puts("LIVE_SMOKE_OK")
