use clap::Parser;

/// Qaspa (F53, decision D4): the build identity is the sealed release's source receipt (`release-manifest.json`
/// commit and tree, the binary's sha256 in `artifact-inputs.sha256`), not Git metadata read at compile time: the
/// build needs no `.git` and the same source gives the same binary. This names the upstream base only.
pub const VERSION: &str = "v2.3.1-beta1 (upstream 5e7ffb7e), Qaspa adaptation; build identity: release manifest";

#[derive(Parser, Clone, Debug)]
#[command(name = "simply-kaspa-indexer", version = VERSION)]
// Qaspa: the node endpoints, database and chain come from the installed environment (settings.rs), never from
// arguments or defaults. Upstream modes outside the product contract (DDL, pruning, checkpoint override, filtering,
// self-send exclusion, web listener) and the upstream tuning options nothing reads any more (cache TTL, poll
// intervals, VCP window) are not options at all, so passing one is refused before anything runs.
pub struct CliArgs {
    #[clap(long, default_value = "info", help = "error, warn, info, debug, trace, off")]
    pub log_level: String,
    #[clap(long, help = "Disable colored output")]
    pub log_no_color: bool,
    #[clap(short, long, default_value = "1.0", help = "Batch size factor [0.1-10]. Adjusts internal queues and database batch sizes")]
    pub batch_scale: f64,
    #[clap(long, default_value = "2", help = "Batch concurrency factor [1-10]. Per table batch concurrency")]
    pub batch_concurrency: i8,
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::error::ErrorKind;

    #[test]
    fn upstream_modes_outside_the_contract_are_refused_before_start() {
        // F01/F03, U09/U10/U12/U13: each of these parsed (and some ran DDL, pruning or a listener) upstream
        for refused in [
            &["--rpc-url", "ws://127.0.0.1:17110"][..],
            &["--network", "mainnet"],
            &["--database-url", "postgres://u:p@h/db"],
            &["--listen", "0.0.0.0:8500"],
            &["--base-path", "/x"],
            &["--initialize-db"],
            &["-c"],
            &["--upgrade-db"],
            &["-u"],
            &["--ignore-checkpoint", "p"],
            &["--prune-db"],
            &["--retention", "1d"],
            &["--prune-batch-size", "0"],
            &["--enable", "transactions_inputs_resolve"],
            &["--disable", "transaction_processing"],
            &["--exclude-fields", "tx_payload"],
            &["--ignore-self-sends", "a,b"],
            // I5: accepted upstream but read by nothing here, so they silently did nothing
            &["--cache-ttl", "60"],
            &["-t", "60"],
            &["--block-interval", "1000"],
            &["--vcp-interval", "1000"],
            &["--vcp-window", "600"],
        ] {
            let args = [&["simply-kaspa-indexer"][..], refused].concat();
            let err = CliArgs::try_parse_from(args).expect_err(&format!("{refused:?} must be refused"));
            assert_eq!(err.kind(), ErrorKind::UnknownArgument, "{refused:?}");
        }
        let args = CliArgs::try_parse_from(["simply-kaspa-indexer", "--log-level", "debug", "--batch-scale", "2"]).unwrap();
        assert_eq!((args.log_level.as_str(), args.batch_scale, args.batch_concurrency), ("debug", 2.0, 2));
    }

    #[test]
    fn the_version_names_the_upstream_base_and_needs_no_git_metadata() {
        // F53/D4: upstream printed `git describe` of whatever repository it was built in (vergen-git2), and a build
        // without readable Git metadata failed; the release manifest is the build identity
        let err = CliArgs::try_parse_from(["simply-kaspa-indexer", "--version"]).unwrap_err();
        assert_eq!(err.kind(), ErrorKind::DisplayVersion);
        assert_eq!(err.to_string().trim(), format!("simply-kaspa-indexer {VERSION}"));
        assert!(VERSION.contains("5e7ffb7e") && VERSION.contains("release manifest"), "{VERSION}");
    }
}
