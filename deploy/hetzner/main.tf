data "hcloud_ssh_key" "admin" {
  name = var.admin_ssh_key_name
}

resource "hcloud_network" "development" {
  name     = "sabrang-development"
  ip_range = "10.42.0.0/16"
}

resource "hcloud_network_subnet" "development" {
  network_id   = hcloud_network.development.id
  type         = "cloud"
  network_zone = "eu-central"
  ip_range     = "10.42.1.0/24"
}

resource "hcloud_firewall" "ci" {
  name = "sabrang-ci"

  rule {
    direction  = "in"
    protocol   = "tcp"
    port       = "22"
    source_ips = var.admin_cidrs
  }
}

resource "hcloud_firewall" "development" {
  name = "sabrang-development"

  rule {
    direction  = "in"
    protocol   = "tcp"
    port       = "22"
    source_ips = var.admin_cidrs
  }

  rule {
    direction  = "in"
    protocol   = "tcp"
    port       = "80"
    source_ips = ["0.0.0.0/0", "::/0"]
  }

  rule {
    direction  = "in"
    protocol   = "tcp"
    port       = "443"
    source_ips = ["0.0.0.0/0", "::/0"]
  }
}

resource "hcloud_server" "ci" {
  name        = "sabrang-ci-01"
  image       = "ubuntu-24.04"
  server_type = var.server_type
  location    = var.location
  ssh_keys    = [data.hcloud_ssh_key.admin.id]
  firewall_ids = [
    hcloud_firewall.ci.id,
  ]
  user_data = templatefile("${path.module}/cloud-init-ci.yaml.tftpl", {
    admin_ssh_public_key = var.admin_ssh_public_key
  })

  public_net {
    ipv4_enabled = true
    ipv6_enabled = true
  }

  labels = {
    environment = "development"
    role        = "ci"
    owner       = "sabrang"
  }

  lifecycle {
    ignore_changes = [user_data]
  }
}

resource "hcloud_server" "development" {
  name        = "sabrang-dev-01"
  image       = "ubuntu-24.04"
  server_type = var.server_type
  location    = var.location
  ssh_keys    = [data.hcloud_ssh_key.admin.id]
  backups     = true
  firewall_ids = [
    hcloud_firewall.development.id,
  ]
  user_data = templatefile("${path.module}/cloud-init-development.yaml.tftpl", {
    admin_ssh_public_key = var.admin_ssh_public_key
  })

  public_net {
    ipv4_enabled = true
    ipv6_enabled = true
  }

  labels = {
    environment = "development"
    role        = "application"
    owner       = "sabrang"
  }

  lifecycle {
    ignore_changes = [user_data]
  }
}

resource "hcloud_server_network" "ci" {
  server_id  = hcloud_server.ci.id
  network_id = hcloud_network.development.id
  ip         = "10.42.1.10"

  depends_on = [hcloud_network_subnet.development]
}

resource "hcloud_server_network" "development" {
  server_id  = hcloud_server.development.id
  network_id = hcloud_network.development.id
  ip         = "10.42.1.20"

  depends_on = [hcloud_network_subnet.development]
}
