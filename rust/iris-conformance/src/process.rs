//! Starts drivers so that none outlives the runner.
//!
//! A runner that is interrupted, or killed outright, has no chance to stop a
//! driver that never ends. On Unix each driver therefore leads a process group
//! of its own, and one small shell process keeps the list of the groups that
//! run. It reads them from a pipe that only the runner holds, so the end of
//! the pipe tells it that the runner is gone, however it ended, and it kills
//! what is left. A driver that the runner started but had not yet reported
//! when it was killed is the one it can miss.
//!
//! On other systems a driver is killed at its time limit alone.

use std::io;
use std::process::{Child, Command};

/// A driver process and, on Unix, the processes it started.
#[derive(Debug)]
pub(crate) struct Driver {
    pub(crate) child: Child,
}

impl Driver {
    pub(crate) fn spawn(command: &mut Command) -> io::Result<Self> {
        watch::prepare(command);
        let child = command.spawn()?;
        watch::tell('+', child.id());
        Ok(Self { child })
    }

    /// Kill the driver with every process of its group, and reap it.
    pub(crate) fn kill(&mut self) -> io::Result<()> {
        watch::tell('k', self.child.id());
        // A driver that has ended meanwhile is no failure.
        let killed = self.child.kill();
        self.child.wait()?;
        killed
    }
}

impl Drop for Driver {
    fn drop(&mut self) {
        watch::tell('-', self.child.id());
    }
}

#[cfg(unix)]
mod watch {
    use std::io::Write;
    use std::os::unix::process::CommandExt;
    use std::process::{ChildStdin, Command, Stdio};
    use std::sync::{Mutex, OnceLock};

    /// Reads `+ GROUP` for a driver that started, `- GROUP` for one that
    /// ended and `k GROUP` for one to kill.
    const SCRIPT: &str = r#"
trap '' HUP INT TERM
running=
while read -r change group; do
  [ "$change" = k ] && kill -s KILL -- "-$group"
  if [ "$change" = + ]; then
    running="$running $group"
  else
    left=
    for known in $running; do
      [ "$known" = "$group" ] || left="$left $known"
    done
    running=$left
  fi
done
for group in $running; do
  kill -s KILL -- "-$group"
done
"#;

    /// The pipe to the shell, or nothing on a system without one.
    fn shell() -> &'static Option<Mutex<ChildStdin>> {
        static SHELL: OnceLock<Option<Mutex<ChildStdin>>> = OnceLock::new();
        SHELL.get_or_init(|| {
            let mut shell = Command::new("/bin/sh")
                .args(["-c", SCRIPT])
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                // An interrupt from the terminal must not reach it.
                .process_group(0)
                .spawn()
                .ok()?;
            shell.stdin.take().map(Mutex::new)
        })
    }

    pub(super) fn prepare(command: &mut Command) {
        // Start the shell before any driver, which then cannot inherit its pipe.
        shell();
        command.process_group(0);
    }

    pub(super) fn tell(change: char, group: u32) {
        if let Some(shell) = shell()
            && let Ok(mut pipe) = shell.lock()
        {
            // Without the shell the runner still kills a driver itself.
            let _ = pipe.write_all(format!("{change} {group}\n").as_bytes());
        }
    }
}

#[cfg(not(unix))]
mod watch {
    pub(super) fn prepare(_: &mut std::process::Command) {}

    pub(super) fn tell(_: char, _: u32) {}
}
