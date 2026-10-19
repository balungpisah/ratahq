defmodule RatahqConsumer.Credentials do
  @moduledoc """
  Consumer credential issued at onboarding.

  The credential file is JSON with `client_id`, `key_id`, and `seed`
  (base64url, 32 bytes — the Ed25519 private key material). The seed never
  appears on the wire; it only signs client assertions.
  """

  @derive {Inspect, except: [:private_key]}
  @enforce_keys [:client_id, :key_id, :private_key, :public_key]
  defstruct [:client_id, :key_id, :private_key, :public_key]

  @type t :: %__MODULE__{
          client_id: String.t(),
          key_id: String.t(),
          private_key: binary(),
          public_key: binary()
        }

  @doc """
  Loads a credential file produced by onboarding.

  Returns `{:ok, credentials}` or `{:error, %RatahqConsumer.Error{}}`.
  """
  @spec load(Path.t()) :: {:ok, t()} | {:error, RatahqConsumer.Error.t()}
  def load(path) do
    with {:ok, raw} <- read_file(path),
         {:ok, decoded} <- decode_json(raw),
         {:ok, seed} <- fetch_seed(decoded) do
      build(decoded["client_id"], decoded["key_id"], seed)
    end
  end

  @doc """
  Builds credentials from parts, for callers that store secrets elsewhere.

  `seed` is the 32-byte Ed25519 seed binary.
  """
  @spec new(String.t(), String.t(), binary()) :: {:ok, t()} | {:error, RatahqConsumer.Error.t()}
  def new(client_id, key_id, seed) when is_binary(seed) do
    build(client_id, key_id, seed)
  end

  defp build(client_id, key_id, seed)
       when is_binary(client_id) and is_binary(key_id) and byte_size(seed) == 32 do
    {public_key, private_key} = :crypto.generate_key(:eddsa, :ed25519, seed)

    {:ok,
     %__MODULE__{
       client_id: client_id,
       key_id: key_id,
       private_key: private_key,
       public_key: public_key
     }}
  end

  defp build(_client_id, _key_id, _seed) do
    {:error, RatahqConsumer.Error.local(:invalid_credential)}
  end

  defp read_file(path) do
    with :ok <- check_permissions(path),
         {:ok, raw} <- File.read(path) do
      {:ok, raw}
    else
      {:error, %RatahqConsumer.Error{}} = err -> err
      {:error, reason} -> {:error, RatahqConsumer.Error.local({:credential_file, reason})}
    end
  end

  defp check_permissions(path) do
    case :os.type() do
      {:unix, _} ->
        case File.stat(path) do
          {:ok, %File.Stat{mode: mode}} ->
            if Bitwise.band(mode, 0o077) != 0 do
              {:error, RatahqConsumer.Error.local(:insecure_credential_permissions)}
            else
              :ok
            end

          {:error, reason} ->
            {:error, RatahqConsumer.Error.local({:credential_file, reason})}
        end

      _ ->
        :ok
    end
  end

  defp decode_json(raw) do
    {:ok, :json.decode(raw)}
  rescue
    _ -> {:error, RatahqConsumer.Error.local(:invalid_credential)}
  end

  defp fetch_seed(%{"seed" => seed}) when is_binary(seed) do
    case Base.url_decode64(seed, padding: false) do
      {:ok, decoded} -> {:ok, decoded}
      :error -> {:error, RatahqConsumer.Error.local(:invalid_credential)}
    end
  end

  defp fetch_seed(_decoded), do: {:error, RatahqConsumer.Error.local(:invalid_credential)}
end
