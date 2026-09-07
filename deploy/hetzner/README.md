# Sabrang development cloud on Hetzner

This OpenTofu stack owns the shared development CI host and the development application host.
It deliberately does not register GitHub runners, deploy applications, create application
secrets, or configure DNS. Those operations happen after the base hosts are reachable.

The initial profile uses two `cx23` shared x86 VPSs in Helsinki:

- `sabrang-ci-01`: GitHub Actions verification runner (`sabrang-ci`), sequential builds,
  persistent Cargo/Docker caches. Public SSH from the administrator CIDR only. **Not** on the
  application private network (T08: untrusted jobs must not reach `sabrang-dev-01`).
- `sabrang-dev-01`: Docker Compose development deployments and PostgreSQL.

Only `sabrang-dev-01` joins the private Hetzner network (`10.42.1.20`). Hetzner Cloud firewalls
filter the public interface only, so attaching CI to that subnet would expose the application
edge to pull-request jobs. Only the current administrator CIDR may reach SSH.
The development host exposes HTTPS only on the private network; no public HTTP or HTTPS rule
exists. That is asserted by `scripts/development/check-firewall-posture.py`, which reads the
live firewall and fails closed on any wildcard source or any port beyond SSH. Run it after any
firewall change: this file stated the same sentence while tcp/80, tcp/443 and udp/443 stood
open to `0.0.0.0/0` from 2026-09-02 to 2026-09-07, and nothing in the repository noticed. Password and root SSH login are disabled;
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
