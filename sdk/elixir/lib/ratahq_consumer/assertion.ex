defmodule RatahqConsumer.Assertion do
  @moduledoc """
  EdDSA client assertion for the token endpoint.

  A self-signed JWT: `EdDSA` over `base64url(header) <> "." <>
  base64url(payload)`. The service requires `iss == sub == client_id`,
  `aud` equal to the token endpoint URL, `exp - iat <= 300` seconds, a
  recent `iat`, and a single-use `jti` per client. This module mints a
  120-second assertion with a fresh random `jti` per call.
  """

  alias RatahqConsumer.Credentials

  @assertion_lifetime_seconds 120

  @doc """
  Signs a client assertion for `credentials` bound to `audience` at `now`
  (unix seconds).
  """
  @spec sign(Credentials.t(), String.t(), non_neg_integer()) :: String.t()
  def sign(%Credentials{} = credentials, audience, now) do
    header = %{"alg" => "EdDSA", "kid" => credentials.key_id, "typ" => "JWT"}

    payload = %{
      "iss" => credentials.client_id,
      "sub" => credentials.client_id,
      "aud" => audience,
      "iat" => now,
      "exp" => now + @assertion_lifetime_seconds,
      "jti" => random_id()
    }

    signing_input = encode_part(header) <> "." <> encode_part(payload)

    signature =
      :crypto.sign(:eddsa, :none, signing_input, [credentials.private_key, :ed25519])

    signing_input <> "." <> Base.url_encode64(signature, padding: false)
  end

  defp encode_part(term) do
    term
    |> :json.encode()
    |> IO.iodata_to_binary()
    |> Base.url_encode64(padding: false)
  end

  defp random_id do
    24
    |> :crypto.strong_rand_bytes()
    |> Base.url_encode64(padding: false)
  end
end
