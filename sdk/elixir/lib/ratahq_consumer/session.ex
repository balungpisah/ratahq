defmodule RatahqConsumer.Session do
  @moduledoc """
  An owned process holding a `%RatahqConsumer.Client{}` plus the cached
  bearer token.

  Tokens are cached until `expires_at - 30s`. A refresh runs once, in a
  helper process, and every caller waiting at that moment shares its
  result — one token endpoint round-trip, success or failure. API
  requests run in the calling process with the shared token and their
  own connection, so a slow read neither blocks
  the session nor delays a mint. A 401 drops the cached token, and the
  same call is sent once more with a fresh one. Authentication stays inside this module.

  `nil` in a request body is sent as JSON `null`, at any depth. HTTP response
  objects decode JSON `null` as `nil`, including nested values.
  Non-object success bodies and trailing JSON values are refused; an empty
  success body remains `%{}`.
  """

  use GenServer

  alias RatahqConsumer.{Assertion, Client, Error, Evidence, HTTP}

  @refresh_skew_seconds 30
  @assertion_type "urn:ietf:params:oauth:client-assertion-type:jwt-bearer"
  # A token call waits for at most one mint (callers join an in-flight
  # mint instead of queueing behind it), and a mint is one request whose
  # HTTP deadline counts from submission, so one request budget plus
  # scheduling slack bounds it. API requests are not under this timeout.
  @token_call_timeout HTTP.max_request_ms() + 5_000

  @derive {Inspect, except: [:token]}
  defstruct [:client, :token, :token_expires_at, :mint, waiters: []]

  # --- lifecycle ------------------------------------------------------------

  @spec start_link(keyword() | Client.t()) :: GenServer.on_start()
  def start_link(%Client{} = client), do: GenServer.start_link(__MODULE__, client)

  def start_link(opts) when is_list(opts) do
    case Client.new(opts) do
      {:ok, client} -> GenServer.start_link(__MODULE__, client)
      {:error, error} -> {:error, error}
    end
  end

  @impl true
  def init(%Client{} = client), do: {:ok, %__MODULE__{client: client}}

  # --- token ----------------------------------------------------------------

  @doc "Returns a valid bearer token, minting or refreshing as needed."
  @spec token(GenServer.server()) :: {:ok, String.t()} | {:error, Error.t()}
  def token(session) do
    with {:ok, token, _client} <- checkout(session), do: {:ok, token}
  end

  defp checkout(session), do: GenServer.call(session, :checkout, @token_call_timeout)

  @impl true
  def handle_call(:checkout, from, state) do
    if fresh?(state) do
      {:reply, {:ok, state.token, state.client}, state}
    else
      {:noreply, start_mint(%{state | waiters: [from | state.waiters]})}
    end
  end

  @impl true
  def handle_call({:invalidate_sync, token}, _from, %{token: token} = state) do
    {:reply, :ok, %{state | token: nil, token_expires_at: nil}}
  end

  def handle_call({:invalidate_sync, _stale}, _from, state) do
    {:reply, :ok, state}
  end

  def handle_call(:client, _from, state), do: {:reply, state.client, state}

  @impl true
  def handle_cast({:invalidate, token}, %{token: token} = state) do
    {:noreply, %{state | token: nil, token_expires_at: nil}}
  end

  def handle_cast({:invalidate, _stale}, state), do: {:noreply, state}

  @impl true
  def handle_info({:DOWN, ref, :process, _pid, reason}, %{mint: ref} = state) do
    result =
      case reason do
        {:shutdown, {:minted, result}} -> result
        # The crash reason may carry the assertion; never surface it.
        _crash -> {:error, Error.local(:mint_failed)}
      end

    state = %{state | mint: nil}

    {reply, state} =
      case result do
        {:ok, token, expires_at} ->
          {{:ok, token, state.client}, %{state | token: token, token_expires_at: expires_at}}

        {:error, %Error{} = error} ->
          {{:error, error}, state}
      end

    Enum.each(state.waiters, &GenServer.reply(&1, reply))
    {:noreply, %{state | waiters: []}}
  end

  def handle_info(_message, state), do: {:noreply, state}

  defp fresh?(%{token: token, token_expires_at: expires_at, client: client})
       when is_binary(token) do
    now(client) + @refresh_skew_seconds < expires_at
  end

  defp fresh?(_state), do: false

  defp start_mint(%{mint: ref} = state) when is_reference(ref), do: state

  defp start_mint(state) do
    client = state.client
    {_pid, ref} = spawn_monitor(fn -> exit({:shutdown, {:minted, mint(client)}}) end)
    %{state | mint: ref}
  end

  defp mint(client) do
    assertion = Assertion.sign(client.credentials, client.token_audience, now(client))

    body =
      :json.encode(%{
        "client_id" => client.credentials.client_id,
        "client_assertion_type" => @assertion_type,
        "client_assertion" => assertion
      })

    with {:ok, status, resp_headers, resp_body} <-
           dispatch(
             client,
             :post,
             "/api/v1/token",
             [{"content-type", "application/json"}],
             IO.iodata_to_binary(body)
           ),
         {:ok, decoded} <- decode_response(status, resp_body, resp_headers) do
      fetch_token_fields(decoded)
    end
  end

  defp fetch_token_fields(%{"access_token" => token, "expires_at" => expires_at} = decoded)
       when is_binary(token) and byte_size(token) in 1..256 and is_integer(expires_at) do
    token_type = Map.get(decoded, "token_type", "Bearer")
    scope = Map.get(decoded, "scope", ["consumer"])

    if token_type == "Bearer" and is_list(scope) and scope != [] do
      {:ok, token, expires_at}
    else
      {:error, Error.local(:invalid_token_response)}
    end
  end

  defp fetch_token_fields(_decoded) do
    {:error, Error.local(:invalid_token_response)}
  end

  # --- transport ------------------------------------------------------------

  defp dispatch(client, method, path, headers, body) do
    url = client.origin <> path
    request = {method, url, headers, body}

    case client.transport do
      nil -> HTTP.request(request, client.http_opts)
      transport when is_function(transport, 1) -> wrap_transport(transport.(request))
    end
  end

  defp wrap_transport({:ok, {status, headers, body}}), do: {:ok, status, headers, body}
  defp wrap_transport({:ok, status, headers, body}), do: {:ok, status, headers, body}
  defp wrap_transport({:error, %Error{} = error}), do: {:error, error}
  defp wrap_transport({:error, reason}), do: {:error, Error.local({:transport, reason})}

  defp decode_response(status, body, _headers) when status in 200..299 do
    case IO.iodata_to_binary(body) do
      "" ->
        {:ok, %{}}

      binary ->
        case :json.decode(binary, :ok, %{null: nil}) do
          {decoded, :ok, ""} when is_map(decoded) -> {:ok, decoded}
          _ -> {:error, Error.local(:invalid_response_body)}
        end
    end
  rescue
    _ -> {:error, Error.local(:invalid_response_body)}
  end

  defp decode_response(status, body, headers), do: {:error, Error.problem(status, body, headers)}
  defp now(%Client{now: fun}) when is_function(fun, 0), do: fun.()
  defp now(_client), do: System.os_time(:second)

  # --- API surface ----------------------------------------------------------

  @doc """
  Authenticated request escape hatch. `path` is the absolute API path
  (for example `"/api/v1/management/operations/<id>"`); `headers` is a
  list of `{name, value}` string tuples; `body` is an encodable term or
  raw binary.
  """
  @spec request(GenServer.server(), atom(), String.t(), [{String.t(), String.t()}], term()) ::
          {:ok, map()} | {:error, Error.t()}
  def request(session, method, path, headers \\ [], body \\ nil) do
    encoded = encode_body(body)
    headers = if encoded, do: [{"content-type", "application/json"} | headers], else: headers

    with :ok <- check_path(path),
         :ok <- check_headers(headers),
         {:ok, token, client} <- checkout(session),
         {:ok, status, resp_headers, resp_body} <-
           dispatch(
             client,
             method,
             path,
             [{"authorization", "Bearer " <> token} | headers],
             encoded
           ) do
      if status == 401 do
        GenServer.call(session, {:invalidate_sync, token}, @token_call_timeout)

        with {:ok, retry_token, retry_client} <- checkout(session),
             {:ok, retry_status, retry_headers, retry_body} <-
               dispatch(
                 retry_client,
                 method,
                 path,
                 [{"authorization", "Bearer " <> retry_token} | headers],
                 encoded
               ) do
          if retry_status == 401, do: GenServer.cast(session, {:invalidate, retry_token})
          decode_response(retry_status, retry_body, retry_headers)
        end
      else
        decode_response(status, resp_body, resp_headers)
      end
    end
  end

  # The path is appended to the origin as text: without a leading "/", a
  # path like "@other.host/x" would move the bearer token to another host.
  defp check_path("/" <> _ = path) do
    if not String.valid?(path) or String.match?(path, ~r/[\s\x00-\x1f\x7f]/u),
      do: {:error, Error.local(:invalid_path)},
      else: :ok
  end

  defp check_path(_path), do: {:error, Error.local(:invalid_path)}

  # Refuse malformed caller-supplied headers before opening a connection,
  # preserving typed errors independently of the transport's validation.
  defp check_headers(headers) do
    case Enum.find(headers, &(not valid_header?(&1))) do
      nil -> :ok
      {name, _value} -> {:error, Error.local({:invalid_header, name})}
      _other -> {:error, Error.local(:invalid_header)}
    end
  end

  defp valid_header?({name, value}) when is_binary(name) and is_binary(value) do
    String.valid?(name <> value) and not String.contains?(name <> value, ["\r", "\n", <<0>>])
  end

  defp valid_header?(_header), do: false

  # Canonical consumer identifier (application id, key id): 1..128 ASCII bytes of
  # `[A-Za-z0-9._-]`, starting and ending alphanumeric. Matched bytewise.
  defp valid_consumer_identifier?(value) when is_binary(value) and byte_size(value) in 1..128 do
    Regex.match?(~r/\A[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?\z/, value)
  end

  defp valid_consumer_identifier?(_value), do: false

  defp valid_membership_handle?(value) when is_binary(value) do
    Regex.match?(~r/\A[0-9a-f]{32}\z/, value)
  end

  defp valid_membership_handle?(_value), do: false

  @doc """
  Public request escape hatch. Adds no authentication and performs no
  workload token exchange: the request carries only `headers` and `body`.
  Accepts a session (whose client configuration is used) or a `%Client{}`.
  """
  @spec public_request(
          GenServer.server() | Client.t(),
          atom(),
          String.t(),
          [{String.t(), String.t()}],
          term()
        ) ::
          {:ok, map()} | {:error, Error.t()}
  def public_request(session_or_client, method, path, headers \\ [], body \\ nil) do
    encoded = encode_body(body)
    headers = if encoded, do: [{"content-type", "application/json"} | headers], else: headers

    with :ok <- check_path(path),
         :ok <- check_headers(headers),
         {:ok, status, resp_headers, resp_body} <-
           dispatch(public_client(session_or_client), method, path, headers, encoded) do
      decode_response(status, resp_body, resp_headers)
    end
  end

  defp public_client(%Client{} = client), do: client
  defp public_client(session), do: GenServer.call(session, :client, @token_call_timeout)

  @doc """
  Issues a registration-status challenge. Public: no workload authentication.
  `body` carries exactly `application_id`, `key_id` (canonical identifiers), and
  `verifying_key` (canonical unpadded base64url of 32 bytes); string or atom keys.
  """
  @spec issue_status_challenge(GenServer.server() | Client.t(), map()) ::
          {:ok, map()} | {:error, Error.t()}
  def issue_status_challenge(session_or_client, body) when is_map(body) do
    with {:ok, normalized} <- validate_status_challenge_body(body) do
      public_request(
        session_or_client,
        :post,
        "/api/v1/registration-status/challenge",
        [],
        normalized
      )
    end
  end

  @doc """
  Checks registration status with a caller-signed challenge proof. Public: no
  workload authentication. `body` carries exactly `challenge_id` and `proof`
  (a compact JWS string); string or atom keys.
  """
  @spec check_registration_status(GenServer.server() | Client.t(), map()) ::
          {:ok, map()} | {:error, Error.t()}
  def check_registration_status(session_or_client, body) when is_map(body) do
    with {:ok, normalized} <- validate_status_check_body(body) do
      public_request(session_or_client, :post, "/api/v1/registration-status", [], normalized)
    end
  end

  defp validate_status_challenge_body(body) do
    with {:ok, normalized} <-
           normalize_status_body(body, ~w(application_id key_id verifying_key)),
         true <-
           valid_consumer_identifier?(normalized["application_id"]) and
             valid_consumer_identifier?(normalized["key_id"]) and
             valid_verifying_key?(normalized["verifying_key"]) do
      {:ok, normalized}
    else
      _ -> {:error, Error.local(:invalid_registration_status_request)}
    end
  end

  defp validate_status_check_body(body) do
    with {:ok, %{"challenge_id" => challenge_id, "proof" => proof} = normalized} <-
           normalize_status_body(body, ~w(challenge_id proof)),
         true <-
           valid_status_text?(challenge_id, 256) and valid_status_text?(proof, 16_384) and
             length(:binary.matches(proof, ".")) == 2 do
      {:ok, normalized}
    else
      _ -> {:error, Error.local(:invalid_registration_status_request)}
    end
  end

  # Closed map: binary or atom keys, each allowed field exactly once, no
  # atom/string aliases of one field, values untouched.
  defp normalize_status_body(body, allowed_fields) do
    normalized =
      Enum.reduce_while(body, %{}, fn {key, value}, acc ->
        name = status_field_name(key)

        if name in allowed_fields and not Map.has_key?(acc, name) do
          {:cont, Map.put(acc, name, value)}
        else
          {:halt, :invalid}
        end
      end)

    if is_map(normalized) and map_size(normalized) == length(allowed_fields) do
      {:ok, normalized}
    else
      {:error, Error.local(:invalid_registration_status_request)}
    end
  end

  defp status_field_name(key) when is_binary(key), do: key
  defp status_field_name(key) when is_atom(key), do: Atom.to_string(key)
  defp status_field_name(_key), do: nil

  # Canonical unpadded base64url of exactly 32 bytes; the round trip refuses
  # encodings whose unused tail bits are set.
  defp valid_verifying_key?(value) when is_binary(value) and byte_size(value) == 43 do
    case Base.url_decode64(value, padding: false) do
      {:ok, <<_::binary-size(32)>> = decoded} ->
        Base.url_encode64(decoded, padding: false) == value

      _ ->
        false
    end
  end

  defp valid_verifying_key?(_value), do: false

  # Non-empty bounded UTF-8 without control characters (C0, DEL, C1).
  defp valid_status_text?(value, max_bytes)
       when is_binary(value) and byte_size(value) >= 1 and byte_size(value) <= max_bytes do
    String.valid?(value) and not Regex.match?(~r/[\x00-\x1f\x7f-\x9f]/u, value)
  end

  defp valid_status_text?(_value, _max_bytes), do: false

  @doc "Enrols one stable application-local account reference as an unclaimed member."
  @spec enrol_member(GenServer.server(), String.t(), keyword()) ::
          {:ok, map()} | {:error, Error.t()}
  def enrol_member(session, account_ref, opts \\ [])

  def enrol_member(session, account_ref, opts)
      when is_binary(account_ref) and is_list(opts) do
    if valid_consumer_identifier?(account_ref) do
      request(
        session,
        :post,
        "/api/v1/memberships",
        [{"idempotency-key", Keyword.get(opts, :idempotency_key, idempotency_key())}],
        %{"account_ref" => account_ref}
      )
    else
      {:error, Error.local(:invalid_membership_account_ref)}
    end
  end

  def enrol_member(_session, _account_ref, _opts),
    do: {:error, Error.local(:invalid_membership_account_ref)}

  @doc "Reads one membership in the workload's own application."
  @spec membership(GenServer.server(), String.t()) :: {:ok, map()} | {:error, Error.t()}
  def membership(session, handle), do: get_membership(session, handle)

  @doc "Reads a live trust opinion; the body carries presentation bindings. No idempotency key is sent."
  @spec get_trust_opinion(GenServer.server(), map()) :: {:ok, map()} | {:error, Error.t()}
  def get_trust_opinion(session, body) when is_map(body),
    do: request(session, :post, "/api/v1/passport/trust-opinion", [], body)

  @doc "Reads one membership in the workload's own application."
  @spec get_membership(GenServer.server(), String.t()) :: {:ok, map()} | {:error, Error.t()}
  def get_membership(session, handle) do
    if valid_membership_handle?(handle) do
      request(session, :get, "/api/v1/memberships/" <> encode_segment(handle))
    else
      {:error, Error.local(:invalid_membership_handle)}
    end
  end

  @doc """
  Issues a first-binding invitation for an unclaimed membership in this
  application (`POST /api/v1/memberships/{handle}/invitations`).

  `opts` accepts `:created_at_unix_seconds` (defaults to current Unix time)
  and `:idempotency_key` (defaults to a freshly generated key).
  """
  @spec issue_membership_invitation(GenServer.server(), String.t(), keyword()) ::
          {:ok, map()} | {:error, Error.t()}
  def issue_membership_invitation(session, handle, opts \\ [])

  def issue_membership_invitation(session, handle, opts)
      when is_binary(handle) and is_list(opts) do
    if valid_membership_handle?(handle) do
      created_at =
        Keyword.get_lazy(opts, :created_at_unix_seconds, fn -> System.os_time(:second) end)

      if is_integer(created_at) and created_at >= 0 do
        request(
          session,
          :post,
          "/api/v1/memberships/" <> encode_segment(handle) <> "/invitations",
          [{"idempotency-key", Keyword.get(opts, :idempotency_key, idempotency_key())}],
          %{"created_at_unix_seconds" => created_at}
        )
      else
        {:error, Error.local(:invalid_created_at_unix_seconds)}
      end
    else
      {:error, Error.local(:invalid_membership_handle)}
    end
  end

  def issue_membership_invitation(_session, _handle, _opts),
    do: {:error, Error.local(:invalid_membership_handle)}

  @doc """
  Submits a typed claim. The contract requires all three headers: an
  idempotency key, the owner presentation grant id, and the expected
  participation epoch.
  """
  @spec submit_typed_claim(
          GenServer.server(),
          map(),
          String.t(),
          String.t() | non_neg_integer(),
          keyword()
        ) ::
          {:ok, map()} | {:error, Error.t()}
  def submit_typed_claim(session, claim, owner_presentation_grant_id, expected_epoch, opts \\ []) do
    request(
      session,
      :post,
      "/api/v1/contribution/typed-claims",
      [
        {"idempotency-key", Keyword.get(opts, :idempotency_key, idempotency_key())},
        {"owner-presentation-grant-id", owner_presentation_grant_id},
        {"expected-participation-epoch", to_string(expected_epoch)}
      ],
      claim
    )
  end

  @doc "Submits a lifecycle event at the expected participation epoch."
  @spec submit_lifecycle_event(
          GenServer.server(),
          map(),
          String.t() | non_neg_integer(),
          keyword()
        ) ::
          {:ok, map()} | {:error, Error.t()}
  def submit_lifecycle_event(session, event, expected_epoch, opts \\ []) do
    request(
      session,
      :post,
      "/api/v1/contribution/lifecycle-events",
      [
        {"idempotency-key", Keyword.get(opts, :idempotency_key, idempotency_key())},
        {"expected-participation-epoch", to_string(expected_epoch)}
      ],
      event
    )
  end

  @doc """
  Signs one evidence record with the session's credential and submits it.

  `unsigned` is `%{kind, content, provenance, authority, protected_references,
  retention}`. The content is signed over its canonical bytes (see
  `RatahqConsumer.Evidence`); the `Idempotency-Key` is the content's own
  `envelope.idempotency_key`. A 401 retry resends the same signed body.
  """
  @spec submit_evidence_record(GenServer.server(), map()) :: {:ok, map()} | {:error, Error.t()}
  def submit_evidence_record(session, unsigned) do
    submit_evidence(session, "/api/v1/evidence/records", &Evidence.sign_record(&1, unsigned))
  end

  @doc """
  Signs one evidence lifecycle transition and submits it. `unsigned` is
  `%{content, provenance}`; the `Idempotency-Key` is the content's own
  `idempotency_key`.
  """
  @spec submit_evidence_transition(GenServer.server(), map()) ::
          {:ok, map()} | {:error, Error.t()}
  def submit_evidence_transition(session, unsigned) do
    submit_evidence(
      session,
      "/api/v1/evidence/transitions",
      &Evidence.sign_transition(&1, unsigned)
    )
  end

  defp submit_evidence(session, path, sign) do
    %Client{credentials: credentials} = GenServer.call(session, :client, @token_call_timeout)

    with {:ok, %{body: body, idempotency_key: key}} <- sign.(credentials) do
      request(session, :post, path, [{"idempotency-key", key}], body)
    end
  end

  @doc """
  Reads when this application's access ends (`GET /api/v1/access`): `%{"result" =>
  %{"access_ends_at_unix_seconds", "renewal_due", ...}}`. `renewal_due` is true in the
  last 60 days; only the operator can renew it.
  """
  @spec access(GenServer.server()) :: {:ok, map()} | {:error, Error.t()}
  def access(session) do
    request(session, :get, "/api/v1/access")
  end

  @doc """
  Reads this application's platform handle
  (`GET /api/v1/evidence/platform-handle`): `%{"result" => %{"platform_handle",
  "tenant_id", "application_id"}}`. `RatahqConsumer.Evidence.platform_handle/2`
  computes the same value locally.
  """
  @spec platform_handle(GenServer.server()) :: {:ok, map()} | {:error, Error.t()}
  def platform_handle(session) do
    request(session, :get, "/api/v1/evidence/platform-handle")
  end

  @doc "Reads a claim's dispute state."
  @spec dispute_state(GenServer.server(), String.t()) :: {:ok, map()} | {:error, Error.t()}
  def dispute_state(session, claim_id) do
    request(
      session,
      :get,
      "/api/v1/contribution/claims/#{encode_segment(claim_id)}/dispute-state"
    )
  end

  @purposes ~w(living_record standing_evidence safety)

  @doc """
  Reads one page of a subject's owner-presented passport projection.

  `bindings` is a map or keyword with the five fields the contract requires:
  `owner_presentation_grant_id`, `purpose` (`"living_record"`,
  `"standing_evidence"`, or `"safety"`), `recipient`,
  `period_starts_at_unix_seconds`, and `period_ends_at_unix_seconds`.
  Options: `:limit` (1..200), `:after_claim_id` (a `next_cursor` from a
  previous page), `:sources` (a list of up to 8 application ids; until
  sharing between applications is published, naming any application but your own
  is refused). Returns the decoded page.
  """
  @spec projection(GenServer.server(), String.t(), map() | keyword(), keyword()) ::
          {:ok, map()} | {:error, Error.t()}
  def projection(session, subject, bindings, opts \\ []) do
    with {:ok, query} <- projection_query(bindings, opts) do
      request(
        session,
        :get,
        "/api/v1/passport/subjects/#{encode_segment(subject)}/projection?#{query}"
      )
    end
  end

  @projection_fields [
    "owner_presentation_grant_id",
    "purpose",
    "recipient",
    "period_starts_at_unix_seconds",
    "period_ends_at_unix_seconds"
  ]

  defp projection_query(bindings, opts) do
    bindings = Map.new(bindings, fn {k, v} -> {to_string(k), v} end)

    with :ok <- reject_unknown(bindings, @projection_fields),
         :ok <- require_fields(bindings, @projection_fields),
         :ok <- check_purpose(bindings["purpose"]),
         :ok <-
           check_period(
             bindings["period_starts_at_unix_seconds"],
             bindings["period_ends_at_unix_seconds"]
           ),
         :ok <- check_limit(Keyword.get(opts, :limit)),
         :ok <- check_after_claim_id(Keyword.get(opts, :after_claim_id)),
         :ok <- check_sources(Keyword.get(opts, :sources)) do
      params =
        for field <- @projection_fields do
          {field, to_string(Map.fetch!(bindings, field))}
        end

      optional =
        Enum.reject(
          [
            {"limit", opts |> Keyword.get(:limit) |> then(&if(&1, do: to_string(&1)))},
            {"after_claim_id", Keyword.get(opts, :after_claim_id)},
            {"sources",
             opts
             |> Keyword.get(:sources)
             |> then(&if(&1 in [nil, []], do: nil, else: Enum.join(&1, ",")))}
          ],
          fn {_k, v} -> is_nil(v) end
        )

      {:ok, URI.encode_query(params ++ optional)}
    end
  end

  # Options such as `limit` belong in the fourth argument; one passed in
  # bindings would otherwise be dropped without a word.
  defp reject_unknown(bindings, fields) do
    case Enum.find(Map.keys(bindings), &(&1 not in fields)) do
      nil -> :ok
      unknown -> {:error, Error.local({:unknown_binding, unknown})}
    end
  end

  defp check_limit(nil), do: :ok
  defp check_limit(limit) when is_integer(limit) and limit in 1..200, do: :ok
  defp check_limit(limit), do: {:error, Error.local({:invalid_limit, limit})}

  defp check_after_claim_id(nil), do: :ok

  # `after_claim_id` is the opaque `next_cursor` emitted by the previous page: it encodes a
  # complete record key, not a bare claim id, so it is bounded well past a claim id.
  defp check_after_claim_id(id) when is_binary(id) and byte_size(id) in 1..768, do: :ok

  defp check_after_claim_id(id), do: {:error, Error.local({:invalid_after_claim_id, id})}

  # `:sources` names applications whose scopes the read asks for. Until sharing between
  # applications is published, the server refuses any but the caller's own. Each
  # entry must be a canonical application id (1..128 ASCII bytes of `[A-Za-z0-9._-]`,
  # starting and ending alphanumeric), which also keeps the comma-joined wire form unambiguous.
  defp check_sources(nil), do: :ok

  defp check_sources(sources) when is_list(sources) and length(sources) <= 8 do
    if Enum.all?(sources, &valid_consumer_identifier?/1) do
      :ok
    else
      {:error, Error.local({:invalid_sources, sources})}
    end
  end

  defp check_sources(sources), do: {:error, Error.local({:invalid_sources, sources})}

  defp require_fields(bindings, fields) do
    case Enum.find(fields, fn f -> is_nil(bindings[f]) or bindings[f] == "" end) do
      nil -> :ok
      missing -> {:error, Error.local({:missing_binding, missing})}
    end
  end

  defp check_purpose(purpose) do
    if to_string(purpose) in @purposes do
      :ok
    else
      {:error, Error.local({:invalid_purpose, purpose})}
    end
  end

  defp check_period(start_sec, end_sec)
       when is_integer(start_sec) and is_integer(end_sec) and start_sec >= 0 and
              start_sec <= end_sec,
       do: :ok

  defp check_period(start_sec, end_sec),
    do: {:error, Error.local({:invalid_period, {start_sec, end_sec}})}

  @doc "Fetches a management operation's current state."
  @spec operation(GenServer.server(), String.t()) :: {:ok, map()} | {:error, Error.t()}
  def operation(session, operation_id) do
    request(session, :get, "/api/v1/management/operations/#{encode_segment(operation_id)}")
  end

  @doc "Queries the workload's committed business history."
  @spec history(GenServer.server(), map()) :: {:ok, map()} | {:error, Error.t()}
  def history(session, query \\ %{}) when is_map(query) do
    request(session, :post, "/api/v1/history", [], query)
  end

  @doc "Reads one committed business history event by event_id."
  @spec history_detail(GenServer.server(), String.t()) :: {:ok, map()} | {:error, Error.t()}
  def history_detail(session, event_id) when is_binary(event_id) do
    request(session, :post, "/api/v1/history/detail", [], %{"event_id" => event_id})
  end

  @doc "Files a self-service application registration request."
  @spec file_registration_request(GenServer.server(), map(), keyword()) ::
          {:ok, map()} | {:error, Error.t()}
  def file_registration_request(session, payload, opts \\ []) when is_map(payload) do
    request(
      session,
      :post,
      "/api/v1/registration-requests",
      [{"idempotency-key", Keyword.get(opts, :idempotency_key, idempotency_key())}],
      payload
    )
  end

  @doc """
  Registers a standalone owner presentation grant for passport projection reads.
  `body` carries `{subject, purpose, recipient, period_starts_at_unix_seconds,
  period_ends_at_unix_seconds, expected_consent_revision}`; the grant id is echoed in
  the owner-presentation-grant-id header for binding.
  """
  @spec register_grant(GenServer.server(), String.t(), map(), keyword()) ::
          {:ok, map()} | {:error, Error.t()}
  def register_grant(session, grant_id, body, opts \\ []) do
    request(
      session,
      :post,
      "/api/v1/passport/grants",
      [
        {"idempotency-key", Keyword.get(opts, :idempotency_key, idempotency_key())},
        {"owner-presentation-grant-id", grant_id}
      ],
      body
    )
  end

  @doc """
  Reads one grant id for a membership: the stored terms when the grant exists and
  always the membership's current consent revision for compare-and-swap mutation.
  """
  @spec inspect_grant(GenServer.server(), String.t(), String.t()) ::
          {:ok, map()} | {:error, Error.t()}
  def inspect_grant(session, grant_id, subject) do
    request(
      session,
      :get,
      "/api/v1/passport/grants/#{encode_segment(grant_id)}?subject=#{URI.encode_www_form(subject)}"
    )
  end

  @doc """
  Withdraws one owner presentation grant. `body` carries `{subject,
  expected_consent_revision}`.
  """
  @spec withdraw_grant(GenServer.server(), String.t(), map(), keyword()) ::
          {:ok, map()} | {:error, Error.t()}
  def withdraw_grant(session, grant_id, body, opts \\ []) do
    grant_lifecycle(session, "withdraw", grant_id, body, opts)
  end

  @doc """
  Supersedes one owner presentation grant with replacement terms. `body` carries
  `{subject, purpose, recipient, period_starts_at_unix_seconds,
  period_ends_at_unix_seconds, expected_consent_revision}`.
  """
  @spec supersede_grant(GenServer.server(), String.t(), map(), keyword()) ::
          {:ok, map()} | {:error, Error.t()}
  def supersede_grant(session, grant_id, body, opts \\ []) do
    grant_lifecycle(session, "supersede", grant_id, body, opts)
  end

  @doc """
  Narrows one owner presentation grant to a strictly contained period. `body`
  carries `{subject, period_starts_at_unix_seconds, period_ends_at_unix_seconds,
  expected_consent_revision}`.
  """
  @spec narrow_grant(GenServer.server(), String.t(), map(), keyword()) ::
          {:ok, map()} | {:error, Error.t()}
  def narrow_grant(session, grant_id, body, opts \\ []) do
    grant_lifecycle(session, "narrow", grant_id, body, opts)
  end

  defp grant_lifecycle(session, action, grant_id, body, opts) do
    request(
      session,
      :post,
      "/api/v1/passport/grants/#{encode_segment(grant_id)}/#{action}",
      [
        {"idempotency-key", Keyword.get(opts, :idempotency_key, idempotency_key())},
        {"owner-presentation-grant-id", grant_id}
      ],
      body
    )
  end

  @doc """
  Derives a contextual reliability passport. `body` is the contract's
  reliability-derivation request; it is sent as-is with the workload bearer.
  """
  @spec derive_reliability(GenServer.server(), map()) :: {:ok, map()} | {:error, Error.t()}
  def derive_reliability(session, body) when is_map(body) do
    request(session, :post, "/api/v1/passport/reliability-derivation", [], body)
  end

  @doc """
  Projects a contextual room-moderation passport. `body` is the contract's
  room-moderation projection request; it is sent as-is with the workload bearer.
  """
  @spec project_room_moderation(GenServer.server(), map()) :: {:ok, map()} | {:error, Error.t()}
  def project_room_moderation(session, body) when is_map(body) do
    request(session, :post, "/api/v1/passport/room-moderation-projection", [], body)
  end

  # --- helpers ----------------------------------------------------------------

  @doc "Generates a contract-valid idempotency key (32 chars, 192 bits)."
  @spec idempotency_key() :: String.t()
  def idempotency_key do
    24
    |> :crypto.strong_rand_bytes()
    |> Base.url_encode64(padding: false)
  end

  # Identifiers are opaque UTF-8, possibly URI-shaped; each is encoded as
  # exactly one path segment so embedded %2F stays encoded.
  defp encode_segment(id) when is_binary(id) do
    URI.encode(id, &URI.char_unreserved?/1)
  end

  defp encode_body(nil), do: nil
  defp encode_body(body) when is_binary(body), do: body
  defp encode_body(body), do: body |> :json.encode(&encode_value/2) |> IO.iodata_to_binary()

  # `:json` writes the atom `nil` as the string "nil"; JSON has `null`.
  defp encode_value(nil, _encoder), do: "null"
  defp encode_value(value, encoder), do: :json.encode_value(value, encoder)
end
