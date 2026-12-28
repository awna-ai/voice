//! A child caught between its fork and its exec, for tests that a dropped lock is free at once.

/// A child that holds a copy of every descriptor this process has open, as one another thread is starting does
/// until it execs. It is stopped and reaped on drop.
pub struct HoldingChild(libc::pid_t);
impl HoldingChild {
    pub fn start() -> Self {
        // SAFETY: getpid has no preconditions.
        let test = unsafe { libc::getpid() };
        // SAFETY: the child calls only async-signal-safe functions and never returns to this program.
        let pid = unsafe { libc::fork() };
        if pid == 0 {
            // SAFETY: as above. The child ends itself once the test's process is gone, however it ended.
            unsafe {
                while libc::getppid() == test {
                    libc::sleep(1);
                }
                libc::_exit(0);
            }
        }
        assert!(pid > 0, "fork: {}", std::io::Error::last_os_error());
        Self(pid)
    }
    /// Stops the child, and says whether it was still running until then.
    pub fn stop(self) -> bool {
        let mut status = 0;
        // SAFETY: the process is this test's own child, reaped only here: forget skips the drop.
        unsafe {
            libc::kill(self.0, libc::SIGKILL);
            libc::waitpid(self.0, &mut status, 0);
        }
        std::mem::forget(self);
        libc::WIFSIGNALED(status) && libc::WTERMSIG(status) == libc::SIGKILL
    }
}
impl Drop for HoldingChild {
    fn drop(&mut self) {
        // SAFETY: the process is this test's own child, not yet reaped.
        unsafe {
            libc::kill(self.0, libc::SIGKILL);
            libc::waitpid(self.0, std::ptr::null_mut(), 0);
        }
    }
}
/// Runs the named test in a process of its own, so a `HoldingChild` copies no other test's descriptors.
pub fn alone(name: &str) -> bool {
    if std::env::var_os("VOICE_TEST_HOLDING_CHILD").is_some() {
        return true;
    }
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", name, "--nocapture", "--test-threads=2"])
        .env("VOICE_TEST_HOLDING_CHILD", "1")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("1 passed"));
    false
}
