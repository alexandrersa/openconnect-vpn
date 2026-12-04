use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Child, ExitStatus},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use zeroize::Zeroizing;

use crate::{
    application::{
        BackendErrorMessage, SessionStatus, VpnBackend, VpnBackendError, VpnBackendResult,
        VpnSession,
    },
    domain::{ConnectionOptions, Credentials, VpnProtocol},
    infrastructure::platform::{self, Platform},
};

const LEGACY_PID_FILE: &str = "/run/openconnect-vpn-gui.pid";
const SESSION_FILE_NAME: &str = "session";
const OPENCONNECT_OBSERVATION_WINDOW: Duration = Duration::from_secs(8);
const PROCESS_POLL_INTERVAL: Duration = Duration::from_millis(200);
const COMMAND_LOG_LIMIT: usize = 8192;

/// Snapshot of the local environment, used by `--doctor` to explain what is
/// missing before the user tries to connect.
#[derive(Clone, Debug)]
pub struct DoctorReport {
    pub platform: &'static str,
    pub supports_connections: bool,
    pub openconnect: Option<PathBuf>,
    pub elevator: Option<PathBuf>,
    pub support_script: Option<PathBuf>,
    pub state_dir: PathBuf,
}

impl DoctorReport {
    pub fn is_ready(&self) -> bool {
        self.supports_connections && self.openconnect.is_some() && self.elevator.is_some()
    }

    pub fn render(&self) -> String {
        let mut lines = vec![
            format!("platform: {}", self.platform),
            format!(
                "automatic connections: {}",
                yes_no(self.supports_connections)
            ),
            format!("openconnect: {}", show_path(&self.openconnect)),
            format!("elevator: {}", show_path(&self.elevator)),
            format!("support script: {}", show_path(&self.support_script)),
            format!("state dir: {}", self.state_dir.display()),
            format!("ready: {}", yes_no(self.is_ready())),
        ];

        if !self.supports_connections {
            lines.push(
                "note: automatic privileged connections are not implemented on this platform yet"
                    .to_owned(),
            );
        }

        lines.join("\n")
    }
}

pub struct OpenConnectBackend {
    platform: &'static dyn Platform,
    cancel: AtomicBool,
}

impl Default for OpenConnectBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl OpenConnectBackend {
    pub fn with_platform(platform: &'static dyn Platform) -> Self {
        Self {
            platform,
            cancel: AtomicBool::new(false),
        }
    }

    /// Builds a backend for the current operating system.
    pub fn new() -> Self {
        Self {
            platform: platform::current(),
            cancel: AtomicBool::new(false),
        }
    }

    pub fn doctor(&self) -> DoctorReport {
        DoctorReport {
            platform: self.platform.name(),
            supports_connections: self.platform.supports_automatic_connections(),
            openconnect: self.platform.locate_openconnect(),
            elevator: self.platform.locate_elevator(),
            support_script: self.platform.support_script(),
            state_dir: self.platform.state_dir(),
        }
    }

    fn ensure_supported_platform(&self) -> VpnBackendResult<()> {
        if self.platform.supports_automatic_connections() {
            Ok(())
        } else {
            Err(VpnBackendError::localized(
                BackendErrorMessage::UnsupportedPlatform,
            ))
        }
    }

    fn start_at_endpoint(
        &self,
        server: &str,
        protocol: VpnProtocol,
        username: &str,
        password: &Zeroizing<String>,
        options: &ConnectionOptions,
    ) -> Result<Box<dyn VpnSession>, ConnectionAttemptError> {
        let program = self.platform.locate_openconnect().ok_or_else(|| {
            ConnectionAttemptError::Local(VpnBackendError::localized(
                BackendErrorMessage::OpenConnectNotFound,
            ))
        })?;

        let mut args = openconnect_args_with(server, protocol, username, options);
        if let Some(script) = self.platform.support_script() {
            args.push(format!("--script={}", script.display()));
        }

        let mut child = self
            .platform
            .spawn_elevated(&program, &args)
            .map_err(map_spawn_error)?;

        let command_log = Arc::new(Mutex::new(Vec::new()));
        if let Some(stdout) = child.stdout.take() {
            collect_process_output(stdout, Arc::clone(&command_log));
        }
        if let Some(stderr) = child.stderr.take() {
            collect_process_output(stderr, Arc::clone(&command_log));
        }

        if let Some(mut stdin) = child.stdin.take() {
            stdin
                .write_all(password.as_bytes())
                .and_then(|_| stdin.write_all(b"\n"))
                .map_err(|_| ConnectionAttemptError::Unavailable)?;
        }

        let mut openconnect_pid = None;
        let mut observed_at = None;

        loop {
            if self.cancel.load(Ordering::SeqCst) {
                if let Some(pid) =
                    openconnect_pid.or_else(|| self.platform.resolve_openconnect_pid(child.id()))
                {
                    let _ = self.platform.terminate(pid);
                }
                let _ = child.kill();
                return Err(ConnectionAttemptError::Cancelled);
            }

            if let Some(status) = child
                .try_wait()
                .map_err(|_| ConnectionAttemptError::Unavailable)?
            {
                return connection_exit_error(status, &command_log);
            }

            if openconnect_pid.is_none() {
                openconnect_pid = self.platform.resolve_openconnect_pid(child.id());
                if openconnect_pid.is_some() {
                    observed_at = Some(Instant::now());
                }
            }

            if output_says_connected(&command_log) {
                let pid = openconnect_pid
                    .or_else(|| self.platform.resolve_openconnect_pid(child.id()))
                    .unwrap_or_else(|| child.id());
                return self.register_session(child, pid, true);
            }

            if let (Some(pid), Some(observed_at)) = (openconnect_pid, observed_at)
                && observed_at.elapsed() >= OPENCONNECT_OBSERVATION_WINDOW
            {
                return self.register_session(child, pid, false);
            }

            thread::sleep(PROCESS_POLL_INTERVAL);
        }
    }

