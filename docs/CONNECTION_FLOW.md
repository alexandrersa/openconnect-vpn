# Connection Flow and Authentication Modes — Spec

Status: draft (T-0.2). This is the shared contract for how a connection attempt
moves through the layers, which authentication modes exist today, and where each
one is headed. Update it before changing behavior.

## Scope

In scope: one VPN tunnel at a time, started and stopped from the GUI.
Out of scope for now: multiple simultaneous tunnels, auto-update, mobile.

## Actors and components

- **UI** (`ui::VpnApp`): collects input, drives a worker thread, renders state.
- **Domain** (`domain`): validates inputs and defines `ConnectionState` and the
  primary action. Produces enums, never user-facing strings.
- **Application ports** (`application::VpnBackend`, `VpnSession`): the only
  interface the UI knows.
- **Infrastructure** (`infrastructure::OpenConnectBackend` + `platform::Platform`):
  launches OpenConnect with elevation, tracks the process, stores state.
- **OpenConnect**: external process that owns the tunnel and runs the
  `vpnc-script` hook to configure routes/DNS.

## Security invariants

1. The password is written to OpenConnect's `stdin`, never to `argv`.
2. The server is validated (`ServerAddress::parse`) so it cannot become an
   option; values starting with `-` are rejected.
3. Disconnect only signals a PID whose process token matches the stored
   `SessionRecord`; a recycled PID is never signalled.
4. Session state lives in a per-user `0700` directory, written atomically and
   without following symlinks.
5. User-facing copy comes only from `i18n::Catalog`.

## State machine

```mermaid
stateDiagram-v2
    [*] --> Disconnected
    Disconnected --> Connecting: Connect / Enter
    Connecting --> Connected: session verified
    Connecting --> Error: auth failed / cancelled / timeout
    Connecting --> Disconnected: cancel before spawn
    Connected --> Disconnecting: Disconnect
    Disconnecting --> Disconnected: process gone
    Disconnecting --> Error: terminate failed
    Error --> Connecting: Connect again
    Connected --> Disconnected: tunnel ended on its own
```

`primary_action_for(state, busy)` maps this to the single forward action:
`Connect` for `Disconnected`/`Error`, `Disconnect` for `Connected`, and no
primary action while busy (`Connecting`/`Disconnecting`). During `Connecting`
the button becomes an explicit **Cancel** action.

## Happy path (password authentication)

1. UI reads server, protocol, username, password.
2. Domain builds `ServerAddress`, `Username`, and `Credentials`; empty or
   invalid fields surface as `CredentialError` beside the field and in the
   status panel.
3. `VpnBackend::preflight` checks platform support, OpenConnect, and the
   elevator; failures map to localized messages (`--doctor` shows the same data).
4. UI spawns a worker calling `connect` and enters `Connecting`.
5. Backend locates the OpenConnect binary, builds args (`openconnect_args` plus
   an optional `--script`), and spawns it elevated with piped stdio.
6. The password is written to `stdin`.
7. Backend resolves the real OpenConnect PID, records `(pid, token)` via the
   state store, and returns a `VpnSession`.
8. UI enters `Connected`; `VpnSession::poll` and periodic `is_connected` checks
   keep the display honest.

## Failure modes

| Situation | Detection | Result |
| --- | --- | --- |
| Unsupported platform | `preflight` | `UnsupportedPlatform` |
| OpenConnect missing | `preflight` / spawn | `OpenConnectNotFound` |
| Elevator missing | `preflight` | `PkexecNotFound` / `SystemAuthorizationUnavailable` |
| User cancels elevation | exit code 126 | `AuthorizationCancelled` |
| Auth/handshake fails | early exit + stderr | `ConnectionStartFailed` with detail |
| Running but unverified | 8 s observation window | `Connected` (`verified = false`) |
| Cancel requested | `request_cancel` flag | child terminated, `AuthorizationCancelled` |
| Tunnel dies later | session poll / `is_connected` | `Disconnected`, state cleared |
| Bad state record | token mismatch | `InvalidStateFile`, nothing killed |

## Authentication modes

Current implementation sends a single password over `stdin` with
`--passwd-on-stdin` and passes `--non-inter` (which blocks interactive
MFA/OTP prompts). The table tracks the target set.

| Mode | Status | OpenConnect args | Notes |
| --- | --- | --- | --- |
| Username + password | implemented | `--user`, `--passwd-on-stdin` | Default path |
| One-time code (TOTP) | planned | second line on `stdin` | Needs a question/answer loop, not one write |
| SSO / SAML | planned | `--external-browser` | Opens the system browser; no GUI form |
| Client certificate | implemented | `--certificate`, `--sslkey` | Optional path fields in the form |
| Auth group | implemented | `--authgroup` | Optional text field in the form |
| Server pin | implemented | `--servercert` | Optional text field in the form |

Each new mode must ship with pure `openconnect_args` tests and, where it adds
UI, a catalog entry in every language.

## Cancellation semantics

`VpnBackend::request_cancel` sets a flag the connect loop observes. The loop
terminates the elevated child (and its OpenConnect PID when known) and returns
`AuthorizationCancelled`. The UI triggers it on **Esc** while `Connecting`, on
window close while a worker is running, and from the **Cancel** button. The
flag is cleared at the start of the next `connect`. A hard `join`/timeout so no
OS process can outlive the app is still pending (T-1.6 remainder).

## Connection verification (probe)

Today: stdout markers (`connected as`, `cstp connected`) plus an 8 s window,
which is English-dependent (KI-6). Target (T-1.5): a probe that does not parse
logs, such as a `vpnc-script` hook that records "tunnel up" or an interface
check.

## Acceptance tests

- `given_server_that_looks_like_an_option_when_validating_then_it_is_rejected`
- `given_openconnect_command_when_building_args_then_server_protocol_and_stdin_are_used`
- `given_provider_profiles_when_building_args_then_each_uses_its_supported_protocol`
- `given_connection_state_when_deciding_primary_action_then_action_matches_status`
- `given_connecting_state_when_escape_is_pressed_then_cancellation_starts`
- `given_session_record_when_round_tripping_then_pid_and_token_survive`

## Open questions

- Windows elevation model (T-1.0 spike) and whether a helper binary ships.
- MFA UX: how many prompt steps, and how they map to `stdin`.
- Probe mechanism that works on Linux, macOS, and Windows.
- Where non-secret profiles are persisted (T-2.7) and their format.
