defmodule RatahqConsumer.HTTP do
  @moduledoc false

  # Mint emits response data incrementally for every status and framing mode.
  # Each request owns its connection, so slow reads cannot queue token mints.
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

  @type request ::
          {method :: atom(), url :: String.t(), headers :: [{String.t(), String.t()}],
           body :: binary() | nil}

  @spec request(request(), keyword()) ::
          {:ok, non_neg_integer(), [{String.t(), String.t()}], binary()}
          | {:error, Error.t()}
  def request({method, url, headers, body}, opts) do
    uri = URI.parse(url)
    scheme = if uri.scheme == "https", do: :https, else: :http
    deadline = System.monotonic_time(:millisecond) + @request_timeout
    transport_opts = if scheme == :https, do: ssl_opts(opts), else: []

    connect_opts = [
      protocols: [:http1],
      mode: :passive,
      max_header_list_size: 10_240,
      transport_opts: Keyword.put(transport_opts, :timeout, @connect_timeout)
    ]

    case Mint.HTTP.connect(scheme, uri.host, uri.port, connect_opts) do
      {:ok, conn} ->
        try do
          path = (uri.path || "/") <> if(uri.query, do: "?" <> uri.query, else: "")

          has_content_type =
            Enum.any?(headers, fn {name, _} -> String.downcase(name) == "content-type" end)

          headers =
            if body && !has_content_type,
              do: [{"content-type", "application/json"} | headers],
              else: headers

          case Mint.HTTP.request(
                 conn,
                 method |> Atom.to_string() |> String.upcase(),
                 path,
                 headers,
                 body
               ) do
            {:ok, conn, ref} -> receive_response(conn, ref, deadline, {nil, [], [], 0})
            {:error, _conn, reason} -> {:error, Error.local({:transport, reason})}
          end
        after
          Mint.HTTP.close(conn)
        end

      {:error, reason} ->
        {:error, Error.local({:transport, reason})}
    end
  end

  defp receive_response(conn, ref, deadline, state) do
    remaining = deadline - System.monotonic_time(:millisecond)

    if remaining <= 0 do
      {:error, Error.local(:timeout)}
    else
      case Mint.HTTP.recv(conn, 0, remaining) do
        {:ok, conn, responses} ->
          case consume(responses, ref, state) do
            {:continue, state} -> receive_response(conn, ref, deadline, state)
            result -> result
          end

        {:error, _conn, reason, _responses} ->
          {:error, Error.local({:transport, reason})}
      end
    end
  end

  defp consume([], _ref, state), do: {:continue, state}

  defp consume([{:status, ref, status} | rest], ref, {_, headers, chunks, size}),
    do: consume(rest, ref, {status, headers, chunks, size})

  defp consume([{:headers, ref, headers} | rest], ref, {status, previous, chunks, size}) do
    oversized =
      Enum.any?(headers, fn
        {"content-length", length} ->
          case Integer.parse(length) do
            {length, ""} -> length > @max_response_bytes
            _ -> false
          end

        _ ->
          false
      end)

    header_bytes =
      Enum.reduce(previous ++ headers, 0, fn {name, value}, sum ->
        sum + byte_size(name) + byte_size(value) + 4
      end)

    cond do
      oversized -> {:error, Error.local(:response_too_large)}
      header_bytes > 10_240 -> {:error, Error.local(:response_headers_too_large)}
      true -> consume(rest, ref, {status, previous ++ headers, chunks, size})
    end
  end

  defp consume([{:data, ref, data} | rest], ref, {status, headers, chunks, size}) do
    if byte_size(data) > @max_response_bytes - size do
      {:error, Error.local(:response_too_large)}
    else
      consume(rest, ref, {status, headers, retain_chunk(chunks, data), size + byte_size(data)})
    end
  end

  defp consume([{:done, ref} | _], ref, {status, headers, chunks, _size}),
    do: {:ok, status, headers, chunks |> Enum.reverse() |> IO.iodata_to_binary()}

  # Coalesce tiny fragments so the body limit also bounds list overhead; copy
  # new chunks so a small sub-binary cannot retain a large transport buffer.
  defp retain_chunk(chunks, ""), do: chunks

  defp retain_chunk([head | tail], data) when byte_size(head) + byte_size(data) <= 16_384,
    do: [head <> data | tail]

  defp retain_chunk(chunks, data), do: [:binary.copy(data) | chunks]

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
