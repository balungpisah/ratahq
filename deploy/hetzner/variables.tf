variable "location" {
  description = "Hetzner location for the shared development hosts."
  type        = string
  default     = "hel1"
}

variable "server_type" {
  description = "Initial low-cost shared VPS profile."
  type        = string
  default     = "cx23"
}

variable "admin_ssh_key_name" {
  description = "Existing Hetzner SSH key injected for emergency root bootstrap access."
  type        = string
  default     = "sabrang-admin"
}

variable "admin_ssh_public_key" {
  description = "Public key installed for the non-root sabrang administrator."
  type        = string
}

variable "admin_cidrs" {
  description = "Exact public CIDRs permitted to reach SSH on either host."
  type        = list(string)

  validation {
    condition     = length(var.admin_cidrs) > 0
    error_message = "At least one administrator CIDR is required."
  }
}