    fn register_session(
        &self,
        process: Child,
        pid: u32,
        verified: bool,
    ) -> Result<Box<dyn VpnSession>, ConnectionAttemptError> {
        let token = self.platform.process_token(pid);
        store_session(
            self.platform,
            SessionRecord {
                pid,
                token: token.clone(),
            },
        )
        .map_err(ConnectionAttemptError::Local)?;

        Ok(Box::new(OpenConnectSession {
            process,
            platform: self.platform,
            pid,
            token,
            verified,
        }))
    }
}

impl VpnBackend for OpenConnectBackend {
    fn preflight(&self) -> VpnBackendResult<()> {
        self.ensure_supported_platform()?;

        if self.platform.locate_openconnect().is_none() {
            return Err(VpnBackendError::localized(
                BackendErrorMessage::OpenConnectNotFound,
            ));
        }

        if self.platform.locate_elevator().is_none() {
            let message = if cfg!(target_os = "linux") {
                BackendErrorMessage::PkexecNotFound
            } else {
                BackendErrorMessage::SystemAuthorizationUnavailable
            };
            return Err(VpnBackendError::localized(message));
        }

        Ok(())
    }

    fn is_connected(&self) -> bool {
        self.active_pid()
            .is_some_and(|pid| self.is_managed_process(pid))
    }

    fn active_pid(&self) -> Option<u32> {
        read_session_record(self.platform).map(|record| record.pid)
    }

    fn is_managed_process(&self, pid: u32) -> bool {
        let Some(record) = read_session_record(self.platform) else {
            return false;
        };

        if record.pid != pid {
            return false;
        }

        match &record.token {
            Some(expected) => {
                self.platform.process_token(pid).as_deref() == Some(expected.as_str())
            }
            None => self.platform.is_openconnect_process(pid),
        }
    }

    fn connect(&self, credentials: Credentials) -> VpnBackendResult<Box<dyn VpnSession>> {
        self.preflight()?;
        self.cancel.store(false, Ordering::SeqCst);

        let (server, protocol, username, password, options) = credentials.into_parts();
        match self.start_at_endpoint(
            server.as_str(),
            protocol,
            username.as_str(),
            &password,
            &options,
        ) {
            Ok(connection) => Ok(connection),
            Err(ConnectionAttemptError::Cancelled) => Err(VpnBackendError::localized(
                BackendErrorMessage::AuthorizationCancelled,
            )),
            Err(ConnectionAttemptError::Local(error)) => Err(error),
            Err(ConnectionAttemptError::Unavailable) => Err(VpnBackendError::localized(
                BackendErrorMessage::ConnectionUnavailable,
            )),
        }
    }

    fn disconnect(&self, pid: u32) -> VpnBackendResult<()> {
        if !self.is_managed_process(pid) {
            return Err(VpnBackendError::localized(
                BackendErrorMessage::DisconnectFailed,
            ));
        }

        let output = self.platform.terminate(pid).map_err(|error| {
            VpnBackendError::localized_with_detail(
                BackendErrorMessage::DisconnectFailed,
                error.to_string(),
            )
        })?;

        if !output.status.success() {
            return Err(VpnBackendError::localized_with_detail(
                BackendErrorMessage::DisconnectFailed,
                command_output(&output.stderr, b""),
            ));
        }

        for _ in 0..10 {
            if !self.is_connected() {
                clear_session(self.platform);
                return Ok(());
            }
            thread::sleep(Duration::from_millis(250));
        }

        Err(VpnBackendError::localized(
            BackendErrorMessage::DisconnectStillActive,
        ))
    }

