use std::{
    env, io,
    path::{Path, PathBuf},
    process::{Child, Output},
};

use super::{Platform, find_program};

pub static PLATFORM: WindowsPlatform = WindowsPlatform;

pub struct WindowsPlatform;

impl Platform for WindowsPlatform {
    fn name(&self) -> &'static str {
        "Windows"
    }

    fn supports_automatic_connections(&self) -> bool {
        false
    }

    fn locate_openconnect(&self) -> Option<PathBuf> {
        find_program(
            &["openconnect.exe"],
            &[
                r"C:\Program Files\OpenConnect\openconnect.exe",
                r"C:\Program Files (x86)\OpenConnect\openconnect.exe",
                r"C:\Program Files\OpenConnect-GUI\openconnect.exe",
            ],
        )
    }

    fn locate_elevator(&self) -> Option<PathBuf> {
        None
    }

    fn spawn_elevated(&self, _program: &Path, _args: &[String]) -> io::Result<Child> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "automatic privileged connections are not implemented on Windows",
        ))
    }

    fn terminate(&self, _pid: u32) -> io::Result<Output> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "automatic privileged connections are not implemented on Windows",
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
        if let Some(directory) = env::var_os("LOCALAPPDATA").map(PathBuf::from) {
            return directory.join("openconnect-vpn-gui");
        }

        env::temp_dir().join("openconnect-vpn-gui")
    }
}
