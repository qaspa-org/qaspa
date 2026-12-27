use simply_kaspa_database::client::describe_url;
use simply_kaspa_kaspad::profile::TrustedProfile;
use std::fmt;

/// The installed Qaspa environment (services.env, run.sh): the only source of the database, the node endpoints and
/// the chain (F01, F03; implementation-and-sync §3.2). There is no default for any of them.
#[derive(Clone)]
pub struct QaspaConfig {
    pub database_url: String,
    pub kaspad_hosts: Vec<String>,
    pub profile: TrustedProfile,
}

impl fmt::Debug for QaspaConfig {
    // never the database user or password (review X5/A5)
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("QaspaConfig")
            .field("database", &describe_url(&self.database_url))
            .field("kaspad_hosts", &self.kaspad_hosts)
            .field("profile", &self.profile.name)
            .field("expected_genesis", &self.profile.genesis.to_string())
            .finish()
    }
}

impl QaspaConfig {
    pub fn from_env(var: impl Fn(&str) -> Option<String>) -> Result<QaspaConfig, String> {
        let get = |key: &str| var(key).map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
        // Python dbsession: SQL_URI first, then DATABASE_URL; the configure step writes both to one database
        let database_url = get("SQL_URI").or_else(|| get("DATABASE_URL")).ok_or("SQL_URI or DATABASE_URL must be set")?;
        if !database_url.starts_with("postgres://") && !database_url.starts_with("postgresql://") {
            return Err(format!("the database URL must be a PostgreSQL URL ({})", describe_url(&database_url)));
        }
        let mut kaspad_hosts = vec![];
        while let Some(host) = var(&format!("KASPAD_HOST_{}", kaspad_hosts.len() + 1)).filter(|_| kaspad_hosts.len() < 100) {
            let host = host.trim().to_string();
            match host.rsplit_once(':') {
                Some((name, port)) if !name.is_empty() && port.parse::<u16>().is_ok() => kaspad_hosts.push(host),
                _ => return Err(format!("KASPAD_HOST_{} must be host:port, got {host:?}", kaspad_hosts.len() + 1)),
            }
        }
        if kaspad_hosts.is_empty() {
            return Err("Please set at least KASPAD_HOST_1 environment variable.".to_string());
        }
        let name =
            get("ADDRESS_PROFILE").ok_or("ADDRESS_PROFILE must name the chain profile (pq-devnet-1, pq-testnet-2 or pq-testnet-3)")?;
        let profile = TrustedProfile::from_name(&name).ok_or(format!("unsupported ADDRESS_PROFILE {name:?}"))?;
        let expected = get("EXPECTED_GENESIS_HASH").unwrap_or_default().to_lowercase();
        if expected.len() != 64 || !expected.bytes().all(|c| c.is_ascii_hexdigit()) {
            return Err("EXPECTED_GENESIS_HASH must be configured as a 32-byte lowercase hex value".to_string());
        }
        if expected != profile.genesis.to_string() {
            return Err(format!(
                "EXPECTED_GENESIS_HASH {expected} is not the genesis of profile {} ({})",
                profile.name, profile.genesis
            ));
        }
        // Python config.py: a flag is on unless set to something other than "true"
        let enabled = |key: &str| var(key).is_none_or(|v| v.to_lowercase() == "true");
        let disabled: Vec<_> = ["ENABLE_UTXO_TABLE", "ENABLE_ADDRESS_TX"].into_iter().filter(|k| !enabled(k)).collect();
        if !disabled.is_empty() {
            return Err(format!(
                "{} must be true: the index serves balances and address history from these projections",
                disabled.join(", ")
            ));
        }
        if enabled("ENABLE_STEALTH_INDEXING") {
            return Err(
                "ENABLE_STEALTH_INDEXING must be false: this writer does not ingest stealth compatibility rows (owner decision D3)"
                    .to_string(),
            );
        }
        Ok(QaspaConfig { database_url, kaspad_hosts, profile })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    const GENESIS: &str = "1975a83480fb493e8dc0af0a3aea4d9855e59c3269910c9faef6db1d08986cf8";

    fn env(overrides: &[(&str, Option<&str>)]) -> Result<QaspaConfig, String> {
        let mut vars: HashMap<String, String> = [
            ("DATABASE_URL", "postgresql://indexer_rw:s3cr3t-Pw@db.internal:6543/qaspa"),
            ("KASPAD_HOST_1", "127.0.0.1:16610"),
            ("ADDRESS_PROFILE", "pq-devnet-1"),
            ("EXPECTED_GENESIS_HASH", GENESIS),
            ("ENABLE_STEALTH_INDEXING", "false"),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
        for (k, v) in overrides {
            match v {
                Some(v) => vars.insert(k.to_string(), v.to_string()),
                None => vars.remove(*k),
            };
        }
        QaspaConfig::from_env(|k| vars.get(k).cloned())
    }

    #[test]
    fn the_installed_environment_selects_database_nodes_and_chain() {
        let c = env(&[("KASPAD_HOST_2", Some(" 10.0.0.2:16610 ")), ("KASPAD_HOST_4", Some("ignored:1"))]).unwrap();
        assert_eq!(c.kaspad_hosts, ["127.0.0.1:16610", "10.0.0.2:16610"]); // ordered, contiguous
        assert_eq!(c.profile.genesis.to_string(), GENESIS);
        // SQL_URI wins over DATABASE_URL (Python dbsession precedence)
        let c = env(&[("SQL_URI", Some("postgres://other:pw@h:1/x"))]).unwrap();
        assert_eq!(c.database_url, "postgres://other:pw@h:1/x");
        assert!(env(&[("EXPECTED_GENESIS_HASH", Some(&GENESIS.to_uppercase()))]).is_ok());
    }

    #[test]
    fn testnet_requires_its_own_genesis_and_refuses_retired_profiles() {
        let genesis = "9e08ec30413cac116da00cce1d4eacc1c2fb27f8273efc64a1d0b887ee0646c0";
        let profile = ("ADDRESS_PROFILE", Some("pq-testnet-2"));
        let expected = ("EXPECTED_GENESIS_HASH", Some(genesis));
        let config = env(&[profile, expected]).unwrap();
        assert_eq!(config.profile.name, "pq-testnet-2");
        assert_eq!(config.profile.chain.to_string(), "296ab6ce3eb421780e46c6cdbab5f52eb8ded0596c345a8801ce8b4d4fa8990f");
        assert!(env(&[profile]).is_err());
        assert!(env(&[expected]).is_err());
        let qualification = ("ADDRESS_PROFILE", Some("pq-testnet-3"));
        let candidate_genesis = ("EXPECTED_GENESIS_HASH", Some("af0a478802aa948613d3037749d34f143d0304bd5143fac4be950469de1007c5"));
        assert_eq!(
            env(&[qualification, candidate_genesis]).unwrap().profile.chain.to_string(),
            "cd2d91a713fa299331623da3b2c29eacc9437796339e91306ea30b189d2bebce"
        );
        assert!(env(&[profile, candidate_genesis]).is_err());
        assert!(env(&[qualification, expected]).is_err());
        for retired in ["pq-testnet-1", "pq-t32-devnet-1"] {
            assert!(env(&[("ADDRESS_PROFILE", Some(retired)), expected]).is_err());
        }
    }

    #[test]
    fn the_config_debug_names_host_and_database_but_no_credentials() {
        let shown = format!("{:?}", env(&[]).unwrap());
        assert!(!shown.contains("s3cr3t") && !shown.contains("indexer_rw"), "{shown}");
        assert!(shown.contains("db.internal:6543/qaspa"), "{shown}");
    }

    #[test]
    fn a_missing_or_unsupported_setting_is_refused_before_anything_starts() {
        let zero = "00".repeat(32);
        for (bad, reason) in [
            (vec![("DATABASE_URL", None)], "SQL_URI or DATABASE_URL"),
            (vec![("DATABASE_URL", Some("mysql://u:p@h/db"))], "PostgreSQL URL"),
            (vec![("KASPAD_HOST_1", None)], "KASPAD_HOST_1"),
            (vec![("KASPAD_HOST_1", Some("127.0.0.1"))], "host:port"),
            (vec![("ADDRESS_PROFILE", None)], "ADDRESS_PROFILE"),
            (vec![("ADDRESS_PROFILE", Some("mainnet"))], "unsupported ADDRESS_PROFILE"),
            (vec![("EXPECTED_GENESIS_HASH", None)], "32-byte lowercase hex"),
            (vec![("EXPECTED_GENESIS_HASH", Some(zero.as_str()))], "is not the genesis of profile pq-devnet-1"),
            (vec![("ENABLE_UTXO_TABLE", Some("false"))], "ENABLE_UTXO_TABLE must be true"),
            (vec![("ENABLE_ADDRESS_TX", Some("0"))], "ENABLE_ADDRESS_TX must be true"),
            (vec![("ENABLE_STEALTH_INDEXING", None)], "ENABLE_STEALTH_INDEXING must be false"),
            (vec![("ENABLE_STEALTH_INDEXING", Some("true"))], "ENABLE_STEALTH_INDEXING must be false"),
        ] {
            let err = env(&bad).expect_err(&format!("{bad:?} must be refused"));
            assert!(err.contains(reason), "{bad:?}: {err}");
            assert!(!err.contains("s3cr3t"), "{err}");
        }
    }
}
