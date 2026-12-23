defmodule RatahqConsumer.Client do
  @moduledoc """
  Connection details for one consumer credential against one origin.

  Options:

  - `:origin` — base URL, for example `"https://ratahq.internal"` (required)
  - `:credentials` — `%RatahqConsumer.Credentials{}` (required)
  - `:token_audience` — defaults to `"<origin>/api/v1/token"`; only a
    loopback `http` origin may name another host, and the path never varies
  - `:cacerts` / `:cacertfile` — the pinned private CA (DER list or PEM
    file). TLS verification is always `verify_peer`; the SDK never
    disables it
  - `:ssl_opts` — handshake tuning only (`:versions`, `:ciphers`,
    `:signature_algs`, `:signature_algs_cert`, `:supported_groups`,
    `:eccs`, `:log_level`). Any other key, including `:verify_fun`, is
    refused so the pinned CA cannot be bypassed
  - `:transport` — injectable for tests: a function taking
    `{method, url, headers, body}` and returning
    `{:ok, {status, headers, body}}` or `{:error, reason}`
  - `:now` — injectable unix-seconds clock for tests
  """

  alias RatahqConsumer.{Credentials, Error}

  @enforce_keys [:origin, :credentials, :token_audience]
  defstruct [:origin, :credentials, :token_audience, :transport, :now, http_opts: []]

  @type t :: %__MODULE__{
          origin: String.t(),
          credentials: Credentials.t(),
          token_audience: String.t(),
          transport: fun() | nil,
          now: fun() | nil,
          http_opts: keyword()
        }

  @spec new(keyword()) :: {:ok, t()} | {:error, Error.t()}
  def new(opts) do
    with {:ok, origin} <- fetch_origin(opts),
         {:ok, credentials} <- fetch_credentials(opts),
         {:ok, audience} <- token_audience(opts, origin),
         :ok <- check_ssl_opts(opts) do
      {:ok,
       %__MODULE__{
         origin: origin,
         credentials: credentials,
         token_audience: audience,
         transport: Keyword.get(opts, :transport),
         now: Keyword.get(opts, :now),
         http_opts: Keyword.take(opts, [:cacerts, :cacertfile, :ssl_opts])
       }}
    end
  end

  defp fetch_origin(opts) do
    case Keyword.get(opts, :origin) do
      origin when is_binary(origin) ->
        if origin_base?(origin) and URI.parse(origin).path in [nil, "", "/"] do
          {:ok, String.trim_trailing(origin, "/")}
        else
          {:error, Error.local(:invalid_origin)}
        end

      _ ->
        {:error, Error.local(:missing_origin)}
    end
  end

  defp fetch_credentials(opts) do
    case Keyword.get(opts, :credentials) do
      %Credentials{} = credentials -> {:ok, credentials}
      _ -> {:error, Error.local(:missing_credentials)}
    end
  end

  defp token_audience(opts, origin) do
    audience = Keyword.get(opts, :token_audience, origin <> "/api/v1/token")

    with true <- is_binary(audience),
         true <- https_base?(audience) and URI.parse(audience).path == "/api/v1/token",
         true <- own_audience?(URI.parse(origin), URI.parse(audience)) do
      {:ok, audience}
    else
      _ -> {:error, Error.local(:invalid_token_audience)}
    end
  end

  # A loopback http origin fronts a service known by its https name.
  defp own_audience?(%URI{scheme: "http"}, _audience), do: true

  defp own_audience?(origin, audience) do
    String.downcase(origin.host) == String.downcase(audience.host) and
      origin.port == audience.port
  end

  # Paths are appended to the origin by concatenation, so a query,
  # fragment, or userinfo would swallow or redirect every request path.
  # Check with :uri_string too: it refuses malformed authorities that
  # URI.parse tolerates (whitespace, "host:443:80").
  defp origin_base?(raw) do
    uri = URI.parse(raw)

    (uri.scheme == "https" or (uri.scheme == "http" and loopback_host?(uri.host))) and
      is_binary(uri.host) and uri.host != "" and
      is_nil(uri.query) and is_nil(uri.fragment) and is_nil(uri.userinfo) and
      is_map(:uri_string.parse(raw)) and not String.match?(raw, ~r/[\s\\]/)
  end

  defp https_base?(raw) do
    uri = URI.parse(raw)

    uri.scheme == "https" and is_binary(uri.host) and uri.host != "" and
      is_nil(uri.query) and is_nil(uri.fragment) and is_nil(uri.userinfo) and
      is_map(:uri_string.parse(raw)) and not String.match?(raw, ~r/[\s\\]/)
  end

  defp loopback_host?(host) when host in ["localhost", "127.0.0.1", "::1", "[::1]"], do: true
  defp loopback_host?(_), do: false

  defp check_ssl_opts(opts) do
    ssl_opts = Keyword.get(opts, :ssl_opts, [])
    allowed = RatahqConsumer.HTTP.allowed_ssl_opts()

    cond do
      not Keyword.keyword?(ssl_opts) ->
        {:error, Error.local(:invalid_ssl_opts)}

      key = Enum.find(Keyword.keys(ssl_opts), &(&1 not in allowed)) ->
        {:error, Error.local({:unsupported_ssl_opt, key})}

      true ->
        :ok
    end
  end
end
