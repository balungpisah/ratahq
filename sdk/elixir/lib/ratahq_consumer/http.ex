defmodule RatahqConsumer.HTTP do
  @moduledoc false

  # :httpc transport. The service pins a private CA, so callers supply
  # `cacerts` (DER list) or `cacertfile`. Responses are bounded to
  # @max_response_bytes — enforced on the buffered body; :httpc does not
  # deliver a status code in streaming mode, so streaming cannot replace
  # this check without losing typed problem handling.

  alias RatahqConsumer.Error

  @max_response_bytes 4 * 1024 * 1024
  @connect_timeout 10_000
  @request_timeout 30_000

  # Caller ssl_opts may tune the handshake only. Anything that decides
  # trust (verify, verify_fun, cacerts, partial_chain,
  # customize_hostname_check, server_name_indication, ...) is not on
  # this list, so the pinned CA and hostname check always apply.
  @allowed_ssl_opts [
    :versions,
    :ciphers,
    :signature_algs,
    :signature_algs_cert,
    :supported_groups,
    :eccs,
    :log_level
  ]

  @doc false
  def allowed_ssl_opts, do: @allowed_ssl_opts

  @doc "Worst-case wall time of one request; the clock includes queueing."
  def max_request_ms, do: @request_timeout

  # :httpc queues a request behind busy keep-alive connections to the
  # same host, so the default profile (2 sessions) lets slow reads delay
  # everything else. Token mints get their own profile so an API read can
  # never delay (and time out) a mint; API reads get a wider pool.
  @profiles %{token: {:ratahq_consumer_token, 2}, api: {:ratahq_consumer_api, 32}}

  defp profile(pool) do
    {name, max_sessions} = Map.fetch!(@profiles, pool)

    case :inets.start(:httpc, profile: name) do
      {:ok, _pid} -> :ok = :httpc.set_options([max_sessions: max_sessions], name)
      {:error, {:already_started, _pid}} -> :ok
    end

    name
  end

  @type request ::
          {method :: atom(), url :: String.t(), headers :: [{String.t(), String.t()}],
           body :: binary() | nil}

  @spec request(request(), keyword()) ::
          {:ok, non_neg_integer(), [{String.t(), String.t()}], binary()}
          | {:error, Error.t()}
  def request({method, url, headers, body}, opts) do
    http_request = build_request(url, headers, body)
    # Never follow redirects: :httpc would re-send the body (a client
    # assertion or bearer-authenticated payload) to the Location target,
    # even across a downgrade to http://. A 3xx surfaces as a typed error.
    http_opts = [
      timeout: @request_timeout,
      connect_timeout: @connect_timeout,
      autoredirect: false,
      ssl: ssl_opts(opts)
    ]

    request_opts = [body_format: :binary, full_result: true]
    profile = profile(Keyword.get(opts, :pool, :api))

    case :httpc.request(method, http_request, http_opts, request_opts, profile) do
      {:ok, {{_version, status, _reason}, resp_headers, resp_body}} ->
        if byte_size(resp_body) > @max_response_bytes do
          {:error, Error.local(:response_too_large)}
        else
          {:ok, status, normalize_headers(resp_headers), resp_body}
        end

      {:error, reason} ->
        {:error, Error.local({:transport, reason})}
    end
  end

  defp build_request(url, headers, body) do
    url = String.to_charlist(url)

    headers =
      for {name, value} <- headers, do: {String.to_charlist(name), String.to_charlist(value)}

    case body do
      nil -> {url, headers}
      binary -> {url, headers, ~c"application/json", binary}
    end
  end

  defp normalize_headers(headers) do
    for {name, value} <- headers,
        do: {name |> List.to_string() |> String.downcase(), List.to_string(value)}
  end

  defp ssl_opts(opts) do
    # Only allowlisted caller keys survive; verify_peer and the CA are
    # always set here, never taken from the caller.
    opts
    |> Keyword.get(:ssl_opts, [])
    |> Keyword.take(@allowed_ssl_opts)
    |> Keyword.put(:verify, :verify_peer)
    |> put_ca(opts)
  end

  defp put_ca(ssl, opts) do
    cond do
      cacerts = Keyword.get(opts, :cacerts) ->
        Keyword.put(ssl, :cacerts, cacerts)

      path = Keyword.get(opts, :cacertfile) ->
        Keyword.put(ssl, :cacertfile, String.to_charlist(path))

      true ->
        ssl
    end
  end

  @doc false
  def effective_ssl_opts(opts), do: ssl_opts(opts)
end
