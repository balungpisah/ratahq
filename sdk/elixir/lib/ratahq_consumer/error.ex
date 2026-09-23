defmodule RatahqConsumer.Error do
  @moduledoc """
  Typed error for every failure the client can produce.

  API failures carry the problem+json fields the service returns: `code`
  (from the closed registry in `problem-types.json`), `status`, `type`,
  and `request_id` for support. Local failures carry a `:reason` only.
  """

  defexception [:message, :code, :status, :type, :request_id, :reason]

  @type t :: %__MODULE__{
          message: String.t(),
          code: String.t() | nil,
          status: non_neg_integer() | nil,
          type: String.t() | nil,
          request_id: String.t() | nil,
          reason: term() | nil
        }

  @doc false
  def problem(status, body) do
    decoded = safe_decode(IO.iodata_to_binary(body))

    %__MODULE__{
      message: decoded["title"] || decoded["detail"] || "HTTP #{status}",
      code: decoded["code"],
      status: status,
      type: decoded["type"],
      request_id: decoded["request_id"]
    }
  end

  @doc false
  def local(reason) do
    %__MODULE__{message: format(reason), reason: reason}
  end

  defp safe_decode(body) do
    case :json.decode(body) do
      decoded when is_map(decoded) -> decoded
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
