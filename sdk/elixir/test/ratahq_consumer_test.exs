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

  # Keeps JSON null (`nil`) distinct from the string "nil".
  defp decode_sent(body), do: body |> :json.decode(:ok, %{null: nil}) |> elem(0)

  # --- credentials -----------------------------------------------------------

  test "credentials load derives the Ed25519 keypair from the seed and enforces 0600 mode" do
    path = Path.join(System.tmp_dir!(), "cred-#{System.unique_integer([:positive])}.json")

    File.write!(
      path,
      :json.encode(%{
        "client_id" => "client-1",
        "key_id" => "key-1",
        "seed" => Base.url_encode64(@seed, padding: false)
      })
    )

    File.chmod!(path, 0o644)
    assert {:error, %Error{reason: :insecure_credential_permissions}} = Credentials.load(path)

    File.chmod!(path, 0o600)
    assert {:ok, %Credentials{} = credentials} = Credentials.load(path)
    assert credentials.client_id == "client-1"
    assert byte_size(credentials.private_key) > 0
    File.rm!(path)
  end

  test "credentials reject a short seed" do
    assert {:error, %Error{}} = Credentials.new("client-1", "key-1", "short")
  end

  test "generate + save round-trips through load and produces a distinct key" do
    path = Path.join(System.tmp_dir!(), "cred-gen-#{System.unique_integer([:positive])}.json")

    assert {:ok, %Credentials{} = first} = Credentials.generate("client-1", "key-1")
    assert :ok = Credentials.save(first, path)
    assert {:ok, %File.Stat{mode: mode}} = File.stat(path)
    assert Bitwise.band(mode, 0o077) == 0

    assert {:ok, %Credentials{} = reloaded} = Credentials.load(path)
    assert reloaded.client_id == first.client_id
    assert reloaded.public_key == first.public_key
    assert Credentials.verifying_key(reloaded) == Credentials.verifying_key(first)

    # A second generate makes a different key — the approval boundary holds.
    assert {:ok, %Credentials{} = second} = Credentials.generate("client-1", "key-1")
    refute second.public_key == first.public_key

    # save/2 never overwrites.
    assert {:error, %Error{}} = Credentials.save(second, path)
    File.rm!(path)
  end

  @tag :tmp_dir
  test "save never exposes the credential, even while it is being created", %{tmp_dir: dir} do
    parent = self()

    observer =
      spawn_link(fn ->
        observe = fn observe, seen ->
          receive do
            :stop -> send(parent, {:exposed, Enum.uniq(seen)})
          after
            0 -> observe.(observe, exposed_files(dir) ++ seen)
          end
        end

        observe.(observe, [])
      end)

    for _ <- 1..500 do
      path = Path.join(dir, "cred.json")
      assert :ok = Credentials.save(credentials(), path)
      assert {:ok, %File.Stat{type: :regular, mode: mode}} = File.lstat(path)
      assert Bitwise.band(mode, 0o777) == 0o600
      assert File.ls!(dir) == ["cred.json"]
      File.rm!(path)
    end

    send(observer, :stop)
    assert_receive {:exposed, []}, 5_000
  end

  @tag :tmp_dir
  test "save refuses an existing file or link and leaves nothing behind", %{tmp_dir: dir} do
    existing = Path.join(dir, "existing.json")
    File.write!(existing, "keep")

    dangling = Path.join(dir, "dangling.json")
    File.ln_s!(Path.join(dir, "elsewhere.json"), dangling)

    link = Path.join(dir, "link.json")
    File.ln_s!(existing, link)

    for path <- [existing, dangling, link] do
      assert {:error, %Error{reason: {:credential_file, :eexist}}} =
               Credentials.save(credentials(), path)
    end

    assert File.read!(existing) == "keep"
    assert Enum.sort(File.ls!(dir)) == ["dangling.json", "existing.json", "link.json"]

    assert {:error, %Error{reason: {:credential_file, :enoent}}} =
             Credentials.save(credentials(), Path.join([dir, "missing", "cred.json"]))
  end

  # Files another local user could open: directly in `dir`, or inside a subdirectory they may
  # enter. Contents are listed before the subdirectory's mode is read, so tightening an empty
  # directory is not reported.
  defp exposed_files(dir) do
    with {:ok, names} <- :file.list_dir(dir) do
      Enum.flat_map(names, fn name ->
        path = Path.join(dir, name)

        case File.lstat(path) do
          {:ok, %File.Stat{type: :regular, mode: mode}} ->
            if Bitwise.band(mode, 0o077) == 0, do: [], else: [{name, Bitwise.band(mode, 0o777)}]

          {:ok, %File.Stat{type: :directory}} ->
            with {:ok, [_ | _] = inside} <- :file.list_dir(path),
                 {:ok, %File.Stat{mode: mode}} when Bitwise.band(mode, 0o077) != 0 <-
                   File.lstat(path) do
              Enum.map(inside, &{name, &1})
            else
              _ -> []
            end

          _ ->
            []
        end
      end)
    else
      _ -> []
    end
  end

  test "generate rejects empty identifiers" do
    assert {:error, %Error{reason: :invalid_credential}} = Credentials.generate("", "key-1")
    assert {:error, %Error{reason: :invalid_credential}} = Credentials.generate("client-1", "")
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
    # RFC 8032 section 7.1, TEST 1: the seed, its public key, and the signature of the empty
    # message.
    seed = Base.decode16!("9D61B19DEFFD5A60BA844AF492EC2CC44449C5697B326919703BAC031CAE7F60")

    rfc_public =
      Base.decode16!("d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a",
        case: :lower
      )

    rfc_empty_signature =
      Base.decode16!(
        "e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e06522490155" <>
          "5fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b",
        case: :lower
      )

    {:ok, credentials} = Credentials.new("c", "k", seed)
    assert credentials.public_key == rfc_public

    # The SDK's credential key reproduces the RFC signature of the empty message.
    assert :crypto.sign(:eddsa, :none, "", [credentials.private_key, :ed25519]) ==
             rfc_empty_signature

    # The SDK's own assertion is pure Ed25519 under that key: exactly the signature an
    # RFC 8032 signer derives from the vector seed for the assertion's signing input, and
    # valid under the vector's public key.
    assertion = Assertion.sign(credentials, "https://ratahq.internal/api/v1/token", 1_790_000_000)
    [header64, payload64, signature64] = String.split(assertion, ".")
    signing_input = header64 <> "." <> payload64
    signature = Base.url_decode64!(signature64, padding: false)
    {_public, vector_private} = :crypto.generate_key(:eddsa, :ed25519, seed)
    assert signature == :crypto.sign(:eddsa, :none, signing_input, [vector_private, :ed25519])
    assert :crypto.verify(:eddsa, :none, signing_input, signature, [rfc_public, :ed25519])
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

  test "nil members of typed claims and lifecycle events are sent as JSON null" do
    owner = self()

    transport = fn {:post, url, _headers, body} ->
      if String.ends_with?(url, "/api/v1/token") do
        {:ok, {200, [], @token_body}}
      else
        send(owner, {:sent, body})
        {:ok, {200, [], ~s"{}"}}
      end
    end

    session = session(transport: transport)

    event = %{"kind" => "Withdrawal", "replacement_claim_id" => nil}
    assert {:ok, _} = Session.submit_lifecycle_event(session, event, 3)
    assert_received {:sent, sent}
    assert decode_sent(sent) == event

    claim = %{
      "evidence" => [%{"digest" => nil}, nil],
      "scope" => %{"period" => %{"ends_at" => nil}},
      "text" => "nil",
      "flag" => true
    }

    assert {:ok, _} = Session.submit_typed_claim(session, claim, "grant-9", 7)
    assert_received {:sent, sent}
    assert decode_sent(sent) == claim
  end

  test "membership enrolment and reads use the workload contract routes" do
    handle = "00112233445566778899aabbccddeeff"

    transport = fn
      {:post, url, headers, body} ->
        if String.ends_with?(url, "/api/v1/token") do
          {:ok, {200, [], @token_body}}
        else
          assert String.ends_with?(url, "/api/v1/memberships")

          assert {"idempotency-key", "membership_key_0000000001"} =
                   List.keyfind(headers, "idempotency-key", 0)

          assert %{"account_ref" => "member-042"} = :json.decode(body)
          refute String.contains?(body, "idempotency")

          {:ok,
           {200, [],
            :json.encode(%{
              "result" => %{
                "membership_handle" => handle,
                "state" => "unclaimed",
                "created" => true
              }
            })}}
        end

      {:get, url, headers, nil} ->
        assert String.ends_with?(url, "/api/v1/memberships/" <> handle)
        refute List.keyfind(headers, "idempotency-key", 0)

        {:ok,
         {200, [],
          :json.encode(%{
            "result" => %{
              "membership_handle" => handle,
              "state" => "unclaimed",
              "lifecycle" => "active"
            }
          })}}
    end

    session = session(transport: transport)

    assert {:ok, %{"result" => %{"membership_handle" => ^handle, "created" => true}}} =
             Session.enrol_member(session, "member-042",
               idempotency_key: "membership_key_0000000001"
             )

    assert {:ok, %{"result" => %{"membership_handle" => ^handle, "state" => "unclaimed"}}} =
             Session.membership(session, handle)
  end

  test "trust opinion is a POST read with no idempotency header" do
    body = %{"subject" => "00112233445566778899aabbccddeeff", "view" => "community"}

    transport = fn {:post, url, headers, encoded} ->
      if String.ends_with?(url, "/api/v1/token") do
        {:ok, {200, [], @token_body}}
      else
        assert String.ends_with?(url, "/api/v1/passport/trust-opinion")
        refute List.keyfind(headers, "idempotency-key", 0)
        assert :json.decode(encoded) == body

        {:ok,
         {200, [], :json.encode(%{"result" => %{"abstentions" => ["no-platform-attestation"]}})}}
      end
    end

    assert {:ok, %{"result" => result}} =
             Session.get_trust_opinion(session(transport: transport), body)

    assert result["abstentions"] == ["no-platform-attestation"]
    refute Map.has_key?(result, "value")
  end

  test "issue_membership_invitation posts to invitations with idempotency header" do
    handle = "00112233445566778899aabbccddeeff"

    transport = fn {:post, url, headers, body} ->
      if String.ends_with?(url, "/api/v1/token") do
        {:ok, {200, [], @token_body}}
      else
        assert String.ends_with?(url, "/api/v1/memberships/#{handle}/invitations")
        assert {"idempotency-key", "invitation_key_0000000001"} in headers
        assert :json.decode(body) == %{"created_at_unix_seconds" => 1_700_000_000}

        {:ok,
         {200, [],
          :json.encode(%{
            "result" => %{
              "membership_handle" => handle,
              "invitation" => "inv_once_secret"
            }
          })}}
      end
    end

    assert {:ok,
            %{
              "result" => %{
                "membership_handle" => ^handle,
                "invitation" => "inv_once_secret"
              }
            }} =
             Session.issue_membership_invitation(session(transport: transport), handle,
               created_at_unix_seconds: 1_700_000_000,
               idempotency_key: "invitation_key_0000000001"
             )
  end

  test "membership coordinates are refused locally" do
    transport = fn _ -> flunk("invalid membership coordinates must not send a request") end
    session = session(transport: transport)

    assert {:error, %Error{reason: :invalid_membership_account_ref}} =
             Session.enrol_member(session, "member/other")

    assert {:error, %Error{reason: :invalid_membership_handle}} =
             Session.get_membership(session, "A" <> String.duplicate("0", 31))

    assert {:error, %Error{reason: :invalid_membership_handle}} =
             Session.issue_membership_invitation(session, "A" <> String.duplicate("0", 31))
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

  # --- review findings (2026-09-24) -------------------------------------------

  defp api_transport(get_fun) do
    fn
      {:post, url, _h, _b} = request ->
        if String.ends_with?(url, "/api/v1/token"),
          do: {:ok, {200, [], @token_body}},
          else: get_fun.(request)

      request ->
        get_fun.(request)
    end
  end

  defp test_pki do
    key = [key: {:namedCurve, :secp256r1}, digest: :sha256]
    san = {:Extension, {2, 5, 29, 17}, false, [dNSName: ~c"localhost"]}

    data =
      :public_key.pkix_test_data(%{
        server_chain: %{root: key, intermediates: [], peer: [{:extensions, [san]} | key]},
        client_chain: %{root: key, intermediates: [], peer: key}
      })

    {data.server_config, data.client_config[:cacerts]}
  end

  # One-connection TLS server answering every request with `response`.
  defp tls_server(server_config, response) do
    {:ok, listen} = :ssl.listen(0, server_config ++ [active: false, reuseaddr: true])
    {:ok, {_, port}} = :ssl.sockname(listen)

    spawn_link(fn ->
      with {:ok, socket} <- :ssl.transport_accept(listen, 10_000),
           {:ok, socket} <- :ssl.handshake(socket, 10_000),
           {:ok, _request} <- :ssl.recv(socket, 0, 10_000) do
        :ssl.send(socket, response)
        Process.sleep(500)
      end
    end)

    port
  end

  test "a 307 to http:// is not followed and the assertion never reaches it" do
    {:ok, trap} = :gen_tcp.listen(0, [:binary, active: false, reuseaddr: true])
    {:ok, trap_port} = :inet.port(trap)
    {server_config, cacerts} = test_pki()

    port =
      tls_server(
        server_config,
        "HTTP/1.1 307 Temporary Redirect\r\nlocation: http://127.0.0.1:#{trap_port}/steal\r\n" <>
          "content-length: 0\r\n\r\n"
      )

    {:ok, session} =
      Session.start_link(
        origin: "https://localhost:#{port}",
        credentials: credentials(),
        cacerts: cacerts
      )

    assert {:error, %Error{status: 307}} = Session.token(session)
    assert {:error, :timeout} = :gen_tcp.accept(trap, 500)
  end

  test "ssl_opts cannot accept an untrusted certificate through verify_fun" do
    accept_all = {fn _cert, _event, state -> {:valid, state} end, nil}

    assert {:error, %Error{reason: {:unsupported_ssl_opt, :verify_fun}}} =
             Client.new(
               origin: "https://x",
               credentials: credentials(),
               ssl_opts: [verify_fun: accept_all]
             )

    for key <- [:verify, :cacerts, :partial_chain, :customize_hostname_check] do
      assert {:error, %Error{reason: {:unsupported_ssl_opt, ^key}}} =
               Client.new(origin: "https://x", credentials: credentials(), ssl_opts: [{key, nil}])
    end

    # Transport level: a server whose CA is not pinned still fails even when
    # a verify_fun reaches the HTTP layer; the pinned CA succeeds.
    {server_config, trusted} = test_pki()
    {_other_config, untrusted} = test_pki()
    ok = "HTTP/1.1 200 OK\r\ncontent-length: 2\r\n\r\n{}"
    request = {:get, nil, [], nil}

    port = tls_server(server_config, ok)

    assert {:error, %Error{reason: {:transport, _}}} =
             RatahqConsumer.HTTP.request(
               put_elem(request, 1, "https://localhost:#{port}/"),
               cacerts: untrusted,
               ssl_opts: [verify_fun: accept_all]
             )

    port = tls_server(server_config, ok)

    assert {:ok, 200, _, "{}"} =
             RatahqConsumer.HTTP.request(put_elem(request, 1, "https://localhost:#{port}/"),
               cacerts: trusted
             )
  end

  test "a slow API request does not block other callers" do
    transport =
      api_transport(fn {:get, url, _h, _b} ->
        if String.contains?(url, "slow"), do: Process.sleep(2_000)
        {:ok, {200, [], ~s"{}"}}
      end)

    session = session(transport: transport)
    assert {:ok, _} = Session.token(session)
    slow = Task.async(fn -> Session.dispute_state(session, "slow") end)
    Process.sleep(100)

    {micros, result} = :timer.tc(fn -> Session.dispute_state(session, "fast") end)
    assert {:ok, _} = result
    assert micros < 1_000_000
    assert {:ok, _} = Task.await(slow)
  end

  test "concurrent callers share one mint, including a failed one" do
    mints = :counters.new(1, [])

    transport = fn {:post, _url, _h, _b} ->
      :counters.add(mints, 1, 1)
      Process.sleep(300)
      {:ok, {503, [], :json.encode(%{"code" => "dependency-unavailable"})}}
    end

    session = session(transport: transport)
    results = 1..5 |> Enum.map(fn _ -> Task.async(fn -> Session.token(session) end) end)

    for result <- Task.await_many(results) do
      assert {:error, %Error{status: 503, code: "dependency-unavailable"}} = result
    end

    assert :counters.get(mints, 1) == 1
  end

  test "a 401 drops the cached token and transparently retries once with a fresh mint" do
    mints = :counters.new(1, [])
    gets = :counters.new(1, [])

    transport = fn
      {:post, _url, _h, _b} ->
        :counters.add(mints, 1, 1)
        {:ok, {200, [], @token_body}}

      {:get, _url, _h, _b} ->
        :counters.add(gets, 1, 1)

        if :counters.get(gets, 1) == 1 do
          {:ok, {401, [], :json.encode(%{"code" => "invalid-token"})}}
        else
          {:ok, {200, [], :json.encode(%{"state" => "active"})}}
        end
    end

    session = session(transport: transport)
    assert {:ok, %{"state" => "active"}} = Session.dispute_state(session, "c")
    assert :counters.get(mints, 1) == 2
    assert :counters.get(gets, 1) == 2
  end

  test "retry-after headers are parsed onto Error.retry_after and history wrappers work" do
    transport = fn
      {:post, url, _h, body} ->
        cond do
          String.ends_with?(url, "/api/v1/token") ->
            {:ok, {200, [], @token_body}}

          String.ends_with?(url, "/api/v1/history") ->
            assert %{"limit" => 10} = :json.decode(body)

            {:ok,
             {503, [{"Retry-After", "7"}], :json.encode(%{"code" => "dependency-unavailable"})}}

          String.ends_with?(url, "/api/v1/history/detail") ->
            assert %{"event_id" => "ev-1"} = :json.decode(body)
            {:ok, {200, [], :json.encode(%{"event" => %{"event_id" => "ev-1"}})}}
        end
    end

    session = session(transport: transport)

    assert {:error, %Error{status: 503, code: "dependency-unavailable", retry_after: 7}} =
             Session.history(session, %{"limit" => 10})

    assert {:ok, %{"event" => %{"event_id" => "ev-1"}}} = Session.history_detail(session, "ev-1")
  end

  test "loopback http origins are permitted when paired with an https token audience" do
    assert {:ok, %Client{origin: "http://127.0.0.1:8791"}} =
             Client.new(
               origin: "http://127.0.0.1:8791",
               credentials: credentials(),
               token_audience: "https://ratahq.internal/api/v1/token"
             )
  end

  test "an https origin takes only its own token audience" do
    for {origin, audience} <- [
          {"https://a.example", "https://b.example/api/v1/token"},
          {"https://a.example", "https://a.example:8443/api/v1/token"}
        ] do
      assert {:error, %Error{reason: :invalid_token_audience}} =
               Client.new(origin: origin, credentials: credentials(), token_audience: audience)
    end

    assert {:ok, %Client{}} =
             Client.new(
               origin: "https://a.example",
               credentials: credentials(),
               token_audience: "https://a.example/api/v1/token"
             )
  end

  test "a problem keeps the service's detail, without control characters" do
    body =
      :json.encode(%{
        "title" => "Invalid request",
        "detail" => "limit must be\n\e[31m at most 200",
        "code" => "invalid-request"
      })

    error = Error.problem(400, body)
    assert error.detail == "limit must be[31m at most 200"
    assert Exception.message(error) == "Invalid request: limit must be[31m at most 200"

    assert %Error{detail: nil, message: "Conflict"} =
             Error.problem(409, :json.encode(%{"title" => "Conflict", "detail" => 7}))

    assert %Error{detail: nil, message: "HTTP 502"} = Error.problem(502, "<html>")
  end

  test "header values with CR or LF are refused before anything is sent" do
    sent = :counters.new(1, [])

    transport =
      api_transport(fn _request ->
        :counters.add(sent, 1, 1)
        {:ok, {200, [], ~s"{}"}}
      end)

    session = session(transport: transport)

    assert {:error, %Error{reason: {:invalid_header, "owner-presentation-grant-id"}}} =
             Session.submit_typed_claim(session, %{}, "g\r\nx-injected: 1", 1)

    assert {:error, %Error{reason: {:invalid_header, "idempotency-key"}}} =
             Session.submit_lifecycle_event(session, %{}, 1, idempotency_key: "k\nx")

    assert :counters.get(sent, 1) == 0
  end

  test "projection refuses options passed as bindings and out-of-range limits" do
    session = session()

    bindings = [
      owner_presentation_grant_id: "g",
      purpose: "living_record",
      recipient: "r",
      period_starts_at_unix_seconds: 1,
      period_ends_at_unix_seconds: 2
    ]

    assert {:error, %Error{reason: {:unknown_binding, "limit"}}} =
             Session.projection(session, "s", bindings ++ [limit: 23])

    for limit <- [0, 201, "50"] do
      assert {:error, %Error{reason: {:invalid_limit, ^limit}}} =
               Session.projection(session, "s", bindings, limit: limit)
    end
  end

  test "origins and audiences with a query, fragment, userinfo, or no host are refused" do
    audience = "https://x/api/v1/token"

    for origin <- [
          "https://x?a=b",
          "https://x#f",
          "https://u:p@x",
          "https://",
          "https://x?",
          "https://x ",
          "https://x\t",
          "https://x:443:80",
          "https://x:-1",
          "https://a\\\\b"
        ] do
      assert {:error, %Error{reason: :invalid_origin}} =
               Client.new(origin: origin, credentials: credentials(), token_audience: audience)
    end

    for bad <- [audience <> "?a=b", audience <> "#f", "https://u@x/api/v1/token", nil] do
      assert {:error, %Error{reason: :invalid_token_audience}} =
               Client.new(origin: "https://x", credentials: credentials(), token_audience: bad)
    end
  end

  # Keep-alive TLS server; `route` maps each request line to
  # `{delay_ms, body}`. Supporting reuse preserves the original regression:
  # transports with a shared connection pool can queue mints behind reads.
  defp tls_router(server_config, route) do
    {:ok, listen} = :ssl.listen(0, server_config ++ [:binary, active: false, reuseaddr: true])
    {:ok, {_, port}} = :ssl.sockname(listen)

    spawn_link(fn -> accept_loop(listen, route) end)
    port
  end

  defp accept_loop(listen, route) do
    {:ok, socket} = :ssl.transport_accept(listen)

    pid =
      spawn(fn ->
        receive do: (:go -> :ok)

        with {:ok, socket} <- :ssl.handshake(socket, 10_000), do: serve(socket, route)
      end)

    :ok = :ssl.controlling_process(socket, pid)
    send(pid, :go)
    accept_loop(listen, route)
  end

  defp serve(socket, route) do
    with {:ok, request} <- :ssl.recv(socket, 0, 30_000) do
      [line | _] = String.split(request, "\r\n")
      {delay, body} = route.(line)
      Process.sleep(delay)
      :ssl.send(socket, "HTTP/1.1 200 OK\r\ncontent-length: #{byte_size(body)}\r\n\r\n" <> body)
      serve(socket, route)
    end
  end

  test "slow API reads over real TLS neither serialize nor delay a token mint" do
    {server_config, cacerts} = test_pki()
    token = IO.iodata_to_binary(:json.encode(%{"access_token" => "rt1_x", "expires_at" => 0}))

    port =
      tls_router(server_config, fn line ->
        cond do
          String.starts_with?(line, "POST /api/v1/token") -> {0, token}
          String.contains?(line, "slow") -> {3_000, "{}"}
          true -> {0, "{}"}
        end
      end)

    {:ok, session} =
      Session.start_link(
        origin: "https://localhost:#{port}",
        credentials: credentials(),
        cacerts: cacerts
      )

    # Exercise repeated requests, then keep slow reads in flight.
    # expires_at 0 makes every checkout mint, so Session.token below mints
    # while the slow reads are in flight.
    warm = for i <- 1..3, do: Task.async(fn -> Session.dispute_state(session, "warm-#{i}") end)
    assert Enum.all?(Task.await_many(warm), &match?({:ok, _}, &1))

    started = System.monotonic_time(:millisecond)
    reads = for i <- 1..3, do: Task.async(fn -> Session.dispute_state(session, "slow-#{i}") end)
    Process.sleep(500)

    {micros, result} = :timer.tc(fn -> Session.token(session) end)
    assert {:ok, "rt1_x"} = result
    assert micros < 1_000_000

    assert Enum.all?(Task.await_many(reads, 15_000), &match?({:ok, _}, &1))
    assert System.monotonic_time(:millisecond) - started < 5_000
  end

  test "malformed paths and headers are typed errors, not crashes" do
    session = session()

    assert {:error, %Error{reason: :invalid_path}} =
             Session.request(session, :get, "/a" <> <<0xFF>>)

    assert {:error, %Error{reason: :invalid_header}} =
             Session.request(session, :get, "/a", [{"a", "b", "c"}])

    assert {:error, %Error{reason: {:invalid_header, "x"}}} =
             Session.request(session, :get, "/a", [{"x", <<0xFF>>}])

    assert {:error, %Error{reason: {:invalid_after_claim_id, ""}}} =
             Session.projection(
               session,
               "s",
               [
                 owner_presentation_grant_id: "g",
                 purpose: "living_record",
                 recipient: "r",
                 period_starts_at_unix_seconds: 1,
                 period_ends_at_unix_seconds: 2
               ],
               after_claim_id: ""
             )
  end

  test "request paths that could leave the origin are refused" do
    sent = :counters.new(1, [])

    transport =
      api_transport(fn _request ->
        :counters.add(sent, 1, 1)
        {:ok, {200, [], ~s"{}"}}
      end)

    session = session(transport: transport)

    for path <- ["@evil.example/x", ":8443/api/v1/x", "api/v1/x", "/api/v1/x y", "/a\r\nb: c"] do
      assert {:error, %Error{reason: :invalid_path}} = Session.request(session, :get, path)
    end

    assert :counters.get(sent, 1) == 0
    assert {:ok, _} = Session.request(session, :get, "/api/v1/management/operations/op-1")
  end

  test "a missing credential file is a typed error" do
    assert {:error, %Error{reason: {:credential_file, :enoent}}} =
             Credentials.load(Path.join(System.tmp_dir!(), "no-such-credential.json"))
  end

  # --- contextual passports, public registration status, canonical sources ---

  defp bearer do
    "Bearer " <> :json.decode(IO.iodata_to_binary(@token_body))["access_token"]
  end

  defp challenge_body do
    %{
      "application_id" => "app-1",
      "key_id" => "key-1",
      "verifying_key" => Credentials.verifying_key(credentials())
    }
  end

  defp check_body, do: %{"challenge_id" => "ch_test", "proof" => "header.claims.signature"}

  defp direct_client(transport) do
    {:ok, client} =
      Client.new(
        origin: "https://ratahq.internal",
        credentials: credentials(),
        transport: transport,
        now: fn -> 1_000_000 end
      )

    client
  end

  # Counts every dispatch (counter 1) and token exchanges (counter 2). Token
  # requests run in the mint helper and are answered here; every other request
  # is reported to the test process and answered by `respond`.
  defp spy_transport(respond) do
    test = self()
    calls = :counters.new(2, [])

    transport = fn {_method, url, _headers, _body} = request ->
      :counters.add(calls, 1, 1)

      if String.ends_with?(url, "/api/v1/token") do
        :counters.add(calls, 2, 1)
        {:ok, {200, [], @token_body}}
      else
        send(test, {:wire, request})
        respond.(request)
      end
    end

    {transport, calls}
  end

  defp status_response(
         {:post, "https://ratahq.internal/api/v1/registration-status/challenge", _, _}
       ),
       do: {:ok, {200, [], ~s({"challenge_id":"ch_test"})}}

  defp status_response({:post, "https://ratahq.internal/api/v1/registration-status", _, _}),
    do: {:ok, {200, [], ~s({"status":"pending"})}}

  defp assert_public_wire(path, body) do
    url = "https://ratahq.internal" <> path
    assert_received {:wire, {:post, ^url, headers, sent}}
    refute Enum.any?(headers, fn {name, _} -> String.downcase(name) == "authorization" end)
    assert {"content-type", "application/json"} in headers
    assert :json.decode(sent) == body
  end

  test "contextual passport wrappers post the exact body with the workload bearer" do
    {transport, calls} =
      spy_transport(fn
        {:post, "https://ratahq.internal/api/v1/passport/reliability-derivation", _, _} ->
          {:ok, {200, [], ~s({"kind":"reliability"})}}

        {:post, "https://ratahq.internal/api/v1/passport/room-moderation-projection", _, _} ->
          {:ok, {200, [], ~s({"kind":"room-moderation"})}}
      end)

    session = session(transport: transport)
    reliability = %{"key" => %{}, "declarations" => [], "mapping_hops" => []}
    room = %{"room_id" => "room-1", "grouping" => %{}, "input" => %{}}

    assert {:ok, %{"kind" => "reliability"}} = Session.derive_reliability(session, reliability)
    assert {:ok, %{"kind" => "room-moderation"}} = Session.project_room_moderation(session, room)

    for {path, body} <- [
          {"reliability-derivation", reliability},
          {"room-moderation-projection", room}
        ] do
      url = "https://ratahq.internal/api/v1/passport/" <> path
      assert_received {:wire, {:post, ^url, headers, sent}}

      assert [bearer()] ==
               for({name, value} <- headers, String.downcase(name) == "authorization", do: value)

      assert {"content-type", "application/json"} in headers
      assert :json.decode(sent) == body
    end

    assert :counters.get(calls, 2) == 1
    assert :counters.get(calls, 1) == 3
  end

  test "public registration-status wrappers never authenticate, whatever the receiver" do
    {transport, calls} = spy_transport(&status_response/1)
    session = session(transport: transport)
    client = direct_client(transport)
    key = challenge_body()["verifying_key"]
    atom_challenge = %{application_id: "app-1", key_id: "key-1", verifying_key: key}
    atom_check = %{challenge_id: "ch_test", proof: "header.claims.signature"}
    mixed_challenge = %{:application_id => "app-1", "key_id" => "key-1", :verifying_key => key}
    mixed_check = %{"challenge_id" => "ch_test", :proof => "header.claims.signature"}

    run = fn receiver, challenge, check ->
      assert {:ok, %{"challenge_id" => "ch_test"}} =
               Session.issue_status_challenge(receiver, challenge)

      assert {:ok, %{"status" => "pending"}} = Session.check_registration_status(receiver, check)
      assert_public_wire("/api/v1/registration-status/challenge", challenge_body())
      assert_public_wire("/api/v1/registration-status", check_body())
    end

    run.(session, challenge_body(), check_body())
    run.(client, atom_challenge, atom_check)
    run.(client, mixed_challenge, mixed_check)
    assert :counters.get(calls, 2) == 0

    assert {:ok, _token} = Session.token(session)
    assert :counters.get(calls, 2) == 1
    run.(session, atom_challenge, atom_check)
    run.(session, mixed_challenge, mixed_check)
    assert :counters.get(calls, 2) == 1
  end

  test "public wrappers accept a registered session name" do
    {transport, calls} = spy_transport(&status_response/1)
    session = session(transport: transport)
    name = {__MODULE__, make_ref()}
    :yes = :global.register_name(name, session)
    on_exit(fn -> :global.unregister_name(name) end)

    assert {:ok, %{"status" => "pending"}} =
             Session.check_registration_status({:global, name}, check_body())

    assert_public_wire("/api/v1/registration-status", check_body())
    assert :counters.get(calls, 2) == 0
  end

  test "public wrapper failures stay typed and never trigger a workload retry" do
    unauthorized = {:ok, {401, [], ~s({"code":"invalid-token","title":"unauthorized"})}}

    capacity =
      {:ok,
       {429, [{"retry-after", "7"}],
        ~s({"code":"registration-status-capacity-exhausted","title":"busy"})}}

    for {response, expected} <- [
          {unauthorized, &match?(%Error{status: 401, code: "invalid-token"}, &1)},
          {capacity,
           &match?(
             %Error{
               status: 429,
               retry_after: 7,
               code: "registration-status-capacity-exhausted"
             },
             &1
           )},
          {{:error, :closed}, &match?(%Error{reason: {:transport, :closed}}, &1)}
        ],
        kind <- [:fresh_session, :cached_session, :client],
        call <- [
          &Session.issue_status_challenge(&1, challenge_body()),
          &Session.check_registration_status(&1, check_body())
        ] do
      {transport, calls} = spy_transport(fn _request -> response end)

      receiver =
        case kind do
          :client ->
            direct_client(transport)

          :fresh_session ->
            session(transport: transport)

          :cached_session ->
            session = session(transport: transport)
            {:ok, _token} = Session.token(session)
            session
        end

      tokens = if kind == :cached_session, do: 1, else: 0
      assert {:error, error} = call.(receiver)
      assert expected.(error), "unexpected #{inspect(error)} for #{kind}"
      assert :counters.get(calls, 2) == tokens
      assert :counters.get(calls, 1) == tokens + 1
    end
  end

  test "malformed challenge bodies are refused before any dispatch" do
    {transport, calls} = spy_transport(&status_response/1)
    receivers = [session(transport: transport), direct_client(transport)]
    valid = challenge_body()
    key = valid["verifying_key"]

    bad_ids = [
      "",
      "-bad",
      "bad-",
      ".bad",
      "bad_",
      "bad source!",
      "é",
      <<255>>,
      String.duplicate("a", 129)
    ]

    bad_keys = [
      binary_part(key, 0, 42),
      key <> "A",
      Base.url_encode64(@seed),
      "+" <> binary_part(key, 1, 42),
      "/" <> binary_part(key, 1, 42),
      String.duplicate("A", 42) <> "B"
    ]

    fields = Map.keys(valid)

    bodies =
      Enum.map(fields, &Map.delete(valid, &1)) ++
        for(field <- fields, value <- [nil, 1, :atom, ["x"]], do: Map.put(valid, field, value)) ++
        [
          Map.put(valid, "extra", "x"),
          Map.put(valid, :extra, "x"),
          Map.put(valid, {:application_id}, "app-1"),
          Map.put(valid, :application_id, "app-1"),
          Map.put(valid, :verifying_key, key)
        ] ++
        for(field <- ["application_id", "key_id"], id <- bad_ids, do: Map.put(valid, field, id)) ++
        for(bad <- bad_keys, do: Map.put(valid, "verifying_key", bad))

    for receiver <- receivers, body <- bodies do
      assert {:error, %Error{reason: :invalid_registration_status_request}} =
               Session.issue_status_challenge(receiver, body),
             "accepted #{inspect(body)}"
    end

    assert :counters.get(calls, 1) == 0

    accepted =
      for id <- ["a", String.duplicate("a", 128), "a..b", "A-_.9"],
          vk <- [key, String.duplicate("A", 43), "_" <> String.duplicate("w", 41) <> "8"] do
        %{valid | "application_id" => id, "key_id" => id, "verifying_key" => vk}
      end

    for receiver <- receivers, body <- accepted do
      assert {:ok, _} = Session.issue_status_challenge(receiver, body)
      assert_public_wire("/api/v1/registration-status/challenge", body)
    end

    assert :counters.get(calls, 1) == 2 * length(accepted)
  end

  test "status-check bodies are bounded and refused before any dispatch" do
    {transport, calls} = spy_transport(&status_response/1)
    receivers = [session(transport: transport), direct_client(transport)]
    valid = check_body()

    controls = [<<0>>, "\n", <<127>>, "\u0085"]

    bodies =
      [
        Map.delete(valid, "challenge_id"),
        Map.delete(valid, "proof"),
        Map.put(valid, "extra", "x"),
        Map.put(valid, :extra, "x"),
        Map.put(valid, :proof, "a.b.c"),
        Map.put(valid, :challenge_id, "ch_test"),
        Map.put(valid, "challenge_id", 7),
        Map.put(valid, "challenge_id", nil),
        Map.put(valid, "proof", nil),
        Map.put(valid, "proof", :"a.b.c")
      ] ++
        for(
          id <-
            ["", String.duplicate("a", 257), String.duplicate("é", 129), <<255>>] ++
              Enum.map(controls, &("ch" <> &1)),
          do: Map.put(valid, "challenge_id", id)
        ) ++
        for(
          proof <-
            [
              "",
              String.duplicate("a", 16_381) <> ".b.c",
              "no-dots",
              "one.dot",
              "a.b.c.d",
              <<255, ".b.c">>
            ] ++ Enum.map(controls, &("a" <> &1 <> ".b.c")),
          do: Map.put(valid, "proof", proof)
        )

    for receiver <- receivers, body <- bodies do
      assert {:error, %Error{reason: :invalid_registration_status_request}} =
               Session.check_registration_status(receiver, body),
             "accepted #{inspect(body)}"
    end

    assert :counters.get(calls, 1) == 0

    accepted = [
      %{valid | "challenge_id" => String.duplicate("a", 256)},
      %{valid | "challenge_id" => String.duplicate("é", 128)},
      %{valid | "proof" => String.duplicate("a", 16_380) <> ".b.c"},
      %{valid | "proof" => ".."}
    ]

    for receiver <- receivers, body <- accepted do
      assert {:ok, %{"status" => "pending"}} = Session.check_registration_status(receiver, body)
      assert_public_wire("/api/v1/registration-status", body)
    end

    assert :counters.get(calls, 1) == 2 * length(accepted)
  end

  test "projection sources must be canonical application ids" do
    bindings = [
      owner_presentation_grant_id: "grant-1",
      purpose: "living_record",
      recipient: "example://room",
      period_starts_at_unix_seconds: 10,
      period_ends_at_unix_seconds: 20
    ]

    {transport, _calls} =
      spy_transport(fn {:get, _url, _h, _b} -> {:ok, {200, [], ~s({"signals":[]})}} end)

    session = session(transport: transport)

    sent_query = fn ->
      assert_received {:wire, {:get, url, _headers, _body}}
      URI.decode_query(URI.parse(url).query)
    end

    for sources <- [
          ["a"],
          [String.duplicate("a", 128)],
          ["a..b", "c--d__e"],
          Enum.map(1..8, &"app-#{&1}")
        ] do
      assert {:ok, _page} = Session.projection(session, "subj", bindings, sources: sources)
      assert sent_query.()["sources"] == Enum.join(sources, ",")
    end

    assert {:ok, _page} =
             Session.projection(session, "subj", bindings, sources: ["app-1", "app.two_3"])

    assert sent_query.()["sources"] == "app-1,app.two_3"

    for sources <- [nil, []] do
      assert {:ok, _page} = Session.projection(session, "subj", bindings, sources: sources)
      refute Map.has_key?(sent_query.(), "sources")
    end

    {transport, calls} = spy_transport(fn request -> flunk("dispatched #{inspect(request)}") end)
    fresh = session(transport: transport)

    for sources <- [
          ["-bad"],
          ["bad source!"],
          [String.duplicate("a", 129)],
          ["bad-"],
          ["bad."],
          ["é"],
          [<<255>>],
          [""],
          ["a,b"],
          [:app],
          [1],
          "app-1",
          Enum.map(1..9, &"app-#{&1}")
        ] do
      assert {:error, %Error{reason: {:invalid_sources, ^sources}}} =
               Session.projection(fresh, "subj", bindings, sources: sources)
    end

    assert :counters.get(calls, 1) == 0
  end

  test "projection decodes next_cursor null as nil and omits after_claim_id on the next page" do
    page = ~s({"signals":[],"counts_by_type":{},"next_cursor":null})

    transport =
      api_transport(fn {:get, url, _h, _b} ->
        send(self(), {:wire, URI.parse(url).query})
        {:ok, {200, [], page}}
      end)

    session = session(transport: transport)

    bindings = [
      owner_presentation_grant_id: "grant-1",
      purpose: "living_record",
      recipient: "example://room",
      period_starts_at_unix_seconds: 10,
      period_ends_at_unix_seconds: 20
    ]

    assert {:ok, %{"next_cursor" => nil} = page1} = Session.projection(session, "subj", bindings)

    assert {:ok, %{"next_cursor" => nil}} =
             Session.projection(session, "subj", bindings, after_claim_id: page1["next_cursor"])

    assert_received {:wire, first_query}
    assert_received {:wire, second_query}
    refute URI.decode_query(first_query) |> Map.has_key?("after_claim_id")
    refute URI.decode_query(second_query) |> Map.has_key?("after_claim_id")
  end

  test "history_detail decodes nested JSON nulls as nil" do
    transport = fn
      {:post, url, _h, _b} ->
        if String.ends_with?(url, "/api/v1/token"),
          do: {:ok, {200, [], @token_body}},
          else: {:ok, {200, [], ~s({"event":{"operation_id":null}})}}
    end

    session = session(transport: transport)

    assert {:ok, %{"event" => %{"operation_id" => nil}}} =
             Session.history_detail(session, "ev-1")
  end

  test "successful responses that are not exactly one JSON object are refused" do
    for body <- ["null", "{", ~s({"a":1} true)] do
      transport = api_transport(fn _request -> {:ok, {200, [], body}} end)
      session = session(transport: transport)

      assert {:error, %Error{reason: :invalid_response_body}} =
               Session.request(session, :get, "/api/v1/x")
    end

    transport = api_transport(fn _request -> {:ok, {200, [], ~s({"a":1} \n\t)}} end)
    session = session(transport: transport)
    assert {:ok, %{"a" => 1}} = Session.request(session, :get, "/api/v1/x")
  end

  test "problem responses decode JSON nulls to nil fields" do
    body =
      ~s({"title":null,"detail":"refused","code":null,"request_id":null,"retry_after":null})

    transport = api_transport(fn _request -> {:ok, {422, [], body}} end)
    session = session(transport: transport)

    assert {:error,
            %Error{
              message: "refused",
              status: 422,
              code: nil,
              request_id: nil,
              retry_after: nil
            }} = Session.request(session, :get, "/api/v1/x")
  end
end