    fn clear_state(&self) {
        clear_session(self.platform);
    }

    fn request_cancel(&self) {
        self.cancel.store(true, Ordering::SeqCst);
    }
}

struct OpenConnectSession {
    process: Child,
    platform: &'static dyn Platform,
    pid: u32,
    token: Option<String>,
    verified: bool,
}

impl VpnSession for OpenConnectSession {
    fn pid(&self) -> u32 {
        self.pid
    }

    fn verified(&self) -> bool {
        self.verified
    }

    fn poll(&mut self) -> VpnBackendResult<SessionStatus> {
        match self.process.try_wait() {
            Ok(Some(_)) => return Ok(SessionStatus::Exited),
            Ok(None) => {}
            Err(_) => {
                return Err(VpnBackendError::localized(
                    BackendErrorMessage::ProcessMonitoringFailed,
                ));
            }
        }

        let still_ours = match &self.token {
            Some(expected) => {
                self.platform.process_token(self.pid).as_deref() == Some(expected.as_str())
            }
            None => self.platform.is_openconnect_process(self.pid),
        };

        if !still_ours {
            return Ok(SessionStatus::Exited);
        }

        Ok(SessionStatus::Active)
    }
}

enum ConnectionAttemptError {
    Cancelled,
    Local(VpnBackendError),
    Unavailable,
}

fn map_spawn_error(error: std::io::Error) -> ConnectionAttemptError {
    if error.kind() == std::io::ErrorKind::Unsupported {
        ConnectionAttemptError::Local(VpnBackendError::localized(
            BackendErrorMessage::UnsupportedPlatform,
        ))
    } else {
        ConnectionAttemptError::Local(VpnBackendError::localized_with_detail(
            BackendErrorMessage::SystemAuthorizationUnavailable,
            error.to_string(),
        ))
    }
}

pub fn openconnect_args(server: &str, protocol: VpnProtocol, username: &str) -> Vec<String> {
    openconnect_args_with(server, protocol, username, &ConnectionOptions::default())
}

/// Like [`openconnect_args`], but also emits optional flags such as the
/// authentication group. Every optional value is rendered as a single
/// `--flag=value` argument, so user input can never become a separate option.
pub fn openconnect_args_with(
    server: &str,
    protocol: VpnProtocol,
    username: &str,
    options: &ConnectionOptions,
) -> Vec<String> {
    let mut args = vec![
        format!("--protocol={}", protocol.openconnect_name()),
        server.to_owned(),
        "--user".to_owned(),
        username.to_owned(),
        "--passwd-on-stdin".to_owned(),
        "--non-inter".to_owned(),
    ];

    if let Some(auth_group) = options.auth_group() {
        args.push(format!("--authgroup={auth_group}"));
    }

    if let Some(server_cert) = options.server_cert() {
        args.push(format!("--servercert={server_cert}"));
    }

    if let Some(certificate) = options.certificate() {
        args.push(format!("--certificate={certificate}"));
    }

    if let Some(ssl_key) = options.ssl_key() {
        args.push(format!("--sslkey={ssl_key}"));
    }

    args
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct SessionRecord {
    pid: u32,
    token: Option<String>,
}

fn ensure_state_dir(platform: &dyn Platform) -> VpnBackendResult<PathBuf> {
    let directory = platform.state_dir();
    fs::create_dir_all(&directory).map_err(state_store_error)?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&directory, fs::Permissions::from_mode(0o700));
    }

    Ok(directory)
}

fn state_store_error(error: std::io::Error) -> VpnBackendError {
    VpnBackendError::localized_with_detail(BackendErrorMessage::StateStoreFailed, error.to_string())
}

fn read_session_record(platform: &dyn Platform) -> Option<SessionRecord> {
    [
        platform.state_dir().join(SESSION_FILE_NAME),
        PathBuf::from(LEGACY_PID_FILE),
    ]
    .into_iter()
    .find_map(|path| {
        fs::read_to_string(path)
            .ok()
            .and_then(|value| parse_session_record(&value))
    })
}

fn parse_session_record(value: &str) -> Option<SessionRecord> {
    let value = value.trim_end_matches(['\n', '\r']);
    let (pid_part, token_part) = match value.split_once('\t') {
        Some((pid, token)) => (pid, Some(token.trim())),
        None => (value, None),
    };

    let pid = pid_part.trim().parse::<u32>().ok().filter(|pid| *pid > 1)?;
    let token = token_part
        .filter(|token| !token.is_empty())
        .map(str::to_owned);

    Some(SessionRecord { pid, token })
}

