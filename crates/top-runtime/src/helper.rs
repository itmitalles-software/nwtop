//! Private, bounded, deadline- and cancellation-aware JSON-lines stdio
//! protocol and child-process lifecycle for privileged helper binaries.

use std::{
    fmt, fs,
    io::{BufRead, Read, Write},
    os::{fd::AsRawFd, unix::fs::MetadataExt},
    path::Path,
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
    time::{Duration, Instant},
};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

/// Standard reply envelope shared by `nwtop` and `dftop` helpers.
#[derive(Deserialize, Serialize)]
#[serde(tag = "result", rename_all = "snake_case", deny_unknown_fields)]
pub enum ReplyEnvelope<T> {
    Snapshot { version: u32, snapshot: Box<T> },
    Error { version: u32, message: String },
}

/// Transport-level failures produced by [`HelperClient`].
///
/// Consumers may match these variants to format localized or tool-specific
/// messages while keeping the underlying framing and lifecycle shared.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HelperError {
    NotInstalled,
    TimedOut,
    Exited,
    Interrupted,
    ResponseTooLarge,
    UnexpectedTrailingData,
}

impl fmt::Display for HelperError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::NotInstalled => "helper is not installed",
            Self::TimedOut => "helper timed out",
            Self::Exited => "helper exited",
            Self::Interrupted => "helper interrupted",
            Self::ResponseTooLarge => "helper response exceeds limit",
            Self::UnexpectedTrailingData => "unexpected data after helper response",
        })
    }
}

impl std::error::Error for HelperError {}

/// Framing and timeout limits for a [`HelperClient`] connection.
#[derive(Clone, Copy, Debug)]
pub struct HelperConfig {
    pub max_response: usize,
    pub reply_deadline: Duration,
    pub poll_interval: Duration,
    pub read_chunk_size: usize,
}

impl Default for HelperConfig {
    fn default() -> Self {
        Self {
            max_response: 32 * 1024 * 1024,
            reply_deadline: Duration::from_secs(10),
            poll_interval: Duration::from_millis(100),
            read_chunk_size: 8192,
        }
    }
}

/// Consume at most `max + 1` bytes, including the required newline terminator.
pub fn read_frame(reader: &mut impl BufRead, max: usize, label: &str) -> Result<Option<Vec<u8>>> {
    let mut bytes = Vec::new();
    let read = reader
        .take((max + 1) as u64)
        .read_until(b'\n', &mut bytes)?;
    if read == 0 {
        return Ok(None);
    }
    if read > max || bytes.last() != Some(&b'\n') {
        bail!("{label} protocol frame exceeds limit or is incomplete");
    }
    bytes.pop();
    Ok(Some(bytes))
}

/// Serialize `value` as one newline-terminated JSON frame strictly smaller than `max`.
pub fn write_json_line(
    writer: &mut impl Write,
    value: &impl Serialize,
    max: usize,
    label: &str,
) -> Result<()> {
    let bytes = serde_json::to_vec(value)?;
    if bytes.len() >= max {
        bail!("{label} exceeds limit");
    }
    writer.write_all(&bytes)?;
    writer.write_all(b"\n")?;
    writer.flush()?;
    Ok(())
}

/// Count serialized JSON bytes without allocating a potentially oversized frame.
#[derive(Default)]
struct JsonSize(usize);

