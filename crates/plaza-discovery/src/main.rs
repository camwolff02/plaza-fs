// SPDX-License-Identifier: AGPL-3.0-only
//! The `plaza-discovery` server binary.

use clap::Parser;
use plaza_discovery::{ServeError, State, serve};
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

/// Global discovery server for Plaza. Plain HTTP: put a TLS-terminating proxy in front.
#[derive(Debug, Parser)]
#[command(version, about)]
struct Args {
    /// Address to listen on.
    #[arg(long, env = "PLAZA_DISCOVERY_LISTEN", default_value = "0.0.0.0:8443")]
    listen: String,
}

#[tokio::main]
async fn main() -> Result<(), ServeError> {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt().with_env_filter(filter).init();
    let args = Args::parse();
    let listener = TcpListener::bind(&args.listen)
        .await
        .map_err(|source| ServeError::Bind {
            addr: args.listen.clone(),
            source,
        })?;
    tracing::info!(listen = %args.listen, "plaza-discovery listening");
    serve(listener, State::new()).await
}
