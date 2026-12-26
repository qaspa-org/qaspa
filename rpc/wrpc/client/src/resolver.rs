//!
//! Module implementing [`Resolver`] client for obtaining public Kaspa wRPC endpoints.
//!

use crate::error::Error;
use crate::imports::*;
use crate::node::NodeDescriptor;
pub use futures::future::join_all;
use rand::seq::SliceRandom;
use rand::thread_rng;
use url::Url;
use workflow_core::runtime;
use workflow_http::get_json;

const CURRENT_VERSION: usize = 2;
const RESOLVER_CONFIG: &str = include_str!("../Resolvers.toml");

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResolverRecord {
    pub address: String,
    pub enable: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResolverGroup {
    pub template: String,
    pub nodes: Vec<String>,
    pub enable: Option<bool>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ResolverConfig {
    #[serde(rename = "group")]
    groups: Vec<ResolverGroup>,
    #[serde(rename = "resolver")]
    resolvers: Vec<ResolverRecord>,
}

fn try_parse_resolvers(toml: &str) -> Result<Vec<Arc<String>>> {
    let config = toml::from_str::<ResolverConfig>(toml)?;

    let mut resolvers = config
        .resolvers
        .into_iter()
        .filter_map(|resolver| resolver.enable.unwrap_or(true).then_some(resolver.address))
        .collect::<Vec<_>>();

    let groups = config.groups.into_iter().filter(|group| group.enable.unwrap_or(true)).collect::<Vec<_>>();

    for group in groups {
        let ResolverGroup { template, nodes, .. } = group;
        for node in nodes {
            resolvers.push(template.replace('*', &node));
        }
    }

    Ok(resolvers.into_iter().map(Arc::new).collect::<Vec<_>>())
}

#[derive(Debug)]
struct Inner {
    pub urls: Vec<Arc<String>>,
    pub tls: bool,
    public: bool,
}

impl Inner {
    pub fn new(urls: Option<Vec<Arc<String>>>, tls: bool) -> Self {
        if urls.as_ref().is_some_and(|urls| urls.is_empty()) {
            log_warn!("Resolver: Empty URL list supplied to the constructor");
        }

        let mut public = false;
        let urls = urls.unwrap_or_else(|| {
            public = true;
            try_parse_resolvers(RESOLVER_CONFIG).expect("TOML: Unable to parse RPC Resolver list")
        });

        Self { urls, tls, public }
    }
}

///
/// # Resolver - a client for obtaining public Kaspa wRPC endpoints.
///
/// This client operates against [Kaspa Resolver](https://github.com/aspectron/kaspa-resolver) service
/// that provides load-balancing and failover capabilities for Kaspa wRPC endpoints. The default
/// configuration allows access to public Kaspa nodes, while custom configurations can be supplied
/// if you are running your own custom Kaspa node cluster.
///
#[derive(Debug, Clone)]
pub struct Resolver {
    inner: Arc<Inner>,
}

impl Default for Resolver {
    fn default() -> Self {
        Self { inner: Arc::new(Inner::new(None, false)) }
    }
}

impl Resolver {
    /// Create a new [`Resolver`] client with the specified list of resolver URLs and an optional `tls` flag.
    /// The `tls` flag can be used to enforce secure connection to the node.
    pub fn new(urls: Option<Vec<Arc<String>>>, tls: bool) -> Self {
        Self { inner: Arc::new(Inner::new(urls, tls)) }
    }

    /// Obtain a list of URLs in the resolver client. (This function
    /// returns `None` if the resolver is configured to use public
    /// node endpoints.)
    pub fn urls(&self) -> Option<Vec<Arc<String>>> {
        if self.inner.public { None } else { Some(self.inner.urls.clone()) }
    }

    /// Obtain the `tls` flag in the resolver client.
    pub fn tls(&self) -> bool {
        self.inner.tls
    }

    fn requires_tls(&self) -> bool {
        self.tls()
            || (runtime::is_web()
                && js_sys::Reflect::get(&js_sys::global(), &"location".into())
                    .and_then(|location| js_sys::Reflect::get(&location, &"protocol".into()))
                    .ok()
                    .and_then(|protocol| protocol.as_string())
                    .is_some_and(|protocol| protocol.starts_with("https")))
    }

    fn validate_node(node: NodeDescriptor, requires_tls: bool) -> Result<NodeDescriptor> {
        if requires_tls && !Url::parse(&node.url).is_ok_and(|url| url.scheme() == "wss" && url.has_host()) {
            return Err(Error::custom("Resolver returned an invalid or non-TLS WebSocket URL for a TLS lookup"));
        }
        Ok(node)
    }

    // query a single resolver service
    async fn fetch_node_info(url: &str, encoding: Encoding, network_id: NetworkId, requires_tls: bool) -> Result<NodeDescriptor> {
        let tls = if requires_tls { "tls" } else { "any" };
        let url = format!("{url}/v{CURRENT_VERSION}/kaspa/{network_id}/{tls}/wrpc/{encoding}");
        let node =
            get_json::<NodeDescriptor>(&url).await.map_err(|error| Error::custom(format!("Unable to connect to {url}: {error}")))?;
        Self::validate_node(node, requires_tls)
    }

    // query multiple resolver services in random order
    async fn fetch(&self, encoding: Encoding, network_id: NetworkId) -> Result<NodeDescriptor> {
        let requires_tls = self.requires_tls();
        let mut urls = self.inner.urls.clone();
        urls.shuffle(&mut thread_rng());

        let mut errors = Vec::default();
        for url in urls {
            match Self::fetch_node_info(&url, encoding, network_id, requires_tls).await {
                Ok(node) => return Ok(node),
                Err(error) => errors.push(error),
            }
        }
        Err(Error::Custom(format!("Failed to connect: {:?}", errors)))
    }

    /// Obtain a Kaspa p2p [`NodeDescriptor`] from the resolver based on the supplied [`Encoding`] and [`NetworkId`].
    pub async fn get_node(&self, encoding: Encoding, network_id: NetworkId) -> Result<NodeDescriptor> {
        self.fetch(encoding, network_id).await
    }

    /// Returns a Kaspa wRPC URL from the resolver based on the supplied [`Encoding`] and [`NetworkId`].
    pub async fn get_url(&self, encoding: Encoding, network_id: NetworkId) -> Result<String> {
        let nodes = self.fetch(encoding, network_id).await?;
        Ok(nodes.url.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn tls_policy_is_per_resolver() {
        let permissive = Resolver::new(None, false);
        let strict = Resolver::new(None, true);
        assert!(!permissive.requires_tls());
        assert!(strict.requires_tls());
        assert!(!permissive.requires_tls());
    }

    #[test]
    fn tls_lookup_requires_a_secure_websocket_url() {
        let node = |url: &str| NodeDescriptor { uid: "node".into(), url: url.into() };

        assert!(Resolver::validate_node(node("wss://node.example.org:17110/rpc"), true).is_ok());
        for url in ["ws://node.example.org:17110", "https://node.example.org", "wss://", "not a URL"] {
            assert!(Resolver::validate_node(node(url), true).is_err());
        }
        assert!(Resolver::validate_node(node("ws://node.example.org:17110"), false).is_ok());
    }

    #[test]
    fn test_resolver_config_1() {
        let toml = r#"
            [[group]]
            enable = true
            template = "https://*.example.org"
            nodes = ["alpha", "beta", "gamma", "delta", "epsilon", "zeta", "eta", "theta"]

            [[group]]
            enable = true
            template = "https://*.example.com"
            nodes = ["iota", "kappa", "lambda", "mu", "nu", "xi", "omicron", "pi"]

            [[resolver]]
            enable = true
            address = "http://127.0.0.1:8888"
        "#;

        let urls = try_parse_resolvers(toml).expect("TOML: Unable to parse RPC Resolver list");
        // println!("{:#?}", urls);
        assert_eq!(urls.len(), 17);
    }

    #[test]
    fn test_resolver_config_2() {
        let _urls = try_parse_resolvers(RESOLVER_CONFIG).expect("TOML: Unable to parse RPC Resolver list");
        // println!("{:#?}", urls);
    }
}
