defmodule RatahqConsumer.Evidence do
  @moduledoc """
  Canonical bytes and signatures for evidence intake
  (`POST /api/v1/evidence/records`, `POST /api/v1/evidence/transitions`).

  The service re-serializes the `content` it receives — compact JSON, members
  in each schema object's `properties` order, `contexts` sorted ascending
  without duplicates, absent optional members as `null` — and refuses a
  signature over any other bytes (`api/production-consumer-v1/README.md`,
  platform evidence intake, step 2). Elixir maps are unordered, so the member
  order lives in the tables below and the encoder writes it explicitly; the
  tests hold the tables to the contract schemas and fixtures.

  Input maps take string or atom keys (one spelling per member). Scalar values
  are strings or integers in `0..2^64-1`; an optional member may be absent or
  `nil`.
  """

  alias RatahqConsumer.{Credentials, Error}

  @max_u64 18_446_744_073_709_551_615

  @context_ref [
    {"context_id", :scalar, :required},
    {"vocabulary_pack_id", :scalar, :required},
    {"vocabulary_pack_version", :scalar, :required}
  ]

  @envelope [
    {"tenant_id", :scalar, :required},
    {"application_id", :scalar, :required},
    {"actor_handle", :scalar, :required},
    {"idempotency_key", :scalar, :required},
    {"key_epoch", :scalar, :required},
    {"contexts", {:set, @context_ref}, :required},
    {"visibility", :scalar, :required},
    {"portability", :scalar, :required},
    {"occurred_at", :scalar, :required},
    {"expires_at", :scalar, :required}
  ]

  @record_ref [{"kind", :scalar, :required}, {"id", :scalar, :required}]

  @successor [
    {"record", {:object, @record_ref}, :required},
    {"content_digest", :scalar, :required}
  ]

  @corroboration [
    {"source_handle", :scalar, :required},
    {"evidence_sha256", :scalar, :required}
  ]

  @envelope_member {"envelope", {:object, @envelope}, :required}

  @records [
    {"event", "ratahq-typed-interaction-event/1",
     [
       {"event_id", :scalar, :required},
       @envelope_member,
       {"subject_handle", :scalar, :required},
       {"room_id", :scalar, :required},
       {"event_type", :scalar, :required},
       {"upstream_fact", :scalar, :required}
     ]},
    {"assessment", "ratahq-assessment/1",
     [
       {"assessment_id", :scalar, :required},
       @envelope_member,
       {"subject_handle", :scalar, :required},
       {"meaning", :scalar, :required},
       {"direction", :scalar, :required},
       {"upstream_fact", :scalar, :required}
     ]},
    {"outcome", "ratahq-outcome/1",
     [
       {"outcome_id", :scalar, :required},
       @envelope_member,
       {"subject_handle", :scalar, :required},
       {"outcome_type", :scalar, :required},
       {"upstream_fact", :scalar, :required},
       {"assessed_record", :scalar, :optional}
     ]},
    {"resolution", "ratahq-resolution/1",
     [
       {"resolution_id", :scalar, :required},
       @envelope_member,
       {"assessment_id", :scalar, :required},
       {"outcome_id", :scalar, :required},
       {"bearing", :scalar, :required},
       {"finding_justification", :scalar, :required}
     ]},
    {"boundary-action", "ratahq-boundary-action/1",
     [
       {"boundary_action_id", :scalar, :required},
       @envelope_member,
       {"target_handle", :scalar, :required},
       {"action", :scalar, :required}
     ]},
    {"safety-report", "ratahq-safety-report/1",
     [
       {"safety_report_id", :scalar, :required},
       @envelope_member,
       {"subject_handle", :scalar, :required},
       {"justification", :scalar, :required},
       {"corroborations", {:list, @corroboration}, :required}
     ]},
    {"portable-claim", "ratahq-portable-claim/1",
     [
       {"portable_claim_id", :scalar, :required},
       @envelope_member,
       {"subject_handle", :scalar, :required},
       {"purpose", :scalar, :required},
       {"meaning", :scalar, :required},
       {"registered_meaning_id", :scalar, :optional}
     ]}
  ]

  @transition {"ratahq-evidence-lifecycle-transition/1",
               [
                 {"transition_id", :scalar, :required},
                 {"actor_handle", :scalar, :required},
                 {"idempotency_key", :scalar, :required},
                 {"key_epoch", :scalar, :required},
                 {"target", {:object, @record_ref}, :required},
                 {"kind", :scalar, :required},
                 {"predecessor_digest", :scalar, :required},
                 {"justification", :scalar, :optional},
                 {"successor", {:object, @successor}, :optional},
                 {"occurred_at", :scalar, :required},
                 {"expires_at", :scalar, :required}
               ]}

  @record_declarations ~w(provenance authority protected_references retention)
  @transition_declarations ~w(provenance)

  @typedoc "A signed request: the exact JSON body and the `Idempotency-Key` it must carry."
  @type signed :: %{body: binary(), idempotency_key: String.t()}

  @doc false
  def __tables__ do
    %{
      records: @records,
      transition: @transition,
      envelope: @envelope,
      context_ref: @context_ref,
      record_ref: @record_ref,
      successor: @successor,
      corroboration: @corroboration
    }
  end

  @doc """
  The platform handle of `application_id` in `tenant_id`: the reserved handle
  through which the platform states what it knows first-hand, as the `actor`
  of its own application's evidence (never a subject). It is derived, never
  provisioned: the first 16 bytes, as 32 lowercase hex digits, of SHA-256
  over the length-prefixed fields (each a `u64` big-endian byte length, then
  the bytes) `ratahq-platform-handle/1`, `tenant_id`, `application_id`
  (`api/production-consumer-v1/README.md`). `Session.platform_handle/1` asks
  the service for the same value.
  """
  @spec platform_handle(String.t(), String.t()) :: String.t()
  def platform_handle(tenant_id, application_id)
      when is_binary(tenant_id) and is_binary(application_id) do
    message =
      for field <- ["ratahq-platform-handle/1", tenant_id, application_id], into: <<>> do
        <<byte_size(field)::unsigned-big-integer-size(64), field::binary>>
      end

    <<prefix::binary-size(16), _rest::binary>> = :crypto.hash(:sha256, message)
    Base.encode16(prefix, case: :lower)
  end

  @doc """
  The canonical signed bytes of one record's `content` for record `kind`
  (`"event"`, `"assessment"`, `"outcome"`, `"resolution"`, `"boundary-action"`,
  `"safety-report"`, `"portable-claim"`).
  """
  @spec canonical_record_content(String.t(), map()) :: {:ok, binary()} | {:error, Error.t()}
  def canonical_record_content(kind, content) do
    with {:ok, {_version, members}} <- record_wire(kind) do
      canonical(content, members)
    end
  end

  @doc "The canonical signed bytes of one lifecycle transition's `content`."
  @spec canonical_transition_content(map()) :: {:ok, binary()} | {:error, Error.t()}
  def canonical_transition_content(content) do
    {_version, members} = @transition
    canonical(content, members)
  end

  @doc """
  The Ed25519 signature of `bytes` under the credential's key — the key the
  client registered for workload assertions — as 128 lowercase hex characters.
  """
  @spec sign(Credentials.t(), binary()) :: String.t()
  def sign(%Credentials{} = credentials, bytes) when is_binary(bytes) do
    :eddsa
    |> :crypto.sign(:none, bytes, [credentials.private_key, :ed25519])
    |> Base.encode16(case: :lower)
  end

  @doc """
  Signs an evidence record request. `unsigned` is `%{kind, content, provenance,
  authority, protected_references, retention}`; the declarations are sent as
  given and validated by the service.
  """
  @spec sign_record(Credentials.t(), map()) :: {:ok, signed()} | {:error, Error.t()}
  def sign_record(%Credentials{} = credentials, unsigned) do
    with {:ok, fields} <- closed(unsigned, ["kind", "content" | @record_declarations], ""),
         {:ok, {version, members}} <- record_wire(fields["kind"]),
         {:ok, bytes} <- canonical(fields["content"], members, "content"),
         {:ok, key} <- delivery_key(fields["content"], ["envelope", "idempotency_key"]) do
      signature = sign(credentials, bytes)
      wire = wire(version, bytes, signature)

      body =
        object([
          {"record", object([{"kind", string(fields["kind"])}, {"wire", wire}])},
          {"signature_hex", string(signature)}
          | declarations(fields, @record_declarations)
        ])

      {:ok, %{body: IO.iodata_to_binary(body), idempotency_key: key}}
    end
  end

  @doc "Signs an evidence lifecycle transition request. `unsigned` is `%{content, provenance}`."
  @spec sign_transition(Credentials.t(), map()) :: {:ok, signed()} | {:error, Error.t()}
  def sign_transition(%Credentials{} = credentials, unsigned) do
    {version, members} = @transition

    with {:ok, fields} <- closed(unsigned, ["content" | @transition_declarations], ""),
         {:ok, bytes} <- canonical(fields["content"], members, "content"),
         {:ok, key} <- delivery_key(fields["content"], ["idempotency_key"]) do
      signature = sign(credentials, bytes)

      body =
        object([
          {"transition", wire(version, bytes, signature)},
          {"signature_hex", string(signature)}
          | declarations(fields, @transition_declarations)
        ])

      {:ok, %{body: IO.iodata_to_binary(body), idempotency_key: key}}
    end
  end

  # --- canonical form --------------------------------------------------------

  defp record_wire(kind) do
    case List.keyfind(@records, kind, 0) do
      {^kind, version, members} -> {:ok, {version, members}}
      nil -> invalid("`kind` is not one of the seven evidence record kinds")
    end
  end

  defp canonical(content, members, path \\ "content") do
    with {:ok, node} <- canonical_object(content, members, path) do
      {:ok, IO.iodata_to_binary(encode(node))}
    end
  end

  defp canonical_object(value, members, path) when is_map(value) do
    names = Enum.map(members, &elem(&1, 0))

    with {:ok, fields} <- string_keys(value, path),
         :ok <- refuse_unknown(fields, names, path) do
      Enum.reduce_while(members, {:ok, []}, fn {name, shape, presence}, {:ok, acc} ->
        at = join(path, name)

        result =
          case {Map.fetch(fields, name), presence} do
            {:error, :optional} -> {:ok, :null}
            {{:ok, nil}, :optional} -> {:ok, :null}
            {:error, :required} -> invalid("missing member `#{at}`")
            {{:ok, nil}, :required} -> invalid("`#{at}` must not be null")
            {{:ok, member}, _} -> canonical_value(member, shape, at)
          end

        case result do
          {:ok, node} -> {:cont, {:ok, [{name, node} | acc]}}
          error -> {:halt, error}
        end
      end)
      |> case do
        {:ok, reversed} -> {:ok, {:object, Enum.reverse(reversed)}}
        error -> error
      end
    end
  end

  defp canonical_object(_value, _members, path), do: invalid("`#{path}` must be an object")

  defp canonical_value(value, :scalar, path) do
    cond do
      is_binary(value) and String.valid?(value) -> {:ok, {:string, value}}
      is_integer(value) and value >= 0 and value <= @max_u64 -> {:ok, {:integer, value}}
      is_integer(value) -> invalid("`#{path}` must be an unsigned 64-bit integer")
      true -> invalid("`#{path}` must be a UTF-8 string or an unsigned integer")
    end
  end

  defp canonical_value(value, {:object, members}, path),
    do: canonical_object(value, members, path)

  defp canonical_value(value, {kind, members}, path)
       when kind in [:list, :set] and is_list(value) do
    value
    |> Enum.with_index()
    |> Enum.reduce_while({:ok, []}, fn {item, index}, {:ok, acc} ->
      case canonical_object(item, members, "#{path}[#{index}]") do
        {:ok, node} -> {:cont, {:ok, [node | acc]}}
        error -> {:halt, error}
      end
    end)
    |> case do
      {:ok, reversed} when kind == :list ->
        {:ok, {:array, Enum.reverse(reversed)}}

      {:ok, nodes} ->
        sorted = Enum.sort(nodes, &(compare(&1, &2) != :gt))

        if sorted
           |> Enum.chunk_every(2, 1, :discard)
           |> Enum.any?(fn [a, b] -> compare(a, b) == :eq end),
           do: invalid("`#{path}` holds a duplicate entry"),
           else: {:ok, {:array, sorted}}

      error ->
        error
    end
  end

  defp canonical_value(_value, {_kind, _members}, path), do: invalid("`#{path}` must be a list")

  # The service's derived ordering: members in declared order, strings bytewise,
  # integers numerically.
  defp compare({:object, left}, {:object, right}) do
    left
    |> Enum.zip(right)
    |> Enum.find_value(:eq, fn {{_, a}, {_, b}} ->
      case compare(a, b) do
        :eq -> nil
        order -> order
      end
    end)
  end

  # Term order: same-tag strings compare bytewise and integers numerically;
  # different kinds order apart, so mistyped entries never count as duplicates.
  defp compare(a, b) when a < b, do: :lt
  defp compare(a, b) when a > b, do: :gt
  defp compare(_a, _b), do: :eq

  defp string_keys(map, path) do
    Enum.reduce_while(map, {:ok, %{}}, fn {key, value}, {:ok, acc} ->
      name =
        cond do
          is_binary(key) -> key
          is_atom(key) -> Atom.to_string(key)
          true -> nil
        end

      cond do
        is_nil(name) -> {:halt, invalid("`#{path}` has a key that is not a string or atom")}
        Map.has_key?(acc, name) -> {:halt, invalid("`#{join(path, name)}` is given twice")}
        true -> {:cont, {:ok, Map.put(acc, name, value)}}
      end
    end)
  end

  defp refuse_unknown(fields, names, path) do
    case fields |> Map.keys() |> Enum.sort() |> Enum.find(&(&1 not in names)) do
      nil -> :ok
      unknown -> invalid("unknown member `#{join(path, unknown)}`")
    end
  end

  defp closed(value, names, path) when is_map(value) do
    with {:ok, fields} <- string_keys(value, path),
         :ok <- refuse_unknown(fields, names, path) do
      case Enum.find(names, &(not Map.has_key?(fields, &1))) do
        nil -> {:ok, fields}
        missing -> invalid("missing member `#{join(path, missing)}`")
      end
    end
  end

  defp closed(_value, _names, _path), do: invalid("the evidence request must be a map")

  defp delivery_key(content, path) do
    at = Enum.join(["content" | path], ".")

    case get_in_any(content, path) do
      key when is_binary(key) ->
        if byte_size(key) in 22..128 and Regex.match?(~r/\A[A-Za-z0-9_-]+\z/, key),
          do: {:ok, key},
          else:
            invalid("`#{at}` must be 22 to 128 URL-safe characters (it is the Idempotency-Key)")

      _ ->
        invalid("`#{at}` must be a string")
    end
  end

  defp get_in_any(value, []), do: value

  defp get_in_any(map, [name | rest]) when is_map(map) do
    case Enum.find(map, fn {key, _} -> to_string(key) == name end) do
      {_, value} -> get_in_any(value, rest)
      nil -> nil
    end
  end

  defp get_in_any(_value, _path), do: nil

  defp join("", name), do: name
  defp join(path, name), do: path <> "." <> name

  defp invalid(message), do: {:error, Error.local({:invalid_evidence, message})}

  # --- request body ------------------------------------------------------------

  defp wire(version, bytes, signature) do
    object([
      {"schema_version", string(version)},
      {"content", bytes},
      {"signature_sha256", string(digest(Base.decode16!(signature, case: :lower)))},
      {"content_digest", string(digest(bytes))}
    ])
  end

  defp declarations(fields, names) do
    for name <- names, do: {name, :json.encode(fields[name], &encode_declared/2)}
  end

  defp encode_declared(nil, _encoder), do: "null"
  defp encode_declared(value, encoder), do: :json.encode_value(value, encoder)

  defp digest(bytes), do: "sha256:" <> Base.encode16(:crypto.hash(:sha256, bytes), case: :lower)

  defp object(members) do
    [
      ?{,
      members
      |> Enum.map(fn {name, value} -> [string(name), ?:, value] end)
      |> Enum.intersperse(?,),
      ?}
    ]
  end

  # --- canonical encoder -------------------------------------------------------

  defp encode(:null), do: "null"
  defp encode({:integer, value}), do: Integer.to_string(value)
  defp encode({:string, value}), do: string(value)
  defp encode({:array, items}), do: [?[, items |> Enum.map(&encode/1) |> Enum.intersperse(?,), ?]]

  defp encode({:object, members}),
    do: object(Enum.map(members, fn {name, node} -> {name, encode(node)} end))

  # Escapes exactly what the service's serializer escapes: `"`, `\`, and
  # U+0000..U+001F (`\b \t \n \f \r` short forms, otherwise `\u00xx` in
  # lowercase hex). Everything else, DEL and U+2028 included, is written as is.
  defp string(value), do: [?", escape(value, []), ?"]

  defp escape(<<>>, acc), do: Enum.reverse(acc)
  defp escape(<<?", rest::binary>>, acc), do: escape(rest, ["\\\"" | acc])
  defp escape(<<?\\, rest::binary>>, acc), do: escape(rest, ["\\\\" | acc])
  defp escape(<<?\b, rest::binary>>, acc), do: escape(rest, ["\\b" | acc])
  defp escape(<<?\t, rest::binary>>, acc), do: escape(rest, ["\\t" | acc])
  defp escape(<<?\n, rest::binary>>, acc), do: escape(rest, ["\\n" | acc])
  defp escape(<<?\f, rest::binary>>, acc), do: escape(rest, ["\\f" | acc])
  defp escape(<<?\r, rest::binary>>, acc), do: escape(rest, ["\\r" | acc])

  defp escape(<<byte, rest::binary>>, acc) when byte < 0x20 do
    hex = byte |> Integer.to_string(16) |> String.downcase() |> String.pad_leading(4, "0")
    escape(rest, ["\\u" <> hex | acc])
  end

  defp escape(<<byte, rest::binary>>, acc), do: escape(rest, [byte | acc])
end
