output "ci_ipv4" {
  description = "Public IPv4 address of the shared CI host."
  value       = hcloud_server.ci.ipv4_address
}

output "development_ipv4" {
  description = "Public IPv4 address of the development application host."
  value       = hcloud_server.development.ipv4_address
}

output "development_temporary_domain" {
  description = "Free temporary DNS suffix; services use subdomains beneath this name."
  value       = "${replace(hcloud_server.development.ipv4_address, ".", "-")}.sslip.io"
}
