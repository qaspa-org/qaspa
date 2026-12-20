//! One bounded collector for `status` and `doctor` (doctor plan §2.4). Every source runs under one deadline; a source
//! that does not finish in time is a `SourceError` with cause `deadline` instead of a hung command. `status` folds the
//! errors into its existing `unavailable` form, so `status.v1` keeps its shape; `doctor` judges the `Result` and keeps
//! the cause.

use crate::observe::{self, now_ms};
use crate::{Config, bridge, install};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use tokio::time::Instant;

/// The overall budget of `status` and `doctor` (plan 10.13).
pub const DEADLINE: std::time::Duration = std::time::Duration::from_secs(15);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    Deadline,
    Permission,
    Error,
}

impl Cause {
    pub fn as_str(self) -> &'static str {
        match self {
            Cause::Deadline => "deadline",
            Cause::Permission => "permission",
            Cause::Error => "error",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SourceError {
    pub cause: Cause,
    pub reason: String,
}

impl SourceError {
    pub fn deadline(what: &str) -> Self {
        SourceError { cause: Cause::Deadline, reason: format!("{what}: not observed within the {} s budget", DEADLINE.as_secs()) }
    }

    pub fn error(reason: impl Into<String>) -> Self {
        SourceError { cause: Cause::Error, reason: reason.into() }
    }
}

/// A section as its view function returned it (an `unavailable` value included), or why there is no view at all.
pub type Source = Result<Value, SourceError>;

/// What `status` prints and `doctor` judges.
pub struct Observation {
    pub observed_ms: u64,
    pub unit: Result<BTreeMap<String, String>, SourceError>,
    pub service: Source,
    pub install: Source,
    pub running: Source,
    pub chain: Source,
    pub disk: Source,
    pub operation: Source,
    pub config: Source,
    pub bridge: Source,
}

/// Runs a blocking source on its own thread; past the deadline the result is a `deadline` error and the thread is left
/// behind (the command exits right after printing, see `main`).
pub async fn bounded<T: Send + 'static>(
    deadline: Instant,
    what: &str,
    f: impl FnOnce() -> T + Send + 'static,
) -> Result<T, SourceError> {
    match tokio::time::timeout_at(deadline, tokio::task::spawn_blocking(f)).await {
        Ok(Ok(value)) => Ok(value),
        Ok(Err(e)) => Err(SourceError::error(format!("{what}: {e}"))),
        Err(_) => Err(SourceError::deadline(what)),
    }
}

pub async fn collect(config: &Config, deadline: Instant) -> Observation {
    let observed_ms = now_ms();
    let c = config.clone();
    let unit = bounded(deadline, "systemd unit", move || observe::unit_properties(&c.unit));
    let c = config.clone();
    let install = bounded(deadline, "installation record", move || install::status_view(&c.state_dir));
    let c = config.clone();
    let disk = bounded(deadline, "data directory", move || observe::disk_view(&c.appdir));
    let c = config.clone();
    let operation = bounded(deadline, "operation store", move || {
        crate::view_store(&c).map(|s| json!(s.recent.first())).unwrap_or_else(observe::unavailable)
    });
    let c = config.clone();
    let bridge = bounded(deadline, "Bridge", move || bridge::status_view(&c));
    let chain = async {
        tokio::time::timeout_at(deadline, observe::chain_view(&config.rpc_url, &config.profile))
            .await
            .map_err(|_| SourceError::deadline("node RPC"))
    };
    let (unit, install, disk, operation, bridge, chain) = tokio::join!(unit, install, disk, operation, bridge, chain);

    // The unit is read once: the service view, the settings view and the running executable all use it.
    let unit = unit.and_then(|props| props.map_err(SourceError::error));
    let service: Source = Ok(observe::service_view_from(&config.unit, &unit.clone().map_err(|e| e.reason)));
    let shown = service.clone().unwrap_or_default();
    let (c, s) = (config.clone(), shown.clone());
    let config_view = bounded(deadline, "settings", move || crate::config_view(&c, &s));
    let artifact = install.as_ref().ok().filter(|i| i["status"] == "ok").map(|i| i["artifact"].clone());
    let running = async {
        match artifact {
            Some(artifact) => bounded(deadline, "running executable", move || install::running_view(&shown, &artifact)).await,
            None => Err(SourceError::error("no installation record")),
        }
    };
    let (config_view, running) = tokio::join!(config_view, running);
    Observation { observed_ms, unit, service, install, running, chain, disk, operation, config: config_view, bridge }
}

/// The `status` form of a section: the view, or `unavailable` with the reason.
pub fn shown(source: &Source) -> Value {
    source.clone().unwrap_or_else(|e| observe::unavailable(e.reason))
}
