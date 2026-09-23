defmodule RatahqConsumerTest do
  use ExUnit.Case, async: true

  alias RatahqConsumer.{Assertion, Client, Credentials, Error, Session}

  @seed Base.url_decode64!("AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA", padding: false)
  @token_body :json.encode(%{
                "access_token" => "rt1_#{String.duplicate("ab", 32)}",
                "token_type" => "Bearer",
                "expires_at" => 1_000_100,
                "scope" => ["consumer"]
              })

  defp credentials do
    {:ok, credentials} = Credentials.new("client-1", "key-1", @seed)
    credentials
  end

  defp session(opts \\ []) do
    transport =
      Keyword.get(opts, :transport, fn {:post, url, _headers, body} ->
        assert String.ends_with?(url, "/api/v1/token")
        assert %{"client_assertion" => _, "client_id" => "client-1"} = :json.decode(body)
        {:ok, {200, [], @token_body}}
      end)

    {:ok, session} =
      Session.start_link(
        origin: "https://ratahq.internal",
        credentials: credentials(),
        transport: transport,
        now: Keyword.get(opts, :now, fn -> 1_000_000 end)
      )

    session
  end

  # --- credentials -----------------------------------------------------------

  test "credentials load derives the Ed25519 keypair from the seed" do
    path = Path.join(System.tmp_dir!(), "cred-#{System.unique_integer([:positive])}.json")

    File.write!(
      path,
      :json.encode(%{
        "client_id" => "client-1",
        "key_id" => "key-1",
        "seed" => Base.url_encode64(@seed, padding: false)
      })
    )

    assert {:ok, %Credentials{} = credentials} = Credentials.load(path)
    assert credentials.client_id == "client-1"
    assert byte_size(credentials.private_key) > 0
    File.rm!(path)
  end

  test "credentials reject a short seed" do
    assert {:error, %Error{}} = Credentials.new("client-1", "key-1", "short")
  end

  # --- assertion ceremony ----------------------------------------------------

  test "assertion is a verifiable EdDSA JWT with the contract shape" do
    credentials = credentials()
    assertion = Assertion.sign(credentials, "https://ratahq.internal/api/v1/token", 1_000_000)
    [header64, payload64, signature64] = String.split(assertion, ".")

    header = header64 |> Base.url_decode64!(padding: false) |> :json.decode()
    assert header == %{"alg" => "EdDSA", "kid" => "key-1", "typ" => "JWT"}

    payload = payload64 |> Base.url_decode64!(padding: false) |> :json.decode()
    assert payload["iss"] == "client-1"
    assert payload["sub"] == "client-1"
    assert payload["aud"] == "https://ratahq.internal/api/v1/token"
    assert payload["exp"] - payload["iat"] == 120
    assert is_binary(payload["jti"])

    signature = Base.url_decode64!(signature64, padding: false)
    signing_input = header64 <> "." <> payload64

    assert :crypto.verify(:eddsa, :none, signing_input, signature, [
             credentials.public_key,
             :ed25519
           ])
  end

  test "assertion uses RFC 8032 Ed25519 signing (deterministic test vector)" do
    # RFC 8032 Test 1: empty message
    seed = Base.decode16!("9D61B19DEFFD5A60BA844AF492EC2CC44449C5697B326919703BAC031CAE7F60")
    {:ok, credentials} = Credentials.new("c", "k", seed)

    assert Base.encode16(credentials.public_key, case: :lower) ==
             "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a"

    signature = :crypto.sign(:eddsa, :none, "", [credentials.private_key, :ed25519])

    assert Base.encode16(signature, case: :lower) ==
             "e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e06522490155" <>
               "5fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b"
  end

  test "each assertion carries a fresh jti" do
    credentials = credentials()
    jtis = for _ <- 1..8, do: jti(Assertion.sign(credentials, "aud", 1))
    assert length(Enum.uniq(jtis)) == 8
  end

  defp jti(assertion) do
    [_h, payload64, _s] = String.split(assertion, ".")
    :json.decode(Base.url_decode64!(payload64, padding: false))["jti"]
  end

  # --- client config -----------------------------------------------------------

  test "client requires an https origin and validates the token audience" do
    assert {:error, %Error{}} = Client.new(origin: "http://x", credentials: credentials())

    assert {:error, %Error{}} =
             Client.new(
               origin: "https://x",
               credentials: credentials(),
               token_audience: "http://x/api/v1/token"
             )

    assert {:error, %Error{}} =
             Client.new(
               origin: "https://x",
               credentials: credentials(),
               token_audience: "https://x/other"
             )

    assert {:ok, %Client{token_audience: "https://x/api/v1/token"}} =
             Client.new(origin: "https://x", credentials: credentials())
  end

  # --- session / token lifecycle ------------------------------------------------

  test "token is minted once, cached, and refreshed at the skew boundary" do
    mints = :counters.new(1, [])
    clock = :atomics.new(1, signed: false)
    :atomics.put(clock, 1, 1_000_000)

    transport = fn {:post, url, _headers, _body} ->
      :counters.add(mints, 1, 1)

      if String.ends_with?(url, "/api/v1/token"),
        do: {:ok, {200, [], @token_body}},
        else: {:ok, {200, [], ~s"{}"}}
    end

    session = session(transport: transport, now: fn -> :atomics.get(clock, 1) end)

    assert {:ok, "rt1_" <> _} = Session.token(session)
    assert {:ok, "rt1_" <> _} = Session.token(session)
    assert :counters.get(mints, 1) == 1

    # Inside the skew window (expires_at 1_000_100, skew 30s) → refresh.
    :atomics.put(clock, 1, 1_000_075)
    assert {:ok, "rt1_" <> _} = Session.token(session)
    assert :counters.get(mints, 1) == 2
  end

  test "typed problem responses decode into the error fields" do
    problem =
      :json.encode(%{
        "type" => "urn:ratahq:problem:invalid-token",
        "code" => "invalid-token",
        "title" => "token rejected",
        "request_id" => "req-123"
      })

    transport = fn
      {:post, url, _h, _b} ->
        if String.ends_with?(url, "/api/v1/token"),
          do: {:ok, {200, [], @token_body}},
          else: {:ok, {200, [], ~s"{}"}}

      {:get, _url, _h, _b} ->
        {:ok, {401, [], problem}}
    end

    session = session(transport: transport)

    assert {:error, %Error{status: 401, code: "invalid-token", request_id: "req-123"}} =
             Session.dispute_state(session, "claim-1")
  end

  test "typed claims send all required headers" do
    transport = fn
      {:post, url, headers, body} ->
        if String.ends_with?(url, "/api/v1/token") do
          {:ok, {200, [], @token_body}}
        else
          assert {_, "key-abc"} = List.keyfind(headers, "idempotency-key", 0)
          assert {_, "grant-9"} = List.keyfind(headers, "owner-presentation-grant-id", 0)
          assert {_, "7"} = List.keyfind(headers, "expected-participation-epoch", 0)
          assert %{"claim" => true} = :json.decode(body)
          {:ok, {200, [], ~s"{\"ok\":true}"}}
        end
    end

    session = session(transport: transport)

    assert {:ok, %{"ok" => true}} =
             Session.submit_typed_claim(session, %{"claim" => true}, "grant-9", 7,
               idempotency_key: "key-abc"
             )
  end

  test "lifecycle events send idempotency and epoch headers" do
    transport = fn
      {:post, url, headers, _body} ->
        if String.ends_with?(url, "/api/v1/token") do
          {:ok, {200, [], @token_body}}
        else
          assert {_, _} = List.keyfind(headers, "idempotency-key", 0)
          assert {_, "3"} = List.keyfind(headers, "expected-participation-epoch", 0)
          {:ok, {200, [], ~s"{}"}}
        end
    end

    session = session(transport: transport)
    assert {:ok, _} = Session.submit_lifecycle_event(session, %{"kind" => "joined"}, 3)
  end

  test "projection sends all five required bindings" do
    transport = fn
      {:post, url, _h, _b} ->
        if String.ends_with?(url, "/api/v1/token"),
          do: {:ok, {200, [], @token_body}},
          else: {:ok, {200, [], ~s"{}"}}

      {:get, url, _h, _b} ->
        for field <- [
              "owner_presentation_grant_id=grant-1",
              "purpose=living_record",
              "recipient=example%3A%2F%2Froom",
              "period_starts_at_unix_seconds=10",
              "period_ends_at_unix_seconds=20",
              "limit=50"
            ] do
          assert String.contains?(url, field), "missing query field: #{field} in #{url}"
        end

        {:ok, {200, [], ~s"{}"}}
    end

    session = session(transport: transport)

    assert {:ok, _} =
             Session.projection(
               session,
               "subj",
               [
                 owner_presentation_grant_id: "grant-1",
                 purpose: "living_record",
                 recipient: "example://room",
                 period_starts_at_unix_seconds: 10,
                 period_ends_at_unix_seconds: 20
               ],
               limit: 50
             )
  end

  test "projection refuses missing or invalid bindings locally" do
    session = session()

    assert {:error, %Error{reason: {:missing_binding, "recipient"}}} =
             Session.projection(session, "s",
               owner_presentation_grant_id: "g",
               purpose: "living_record",
               period_starts_at_unix_seconds: 1,
               period_ends_at_unix_seconds: 2
             )

    assert {:error, %Error{reason: {:invalid_purpose, "bogus"}}} =
             Session.projection(session, "s",
               owner_presentation_grant_id: "g",
               purpose: "bogus",
               recipient: "r",
               period_starts_at_unix_seconds: 1,
               period_ends_at_unix_seconds: 2
             )
  end

  test "credentials and session never inspect secrets" do
    credentials = credentials()
    rendered = inspect(credentials)
    refute rendered =~ Base.url_encode64(@seed, padding: false)
    refute rendered =~ Base.encode64(@seed)

    {:ok, session} =
      Session.start_link(
        origin: "https://x",
        credentials: credentials,
        transport: fn _ -> {:ok, {200, [], @token_body}} end
      )

    {:ok, token} = Session.token(session)
    assert token =~ "rt1_"
    refute inspect(:sys.get_state(session)) =~ token
  end

  test "calls outlive the old five-second GenServer.call default" do
    transport = fn _ ->
      Process.sleep(6_000)
      {:ok, {200, [], @token_body}}
    end

    session = session(transport: transport)
    assert {:ok, token} = Session.token(session)
    assert token =~ "rt1_"
  end

  test "ssl_opts cannot weaken peer verification" do
    opts = RatahqConsumer.HTTP.effective_ssl_opts(ssl_opts: [verify: :verify_none])
    assert opts[:verify] == :verify_peer
  end

  test "uri-shaped identifiers encode as one path segment" do
    transport = fn
      {:post, url, _h, _b} ->
        if String.ends_with?(url, "/api/v1/token"),
          do: {:ok, {200, [], @token_body}},
          else: {:ok, {200, [], ~s"{}"}}

      {:get, url, _h, _b} ->
        assert String.contains?(
                 url,
                 "/api/v1/contribution/claims/example%3A%2F%2Fx%2Fy/dispute-state"
               )

        {:ok, {200, [], ~s"{}"}}
    end

    session = session(transport: transport)
    assert {:ok, _} = Session.dispute_state(session, "example://x/y")
  end

  test "idempotency keys meet the contract bounds" do
    key = Session.idempotency_key()
    assert byte_size(key) == 32
    assert key =~ ~r/^[A-Za-z0-9_-]+$/
    assert length(Enum.uniq(for _ <- 1..16, do: Session.idempotency_key())) == 16
  end
end
