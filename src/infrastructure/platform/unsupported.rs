use std::{
    env, io,
    path::{Path, PathBuf},
    process::{Child, Output},
};

use super::Platform;

pub static PLATFORM: UnsupportedPlatform = UnsupportedPlatform;

pub struct UnsupportedPlatform;

impl Platform for UnsupportedPlatform {
    fn name(&self) -> &'static str {
        env::consts::OS
    }

    fn supports_automatic_connections(&self) -> bool {
        false
    }

    fn locate_openconnect(&self) -> Option<PathBuf> {
        None
    }

    fn locate_elevator(&self) -> Option<PathBuf> {
        None
    }

    fn spawn_elevated(&self, _program: &Path, _args: &[String]) -> io::Result<Child> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "automatic privileged connections are not implemented on this platform",
        ))
    }

    fn terminate(&self, _pid: u32) -> io::Result<Output> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "automatic privileged connections are not implemented on this platform",
        ))
    }

    fn process_token(&self, _pid: u32) -> Option<String> {
        None
    }

    fn is_openconnect_process(&self, _pid: u32) -> bool {
        false
    }

    fn resolve_openconnect_pid(&self, _root_pid: u32) -> Option<u32> {
        None
    }

    fn state_dir(&self) -> PathBuf {
        env::temp_dir().join("openconnect-vpn-gui")
    }
}
