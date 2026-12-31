//! Linux per-thread capability handling and environment scrubbing for
//! privilege-separated helper binaries.
//!
//! Helper binaries keep only the capabilities required for each worker thread
//! and lock out future privilege elevation with `PR_SET_NO_NEW_PRIVS`.

use anyhow::{Context, Result, bail};

pub const CAP_DAC_READ_SEARCH: u32 = 2;
pub const CAP_NET_ADMIN: u32 = 12;
pub const CAP_NET_RAW: u32 = 13;
pub const CAP_SYS_PTRACE: u32 = 19;

/// Capabilities needed to inspect other users' `/proc` descriptors and I/O.
pub const READ_CAPS: u64 = (1 << CAP_DAC_READ_SEARCH) | (1 << CAP_SYS_PTRACE);
/// Capability needed to traverse directories without full `/proc` inspection.
pub const SCAN_CAPS: u64 = 1 << CAP_DAC_READ_SEARCH;

#[repr(C)]
struct Header {
    version: u32,
    pid: i32,
}

#[derive(Clone, Copy, Default)]
#[repr(C)]
struct Data {
    effective: u32,
    permitted: u32,
    inheritable: u32,
}

/// Permitted capabilities of the calling thread.
pub fn permitted() -> Result<u64> {
    let mut header = Header {
        version: 0x2008_0522,
        pid: 0,
    };
    let mut data = [Data::default(); 2];
    // The kernel capability ABI version 3 uses exactly two 32-bit words.
    let status = unsafe { libc::syscall(libc::SYS_capget, &mut header, data.as_mut_ptr()) };
    if status != 0 {
        return Err(std::io::Error::last_os_error()).context("reading thread capabilities");
    }
    Ok(u64::from(data[0].permitted) | (u64::from(data[1].permitted) << 32))
}

/// Verify that the calling thread holds all bits in `required`.
pub fn require_capabilities(required: u64, missing_message: &str) -> Result<()> {
    if permitted()? & required != required {
        bail!("{missing_message}");
    }
    Ok(())
}

/// Keep at most `allowed` in the calling thread's effective and permitted sets,
/// clear inheritable capabilities, and enable `PR_SET_NO_NEW_PRIVS`.
pub fn retain_capabilities(allowed: u64) -> Result<()> {
    let keep = permitted()? & allowed;
    let mut header = Header {
        version: 0x2008_0522,
        pid: 0,
    };
    let data = [
        Data {
            effective: keep as u32,
            permitted: keep as u32,
            inheritable: 0,
        },
        Data {
            effective: (keep >> 32) as u32,
            permitted: (keep >> 32) as u32,
            inheritable: 0,
        },
    ];
    let status = unsafe { libc::syscall(libc::SYS_capset, &mut header, data.as_ptr()) };
    if status != 0 {
        return Err(std::io::Error::last_os_error()).context("dropping thread capabilities");
    }
    set_no_new_privs()
}

/// Drop all effective, permitted and inheritable capabilities on the calling
/// thread and lock out new privileges.
pub fn drop_all_capabilities() -> Result<()> {
    retain_capabilities(0)
}

/// Enable `PR_SET_NO_NEW_PRIVS` for the calling thread.
pub fn set_no_new_privs() -> Result<()> {
    if unsafe { libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) } != 0 {
        return Err(std::io::Error::last_os_error()).context("locking thread privileges");
    }
    Ok(())
}

/// Replace the inherited environment with `LANG=C`.
///
/// Installed helpers carry file capabilities even when launched directly, and
/// linked libraries may read caller-supplied variables with plain `getenv`.
///
/// # Safety
///
/// The process must still be single-threaded: no other thread may read or
/// modify the environment concurrently.
pub unsafe fn reset_environment() -> Result<()> {
    // SAFETY: guaranteed single-threaded by the caller.
    if unsafe { libc::clearenv() } != 0 {
        bail!("cannot clear the helper environment");
    }
    // SAFETY: guaranteed single-threaded by the caller.
    unsafe { std::env::set_var("LANG", "C") };
    Ok(())
}

/// Best-effort priority reduction for background scanning threads: idle I/O
/// class and lowered CPU priority (`nice +10`) on the calling thread only.
pub fn lower_thread_io_and_cpu_priority() {
    // ioprio_set(IOPRIO_WHO_PROCESS, 0 = calling thread, IOPRIO_CLASS_IDLE).
    const IOPRIO_WHO_PROCESS: libc::c_int = 1;
    const IOPRIO_CLASS_IDLE: libc::c_int = 3;
    const IOPRIO_CLASS_SHIFT: libc::c_int = 13;
    // Best effort: a kernel or seccomp policy may refuse either change.
    unsafe {
        libc::syscall(
            libc::SYS_ioprio_set,
            IOPRIO_WHO_PROCESS,
            0,
            IOPRIO_CLASS_IDLE << IOPRIO_CLASS_SHIFT,
        );
        // On Linux, a thread ID selects only that thread.
        let tid = libc::syscall(libc::SYS_gettid) as libc::id_t;
        libc::setpriority(libc::PRIO_PROCESS, tid, 10);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reset_environment_removes_injected_variables() {
        const CHILD: &str = "TOP_RUNTIME_TEST_RESET_ENV_CHILD";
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
                c"MALLOC_CONF",
                c"LOCPATH",
                c"LD_LIBRARY_PATH",
                c"PATH",
            ] {
                // SAFETY: getenv reads a valid C string; no concurrent writers.
                assert!(unsafe { libc::getenv(name.as_ptr()) }.is_null());
            }
            return;
        }
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", NAME, "--test-threads=1"])
            .env(CHILD, "1")
            .env("RDMAV_DRIVERS", "/tmp/top-runtime-test-injected")
            .env("IBV_DRIVERS", "/tmp/top-runtime-test-injected")
            .env("MALLOC_CONF", "/tmp/top-runtime-test-injected")
            .env("LOCPATH", "/tmp/top-runtime-test-injected")
            .env("LD_LIBRARY_PATH", "/tmp/top-runtime-test-injected")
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
    fn retain_and_drop_capabilities_stay_thread_local() {
        let before = permitted().unwrap();
        std::thread::spawn(|| {
            retain_capabilities(SCAN_CAPS).unwrap();
            assert_eq!(permitted().unwrap() & !SCAN_CAPS, 0);
            drop_all_capabilities().unwrap();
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
