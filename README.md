# SigmaOS-mint

Linux Mint–compatible multicall CLI for SigmaOS's Debian track. It preserves
Mint muscle memory — `mintUpdate`, `mintUpgrade`, `mintBackup`, `mintInstall`,
`mintWelcome`, `mintDrivers`, `mintLocale`, `mintStick`, `mintMeta`,
`mintUploadPackage`, `mintReport`, and `timeshift` — by dispatching to
same-named backend tools, and ships a native re-implementation of the
mintUpdate model (`update` module) for hosts without the Mint stack.

- **Language:** Rust · **Maturity:** Implemented
- **Implementation:** Rust crate — 3 source file(s), ~410 non-empty LOC
- **Tests:** `tests/` present

## CLI

Dispatch is argv[0]-aware: symlink or invoke under a Mint tool name and the
call routes to that backend; `mint <tool> [args]` does the same explicitly.

```sh
mintupdate            # refresh package lists
mintupgrade           # apply upgrades
mint <tool> [args]    # explicit dispatch
```

| Tool | Backend(s) tried |
|------|------------------|
| `mintupdate`, `mintupgrade` | `mintupdate` / `mintupgrade` |
| `mintbackup` | `mintbackup` |
| `mintinstall` | `mintinstall` |
| `mintwelcome` | `mintwelcome` |
| `mintdrivers` | `mintdrivers` |
| `mintlocale` | `mintlocale` |
| `mintstick` | `mintstick` |
| `mintmeta` | `mintmeta` |
| `mintuploadpack` | `mintuploadpack` |
| `mintreport` | `mintreport` |
| `timeshift` | `timeshift` |

An unrecognized or missing subcommand falls through to the `*` entry and runs
the `mintupdate` backend. Backend lookup order: `PATH`, then `/usr/sbin`,
`/sbin`, `/usr/bin`, `/usr/local/sbin`, `/usr/local/bin`. The first backend
found is executed and its exit status returned; if none is found the command
exits non-zero listing what was tried.

## update module

`src/update.rs` re-implements the mintUpdate flow over APT:

- `parse_sources` / `parse_source_line` — parse `deb`/`deb-src` one-line
  entries (comments ignored) from sources text supplied by the caller
- `parse_upgradable` — turn `apt list --upgradable` output into `PkgEntry`
  records with `PkgState` (`NotInstalled`, `Installed`, `Upgradable`,
  `Held`, `Available`)
- `select_upgradable` — mark every upgradable package selected, respecting holds
- `summarize` — count packages per `PkgState`
- `apt_argv` — build the exact `apt-get` argv per `UpdateAction`:
  `Refresh` → `apt-get update`; `UpgradeSelected`/`UpgradeAll` →
  `apt-get [-s] install -y [--only-upgrade] <pkgs>`; `Simulate` → `apt-get -s install <pkgs>`

## Build & Test

```sh
cargo build
cargo test
cargo clippy -- -D warnings
cargo fmt --check
```

## What's next

- Declared next milestone: Hardware and runtime integration
- Harden edge cases, extend differential tests against the reference behavior, and wire the component into the ISO image / dependent suites.
- Agent entry points: `AGENTS.md` (rules), `STATUS.md` (current state + fleet connections), `COMPONENT.toml` (contract), `wiki/` (full docs).

## See Also

- [SigmaOS-apt](https://github.com/AaryanSinghChauhan09/SigmaOS-apt) — APT frontend/backend model this dispatches through
- [SigmaOS-dpkg](https://github.com/AaryanSinghChauhan09/SigmaOS-dpkg) — dpkg layer under APT
- [SigmaOS-pkgs-deb](https://github.com/AaryanSinghChauhan09/SigmaOS-pkgs-deb) — SigmaOS Debian package repo (`trixie-sigmaos`) — SigmaOS Debian binary overlay repository tooling: reprepro trixie-sigmaos suite layout, signed .deb publish pipeline, and dpkg-deb validation
- [SigmaOS-update](https://github.com/AaryanSinghChauhan09/SigmaOS-update) — fleet update orchestration
- [SigmaOS-backup-manager](https://github.com/AaryanSinghChauhan09/SigmaOS-backup-manager) — backup domain `mintbackup`/`timeshift` map onto
