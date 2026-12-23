defmodule RatahqConsumer.EvidenceTest do
  use ExUnit.Case, async: true

  alias RatahqConsumer.{Credentials, Error, Evidence, Session}

  @contract Path.expand("../../../api/production-consumer-v1", __DIR__)
  @token_body :json.encode(%{
                "access_token" => "rt1_#{String.duplicate("cd", 32)}",
                "token_type" => "Bearer",
                "expires_at" => 1_000_100,
                "scope" => ["trust-submit"]
              })

  # The illustrative client key the contract fixtures are signed with: seed <<12>> x 32.
  defp fixture_credentials do
    {:ok, credentials} =
      Credentials.new("application-example", "key-example", :binary.copy(<<12>>, 32))

    credentials
  end

  defp decode(binary), do: :json.decode(binary, :ok, %{null: nil}) |> elem(0)
  defp fixture(path), do: path |> File.read!() |> decode()
  defp fixture_named(relative), do: fixture(Path.join(@contract, relative))

  # Document-order JSON, independent of the SDK's encoder: objects decode to
  # `{:ordered, [{key, value}]}`.
  defp ordered(binary) do
    {value, :ok, ""} =
      :json.decode(binary, :ok, %{
        null: nil,
        object_finish: fn acc, old -> {{:ordered, :lists.reverse(acc)}, old} end
      })

    value
  end

  defp member({:ordered, members}, name) do
    {^name, value} = List.keyfind(members, name, 0)
    value
  end

  defp has?({:ordered, members}, name), do: List.keymember?(members, name, 0)
  defp has?(_value, _name), do: false
  defp names({:ordered, members}), do: Enum.map(members, &elem(&1, 0))

  defp compact({:ordered, members}),
    do:
      :json.encode_key_value_list(
        Enum.map(members, fn {k, v} -> {k, {:raw, compact(v)}} end),
        &raw/2
      )

  defp compact(list) when is_list(list),
    do: :json.encode(Enum.map(list, &{:raw, compact(&1)}), &raw/2)

  defp compact(nil), do: "null"

  # OTP's encoder writes the unnamed control characters as `\u00XX` with uppercase hex; the
  # contract's canonical bytes use lowercase, so only those characters are written here.
  defp compact(value) when is_binary(value) do
    [?", for(<<char::utf8 <- value>>, do: compact_char(char)), ?"]
  end

  defp compact(value), do: :json.encode(value)

  defp compact_char(char) when char < 0x20 and char not in [?\b, ?\t, ?\n, ?\f, ?\r],
    do: "\\u00" <> String.downcase(Base.encode16(<<char>>))

  defp compact_char(char) do
    encoded = IO.iodata_to_binary(:json.encode(<<char::utf8>>))
    binary_part(encoded, 1, byte_size(encoded) - 2)
  end

  defp raw({:raw, iodata}, _encoder), do: iodata
  defp raw(value, encoder), do: :json.encode_value(value, encoder)

  defp request_files(prefix) do
    Path.wildcard(Path.join(@contract, "fixtures/{positive,boundary}/#{prefix}*.json"))
  end

  defp unsigned_record(signed) do
    %{
      "kind" => signed["record"]["kind"],
      "content" => signed["record"]["wire"]["content"],
      "provenance" => signed["provenance"],
      "authority" => signed["authority"],
      "protected_references" => signed["protected_references"],
      "retention" => signed["retention"]
    }
  end

  defp unsigned_transition(signed) do
    %{"content" => signed["transition"]["content"], "provenance" => signed["provenance"]}
  end

  defp digest(bytes), do: "sha256:" <> Base.encode16(:crypto.hash(:sha256, bytes), case: :lower)

  defp verify!(bytes, signature_hex) do
    signature = Base.decode16!(signature_hex, case: :lower)

    assert :crypto.verify(:eddsa, :none, bytes, signature, [
             fixture_credentials().public_key,
             :ed25519
           ])
  end

  # --- contract conformance --------------------------------------------------

  test "every positive evidence request fixture is reproduced byte for byte" do
    credentials = fixture_credentials()
    records = request_files("evidence-record-request")
    assert length(records) >= 8

    kinds =
      for path <- records do
        signed = fixture(path)
        content = signed["record"]["wire"]["content"]
        kind = signed["record"]["kind"]
        expected = path |> File.read!() |> ordered() |> member("record") |> member("wire")
        expected = expected |> member("content") |> compact() |> IO.iodata_to_binary()

        assert {:ok, bytes} = Evidence.canonical_record_content(kind, content)
        assert bytes == expected, path
        assert digest(bytes) == signed["record"]["wire"]["content_digest"]
        verify!(bytes, signed["signature_hex"])

        assert {:ok, %{body: body, idempotency_key: key}} =
                 Evidence.sign_record(credentials, unsigned_record(signed))

        assert decode(body) == signed, path
        assert key == content["envelope"]["idempotency_key"]
        assert String.contains?(body, ~s("content":) <> bytes)
        kind
      end

    assert kinds |> Enum.uniq() |> length() == 7

    transitions = request_files("evidence-transition-request")
    assert length(transitions) >= 2

    for path <- transitions do
      signed = fixture(path)
      expected = path |> File.read!() |> ordered() |> member("transition") |> member("content")
      expected = expected |> compact() |> IO.iodata_to_binary()

      assert {:ok, bytes} = Evidence.canonical_transition_content(signed["transition"]["content"])
      assert bytes == expected, path
      assert digest(bytes) == signed["transition"]["content_digest"]
      verify!(bytes, signed["signature_hex"])

      assert {:ok, %{body: body, idempotency_key: key}} =
               Evidence.sign_transition(credentials, unsigned_transition(signed))

      assert decode(body) == signed, path
      assert key == signed["transition"]["content"]["idempotency_key"]
    end
  end

  defp schema(name), do: Path.join([@contract, "schemas", name]) |> File.read!() |> ordered()

  defp assert_members(schema_object, members, at) do
    assert names(member(schema_object, "properties")) == Enum.map(members, &elem(&1, 0)), at
    required = member(schema_object, "required")

    for {name, _shape, presence} <- members do
      assert presence == if(name in required, do: :required, else: :optional), "#{at}.#{name}"
    end
  end

  defp assert_ref(declared, definition, at) do
    assert String.ends_with?(member(declared, "$ref"), "evidence-common#/$defs/#{definition}"),
           at
  end

  test "member tables follow the contract schemas" do
    tables = Evidence.__tables__()
    defs = schema("evidence-common.schema.json") |> member("$defs")

    assert member(member(defs, "recordKind"), "enum") == Enum.map(tables.records, &elem(&1, 0))
    assert_members(member(defs, "envelope"), tables.envelope, "envelope")
    assert_members(member(defs, "contextRef"), tables.context_ref, "contextRef")
    assert_members(member(defs, "recordRef"), tables.record_ref, "recordRef")

    contexts = defs |> member("envelope") |> member("properties") |> member("contexts")
    assert_ref(member(contexts, "items"), "contextRef", "envelope.contexts")

    files = %{
      "event" => "evidence-typed-interaction-event.schema.json",
      "assessment" => "evidence-assessment.schema.json",
      "outcome" => "evidence-outcome.schema.json",
      "resolution" => "evidence-resolution.schema.json",
      "boundary-action" => "evidence-boundary-action.schema.json",
      "safety-report" => "evidence-safety-report.schema.json",
      "portable-claim" => "evidence-portable-claim.schema.json"
    }

    {transition_version, transition_members} = tables.transition

    wires =
      for({kind, version, members} <- tables.records, do: {files[kind], version, members}) ++
        [{"evidence-lifecycle-transition.schema.json", transition_version, transition_members}]

    for {file, version, members} <- wires do
      properties = schema(file) |> member("properties")
      assert properties |> member("schema_version") |> member("const") == version, file
      assert_members(member(properties, "content"), members, file)
      declared_content = properties |> member("content") |> member("properties")

      for {name, shape, _presence} <- members do
        declared = member(declared_content, name)
        at = "#{file}: #{name}"

        case {shape, name} do
          {:scalar, _} ->
            refute has?(declared, "properties") or has?(declared, "items"), at

          {{:object, _}, "envelope"} ->
            assert_ref(declared, "envelope", at)

          {{:object, _}, "target"} ->
            assert_ref(declared, "recordRef", at)

          {{:object, successor}, "successor"} ->
            [choice | _] = member(declared, "oneOf")
            assert_members(choice, successor, at)
            assert_ref(choice |> member("properties") |> member("record"), "recordRef", at)

          {{:list, items}, _} ->
            assert_members(member(declared, "items"), items, at)
        end
      end
    end
  end

  test "set order, absent optionals, and member spelling do not change the signed bytes" do
    content =
      fixture_named("fixtures/boundary/evidence-record-request-four-contexts.json")["record"][
        "wire"
      ]["content"]

    {:ok, bytes} = Evidence.canonical_record_content("assessment", content)

    shuffled =
      update_in(content, ["envelope", "contexts"], fn [a, b, c, d] -> [c, a, d, b] end)

    assert {:ok, ^bytes} = Evidence.canonical_record_content("assessment", shuffled)

    atom_keys = Map.new(content, fn {key, value} -> {String.to_atom(key), value} end)
    assert {:ok, ^bytes} = Evidence.canonical_record_content("assessment", atom_keys)

    duplicated = update_in(content, ["envelope", "contexts"], fn [a | _] = all -> all ++ [a] end)

    assert {:error, %Error{reason: {:invalid_evidence, message}}} =
             Evidence.canonical_record_content("assessment", duplicated)

    assert message =~ "content.envelope.contexts"

    mistyped =
      put_in(content, ["envelope", "contexts"], [
        %{"context_id" => "c", "vocabulary_pack_id" => "p", "vocabulary_pack_version" => 1},
        %{"context_id" => "c", "vocabulary_pack_id" => "p", "vocabulary_pack_version" => "1"}
      ])

    assert {:ok, _} = Evidence.canonical_record_content("assessment", mistyped)

    versions =
      put_in(content, ["envelope", "contexts"], [
        %{"context_id" => "c", "vocabulary_pack_id" => "p", "vocabulary_pack_version" => 10},
        %{"context_id" => "c", "vocabulary_pack_id" => "p", "vocabulary_pack_version" => 9}
      ])

    {:ok, text} = Evidence.canonical_record_content("assessment", versions)

    assert :binary.match(text, ~s("vocabulary_pack_version":9)) <
             :binary.match(text, ~s("vocabulary_pack_version":10))

    withdrawal = fixture_named("fixtures/positive/evidence-transition-request.json")
    full = withdrawal["transition"]["content"]
    {:ok, expected} = Evidence.canonical_transition_content(full)
    omitted = Map.drop(full, ["justification", "successor"])
    assert {:ok, ^expected} = Evidence.canonical_transition_content(omitted)
  end

  # The same expected bytes as the Rust client's escaping pin: only `"`, `\`,
  # and U+0000..U+001F are escaped, as the service's serializer writes them.
  test "strings are escaped exactly as the service serializes them" do
    content =
      fixture_named("fixtures/positive/evidence-record-request.json")["record"]["wire"]["content"]

    value = "a\"b\\c\n\t\b\f\r" <> <<1, 0x1F, 0x7F>> <> "/é" <> <<0x2028::utf8>>

    {:ok, bytes} =
      Evidence.canonical_record_content("assessment", %{content | "upstream_fact" => value})

    assert String.ends_with?(
             bytes,
             ~S("upstream_fact":"a\"b\\c\n\t\b\f\r\u0001\u001f) <>
               <<0x7F>> <> "/é" <> <<0x2028::utf8>> <> ~S("})
           )
  end

  test "signatures are lowercase hex under the credential key" do
    signature = Evidence.sign(fixture_credentials(), "{}")
    assert signature =~ ~r/\A[0-9a-f]{128}\z/
    verify!("{}", signature)
  end

  # --- session ---------------------------------------------------------------

  defp session(api) do
    transport = fn {method, url, headers, body} = request ->
      if method == :post and String.ends_with?(url, "/api/v1/token"),
        do: {:ok, {200, [], @token_body}},
        else: api.(request) || flunk("unexpected #{method} #{url} #{inspect(headers)} #{body}")
    end

    {:ok, session} =
      Session.start_link(
        origin: "https://ratahq.internal",
        credentials: fixture_credentials(),
        transport: transport,
        now: fn -> 1_000_000 end
      )

    session
  end

  test "the platform handle derivation equals the published fixture" do
    %{"result" => result} = fixture_named("fixtures/positive/platform-handle-response.json")

    assert Evidence.platform_handle(result["tenant_id"], result["application_id"]) ==
             result["platform_handle"]

    assert Evidence.platform_handle("tenant-a", "application-b") ==
             "fb303ffbafb3388a8e8764962bccf4d6"

    refute Evidence.platform_handle("ab", "c") == Evidence.platform_handle("a", "bc")
  end

  test "the platform handle signs as a record's and a transition's actor like any handle" do
    signed = fixture_named("fixtures/positive/evidence-record-request.json")
    envelope = signed["record"]["wire"]["content"]["envelope"]
    platform = Evidence.platform_handle(envelope["tenant_id"], envelope["application_id"])
    unsigned = put_in(unsigned_record(signed), ["content", "envelope", "actor_handle"], platform)

    assert {:ok, %{body: body}} = Evidence.sign_record(fixture_credentials(), unsigned)
    assert decode(body)["record"]["wire"]["content"]["envelope"]["actor_handle"] == platform

    transition = fixture_named("fixtures/positive/evidence-transition-request.json")
    unsigned = put_in(unsigned_transition(transition), ["content", "actor_handle"], platform)
    assert {:ok, %{body: body}} = Evidence.sign_transition(fixture_credentials(), unsigned)
    assert decode(body)["transition"]["content"]["actor_handle"] == platform
  end

  test "platform_handle reads the evidence surface with the bearer" do
    response = File.read!(Path.join(@contract, "fixtures/positive/platform-handle-response.json"))

    session =
      session(fn {:get, url, headers, _body} ->
        assert url == "https://ratahq.internal/api/v1/evidence/platform-handle"
        assert {_, "Bearer rt1_" <> _} = List.keyfind(headers, "authorization", 0)
        refute List.keyfind(headers, "idempotency-key", 0)
        {:ok, {200, [], response}}
      end)

    assert {:ok, result} = Session.platform_handle(session)
    assert result == decode(response)
  end

  test "access reads when the access of the caller ends" do
    response = File.read!(Path.join(@contract, "fixtures/positive/access-response-due.json"))

    session =
      session(fn {:get, url, headers, _body} ->
        assert url == "https://ratahq.internal/api/v1/access"
        assert {_, "Bearer rt1_" <> _} = List.keyfind(headers, "authorization", 0)
        refute List.keyfind(headers, "idempotency-key", 0)
        {:ok, {200, [], response}}
      end)

    assert {:ok, result} = Session.access(session)
    assert result == decode(response)
  end

  test "submit_evidence_record posts the signed fixture with the content's key" do
    signed = fixture_named("fixtures/positive/evidence-record-request.json")
    receipt = File.read!(Path.join(@contract, "fixtures/positive/evidence-record-response.json"))

    session =
      session(fn {:post, url, headers, body} ->
        assert url == "https://ratahq.internal/api/v1/evidence/records"
        assert {_, "Kq3yN0b2fGx7TzA1pLw9cE"} = List.keyfind(headers, "idempotency-key", 0)
        assert {_, "Bearer rt1_" <> _} = List.keyfind(headers, "authorization", 0)
        refute List.keyfind(headers, "expected-participation-epoch", 0)
        refute List.keyfind(headers, "owner-presentation-grant-id", 0)
        assert decode(body) == signed
        {:ok, {200, [], receipt}}
      end)

    assert {:ok, result} = Session.submit_evidence_record(session, unsigned_record(signed))
    assert result == decode(receipt)
  end

  test "a 401 on a transition retries once with the same signed body and key" do
    signed = fixture_named("fixtures/positive/evidence-transition-request.json")

    receipt =
      File.read!(Path.join(@contract, "fixtures/positive/evidence-transition-response.json"))

    seen = :ets.new(:seen, [:public, :duplicate_bag])

    session =
      session(fn {:post, url, headers, body} ->
        assert String.ends_with?(url, "/api/v1/evidence/transitions")
        {_, key} = List.keyfind(headers, "idempotency-key", 0)
        :ets.insert(seen, {:delivery, key, body})

        if length(:ets.lookup(seen, :delivery)) == 1,
          do: {:ok, {401, [], :json.encode(%{"code" => "invalid-token"})}},
          else: {:ok, {200, [], receipt}}
      end)

    assert {:ok, result} =
             Session.submit_evidence_transition(session, unsigned_transition(signed))

    assert result == decode(receipt)
    [{_, key, body}, {_, key, body}] = :ets.lookup(seen, :delivery)
    assert key == "Wd9XyZ1aB3cD5eF7gH9iJ1"
    assert decode(body) == signed
  end

  test "evidence problems come back typed, without a retry" do
    signed = fixture_named("fixtures/positive/evidence-record-request.json")

    for {code, status} <- [
          {"malformed-request", 400},
          {"evidence-scope-refused", 403},
          {"evidence-record-not-found", 404},
          {"idempotency-conflict", 409},
          {"evidence-record-conflict", 409},
          {"evidence-transition-forbidden", 409},
          {"membership-not-admitted", 422},
          {"evidence-record-invalid", 422},
          {"evidence-signature-refused", 422},
          {"evidence-unavailable", 503}
        ] do
      calls = :counters.new(1, [])

      session =
        session(fn {:post, _url, _headers, _body} ->
          :counters.add(calls, 1, 1)
          {:ok, {status, [{"retry-after", "7"}], :json.encode(%{"code" => code})}}
        end)

      assert {:error, %Error{status: ^status, code: ^code, retry_after: 7}} =
               Session.submit_evidence_record(session, unsigned_record(signed))

      assert :counters.get(calls, 1) == 1, code
    end
  end

  test "invalid evidence input is refused before anything is sent and names the input" do
    signed = fixture_named("fixtures/positive/evidence-record-request.json")
    unsigned = unsigned_record(signed)
    session = session(fn request -> flunk("dispatched #{inspect(request)}") end)

    cases = [
      {%{unsigned | "kind" => "reputation-score"}, "`kind`"},
      {put_in(unsigned, ["content", "score"], 5), "`content.score`"},
      {update_in(unsigned, ["content"], &Map.delete(&1, "upstream_fact")),
       "`content.upstream_fact`"},
      {put_in(unsigned, ["content", "envelope", "key_epoch"], -1),
       "`content.envelope.key_epoch`"},
      {put_in(unsigned, ["content", "envelope", "occurred_at"], 1.5),
       "`content.envelope.occurred_at`"},
      {put_in(unsigned, ["content", "envelope", "idempotency_key"], "short"),
       "`content.envelope.idempotency_key`"},
      {put_in(unsigned, ["content", "envelope", "actor_handle"], nil),
       "`content.envelope.actor_handle`"},
      {Map.delete(unsigned, "retention"), "`retention`"},
      {Map.put(unsigned, :kind, "assessment"), "`kind`"}
    ]

    for {input, member} <- cases do
      assert {:error, %Error{reason: {:invalid_evidence, message}}} =
               Session.submit_evidence_record(session, input)

      assert message =~ member
      refute message =~ "credential"
    end

    transition =
      unsigned_transition(fixture_named("fixtures/positive/evidence-transition-request.json"))

    assert {:error, %Error{reason: {:invalid_evidence, message}}} =
             Session.submit_evidence_transition(
               session,
               put_in(transition, ["content", "target", "custodian"], "application-example")
             )

    assert message =~ "`content.target.custodian`"
  end
end
