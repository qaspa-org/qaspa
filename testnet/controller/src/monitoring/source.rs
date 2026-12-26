//! Where the monitoring loop finds nodes and miners.
//!
//! `Docker` lists the labelled devnet containers (the original behaviour). `Pilot` observes the persistent PQ devnet
//! run by `testnet/pilot/pilot.py`: its nodes and miners are host processes on loopback endpoints, so the controller
//! only reads them (node gRPC, miner `/stats`). It never starts, stops or signals them; their lifecycle stays with
//! `pilot start|stop|restart`. The endpoints are defined once, in the pilot, and come from `PILOT_NODES` /
//! `PILOT_MINERS`, which `make run-controller-pilot` derives from `pilot status --json`. The controller keeps no copy.

use std::sync::Arc;
use std::time::Duration;

use futures::future::join_all;
use tokio::net::TcpStream;

use crate::docker::{ContainerInfo, DockerManager};
use crate::error::{ControllerError, Result};

/// How long a pilot endpoint may take to accept a TCP connection before it counts as unreachable.
const PROBE_TIMEOUT: Duration = Duration::from_millis(1000);

/// Status of a pilot endpoint that does not accept connections (stopped, restarting or not started by the pilot).
pub const STATUS_UNREACHABLE: &str = "unreachable";

pub enum ClusterSource {
    Docker(Arc<DockerManager>),
    Pilot(PilotEndpoints),
}

impl ClusterSource {
    /// Current nodes and miners. For the pilot, `status` is `running` when the endpoint accepts a TCP connection.
    pub async fn list_containers(&self) -> Result<Vec<ContainerInfo>> {
        match self {
            ClusterSource::Docker(docker) => docker.list_containers().await,
            ClusterSource::Pilot(pilot) => Ok(pilot.probe().await),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PilotNode {
    pub name: String,
    pub host: String,
    pub grpc_port: u16,
    pub p2p_port: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PilotMiner {
    pub name: String,
    pub host: String,
    pub stats_port: u16,
    pub node: String,
}

/// The pilot's read endpoints, from `PILOT_NODES` / `PILOT_MINERS`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PilotEndpoints {
    pub nodes: Vec<PilotNode>,
    pub miners: Vec<PilotMiner>,
}

fn bad(what: &str, entry: &str) -> ControllerError {
    ControllerError::InvalidConfig(format!("invalid {what} entry {entry:?}"))
}

fn port(value: &str, what: &str, entry: &str) -> Result<u16> {
    value.parse::<u16>().ok().filter(|p| *p > 0).ok_or_else(|| bad(what, entry))
}

/// `name=host:port`, the shared part of both entry formats.
fn split_entry<'a>(entry: &'a str, what: &str) -> Result<(&'a str, &'a str, &'a str)> {
    let (name, address) = entry.split_once('=').ok_or_else(|| bad(what, entry))?;
    let (host, rest) = address.rsplit_once(':').ok_or_else(|| bad(what, entry))?;
    let name = name.trim();
    if name.is_empty() || host.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return Err(bad(what, entry));
    }
    Ok((name, host, rest))
}

fn entries(list: &str) -> impl Iterator<Item = &str> {
    list.split(',').map(str::trim).filter(|e| !e.is_empty())
}

impl PilotEndpoints {
    /// The endpoints from `PILOT_NODES` and `PILOT_MINERS`. Both must be set: the pilot owns them, so there is no
    /// built-in default that could drift from `pilot.py`.
    pub fn from_env(nodes: Option<&str>, miners: Option<&str>) -> Result<Self> {
        let missing: Vec<&str> =
            [("PILOT_NODES", nodes), ("PILOT_MINERS", miners)].into_iter().filter(|(_, v)| v.is_none()).map(|(k, _)| k).collect();
        if !missing.is_empty() {
            return Err(ControllerError::InvalidConfig(format!(
                "CLUSTER_SOURCE=pilot needs {}: run `make run-controller-pilot PILOT_HOME=<pilot --home>`, which derives \
                 them from `pilot status --json`, or set them (`name=host:grpc[/p2p]`, `name=host:stats@node`)",
                missing.join(" and ")
            )));
        }
        Self::parse(nodes.unwrap_or_default(), miners.unwrap_or_default())
    }

