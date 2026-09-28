alias RatahqConsumer.HTTP
{:ok, listener} = :gen_tcp.listen(0, [:binary, active: false, reuseaddr: true, ip: {127, 0, 0, 1}])
{:ok, {_, port}} = :inet.sockname(listener)
server = spawn(fn ->
  {:ok, socket} = :gen_tcp.accept(listener)
  {:ok, _} = :gen_tcp.recv(socket, 0, 2000)
  :ok = :gen_tcp.send(socket, "HTTP/1.1 200 OK\r\nContent-Length: 100000000\r\n\r\n")
  receive do :stop -> :gen_tcp.close(socket) end
end)
task = Task.async(fn -> HTTP.request({:get, "http://127.0.0.1:#{port}/", [], nil}, []) end)
result = Task.yield(task, 1000)
IO.inspect(result, label: "SDK result after oversized headers (nil means still buffering/waiting)")
send(server, :stop)
if result == nil, do: IO.inspect(Task.await(task, 2000), label: "SDK result after server closes")
:gen_tcp.close(listener)
