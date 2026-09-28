defmodule RatahqConsumer.MixProject do
  use Mix.Project

  def project do
    [
      app: :ratahq_consumer,
      version: "0.1.0",
      elixir: "~> 1.18",
      start_permanent: Mix.env() == :prod,
      deps: [{:mint, "~> 1.10.1"}],
      description: "Thin first-party client for the RataHQ production-consumer-v1 API",
      package: package()
    ]
  end

  def application do
    [
      extra_applications: [:logger, :ssl, :crypto, :public_key]
    ]
  end

  defp package do
    [
      licenses: ["Apache-2.0"],
      files: ~w(lib mix.exs README.md)
    ]
  end
end
