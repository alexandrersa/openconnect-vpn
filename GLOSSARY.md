# Glossary

Ubiquitous language for this project. Use these terms in code, tests, commits,
and documentation. When a term below maps to a code identifier, prefer the
identifier in code and the term in prose.

## Domain

- **Profile** — a provider plus the OpenConnect wire protocol it needs, e.g.
  `GlobalProtect` → `gp`. Implemented as `domain::VpnProtocol`; the user-facing
  list is `VpnProtocol::ALL`.
- **Server** — the VPN endpoint the user types (`vpn.example.org`, optionally
  with scheme/port). Validated by `domain::ServerAddress`. Never starts with an
  option-like character, so it cannot become a command-line flag.
- **Credentials** — validated server, protocol, username, and password bundle
  (`domain::Credentials`). Construction fails on empty inputs.
- **Auth group** — an optional OpenConnect `--authgroup` selector carried by
  `domain::ConnectionOptions` and rendered as a single `--authgroup=<value>`
  argument (so it can never become a separate option).
- **Server pin** — an optional `--servercert` certificate hash carried by
  `domain::ConnectionOptions`, rendered as a single `--servercert=<value>`
  argument.
- **Client certificate** — optional `--certificate`/`--sslkey` paths carried by
  `domain::ConnectionOptions` for mutual-TLS authentication.
- **Connection state** — one of `Disconnected`, `Connecting`, `Connected`,
  `Disconnecting`, `Error` (`domain::ConnectionState`).
- **Primary action** — the single forward action implied by the state and
  whether a worker is busy (`domain::primary_action_for`).

## Application

- **Backend** — the port the UI depends on (`application::VpnBackend`). The UI
  never sees processes, paths, or operating-system details.
- **Session** — a live tunnel handle (`application::VpnSession`) that can be
  polled for liveness and reports whether the connection was verified.
- **Cancellation** — a request to abort an in-flight connection attempt
  (`VpnBackend::request_cancel`). Best effort; the backend keeps the signal
  until the next `connect`.

## Infrastructure

- **Platform** — the operating-system capability set
  (`infrastructure::platform::Platform`): where binaries live, how privilege is
  elevated, how processes are identified, and where state is stored.
- **Adapter** — a concrete `Platform` implementation for one OS
  (`linux.rs`, `macos.rs`, `windows.rs`, `unsupported.rs`).
- **Elevation** — running OpenConnect with administrative rights: `pkexec` on
  Linux, `sudo`/`osascript` on macOS. Windows is not implemented yet.
- **Elevator** — the program that performs elevation (`Platform::locate_elevator`).
- **Process token** — a stable process identity that survives PID reuse
  (`Platform::process_token`); on Linux it is field 22 (`starttime`) from
  `/proc/<pid>/stat`.
- **State directory** — the per-user, private (0700) directory holding
  non-secret session state (`Platform::state_dir`).
- **Session record** — the persisted `(pid, token)` pair used to disconnect
  safely (`SessionRecord` in `openconnect.rs`).
- **Doctor** — a read-only capability report printed by `--doctor`
  (`infrastructure::DoctorReport`).

## UI

- **Palette** — the colour set for one theme (`ui::colors::Palette`, `LIGHT`,
  `DARK`), selected with `palette_for(dark: bool)`.
- **Theme** — derived geometry/strokes for a palette (`ui::theme::app_theme`).
- **Catalog** — the translated strings for one language (`i18n::Catalog`). The
  single source of user-facing copy; the domain returns enums, not text.
- **Status detail** — why the app is in its current state (`StatusDetail`):
  a status message, a credential error, or a backend error.

## Process

- **Worker** — the background thread running `connect`/`disconnect`
  (`std::thread::spawn` in `ui::app`), reporting back over a channel.
- **Probe** — an intended check that the tunnel really came up, without relying
  on English stdout text. Not implemented yet (T-1.5).