    /// Parse `PILOT_NODES` (`name=host:grpc[/p2p]`) and `PILOT_MINERS` (`name=host:stats@node`).
    pub fn parse(nodes: &str, miners: &str) -> Result<Self> {
        let nodes = entries(nodes)
            .map(|entry| {
                let (name, host, ports) = split_entry(entry, "PILOT_NODES")?;
                let (grpc, p2p) = match ports.split_once('/') {
                    Some((grpc, p2p)) => (port(grpc, "PILOT_NODES", entry)?, port(p2p, "PILOT_NODES", entry)?),
                    None => (port(ports, "PILOT_NODES", entry)?, 0),
                };
                Ok(PilotNode { name: name.to_string(), host: host.to_string(), grpc_port: grpc, p2p_port: p2p })
            })
            .collect::<Result<Vec<_>>>()?;
        let miners = entries(miners)
            .map(|entry| {
                let (name, host, rest) = split_entry(entry, "PILOT_MINERS")?;
                let (stats, node) = rest.split_once('@').ok_or_else(|| bad("PILOT_MINERS", entry))?;
                if !nodes.iter().any(|n| n.name == node) {
                    return Err(bad("PILOT_MINERS (unknown node)", entry));
                }
                Ok(PilotMiner {
                    name: name.to_string(),
                    host: host.to_string(),
                    stats_port: port(stats, "PILOT_MINERS", entry)?,
                    node: node.to_string(),
                })
            })
            .collect::<Result<Vec<_>>>()?;
        if nodes.is_empty() {
            return Err(ControllerError::InvalidConfig("PILOT_NODES lists no node".to_string()));
        }
        let mut names: Vec<&str> = nodes.iter().map(|n| n.name.as_str()).chain(miners.iter().map(|m| m.name.as_str())).collect();
        names.sort_unstable();
        if names.windows(2).any(|w| w[0] == w[1]) {
            return Err(ControllerError::InvalidConfig("PILOT_NODES/PILOT_MINERS repeat a name".to_string()));
        }
        Ok(Self { nodes, miners })
    }

