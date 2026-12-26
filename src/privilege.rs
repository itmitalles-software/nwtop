//! Linux per-thread capability handling for the optional capture helper.
//!
//! The UI has no file capabilities. Standard helpers receive NET_RAW,
//! DAC_READ_SEARCH and SYS_PTRACE; extended helpers add BPF, PERFMON and
//! NET_ADMIN. Capture and BPF workers drop all capabilities after setup, the
//! conntrack worker keeps NET_ADMIN, and sampling keeps only /proc read access.

use anyhow::Result;
use top_runtime::privilege::{
    CAP_NET_ADMIN, CAP_NET_RAW, READ_CAPS, drop_all_capabilities, require_capabilities,
    retain_capabilities,
};

pub use top_runtime::privilege::reset_environment;

const REQUIRED_CAPS: u64 = READ_CAPS | (1 << CAP_NET_RAW);

pub fn require_helper_capabilities() -> Result<()> {
    require_capabilities(
        REQUIRED_CAPS,
        "Capture setup incomplete: run scripts/setup-capture.sh once as your regular user",
    )
}

/// Called by the capture worker itself, after opening its packet socket.
pub fn drop_capture_privileges() -> Result<()> {
    drop_all_capabilities()
}

/// Called by the helper's sampling thread after the capture worker is ready.
pub fn retain_process_read_privileges() -> Result<()> {
    retain_capabilities(READ_CAPS)
}

/// The fixed read-only conntrack worker alone needs NET_ADMIN for queries.
pub fn retain_conntrack_privileges() -> Result<()> {
    retain_capabilities(1 << CAP_NET_ADMIN)
}

#[cfg(test)]
mod tests {
    use super::*;
    use top_runtime::privilege::permitted;

    #[test]
    fn reset_environment_removes_injected_variables() {
        const CHILD: &str = "NWTOP_TEST_RESET_ENVIRONMENT_CHILD";
        const NAME: &str = "privilege::tests::reset_environment_removes_injected_variables";
        if std::env::var_os(CHILD).is_some() {
            // SAFETY: this re-executed test process runs only this test on one
            // test thread, and nothing else touches the environment meanwhile.
            unsafe { reset_environment() }.unwrap();
            let remaining: Vec<_> = std::env::vars_os().collect();
            assert_eq!(remaining, [("LANG".into(), "C".into())]);
            for name in [
                c"RDMAV_DRIVERS",
                c"IBV_DRIVERS",
                c"LD_LIBRARY_PATH",
                c"PATH",
            ] {
                // SAFETY: getenv reads a valid C string; no concurrent writers.
                assert!(unsafe { libc::getenv(name.as_ptr()) }.is_null());
            }
            return;
        }
        // Clearing the environment would affect other tests in this process.
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", NAME, "--test-threads=1"])
            .env(CHILD, "1")
            .env("RDMAV_DRIVERS", "/tmp/nwtop-test-injected")
            .env("IBV_DRIVERS", "/tmp/nwtop-test-injected")
            .env("LD_LIBRARY_PATH", "/tmp/nwtop-test-injected")
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(output.status.success(), "{stdout}");
        assert!(
            stdout.contains("1 passed"),
            "child test did not run: {stdout}"
        );
    }

    #[test]
    fn capture_thread_drops_all_capabilities_without_changing_parent() {
        let before = permitted().unwrap();
        std::thread::spawn(|| {
            drop_capture_privileges().unwrap();
            assert_eq!(permitted().unwrap(), 0);
            assert_eq!(
                unsafe { libc::prctl(libc::PR_GET_NO_NEW_PRIVS, 0, 0, 0, 0) },
                1
            );
        })
        .join()
        .unwrap();
        assert_eq!(permitted().unwrap(), before);
    }
}
