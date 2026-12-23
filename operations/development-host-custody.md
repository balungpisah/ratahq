# Host key custody

A RataHQ host holds secrets that the service and its operator need. This page names the kinds.
It is not a production-admission ceremony.

| Kind | What it is for |
| --- | --- |
| Service custody secrets | Derive member handles, authenticate stored records and evidence, sign the authority head, and protect browser sessions and history cursors |
| Signing seeds | Sign rosters and trust releases for a tenant |
| Workload client credentials | Let a registered client, including the manager, prove who it is |
| Operator and database credentials | Open the operator console and connect the service to its database |
| Backup decryption identity | Open an encrypted backup |

- Secrets are never committed to this repository, and never pasted into issues, pull requests,
  logs or evidence. Records may name a kind of secret, never its value.
- The operator of a host is responsible for the secrets on it: who may read them, where they are
  kept, and what happens when one must change.
- The detailed guide for a host is kept by its operator. Ask the operator before you change or
  move a secret.
