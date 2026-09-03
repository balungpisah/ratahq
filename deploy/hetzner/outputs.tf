output "ci_ipv4" {
  description = "Public IPv4 address of the shared CI host."
  value       = hcloud_server.ci.ipv4_address
}

output "development_ipv4" {
  description = "Public IPv4 address of the development application host."
  value       = hcloud_server.development.ipv4_address
}

output "development_private_edge" {
  description = "Private consumer edge: name and address reachable only inside the cloud network."
  value       = "ratahq.internal -> ${hcloud_server_network.development.ip}"
}
