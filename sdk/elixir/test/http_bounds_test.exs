defmodule RatahqConsumer.HTTPBoundsTest do
  use ExUnit.Case, async: true

  alias RatahqConsumer.{Error, HTTP}
  @limit 4 * 1024 * 1024

  test "oversized Content-Length refuses before any body or EOF, including error statuses" do
    for status <- [200, 413] do
      assert_too_large("HTTP/1.1 #{status} Test\r\nContent-Length: 100000000\r\n\r\n")
    end
  end

  test "one unfinished oversized chunk cannot bypass the receive limit" do
    assert_too_large([
      "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n5f5e100\r\n",
      :binary.copy("x", @limit + 1)
    ])
  end

  test "many chunks are limited cumulatively before the terminating chunk" do
    chunk = :binary.copy("x", 65_536)
    chunks = List.duplicate(["10000\r\n", chunk, "\r\n"], 65)
    assert_too_large(["HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n", chunks])
  end

  test "close-delimited responses are limited without waiting for EOF" do
    for status <- [200, 413] do
      assert_too_large(["HTTP/1.0 #{status} Test\r\n\r\n", :binary.copy("x", @limit + 1)])
    end
  end

  test "oversized unfinished headers refuse before the body" do
    result = receive_response(["HTTP/1.1 200 OK\r\nX-Padding: ", :binary.copy("x", 10_241)])
    assert {:error, %Error{reason: {:transport, %Mint.HTTPError{}}}} = result
  end

  test "the exact body limit and small error responses retain status and bytes" do
    body = :binary.copy("x", @limit)

    assert {:ok, 200, _, ^body} =
             receive_response(["HTTP/1.1 200 OK\r\nContent-Length: #{@limit}\r\n\r\n", body])

    assert {:ok, 429, _, "busy"} =
             receive_response("HTTP/1.1 429 Busy\r\nContent-Length: 4\r\n\r\nbusy")
  end

  test "tiny fragments retain their original order across buffer boundaries" do
    body = :binary.copy("abcdef", 4_000)
    chunks = for <<byte <- body>>, do: ["1\r\n", <<byte>>, "\r\n"]

    assert {:ok, 200, _, ^body} =
             receive_response([
               "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n",
               chunks,
               "0\r\n\r\n"
             ])
  end

  defp assert_too_large(response) do
    assert {:error, %Error{reason: :response_too_large}} = receive_response(response)
  end

  defp receive_response(response) do
    {:ok, listener} = :gen_tcp.listen(0, [:binary, active: false, ip: {127, 0, 0, 1}])
    {:ok, {_, port}} = :inet.sockname(listener)

    server =
      spawn_link(fn ->
        {:ok, socket} = :gen_tcp.accept(listener)
        {:ok, _request} = :gen_tcp.recv(socket, 0, 5_000)
        # An early refusal may close the connection while send is still in progress.
        :gen_tcp.send(socket, response)

        receive do
          :release -> :gen_tcp.close(socket)
        after
          10_000 -> :gen_tcp.close(socket)
        end
      end)

    task = Task.async(fn -> HTTP.request({:get, "http://127.0.0.1:#{port}/", [], nil}, []) end)

    try do
      # The server never sends EOF; a buffered/post-download check cannot pass.
      Task.await(task, 5_000)
    after
      send(server, :release)
      :gen_tcp.close(listener)
    end
  end
end
