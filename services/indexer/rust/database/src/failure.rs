//! Qaspa: why a write unit failed, classed for its caller (owner decision 14 December 2026, I3 follow-up). A
//! transient failure (the database or its connection may serve a retry: connection loss, restart, serialization or
//! lock timeout, an ended writer session) is logged and retried from the durable state with bounded backoff. Anything
//! else is an invariant violation (a payload contradiction, writer ownership taken by another session, impossible
//! stored state) and ends the process with a nonzero exit. pilot.sh does not restart the indexer, so an exit is an
//! outage: only an invariant violation may cause one.
use std::fmt;
use std::ops::Deref;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failure {
    pub transient: bool,
    pub message: String,
}

impl Failure {
    pub fn invariant(message: impl Into<String>) -> Failure {
        Failure { transient: false, message: message.into() }
    }

    pub fn transient(message: impl Into<String>) -> Failure {
        Failure { transient: true, message: message.into() }
    }

    /// A SQL error while doing `what`, classed by `is_transient`.
    pub fn sql(what: &str, e: sqlx::Error) -> Failure {
        Failure { transient: is_transient(&e), message: format!("{what}: {e}") }
    }
}

/// Errors the same statement may not give again: the connection or server went away or is restarting (I/O, pool
/// timeout, SQLSTATE class 08, 57P01-57P03), the server ended a session that idled in a transaction (25P03, the
/// `idle_in_transaction_session_timeout` of `SESSION_TIMEOUTS`: a stalled process, review 17 December 2026), the
/// server is out of a resource (class 53), or a concurrency abort (serialization failure 40001, deadlock 40P01, lock
/// timeout 55P03, statement timeout 57014). Constraint, data, syntax and every other database error is not transient.
pub fn is_transient(e: &sqlx::Error) -> bool {
    match e {
        sqlx::Error::Io(_) | sqlx::Error::PoolTimedOut | sqlx::Error::WorkerCrashed => true,
        sqlx::Error::Database(db) => db.code().is_some_and(|c| {
            c.starts_with("08")
                || c.starts_with("53")
                || matches!(&*c, "25P03" | "40001" | "40P01" | "55P03" | "57014" | "57P01" | "57P02" | "57P03")
        }),
        _ => false,
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl Deref for Failure {
    type Target = str;
    fn deref(&self) -> &str {
        &self.message
    }
}

impl From<String> for Failure {
    fn from(message: String) -> Failure {
        Failure::invariant(message)
    }
}

impl From<&str> for Failure {
    fn from(message: &str) -> Failure {
        Failure::invariant(message)
    }
}

impl From<Failure> for String {
    fn from(f: Failure) -> String {
        f.message
    }
}

impl PartialEq<&str> for Failure {
    fn eq(&self, other: &&str) -> bool {
        self.message == *other
    }
}

impl PartialEq<String> for Failure {
    fn eq(&self, other: &String) -> bool {
        self.message == *other
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lost_connection_is_transient_and_a_broken_invariant_is_not() {
        let io = sqlx::Error::Io(std::io::Error::new(std::io::ErrorKind::ConnectionReset, "reset"));
        assert!(Failure::sql("write", io).transient);
        assert!(Failure::sql("acquire", sqlx::Error::PoolTimedOut).transient);
        assert!(!Failure::sql("decode", sqlx::Error::RowNotFound).transient);
        assert!(!Failure::sql("closed", sqlx::Error::PoolClosed).transient, "the pool closes only at shutdown");
        assert!(!Failure::from("conflicting payload".to_string()).transient);
    }
}
