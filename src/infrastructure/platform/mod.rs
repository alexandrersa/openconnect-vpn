use std::{
    fs, io,
    path::{Path, PathBuf},
    process::{Child, Output},
};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
mod unsupported;
#[cfg(target_os = "windows")]
mod windows;

/// Operating-system capabilities used by [`crate::infrastructure::OpenConnectBackend`].
///
/// Implementations hide how privilege elevation, process identity, and state
/// storage work on each platform. Callers only see this small interface.
pub trait Platform: Send + Sync {
    fn name(&self) -> &'static str;

    /// Whether this platform can start and stop tunnels automatically.
    fn supports_automatic_connections(&self) -> bool;

    fn locate_openconnect(&self) -> Option<PathBuf>;

    /// Optional `vpnc-script` used to configure routes and DNS.
    fn support_script(&self) -> Option<PathBuf> {
        None
    }

    /// Administrative helper used to run OpenConnect (pkexec, sudo, ...).
    fn locate_elevator(&self) -> Option<PathBuf>;

    /// Spawns `program` with administrative privileges, with piped stdio.
    fn spawn_elevated(&self, program: &Path, args: &[String]) -> io::Result<Child>;

    /// Terminates an elevated process.
    fn terminate(&self, pid: u32) -> io::Result<Output>;

    /// Stable identity of a live process, used to defeat PID reuse.
    fn process_token(&self, pid: u32) -> Option<String>;

    fn is_openconnect_process(&self, pid: u32) -> bool;

    /// Finds the real `openconnect` child behind an elevated supervisor.
    fn resolve_openconnect_pid(&self, root_pid: u32) -> Option<u32>;

    /// Per-user directory for non-secret session state.
    fn state_dir(&self) -> PathBuf;
}

pub fn current() -> &'static dyn Platform {
    #[cfg(target_os = "linux")]
    {
        &linux::PLATFORM
    }
    #[cfg(target_os = "macos")]
    {
        &macos::PLATFORM
    }
    #[cfg(target_os = "windows")]
    {
        &windows::PLATFORM
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    {
        &unsupported::PLATFORM
    }
}

/// Finds an executable by name on `PATH`, then in the provided absolute paths.
///
/// The extra paths matter for GUI apps, which often start with a minimal `PATH`
/// that does not include Homebrew or distribution-specific locations.
pub(crate) fn find_program(names: &[&str], extra_paths: &[&str]) -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("PATH") {
        for directory in std::env::split_paths(&path) {
            for name in names {
                let candidate = directory.join(name);
                if is_executable(&candidate) {
                    return Some(candidate);
                }
            }
        }
    }

    for candidate in extra_paths {
        let candidate = PathBuf::from(candidate);
        if is_executable(&candidate) {
            return Some(candidate);
        }
    }

    None
}

fn is_executable(path: &Path) -> bool {
    let Ok(metadata) = fs::metadata(path) else {
        return false;
    };

    if !metadata.is_file() {
        return false;
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        metadata.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}
