defmodule RatahqConsumer.Client do
  @moduledoc """
  Connection details for one consumer credential against one origin.

  Options:

  - `:origin` — base URL, for example `"https://ratahq.internal"` (required)
  - `:credentials` — `%RatahqConsumer.Credentials{}` (required)
  - `:token_audience` — defaults to `"<origin>/api/v1/token"`; the service
    requires exactly that path
  - `:cacerts` / `:cacertfile` — the pinned private CA (DER list or PEM
    file). TLS verification is always `verify_peer`; the SDK never
    disables it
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
         {:ok, audience} <- token_audience(opts, origin) do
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
        uri = URI.parse(origin)

        if uri.scheme == "https" and is_binary(uri.host) and uri.path in [nil, "", "/"] do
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
    uri = URI.parse(audience)

    if uri.scheme == "https" and uri.path == "/api/v1/token" do
      {:ok, audience}
    else
      {:error, Error.local(:invalid_token_audience)}
    end
  end
end
