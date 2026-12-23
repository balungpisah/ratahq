defmodule RatahqConsumer.MixProject do
  use Mix.Project

  @version "0.1.0"
  @source_url "https://github.com/balungpisah/ratahq/tree/main/sdk/elixir"

  def project do
    [
      app: :ratahq_consumer,
      version: @version,
      elixir: "~> 1.18",
      start_permanent: Mix.env() == :prod,
      deps: deps(),
      description: "Thin first-party client for the RataHQ production-consumer-v1 API",
      package: package(),
      docs: docs()
    ]
  end

  def application do
    [
      extra_applications: [:logger, :ssl, :crypto, :public_key]
    ]
  end

  defp deps do
    [
      # 1.10.2 is CVE-2026-134902 / -140329 / -143856 / -144881 / -144982; the security floor is 1.12.0.
      {:mint, "~> 1.12.0"},
      {:ex_doc, ">= 0.0.0", only: :dev, runtime: false}
    ]
  end

  defp package do
    [
      name: "ratahq_consumer",
      licenses: ["Apache-2.0"],
      files: ~w(lib mix.exs README.md),
      maintainers: ["RataHQ"],
      links: %{
        "Contract" =>
          "https://github.com/balungpisah/ratahq/tree/main/api/production-consumer-v1",
        "Source" => @source_url
      }
    ]
  end

  defp docs do
    [
      main: "RatahqConsumer",
      source_url: @source_url,
      extras: ["README.md"]
    ]
  end
end
