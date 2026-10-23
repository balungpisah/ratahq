defmodule RatahqConsumer.Error do
  @moduledoc """
  Typed error for every failure the client can produce.

  API failures carry the problem+json fields the service returns: `code`
  (from the closed registry in `problem-types.json`), `status`, `type`,
  and `request_id` for support. Local failures carry a `:reason` only.
  """

  defexception [:message, :code, :status, :type, :request_id, :retry_after, :reason]

  @type t :: %__MODULE__{
          message: String.t(),
          code: String.t() | nil,
          status: non_neg_integer() | nil,
          type: String.t() | nil,
          request_id: String.t() | nil,
          retry_after: non_neg_integer() | nil,
          reason: term() | nil
        }

  @doc false
  def problem(status, body, headers \\ []) do
    decoded = safe_decode(IO.iodata_to_binary(body))

    %__MODULE__{
      message: decoded["title"] || decoded["detail"] || "HTTP #{status}",
      code: decoded["code"],
      status: status,
      type: decoded["type"],
      request_id: decoded["request_id"],
      retry_after: parse_retry_after(headers) || decoded["retry_after"]
    }
  end

  defp parse_retry_after(headers) when is_list(headers) do
    Enum.find_value(headers, fn
      {name, value} when is_binary(name) and is_binary(value) ->
        if String.downcase(name) == "retry-after" do
          case Integer.parse(String.trim(value)) do
            {seconds, ""} when seconds >= 0 -> seconds
            _ -> nil
          end
        end

      _ ->
        nil
    end)
  end

  defp parse_retry_after(_), do: nil
  @doc false
  def local(reason) do
    %__MODULE__{message: format(reason), reason: reason}
  end

  defp safe_decode(body) do
    case :json.decode(body, :ok, %{null: nil}) do
      {decoded, :ok, ""} when is_map(decoded) -> decoded
      _ -> %{}
    end
  rescue
    _ -> %{}
  end

  defp format(:timeout), do: "request timed out"
  defp format(:response_too_large), do: "response exceeded the 4 MiB bound"
  defp format({:transport, reason}), do: "transport failure: #{inspect(reason)}"
  defp format(reason), do: inspect(reason)
end
