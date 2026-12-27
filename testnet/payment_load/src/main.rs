use anyhow::Context;
use clap::{Args, Parser, Subcommand};
use kaspa_consensus_core::config::params::PqProfile;
use payment_load::{MAX_PAYMENTS, MAX_RATE, Settings, key, run};
use std::{fs, path::PathBuf, process::ExitCode, time::Duration};
use tokio::sync::watch;

/// Payment load for a closed pq-testnet-2 rehearsal. Signing needs Linux x86_64.
#[derive(Parser)]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Create a disposable test key and print its address. The file is NOT encrypted.
    Keygen { key_file: PathBuf },
    /// Print the address of a key file.
    Address { key_file: PathBuf },
    /// Send payments on a fixed schedule and account for every one of them.
    Run(RunArgs),
}

#[derive(Args)]
struct RunArgs {
    /// The key that owns the mined coins.
    #[arg(long)]
    key_file: PathBuf,
    /// Where half of every payment goes. Must not be the payer's address.
    #[arg(long)]
    recipient: String,
    /// A node as grpc://ADDRESS:PORT, loopback or private only. Repeat it to follow more nodes; the first one gets
    /// the payments.
    #[arg(long = "node", required = true)]
    nodes: Vec<String>,
    #[arg(long, value_parser = clap::value_parser!(u32).range(1..=MAX_RATE as i64))]
    rate: u32,
    #[arg(long, value_parser = clap::value_parser!(u32).range(1..=MAX_PAYMENTS as i64))]
    payments: u32,
    /// Stop sending when this many payments wait for acceptance.
    #[arg(long, default_value_t = 1000)]
    max_pending: usize,
    /// How long to wait for the last payments, in seconds.
    #[arg(long, default_value_t = 120)]
    drain: u64,
    /// A new directory for report.json and payments.csv.
    #[arg(long)]
    out: PathBuf,
}

#[tokio::main]
async fn main() -> anyhow::Result<ExitCode> {
    let profile = PqProfile::Testnet2;
    match Cli::parse().command {
        Command::Keygen { key_file } => println!("{}", key::address(profile, &key::create(profile, &key_file)?)?),
        Command::Address { key_file } => println!("{}", key::address(profile, &key::load(profile, &key_file)?)?),
        Command::Run(args) => {
            let settings = Settings {
                profile,
                nodes: args.nodes,
                recipient: key::parse_address(profile, &args.recipient)?,
                payments: args.payments as usize,
                rate: args.rate,
                max_pending: args.max_pending,
                drain: Duration::from_secs(args.drain),
            };
            let key = key::load(profile, &args.key_file)?;
            // Before the run: a result must not be lost because its directory cannot be written.
            fs::create_dir(&args.out).with_context(|| format!("cannot create {}", args.out.display()))?;
            let (stop, stopped) = watch::channel(false);
            tokio::spawn(async move {
                let mut terminate = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).expect("signal handler");
                tokio::select! { _ = tokio::signal::ctrl_c() => {}, _ = terminate.recv() => {} }
                eprintln!("stopping: no new payments, waiting for the ones already sent");
                let _ = stop.send(true);
                // Keep the sender: a closed channel is not a stop.
                std::future::pending::<()>().await
            });
            let outcome = match run(settings, key, stopped).await {
                Ok(outcome) => outcome,
                Err(error) => {
                    // Nothing to report: leave no empty directory in the way of the next attempt.
                    let _ = fs::remove_dir(&args.out);
                    return Err(error);
                }
            };
            let report = serde_json::to_string_pretty(&outcome.report)?;
            fs::write(args.out.join("payments.csv"), outcome.payments_csv)?;
            fs::write(args.out.join("report.json"), format!("{report}\n"))?;
            println!("{report}");
            if !outcome.passed {
                return Ok(ExitCode::FAILURE);
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}