fn store_session(platform: &dyn Platform, record: SessionRecord) -> VpnBackendResult<()> {
    let directory = ensure_state_dir(platform)?;
    let target = directory.join(SESSION_FILE_NAME);
    let temporary = directory.join(format!(".session-{}.tmp", std::process::id()));

    let contents = match &record.token {
        Some(token) => format!("{}\t{}\n", record.pid, token),
        None => format!("{}\n", record.pid),
    };

    let _ = fs::remove_file(&temporary);

    let result = write_private_file(&temporary, contents.as_bytes())
        .and_then(|()| fs::rename(&temporary, &target));

    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }

    result.map_err(state_store_error)
}

fn write_private_file(path: &Path, contents: &[u8]) -> std::io::Result<()> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);

    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }

    let mut file = options.open(path)?;
    file.write_all(contents)?;
    file.sync_all()
}

fn clear_session(platform: &dyn Platform) {
    let _ = fs::remove_file(platform.state_dir().join(SESSION_FILE_NAME));
    let _ = fs::remove_file(LEGACY_PID_FILE);
}

fn collect_process_output<R>(mut stream: R, log: Arc<Mutex<Vec<u8>>>)
where
    R: Read + Send + 'static,
{
    thread::spawn(move || {
        let mut buffer = [0_u8; 1024];
        loop {
            match stream.read(&mut buffer) {
                Ok(0) | Err(_) => break,
                Ok(count) => append_limited_log(&log, &buffer[..count]),
            }
        }
    });
}

fn append_limited_log(log: &Arc<Mutex<Vec<u8>>>, chunk: &[u8]) {
    let Ok(mut log) = log.lock() else {
        return;
    };
    log.extend_from_slice(chunk);
    if log.len() > COMMAND_LOG_LIMIT {
        let excess = log.len() - COMMAND_LOG_LIMIT;
        log.drain(..excess);
    }
}

fn output_says_connected(log: &Arc<Mutex<Vec<u8>>>) -> bool {
    let Ok(log) = log.lock() else {
        return false;
    };
    let output = String::from_utf8_lossy(&log).to_ascii_lowercase();
    output.contains("connected as")
        || output.contains("esp session established")
        || output.contains("cstp connected")
}

fn connection_exit_error<T>(
    status: ExitStatus,
    log: &Arc<Mutex<Vec<u8>>>,
) -> Result<T, ConnectionAttemptError> {
    if status.code() == Some(126) {
        return Err(ConnectionAttemptError::Cancelled);
    }

    let output = log.lock().map(|log| log.clone()).unwrap_or_default();
    if output.is_empty() {
        Err(ConnectionAttemptError::Unavailable)
    } else {
        Err(ConnectionAttemptError::Local(
            VpnBackendError::localized_with_detail(
                BackendErrorMessage::ConnectionStartFailed,
                command_output(&output, b""),
            ),
        ))
    }
}

pub fn command_error(prefix: &str, stderr: &[u8], stdout: &[u8]) -> String {
    let message = command_output(stderr, stdout);
    if message.is_empty() {
        prefix.into()
    } else {
        format!(
            "{prefix}: {}",
            message.chars().take(300).collect::<String>()
        )
    }
}

fn command_output(stderr: &[u8], stdout: &[u8]) -> String {
    let raw = String::from_utf8_lossy(stderr);
    let raw = if raw.trim().is_empty() {
        String::from_utf8_lossy(stdout)
    } else {
        raw
    };
    raw.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn show_path(path: &Option<PathBuf>) -> String {
    path.as_ref()
        .map(|path| path.display().to_string())
        .unwrap_or_else(|| "not found".to_owned())
}

fn yes_no(value: bool) -> &'static str {
    if value { "yes" } else { "no" }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_session_record_when_round_tripping_then_pid_and_token_survive() {
        let record = SessionRecord {
            pid: 4321,
            token: Some("99".to_owned()),
        };

        assert_eq!(parse_session_record("4321\t99\n"), Some(record));
    }

    #[test]
    fn given_legacy_pid_only_record_when_parsing_then_token_is_absent() {
        assert_eq!(
            parse_session_record("4321\n"),
            Some(SessionRecord {
                pid: 4321,
                token: None,
            })
        );
    }

    #[test]
    fn given_record_with_invalid_pid_when_parsing_then_it_is_rejected() {
        assert_eq!(parse_session_record("1\t99\n"), None);
        assert_eq!(parse_session_record("not-a-pid\n"), None);
    }

    #[test]
    fn given_doctor_report_when_not_ready_then_render_explains_the_gap() {
        let report = DoctorReport {
            platform: "Test",
            supports_connections: false,
            openconnect: None,
            elevator: None,
            support_script: None,
            state_dir: PathBuf::from("/tmp/test"),
        };

        let rendered = report.render();
        assert!(rendered.contains("ready: no"));
        assert!(rendered.contains("openconnect: not found"));
        assert!(rendered.contains("not implemented"));
    }
}
