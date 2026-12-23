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

  @doc """
  Generates a fresh credential for `client_id` / `key_id` with a random
  32-byte Ed25519 seed — the pure-Elixir equivalent of
  `ratahq-consumer key generate`.

  Persist the result with `save/2`, which writes
  `{"client_id","key_id","seed"}` at 0600 and never overwrites.
  """
  @spec generate(String.t(), String.t()) :: {:ok, t()} | {:error, RatahqConsumer.Error.t()}
  def generate(client_id, key_id)
      when is_binary(client_id) and is_binary(key_id) and client_id != "" and key_id != "" do
    new(client_id, key_id, :crypto.strong_rand_bytes(32))
  end

  def generate(_client_id, _key_id), do: {:error, RatahqConsumer.Error.local(:invalid_credential)}

  @doc "Returns the base64url (unpadded) verifying key — the half you hand to onboarding."
  @spec verifying_key(t()) :: String.t()
  def verifying_key(%__MODULE__{public_key: public_key}),
    do: Base.url_encode64(public_key, padding: false)

  @doc """
  Writes the credential file (`{"client_id","key_id","seed"}`) at 0600.

  Refuses to overwrite an existing path — a second seed does not replace the
  approved credential, it produces a different, unapproved key. The directory
  must be writable and its file system must support hard links. The seed is
  base64url-encoded without padding to match `Credential::save_new`.
  """
  @spec save(t(), Path.t()) :: :ok | {:error, RatahqConsumer.Error.t()}
  def save(%__MODULE__{} = credentials, path) do
    body =
      :json.encode(%{
        "client_id" => credentials.client_id,
        "key_id" => credentials.key_id,
        "seed" => Base.url_encode64(extract_seed(credentials), padding: false)
      })

    case write_new(path, body) do
      :ok -> :ok
      {:error, reason} -> {:error, RatahqConsumer.Error.local({:credential_file, reason})}
    end
  end

  # OTP stores an ed25519 private key as seed || public; the first 32 bytes
  # are the seed we must round-trip.
  defp extract_seed(%__MODULE__{private_key: private_key})
       when is_binary(private_key) and byte_size(private_key) == 64,
       do: binary_part(private_key, 0, 32)

  defp extract_seed(%__MODULE__{private_key: private_key})
       when byte_size(private_key) == 32,
       do: private_key

  # OTP cannot create a file with a chosen mode, so the file is written inside a new directory
  # that only this user can enter, then hard-linked into place. The link fails if anything,
  # including a dangling symbolic link, is already at `path`.
  defp write_new(path, body) do
    suffix = Base.url_encode64(:crypto.strong_rand_bytes(16), padding: false)
    directory = Path.join(Path.dirname(path), ".#{Path.basename(path)}.#{suffix}.tmp")
    temporary = Path.join(directory, "credential")

    with :ok <- File.mkdir(directory) do
      try do
        with :ok <- File.chmod(directory, 0o700),
             :ok <- write_private(temporary, body) do
          File.ln(temporary, path)
        end
      after
        File.rm(temporary)
        File.rmdir(directory)
      end
    end
  end

  defp write_private(path, body) do
    with {:ok, io} <- :file.open(path, [:write, :exclusive, :raw]) do
      try do
        with :ok <- File.chmod(path, 0o600),
             :ok <- :file.write(io, body) do
          :file.sync(io)
        end
      after
        :file.close(io)
      end
    end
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
