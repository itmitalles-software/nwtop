//! Private, bounded stdio protocol between the unprivileged UI and collector.

use std::{
    io::{BufRead, Write},
    path::Path,
    time::Duration,
};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use top_runtime::helper::{HelperClient, HelperConfig, HelperError, ReplyEnvelope};

use crate::model::Snapshot;

pub const HELPER_PATH: &str = "/usr/local/libexec/nwtop-collector";
pub const PROTOCOL_VERSION: u32 = 1;
pub const MAX_REQUEST: usize = 1024;
const MAX_RESPONSE: usize = 32 * 1024 * 1024;
const HELPER_CONFIG: HelperConfig = HelperConfig {
    max_response: MAX_RESPONSE,
    reply_deadline: Duration::from_secs(10),
    poll_interval: Duration::from_millis(100),
    read_chunk_size: 8192,
};

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub version: u32,
    pub interface: Option<String>,
}

impl Request {
    pub fn validate(&self) -> Result<()> {
        if self.version != PROTOCOL_VERSION {
            bail!("collector protocol mismatch; rerun capture setup after updating nwtop");
        }
        if let Some(name) = &self.interface
            && (name.is_empty()
                || name.len() >= libc::IFNAMSIZ
                || name
                    .chars()
                    .any(|c| c.is_control() || c == '/' || c == '\0'))
        {
            bail!("invalid interface name");
        }
        Ok(())
    }
}

pub type Reply = ReplyEnvelope<Snapshot>;

/// Consume at most max+1 bytes, including the required newline terminator.
pub fn read_frame(reader: &mut impl BufRead, max: usize) -> Result<Option<Vec<u8>>> {
    top_runtime::helper::read_frame(reader, max, "collector")
}

pub fn write_reply(writer: &mut impl Write, reply: &Reply) -> Result<()> {
    top_runtime::helper::write_json_line(writer, reply, MAX_RESPONSE, "collector response")
}

/// Only the fixed administrator-installed path is eligible. No environment or
/// PATH override can select an executable to receive monitoring privileges.
pub fn trusted_helper() -> Result<bool> {
    top_runtime::helper::trusted_helper_path(Path::new(HELPER_PATH), "capture helper")
}

fn map_helper_error(error: anyhow::Error) -> anyhow::Error {
    match error.downcast_ref::<HelperError>() {
        Some(HelperError::NotInstalled) => anyhow::anyhow!("capture helper is not installed"),
        Some(HelperError::TimedOut) => anyhow::anyhow!("capture helper timed out"),
        Some(HelperError::Exited) => {
            anyhow::anyhow!("capture helper exited; rerun scripts/setup-capture.sh after updating")
        }
        Some(HelperError::Interrupted) => anyhow::anyhow!("capture helper interrupted"),
        Some(HelperError::ResponseTooLarge) => {
            anyhow::anyhow!("capture helper response exceeds limit")
        }
        Some(HelperError::UnexpectedTrailingData) => {
            anyhow::anyhow!("unexpected data after collector response")
        }
        None => error,
    }
}

pub struct Client {
    inner: HelperClient,
}

impl Client {
    pub fn start() -> Result<Self> {
        let inner = HelperClient::start(
            Path::new(HELPER_PATH),
            "capture helper",
            HELPER_CONFIG,
            "starting capture helper; rerun scripts/setup-capture.sh if access was revoked",
        )
        .map_err(map_helper_error)?;
        Ok(Self { inner })
    }

    pub fn sample(
        &mut self,
        interface: Option<&str>,
        interrupted: impl Fn() -> bool,
    ) -> Result<Snapshot> {
        let request = Request {
            version: PROTOCOL_VERSION,
            interface: interface.map(str::to_owned),
        };
        request.validate()?;
        let frame = self
            .inner
            .request_json(&request, MAX_REQUEST, "collector request", interrupted)
            .map_err(map_helper_error)?;
        let reply: Reply =
            serde_json::from_slice(&frame).context("decoding capture helper response")?;
        match reply {
            Reply::Snapshot { version, snapshot } if version == PROTOCOL_VERSION => Ok(*snapshot),
            Reply::Error { version, message } if version == PROTOCOL_VERSION => bail!("{message}"),
            _ => bail!("capture helper protocol mismatch; rerun scripts/setup-capture.sh"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn protocol_bounds_and_interface_validation() {
        assert!(read_frame(&mut Cursor::new(b"12345\n"), 5).is_err());
        assert!(read_frame(&mut Cursor::new(b"{}"), 10).is_err());
        assert_eq!(
            read_frame(&mut Cursor::new(b"{}\n"), 3).unwrap(),
            Some(b"{}".to_vec())
        );
        assert!(read_frame(&mut Cursor::new(b""), 3).unwrap().is_none());
        for name in ["", "../net", "eth0\nescape", "abcdefghijklmnop"] {
            assert!(
                Request {
                    version: 1,
                    interface: Some(name.into())
                }
                .validate()
                .is_err()
            );
        }
        assert!(
            Request {
                version: 1,
                interface: Some("enp112s0".into())
            }
            .validate()
            .is_ok()
        );
        assert!(
            Request {
                version: 2,
                interface: None
            }
            .validate()
            .is_err()
        );
    }
}
