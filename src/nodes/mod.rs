//! A node opens one authenticated, bidirectional connection to the gateway.
mod client;
mod gateway;
mod workers;

pub use client::run;
pub use gateway::{Access, Registry, connect};

use crate::coding::{Call, session::Listed};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use smelt_control::{SessionError, public_status::Incompatible};
use std::time::Duration;

const LIMIT: usize = 16;
const MAX_FRAME: usize = 512 * 1024;
const IO_TIMEOUT: Duration = Duration::from_secs(10);
const HEARTBEAT: Duration = Duration::from_secs(15);
const CONTROL: &str = "x-localagent-control";

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    id: u64,
    call: Call,
}

/// What runs on a node.
#[derive(Default, Serialize, Deserialize)]
pub struct Live {
    pub sessions: Vec<Listed>,
    pub incompatible: Vec<Incompatible>,
}

/// What a node sends: what runs there after each change, and its replies.
#[derive(Serialize, Deserialize)]
enum Report {
    Live(Live),
    Reply {
        id: u64,
        result: Result<Value, SessionError>,
    },
}

fn valid_alias(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
}

fn token(key_env: &str) -> Result<String> {
    let value = std::env::var(key_env).context("missing node key")?;
    ensure!(
        value.len() >= 32 && value.bytes().all(|b| b.is_ascii_graphic()),
        "node key must contain at least 32 printable non-space ASCII characters"
    );
    Ok(format!("Bearer {value}"))
}
