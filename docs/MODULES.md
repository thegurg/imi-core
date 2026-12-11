# Module Registry — imi-core

## 1. Current layout

First-party modules live in `modules/<category>/<id>/` inside this repository
for ease of development. The machine-readable catalog is [`modules/index.toml`](../modules/index.toml),
generated from the manifests. Each entry records:

- `id`, `category`, `type`, `version`, `language`
- `path` relative to `modules/`
- `description`, `tags`

## 2. Categories / packs

| Pack | Purpose | Modules |
|------|---------|---------|
| `audit/` | Defensive Linux security checks | ssh-audit, fs-permissions, user-auth, firewall-audit, ssh-private-keys-audit |
| `triage/` | File and artifact analysis | python-audit, go-scan |
| `web/` | Web reconnaissance | web-recon |
| `forensic/` | External forensic tool bridges | nvox, gethisengine, exiftool-bridge, binwalk-bridge |
| `recon/` | Network discovery bridge (authorization-gated) | findarat |
| `ctf/` | CTF utilities | decoder-chain, rsa-check |
| `pwn/` | Exploit-facing ELF triage | pwn-checksec, rop-gadget, libc-identify |
| `rev/` | Reverse-engineering triage | rev-triage |
| `analytics/` | Heuristic classification and anomaly detection | url-classifier, log-anomaly |
| `utility/` | Self-hosted / small tools, adapter demos | seeds, container-demo |

## 3. Future: separate `imi-modules` repository

The long-term plan is to move first-party modules into a dedicated
**`imi-modules`** repository so the kernel and the module ecosystem version
independently:

```
imi-core/      # kernel only (crates/, docs/, tests/, profiles/)
imi-modules/   # all modules + registry index + module templates
```

Migration steps (not yet executed — modules stay here during active development):

1. Publish `imi-modules` with the current 13 modules and `index.toml`.
2. Add a `sync` script that copies `imi-core/modules/*` → `imi-modules/`.
3. Replace `imi-core/modules/` with a short README pointing to the new repo.
4. Teach `imi-core plugin install` to resolve registry ids to Git URLs.
5. Add CI to `imi-modules` that validates every manifest with `imi-core doctor`.

Until then, `modules/index.toml` is the authoritative local catalog.

## 4. Adding a module to the catalog

```bash
imi-core plugin new <category> <id> --lang <lang> --modules-dir modules
# edit manifest.json, implement bin/<entrypoint>
imi-core doctor <id> --modules-dir modules
# regenerate modules/index.toml from all manifests
```

## 5. Third-party modules

Anyone can publish a Git repo with `manifest.json` and a contract-speaking
entrypoint, then:

```bash
imi-core plugin install https://github.com/user/my-module.git
```

Or install by registry id from a catalog directory:

```bash
imi-core plugin install ssh-audit --registry-dir /home/persius/dev/imi-modules/modules
```
