use std::io;

#[cfg(target_os = "linux")]
mod imp {
    use std::io;

    pub(super) fn start_if_alive(pid: u32) -> Option<String> {
        let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
        // The process name may contain spaces: fields are only reliable after the last ")".
        let (_, rest) = stat.rsplit_once(')')?;
        let mut fields = rest.split_whitespace();
        // A zombie has already exited: only the parent still has to reap it.
        if fields.next() == Some("Z") {
            return None;
        }
        fields.nth(18).map(str::to_owned)
    }

    pub(super) fn environ(pid: u32) -> io::Result<Vec<u8>> {
        std::fs::read(format!("/proc/{pid}/environ"))
    }

    pub(super) fn arguments(pid: u32) -> io::Result<Vec<String>> {
        let raw = std::fs::read(format!("/proc/{pid}/cmdline"))?;
        let mut parts = raw
            .split(|byte| *byte == 0)
            .map(|part| String::from_utf8_lossy(part).into_owned())
            .collect::<Vec<_>>();
        if parts.last().is_some_and(String::is_empty) {
            parts.pop();
        }
        Ok(parts)
    }
}

#[cfg(target_os = "macos")]
mod imp {
    use std::io;
    use std::process::Command;

    use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

    // Claude Code records procStart as `ps -o lstart=` in UTC; days below 10 are space-padded.
    pub(super) fn start_if_alive(pid: u32) -> Option<String> {
        let output = Command::new("/bin/ps")
            .args(["-o", "stat=,lstart=", "-p", &pid.to_string()])
            .env("TZ", "UTC")
            .env("LC_ALL", "C")
            .output()
            .ok()?;
        let text = String::from_utf8(output.stdout).ok()?;
        let mut words = text.split_whitespace();
        if words.next()?.starts_with('Z') {
            return None;
        }
        let start = words.collect::<Vec<_>>().join(" ");
        (!start.is_empty()).then_some(start)
    }

    fn with_process<T>(
        pid: u32,
        kind: ProcessRefreshKind,
        read: impl Fn(&sysinfo::Process) -> T,
    ) -> io::Result<T> {
        let mut system = System::new().map_err(io::Error::other)?;
        let pid = Pid::from_u32(pid);
        system.refresh_processes_specifics(ProcessesToUpdate::Some(&[pid]), true, kind);
        system
            .process(pid)
            .map(read)
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no such process"))
    }

    pub(super) fn environ(pid: u32) -> io::Result<Vec<u8>> {
        let kind = ProcessRefreshKind::nothing().with_environ(UpdateKind::Always);
        let bytes = with_process(pid, kind, |process| {
            let mut bytes = Vec::new();
            for var in process.environ() {
                bytes.extend_from_slice(var.as_encoded_bytes());
                bytes.push(0);
            }
            bytes
        })?;
        // sysinfo keeps a process whose environment it could not read, with none: a live claude always has one,
        // and reading "no variables" would let takeover pick the default provider.
        if bytes.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "could not read the environment",
            ));
        }
        Ok(bytes)
    }

    pub(super) fn arguments(pid: u32) -> io::Result<Vec<String>> {
        let kind = ProcessRefreshKind::nothing().with_cmd(UpdateKind::Always);
        with_process(pid, kind, |process| {
            process
                .cmd()
                .iter()
                .map(|part| part.to_string_lossy().into_owned())
                .collect()
        })
    }
}

/// The start time of a live, non-zombie process, in the format Claude Code writes to `procStart`.
pub(crate) fn start_if_alive(pid: u32) -> Option<String> {
    imp::start_if_alive(pid)
}

/// The process environment as NUL-separated `NAME=value` entries.
pub(crate) fn environ(pid: u32) -> io::Result<Vec<u8>> {
    imp::environ(pid)
}

/// The process command line, program first.
pub(crate) fn arguments(pid: u32) -> io::Result<Vec<String>> {
    imp::arguments(pid)
}

/// Compares two `procStart` values; macOS pads days below 10 with a second space.
pub(crate) fn same_start(recorded: &str, current: &str) -> bool {
    recorded.split_whitespace().eq(current.split_whitespace())
}
