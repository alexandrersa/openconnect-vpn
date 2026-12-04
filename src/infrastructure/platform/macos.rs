use std::{
    env, fs, io,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Child, Command, Output, Stdio},
};

use super::{Platform, find_program};

pub static PLATFORM: MacOsPlatform = MacOsPlatform;

pub struct MacOsPlatform;

const ASKPASS_SCRIPT: &str = "#!/bin/sh\nexec /usr/bin/osascript -e 'text returned of (display dialog \"OpenConnect VPN needs administrator authorization.\" default answer \"\" with hidden answer buttons {\"Cancel\", \"OK\"} default button \"OK\" with title \"OpenConnect VPN\")'\n";

impl Platform for MacOsPlatform {
    fn name(&self) -> &'static str {
        "macOS"
    }

    fn supports_automatic_connections(&self) -> bool {
        true
    }

    fn locate_openconnect(&self) -> Option<PathBuf> {
        find_program(
            &["openconnect"],
            &[
                "/opt/homebrew/bin/openconnect",
                "/usr/local/bin/openconnect",
                "/opt/local/bin/openconnect",
            ],
        )
    }

    fn support_script(&self) -> Option<PathBuf> {
        find_program(
            &["vpnc-script"],
            &[
                "/opt/homebrew/etc/vpnc/vpnc-script",
                "/usr/local/etc/vpnc/vpnc-script",
                "/opt/local/etc/vpnc/vpnc-script",
                "/etc/vpnc/vpnc-script",
            ],
        )
    }

    fn locate_elevator(&self) -> Option<PathBuf> {
        find_program(&["sudo"], &["/usr/bin/sudo", "/bin/sudo"])
    }

    fn spawn_elevated(&self, program: &Path, args: &[String]) -> io::Result<Child> {
        let sudo = self
            .locate_elevator()
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "sudo was not found"))?;
        let askpass = self.ensure_askpass()?;

        Command::new(sudo)
            .arg("-A")
            .arg("--")
            .arg(program)
            .args(args)
            .env("SUDO_ASKPASS", askpass)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
    }

    fn terminate(&self, pid: u32) -> io::Result<Output> {
        let sudo = self
            .locate_elevator()
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "sudo was not found"))?;
        let kill = find_program(&["kill"], &["/bin/kill", "/usr/bin/kill"])
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "kill was not found"))?;
        let askpass = self.ensure_askpass()?;

        Command::new(sudo)
            .arg("-A")
            .arg("--")
            .arg(kill)
            .args(["-TERM", &pid.to_string()])
            .env("SUDO_ASKPASS", askpass)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
    }

    fn process_token(&self, pid: u32) -> Option<String> {
        let output = Command::new("/bin/ps")
            .args(["-p", &pid.to_string(), "-o", "lstart="])
            .output()
            .ok()?;

        if !output.status.success() {
            return None;
        }

        let token = String::from_utf8_lossy(&output.stdout).trim().to_owned();
        if token.is_empty() { None } else { Some(token) }
    }

    fn is_openconnect_process(&self, pid: u32) -> bool {
        let Ok(output) = Command::new("/bin/ps")
            .args(["-p", &pid.to_string(), "-o", "comm="])
            .output()
        else {
            return false;
        };

        if !output.status.success() {
            return false;
        }

        let command = String::from_utf8_lossy(&output.stdout);
        is_openconnect_command(command.trim())
    }

    fn resolve_openconnect_pid(&self, root_pid: u32) -> Option<u32> {
        if self.is_openconnect_process(root_pid) {
            return Some(root_pid);
        }

        let table = process_table();
        let mut stack = vec![root_pid];

        while let Some(current) = stack.pop() {
            for (pid, parent, command) in &table {
                if *parent == current {
                    if is_openconnect_command(command) {
                        return Some(*pid);
                    }
                    stack.push(*pid);
                }
            }
        }

        None
    }

    fn state_dir(&self) -> PathBuf {
        if let Some(home) = env::var_os("HOME").map(PathBuf::from) {
            return home
                .join("Library")
                .join("Application Support")
                .join("openconnect-vpn-gui");
        }

        env::temp_dir().join("openconnect-vpn-gui")
    }
}

impl MacOsPlatform {
    fn ensure_askpass(&self) -> io::Result<PathBuf> {
        let directory = self.state_dir();
        fs::create_dir_all(&directory)?;
        fs::set_permissions(&directory, fs::Permissions::from_mode(0o700))?;

        let path = directory.join("askpass.sh");
        if !path.exists() {
            fs::write(&path, ASKPASS_SCRIPT)?;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o700))?;
        }

        Ok(path)
    }
}

fn is_openconnect_command(command: &str) -> bool {
    Path::new(command)
        .file_name()
        .and_then(|name| name.to_str())
        == Some("openconnect")
}

fn process_table() -> Vec<(u32, u32, String)> {
    let Ok(output) = Command::new("/bin/ps")
        .args(["-axo", "pid=,ppid=,comm="])
        .output()
    else {
        return Vec::new();
    };

    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(parse_process_line)
        .collect()
}

fn parse_process_line(line: &str) -> Option<(u32, u32, String)> {
    let mut parts = line.split_whitespace();
    let pid = parts.next()?.parse().ok()?;
    let parent = parts.next()?.parse().ok()?;
    let command = parts.collect::<Vec<_>>().join(" ");

    if command.is_empty() {
        return None;
    }

    Some((pid, parent, command))
}
