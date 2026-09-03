# Sabrang development cloud on Hetzner

This OpenTofu stack owns the shared development CI host and the development application host.
It deliberately does not register GitHub runners, deploy applications, create application
secrets, or configure DNS. Those operations happen after the base hosts are reachable.

The initial profile uses two `cx23` shared x86 VPSs in Helsinki:

- `sabrang-ci-01`: repository runners, sequential builds, persistent Cargo/Docker caches;
- `sabrang-dev-01`: Docker Compose development deployments and PostgreSQL.

Both hosts join one private Hetzner network. Only the current administrator CIDR may reach SSH.
The development host exposes HTTPS only on the private network; no public HTTP or HTTPS rule
exists. Password and root SSH login are disabled;
the `sabrang` user has key-only sudo access. The application host enables Hetzner backups.
Cloud-init is immutable after server creation, so its `user_data` lifecycle is ignored for existing
hosts. Template changes apply to replacement hosts; apply equivalent changes explicitly to a live
host when replacement is not intended.

## Apply

The provider reads `HCLOUD_TOKEN`; never put the token in this directory or a `.tfvars` file.

```sh
cd deploy/hetzner
export HCLOUD_TOKEN='set in the shell, never commit it'
tofu init
tofu plan -out=sabrang.tfplan \
  -var='admin_ssh_public_key=ssh-ed25519 ...' \
  -var='admin_cidrs=["203.0.113.10/32"]'
tofu apply sabrang.tfplan
```

State is local in this first bootstrap and is ignored by Git. Before a second operator or automated
infrastructure changes are admitted, move state to a locked encrypted remote backend. Do not run
concurrent applies against local state.
