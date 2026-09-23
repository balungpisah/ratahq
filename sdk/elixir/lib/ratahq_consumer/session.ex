defmodule RatahqConsumer.Session do
  @moduledoc """
  An owned process holding a `%RatahqConsumer.Client{}` plus the cached
  bearer token.

  Tokens are cached until `expires_at - 30s` and refreshed once, in the
  process, so concurrent callers share one token endpoint round-trip.
  All API calls go through the session so authentication stays inside
  this module.
  """

  use GenServer

  alias RatahqConsumer.{Assertion, Client, Error, HTTP}

  @refresh_skew_seconds 30
  @assertion_type "urn:ietf:params:oauth:client-assertion-type:jwt-bearer"

  defstruct [:client, :token, :token_expires_at]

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
  def token(session), do: GenServer.call(session, :token)

  @impl true
  def handle_call(:token, _from, state) do
    case ensure_token(state) do
      {:ok, token, state} -> {:reply, {:ok, token}, state}
      {:error, error} -> {:reply, {:error, error}, state}
    end
  end

  def handle_call({:api, method, path, headers, body}, _from, state) do
    with {:ok, token, state} <- ensure_token(state),
         {:ok, status, _resp_headers, resp_body} <-
           dispatch(
             state.client,
             method,
             path,
             [{"authorization", "Bearer " <> token} | headers],
             body
           ) do
      {:reply, decode_response(status, resp_body), state}
    else
      {:error, %Error{} = error} -> {:reply, {:error, error}, state}
    end
  end

  defp ensure_token(%{token: token, token_expires_at: expires_at} = state)
       when is_binary(token) do
    if now(state.client) + @refresh_skew_seconds < expires_at do
      {:ok, token, state}
    else
      mint(state)
    end
  end

  defp ensure_token(state), do: mint(state)

  defp mint(state) do
    client = state.client
    assertion = Assertion.sign(client.credentials, client.token_audience, now(client))

    body =
      :json.encode(%{
        "client_id" => client.credentials.client_id,
        "client_assertion_type" => @assertion_type,
        "client_assertion" => assertion
      })

    with {:ok, status, _headers, resp_body} <-
           dispatch(
             client,
             :post,
             "/api/v1/token",
             [{"content-type", "application/json"}],
             IO.iodata_to_binary(body)
           ),
         {:ok, decoded} <- decode_response(status, resp_body),
         {:ok, token, expires_at} <- fetch_token_fields(decoded) do
      {:ok, token, %{state | token: token, token_expires_at: expires_at}}
    end
  end

  defp fetch_token_fields(%{"access_token" => token, "expires_at" => expires_at})
       when is_binary(token) and is_integer(expires_at) do
    {:ok, token, expires_at}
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

  defp decode_response(status, body) when status in 200..299 do
    case IO.iodata_to_binary(body) do
      "" ->
        {:ok, %{}}

      binary ->
        case :json.decode(binary) do
          decoded when is_map(decoded) -> {:ok, decoded}
          _ -> {:error, Error.local(:invalid_response_body)}
        end
    end
  rescue
    _ -> {:error, Error.local(:invalid_response_body)}
  end

  defp decode_response(status, body), do: {:error, Error.problem(status, body)}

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
    GenServer.call(session, {:api, method, path, headers, encoded})
  end

  @doc "Submits a typed claim. Requires the owner presentation grant id."
  @spec submit_typed_claim(GenServer.server(), map(), String.t(), keyword()) ::
          {:ok, map()} | {:error, Error.t()}
  def submit_typed_claim(session, claim, owner_presentation_grant_id, opts \\ []) do
    request(
      session,
      :post,
      "/api/v1/contribution/typed-claims",
      [
        {"idempotency-key", Keyword.get(opts, :idempotency_key, idempotency_key())},
        {"owner-presentation-grant-id", owner_presentation_grant_id}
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

  @doc "Reads a claim's dispute state."
  @spec dispute_state(GenServer.server(), String.t()) :: {:ok, map()} | {:error, Error.t()}
  def dispute_state(session, claim_id) do
    request(
      session,
      :get,
      "/api/v1/contribution/claims/#{encode_segment(claim_id)}/dispute-state"
    )
  end

  @doc """
  Reads one page of a subject's passport projection.

  Options: `:limit` (1..200), `:after_claim_id` (a `next_cursor` from a
  previous page). Returns the decoded page — the cursor rides in the
  response body's `next_cursor` field.
  """
  @spec projection(GenServer.server(), String.t(), keyword()) ::
          {:ok, map()} | {:error, Error.t()}
  def projection(session, subject, opts \\ []) do
    query =
      URI.encode_query(
        Enum.reject(
          [
            {"limit", opts |> Keyword.get(:limit) |> then(&if(&1, do: to_string(&1)))},
            {"after_claim_id", Keyword.get(opts, :after_claim_id)}
          ],
          fn {_k, v} -> is_nil(v) end
        )
      )

    suffix = if query == "", do: "", else: "?" <> query

    request(
      session,
      :get,
      "/api/v1/passport/subjects/#{encode_segment(subject)}/projection" <> suffix
    )
  end

  @doc "Fetches a management operation's current state."
  @spec operation(GenServer.server(), String.t()) :: {:ok, map()} | {:error, Error.t()}
  def operation(session, operation_id) do
    request(session, :get, "/api/v1/management/operations/#{encode_segment(operation_id)}")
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
  defp encode_body(body), do: body |> :json.encode() |> IO.iodata_to_binary()
end
