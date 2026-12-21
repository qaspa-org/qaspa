//! Qaspa: recovery from a transient database failure (owner decision 14 December 2026, I3 follow-up; Python logs a
//! failed acceptance pass and retries, SourceFollower backs off 1 s doubling to 30 s). The failed unit committed
//! nothing; after a bounded backoff the writer lock is checked (taken again on a new session if its session ended
//! with nobody else holding it, e.g. a database restart) and the caller retries from the durable state. An invariant
//! violation, including the writer lock held by another session, is returned and ends the process.
use log::warn;
use simply_kaspa_database::client::KaspaDbClient;
use simply_kaspa_signal::signal_handler::SignalHandler;
use std::time::Duration;

/// The backoff bounds between attempts.
#[derive(Clone, Copy, Debug)]
pub struct Retry {
    pub min: Duration,
    pub max: Duration,
}

impl Default for Retry {
    fn default() -> Retry {
        Retry { min: Duration::from_secs(1), max: Duration::from_secs(30) }
    }
}

pub struct Backoff {
    retry: Retry,
    next: Duration,
}

impl Backoff {
    pub fn new(retry: Retry) -> Backoff {
        Backoff { retry, next: retry.min }
    }

    /// Wait (doubling up to the bound while the database stays unavailable; a stop request ends the wait early), then
    /// check the writer lock until the database answers; the next failure waits the minimum again. `Ok(true)` if a
    /// stop was requested, `Err` on an invariant violation.
    pub async fn recover(&mut self, database: &KaspaDbClient, signal: Option<&SignalHandler>) -> Result<bool, String> {
        loop {
            let wait = self.next;
            self.next = (self.next * 2).min(self.retry.max);
            let stopped = match signal {
                Some(signal) => signal.pause(wait).await,
                None => {
                    tokio::time::sleep(wait).await;
                    false
                }
            };
            if stopped {
                return Ok(true);
            }
            match database.restore_writer_lock().await {
                Ok(()) => {
                    self.next = self.retry.min;
                    return Ok(false);
                }
                Err(f) if f.transient => warn!("The database is still unavailable ({f}); next attempt in {:?}", self.next),
                Err(f) => return Err(f.message),
            }
        }
    }
}
