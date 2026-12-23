# Runs one document's Elixir examples in order, as written, each seeing the names bound by the
# ones before it. Usage: run-examples.exs <example.exs>...
{:ok, _} = Application.ensure_all_started(:ratahq_consumer)
read = fn name -> :json.decode(File.read!(name), :ok, %{null: nil}) |> elem(0) end
handle = System.fetch_env!("MEMBERSHIP_HANDLE")

# What an integrator already has in scope. Any other free name fails to compile.
scope = [
  grant_id: System.fetch_env!("GRANT_ID"),
  recipient_id: "app-consumer",
  start: 1_700_000_000,
  end_: 1_800_000_000,
  period_start: 1_700_000_000,
  period_end: 1_800_000_000,
  claim_id: "claim-example-0001",
  claim: read.("claim.json"),
  epoch: 1,
  client_id: "client-example",
  key_id: "key-example-1",
  actor_handle: handle,
  subject_handle: handle,
  occurred_at: 1_798_761_000,
  expires_at: 1_830_297_600
]

# `answer["field"]` yields nil for a field the answer does not have; make it fail instead.
strict = fn
  {{:., _, [Access, :get]}, meta, [container, key]} when is_binary(key) ->
    {{:., meta, [{:__aliases__, meta, [:Map]}, :fetch!]}, meta, [container, key]}

  node ->
    node
end

Enum.reduce(System.argv(), scope, fn path, scope ->
  if File.read!(path) =~ "Credentials.save(", do: File.rm("consumer.json")
  code = path |> File.read!() |> Code.string_to_quoted!(file: path) |> Macro.prewalk(strict)
  {_, scope} = Code.eval_quoted(code, scope, file: path)
  scope
end)