    /// One entry per configured node and miner. The name doubles as the id; `container_name` carries the host the
    /// existing monitoring, DAG and miner-stats code connects to (it uses `container_name` as the host name).
    pub async fn probe(&self) -> Vec<ContainerInfo> {
        let nodes = join_all(self.nodes.iter().map(|n| reachable(&n.host, n.grpc_port)));
        let miners = join_all(self.miners.iter().map(|m| reachable(&m.host, m.stats_port)));
        let (nodes_up, miners_up) = tokio::join!(nodes, miners);
        let status = |up: bool| if up { "running" } else { STATUS_UNREACHABLE }.to_string();
        let nodes = self.nodes.iter().zip(nodes_up).map(|(n, up)| ContainerInfo {
            id: n.name.clone(),
            docker_id: None,
            name: n.name.clone(),
            container_name: n.host.clone(),
            role: "peer".to_string(),
            status: status(up),
            p2p_port: n.p2p_port,
            grpc_port: n.grpc_port,
            stats_port: 0,
            target_node: String::new(),
        });
        let miners = self.miners.iter().zip(miners_up).map(|(m, up)| ContainerInfo {
            id: m.name.clone(),
            docker_id: None,
            name: m.name.clone(),
            container_name: m.host.clone(),
            role: "miner".to_string(),
            status: status(up),
            p2p_port: 0,
            grpc_port: 0,
            stats_port: m.stats_port,
            target_node: m.node.clone(),
        });
        nodes.chain(miners).collect()
    }
}

async fn reachable(host: &str, port: u16) -> bool {
    matches!(tokio::time::timeout(PROBE_TIMEOUT, TcpStream::connect((host, port))).await, Ok(Ok(_)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const NODES: &str = "node-a=127.0.0.1:16610/16611,node-b=127.0.0.1:16620/16621,node-c=127.0.0.1:16630/16631";
    const MINERS: &str = "miner-1=127.0.0.1:19090@node-a,miner-2=127.0.0.1:19091@node-b";

    #[test]
    fn parses_pilot_endpoints() {
        let p = PilotEndpoints::parse(NODES, MINERS).unwrap();
        assert_eq!(p.nodes.len(), 3);
        assert_eq!(p.nodes[1], PilotNode { name: "node-b".into(), host: "127.0.0.1".into(), grpc_port: 16620, p2p_port: 16621 });
        assert_eq!(
            p.miners[1],
            PilotMiner { name: "miner-2".into(), host: "127.0.0.1".into(), stats_port: 19091, node: "node-b".into() }
        );
        // p2p is optional, spaces and empty entries are ignored
        let p = PilotEndpoints::parse(" node-a=localhost:16610 ,", "").unwrap();
        assert_eq!(p.nodes[0].p2p_port, 0);
        assert!(p.miners.is_empty());
    }

    #[test]
    fn from_env_requires_both_lists_and_names_what_is_missing() {
        let err = |nodes, miners| PilotEndpoints::from_env(nodes, miners).unwrap_err().to_string();
        let none = err(None, None);
        assert!(none.contains("PILOT_NODES and PILOT_MINERS") && none.contains("pilot status --json"), "{none}");
        assert!(err(None, Some(MINERS)).contains("needs PILOT_NODES:"));
        assert!(err(Some(NODES), None).contains("needs PILOT_MINERS:"));
        // set but empty: nodes are still required, an empty miner list is a nodes-only pilot
        assert!(err(Some(""), Some("")).contains("PILOT_NODES lists no node"));
        let p = PilotEndpoints::from_env(Some(NODES), Some("")).unwrap();
        assert_eq!((p.nodes.len(), p.miners.len()), (3, 0));
        // the output of testnet/scripts/pilot_endpoints.py, every miner slot included
        let p = PilotEndpoints::from_env(Some(NODES), Some(&format!("{MINERS},miner-3=127.0.0.1:19092@node-c"))).unwrap();
        assert_eq!(
            p.miners[2],
            PilotMiner { name: "miner-3".into(), host: "127.0.0.1".into(), stats_port: 19092, node: "node-c".into() }
        );
    }

    #[test]
    fn rejects_malformed_entries() {
        for (nodes, miners) in [
            ("", ""),
            ("node-a", ""),
            ("node-a=127.0.0.1", ""),
            ("node-a=127.0.0.1:0", ""),
            ("node-a=127.0.0.1:70000", ""),
            ("node a=127.0.0.1:16610", ""),
            ("node-a=127.0.0.1:16610", "miner-1=127.0.0.1:19090"),
            ("node-a=127.0.0.1:16610", "miner-1=127.0.0.1:19090@node-z"),
            ("node-a=127.0.0.1:16610,node-a=127.0.0.1:16620", ""),
        ] {
            assert!(PilotEndpoints::parse(nodes, miners).is_err(), "{nodes:?} / {miners:?}");
        }
    }

    #[tokio::test]
    async fn probe_reports_running_only_for_listening_endpoints() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let open = listener.local_addr().unwrap().port();
        let closed = {
            let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            l.local_addr().unwrap().port()
        };
        let p = PilotEndpoints::parse(
            &format!("node-a=127.0.0.1:{open}/16611,node-b=127.0.0.1:{closed}"),
            &format!("miner-1=127.0.0.1:{closed}@node-a"),
        )
        .unwrap();
        let list = p.probe().await;
        let get = |id: &str| list.iter().find(|c| c.id == id).unwrap();
        assert_eq!(get("node-a").status, "running");
        assert_eq!(get("node-a").container_name, "127.0.0.1");
        assert_eq!((get("node-a").grpc_port, get("node-a").p2p_port), (open, 16611));
        assert_eq!(get("node-b").status, STATUS_UNREACHABLE);
        assert_eq!(get("miner-1").status, STATUS_UNREACHABLE);
        assert_eq!((get("miner-1").role.as_str(), get("miner-1").target_node.as_str()), ("miner", "node-a"));
    }
}
