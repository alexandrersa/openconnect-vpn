use std::{
    env, fs, io,
    path::{Path, PathBuf},
    process::{Child, Command, Output, Stdio},
};

use super::{Platform, find_program};

pub static PLATFORM: LinuxPlatform = LinuxPlatform;

pub struct LinuxPlatform;

impl Platform for LinuxPlatform {
    fn name(&self) -> &'static str {
        "Linux"
    }

    fn supports_automatic_connections(&self) -> bool {
        true
    }

    fn locate_openconnect(&self) -> Option<PathBuf> {
        find_program(
            &["openconnect"],
            &[
                "/usr/sbin/openconnect",
                "/usr/bin/openconnect",
                "/sbin/openconnect",
                "/bin/openconnect",
                "/run/current-system/sw/bin/openconnect",
            ],
        )
    }

    fn locate_elevator(&self) -> Option<PathBuf> {
        find_program(
            &["pkexec"],
            &["/usr/bin/pkexec", "/bin/pkexec", "/usr/local/bin/pkexec"],
        )
    }

    fn spawn_elevated(&self, program: &Path, args: &[String]) -> io::Result<Child> {
        let elevator = self
            .locate_elevator()
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "pkexec was not found"))?;

        Command::new(elevator)
            .arg(program)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
    }

    fn terminate(&self, pid: u32) -> io::Result<Output> {
        let elevator = self
            .locate_elevator()
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "pkexec was not found"))?;
        let kill = find_program(&["kill"], &["/bin/kill", "/usr/bin/kill"])
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "kill was not found"))?;

        Command::new(elevator)
            .arg(kill)
            .args(["-TERM", &pid.to_string()])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
    }

    fn process_token(&self, pid: u32) -> Option<String> {
        let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
        parse_stat_start_time(&stat).map(|start_time| start_time.to_string())
    }

    fn is_openconnect_process(&self, pid: u32) -> bool {
        matches!(
            fs::read_to_string(format!("/proc/{pid}/comm")),
            Ok(name) if name.trim() == "openconnect"
        )
    }

    fn resolve_openconnect_pid(&self, root_pid: u32) -> Option<u32> {
        if self.is_openconnect_process(root_pid) {
            return Some(root_pid);
        }

        let children_path = format!("/proc/{root_pid}/task/{root_pid}/children");
        fs::read_to_string(children_path)
            .ok()?
            .split_whitespace()
            .filter_map(|pid| pid.parse::<u32>().ok())
            .find_map(|pid| self.resolve_openconnect_pid(pid))
    }

    fn state_dir(&self) -> PathBuf {
        if let Some(directory) = env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from) {
            return directory.join("openconnect-vpn-gui");
        }

        if let Some(home) = env::var_os("HOME").map(PathBuf::from) {
            return home
                .join(".local")
                .join("state")
                .join("openconnect-vpn-gui");
        }

        env::temp_dir().join("openconnect-vpn-gui")
    }
}

/// Reads field 22 (`starttime`) from `/proc/<pid>/stat`. The `comm` field can
/// contain spaces and parentheses, so parsing restarts after the last `)`.
fn parse_stat_start_time(stat: &str) -> Option<u64> {
    let close = stat.rfind(')')?;
    stat.get(close + 1..)?
        .split_whitespace()
        .nth(19)?
        .parse()
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_proc_stat_line_when_parsing_start_time_then_field_22_is_returned() {
        let stat =
            "1234 (openconnect) S 1 1234 1234 0 -1 4194560 100 0 0 0 5 3 0 0 20 0 1 0 987654 0 0";

        assert_eq!(parse_stat_start_time(stat), Some(987_654));
    }

    #[test]
    fn given_comm_with_spaces_when_parsing_start_time_then_comm_does_not_confuse_parsing() {
        let stat =
            "42 (my openconnect) S 1 1234 1234 0 -1 4194560 100 0 0 0 5 3 0 0 20 0 1 0 777 0 0";

        assert_eq!(parse_stat_start_time(stat), Some(777));
    }
}
