defmodule RatahqConsumer.HTTP do
  @moduledoc false

  # :httpc transport. The service pins a private CA, so callers supply
  # `cacerts` (DER list) or `cacertfile`. Responses are bounded to
  # @max_response_bytes — enforced on the buffered body; :httpc does not
  # deliver a status code in streaming mode, so streaming cannot replace
  # this check without losing typed problem handling.

  alias RatahqConsumer.Error

  @max_response_bytes 4 * 1024 * 1024
  @request_timeout 30_000

  @type request ::
          {method :: atom(), url :: String.t(), headers :: [{String.t(), String.t()}],
           body :: binary() | nil}

  @spec request(request(), keyword()) ::
          {:ok, non_neg_integer(), [{String.t(), String.t()}], binary()}
          | {:error, Error.t()}
  def request({method, url, headers, body}, opts) do
    http_request = build_request(url, headers, body)
    http_opts = [timeout: @request_timeout, ssl: ssl_opts(opts)]
    request_opts = [body_format: :binary, full_result: true]

    case :httpc.request(method, http_request, http_opts, request_opts) do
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
    # Caller ssl_opts merge under the forced verify_peer — the option exists
    # for pinning/timeouts, never for disabling verification.
    opts
    |> Keyword.get(:ssl_opts, [])
    |> Keyword.merge(verify: :verify_peer)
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
