# AGENTS.md

Guidance for coding agents working in this repository. Read this first; it
should be enough to navigate and validate changes without asking.

## What this is

A cross-platform Rust GUI (egui/eframe) for OpenConnect VPNs. Layers:

```text
src/
  domain/          pure rules: credentials, server, protocol, states
  application/     ports: VpnBackend, VpnSession
  infrastructure/  adapters: openconnect backend + platform/{linux,macos,windows}
  ui/              egui app, theme (palette), widgets
  i18n.rs          catalogs for 9 languages
tests/             BDD scenarios (given_when_then names)
```

The UI depends only on `VpnBackend`; operating-system detail lives behind
`infrastructure::platform::Platform`. See `GLOSSARY.md` for vocabulary and
`docs/ARCHITECTURE.md` for the design.

## Validation (run before finishing any change)

```bash
cargo fmt --all
cargo test --all-targets
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

On a machine without a VPN, you can still exercise diagnostics:

```bash
cargo run -- --doctor    # capability report; exit 1 if not ready
cargo run -- --version
```

## Invariants (do not regress)

- **The password never appears in process arguments.** It goes to OpenConnect
  over `stdin`. Keep it that way.
- **User input never becomes an option.** Server validation rejects values that
  start with `-` (see `ServerAddress::parse`).
- **Disconnect validates identity first.** Only kill a PID whose process token
  matches the stored session record; never trust a bare PID.
- **State lives in a per-user 0700 directory**, written atomically without
  following symlinks.
- **One source of user-facing text.** The domain returns enums; only `i18n`
  produces strings. Add new strings to every catalog and extend the
  completeness test in `tests/localization.rs`.
- **Colors come from the palette.** Do not hardcode `Color32` values in
  widgets/app code; use `colors::palette_for(ui.visuals().dark_mode)`.

## Conventions

- Tests use `given_<context>_when_<action>_then_<outcome>` names.
- Keep changes small and layered: domain → application → infrastructure → ui.
- Prefer platform seams (`Platform`) over `cfg!` sprinkling in the backend.
- Run `cargo fmt` before committing; clippy must be warning-free.