impl Write for JsonSize {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0 = self.0.saturating_add(bytes.len());
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Serialized byte length of `value` as compact JSON.
pub fn json_size(value: &impl Serialize) -> Result<usize> {
    let mut size = JsonSize::default();
    serde_json::to_writer(&mut size, value)?;
    Ok(size.0)
}

/// Verify that `path` exists as a regular file and that every component from
/// `/` down to `path` is root-owned, not a symlink, and not group/world writable.
///
/// Returns `Ok(false)` when `path` does not exist.
pub fn trusted_helper_path(path: &Path, label: &str) -> Result<bool> {
    if !path.try_exists()? {
        return Ok(false);
    }
    for component in path.ancestors() {
        let metadata = fs::symlink_metadata(component)?;
        if metadata.file_type().is_symlink() || metadata.uid() != 0 || metadata.mode() & 0o022 != 0
        {
            bail!(
                "{label} path must be root-owned and not writable by other users: {}",
                component.display()
            );
        }
        if component == path && !metadata.is_file() {
            bail!("{label} is not a regular file");
        }
    }
    Ok(true)
}

/// Owns a spawned helper child connected over private stdin/stdout pipes.
///
/// Dropping this client closes stdin, kills the child, and reaps it so a
/// helper never outlives its parent UI.
pub struct HelperClient {
    child: Child,
    input: Option<ChildStdin>,
    output: ChildStdout,
    config: HelperConfig,
}

impl HelperClient {
    /// Validate `path` with [`trusted_helper_path`] and spawn it with
    /// `--stdio`, a cleared environment (`LANG=C`), working directory `/`,
    /// piped stdin/stdout, and discarded stderr.
    pub fn start(
        path: &Path,
        label: &str,
        config: HelperConfig,
        spawn_context: &str,
    ) -> Result<Self> {
        if !trusted_helper_path(path, label)? {
            return Err(HelperError::NotInstalled.into());
        }
        let mut command = Command::new(path);
        command
            .arg("--stdio")
            // Helper configuration never comes from the user's environment.
            .env_clear()
            .env("LANG", "C")
            .current_dir("/")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        Self::start_command(command, config).with_context(|| spawn_context.to_owned())
    }

    /// Spawn a preconfigured command whose stdin/stdout are wired by this client.
    pub fn start_command(mut command: Command, config: HelperConfig) -> Result<Self> {
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        let mut child = command.spawn()?;
        let input = child.stdin.take().context("opening helper input")?;
        let output = child.stdout.take().context("opening helper output")?;
        Ok(Self {
            child,
            input: Some(input),
            output,
            config,
        })
    }

    /// Send one serialized request frame and read one bounded reply frame.
    pub fn request_json<Req: Serialize>(
        &mut self,
        request: &Req,
        max_request: usize,
        request_label: &str,
        interrupted: impl Fn() -> bool,
    ) -> Result<Vec<u8>> {
        let input = self.input.as_mut().context("helper input closed")?;
        write_json_line(input, request, max_request, request_label)?;
        self.read_response(interrupted)
    }

    /// Read one newline-terminated response frame with deadline and cancellation.
    pub fn read_response(&mut self, interrupted: impl Fn() -> bool) -> Result<Vec<u8>> {
        let deadline = Instant::now() + self.config.reply_deadline;
        let timeout_ms = self
            .config
            .poll_interval
            .as_millis()
            .clamp(1, i32::MAX as u128) as libc::c_int;
        let mut bytes = Vec::new();
        let mut chunk = vec![0u8; self.config.read_chunk_size.max(1)];
        loop {
            if interrupted() {
                return Err(HelperError::Interrupted.into());
            }
            if Instant::now() >= deadline {
                return Err(HelperError::TimedOut.into());
            }
            let mut descriptor = libc::pollfd {
                fd: self.output.as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            };
            // A single reader owns this pipe. After readiness, read returns the
            // available bytes without waiting for a complete frame.
            let ready = unsafe { libc::poll(&mut descriptor, 1, timeout_ms) };
            if ready < 0 {
                let error = std::io::Error::last_os_error();
                if error.kind() == std::io::ErrorKind::Interrupted {
                    continue;
                }
                return Err(error.into());
            }
            if ready == 0 {
                continue;
            }
            let count = self.output.read(&mut chunk)?;
            if count == 0 {
                return Err(HelperError::Exited.into());
            }
            bytes.extend_from_slice(&chunk[..count]);
            if bytes.len() > self.config.max_response {
                return Err(HelperError::ResponseTooLarge.into());
            }
            if let Some(end) = chunk[..count].iter().position(|&byte| byte == b'\n') {
                if end + 1 != count {
                    return Err(HelperError::UnexpectedTrailingData.into());
                }
                bytes.pop();
                return Ok(bytes);
            }
        }
    }
}

impl Drop for HelperClient {
    fn drop(&mut self) {
        self.input.take();
        // This is our exclusively owned, headless child. Never leave a helper
        // running when its UI goes away, including on malformed responses.
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn frame_bounds_and_json_size_match_serialized_bytes() {
        assert!(read_frame(&mut Cursor::new(b"12345\n"), 5, "test").is_err());
        assert!(read_frame(&mut Cursor::new(b"{}"), 10, "test").is_err());
        assert_eq!(
            read_frame(&mut Cursor::new(b"{}\n"), 3, "test").unwrap(),
            Some(b"{}".to_vec())
        );
        assert!(
            read_frame(&mut Cursor::new(b""), 3, "test")
                .unwrap()
                .is_none()
        );

        let value = serde_json::json!({"ok": true, "count": 42});
        assert_eq!(
            json_size(&value).unwrap(),
            serde_json::to_vec(&value).unwrap().len()
        );
        let mut out = Vec::new();
        assert!(write_json_line(&mut out, &value, 8, "frame").is_err());
        assert!(out.is_empty());
        write_json_line(&mut out, &value, 64, "frame").unwrap();
        assert_eq!(out.last(), Some(&b'\n'));
    }

    #[test]
    fn helper_client_handles_reply_timeout_cancellation_and_trailing_data() {
        let config = HelperConfig {
            max_response: 128,
            reply_deadline: Duration::from_millis(250),
            poll_interval: Duration::from_millis(20),
            read_chunk_size: 64,
        };

        // Normal echo round-trip.
        let mut command = Command::new("sh");
        command.args(["-c", "read -r line && printf '%s\\n' \"$line\""]);
        let mut client = HelperClient::start_command(command, config).unwrap();
        let response = client
            .request_json(&serde_json::json!({"version": 1}), 64, "request", || false)
            .unwrap();
        assert_eq!(response, br#"{"version":1}"#);
        drop(client);

        // Timeout.
        let mut command = Command::new("sh");
        command.args(["-c", "sleep 5"]);
        let mut client = HelperClient::start_command(command, config).unwrap();
        let error = client.read_response(|| false).unwrap_err();
        assert_eq!(
            error.downcast_ref::<HelperError>(),
            Some(&HelperError::TimedOut)
        );
        drop(client);

        // Cancellation.
        let mut command = Command::new("sh");
        command.args(["-c", "sleep 5"]);
        let mut client = HelperClient::start_command(command, config).unwrap();
        let error = client.read_response(|| true).unwrap_err();
        assert_eq!(
            error.downcast_ref::<HelperError>(),
            Some(&HelperError::Interrupted)
        );
        drop(client);

        // Trailing data after newline.
        let mut command = Command::new("sh");
        command.args(["-c", "printf '{\"ok\":1}\\nextra'"]);
        let mut client = HelperClient::start_command(command, config).unwrap();
        let error = client.read_response(|| false).unwrap_err();
        assert_eq!(
            error.downcast_ref::<HelperError>(),
            Some(&HelperError::UnexpectedTrailingData)
        );
        drop(client);

        // Response exceeding limit.
        let mut command = Command::new("sh");
        command.args(["-c", "printf '%0200d\\n' 0"]);
        let mut client = HelperClient::start_command(command, config).unwrap();
        let error = client.read_response(|| false).unwrap_err();
        assert_eq!(
            error.downcast_ref::<HelperError>(),
            Some(&HelperError::ResponseTooLarge)
        );
    }

    #[test]
    fn trusted_helper_path_reports_missing_and_rejects_unprivileged_file() {
        let missing = Path::new("/nonexistent/top-runtime-missing-helper");
        assert!(!trusted_helper_path(missing, "test helper").unwrap());

        let temp =
            std::env::temp_dir().join(format!("top-runtime-untrusted-{}", std::process::id()));
        fs::write(&temp, b"test").unwrap();
        let result = trusted_helper_path(&temp, "test helper");
        let _ = fs::remove_file(&temp);
        assert!(result.is_err());
    }
}
