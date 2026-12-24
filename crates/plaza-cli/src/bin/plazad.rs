// SPDX-License-Identifier: AGPL-3.0-only
//! `plazad`: creates a node's state, runs the daemon, or supervises it.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use plaza_cli::supervisor::{SupervisorOptions, run_supervisor};
use plaza_node::config::NodeConfig;
use plaza_node::telemetry::{Telemetry, init_logging};
use plaza_node::{Node, NodeOptions, update};

#[derive(Parser)]
#[command(name = "plazad", version, about = "The Plaza daemon")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Create the state directory with a default config.
    Init {
        /// The state directory.
        #[arg(long, env = "PLAZA_STATE")]
        state: PathBuf,
        /// The device name.
        #[arg(long, default_value = "Plaza device")]
        name: String,
    },
    /// Run the node in the foreground.
    Daemon {
        /// The state directory.
        #[arg(long, env = "PLAZA_STATE")]
        state: PathBuf,
        /// Log as JSON lines.
        #[arg(long)]
        json_logs: bool,
    },
    /// Run the daemon under the update supervisor.
    Run {
        /// The state directory.
        #[arg(long, env = "PLAZA_STATE")]
        state: PathBuf,
        /// Extra arguments passed to the daemon.
        #[arg(last = true)]
        args: Vec<String>,
    },
}

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    let code = match cli.command {
        Command::Init { state, name } => init(&state, &name),
        Command::Daemon { state, json_logs } => daemon(&state, json_logs).await,
        Command::Run { state, args } => {
            if !NodeConfig::path(&state).exists() && init(&state, "Plaza device") != 0 {
                return ExitCode::from(1);
            }
            match run_supervisor(&state, args, SupervisorOptions::default()).await {
                Ok(code) => code,
                Err(e) => fail(&format!("supervisor: {e}")),
            }
        }
    };
    ExitCode::from(u8::try_from(code).unwrap_or(1))
}

fn init(state: &Path, name: &str) -> i32 {
    if NodeConfig::path(state).exists() {
        return fail(&format!(
            "{} already exists",
            NodeConfig::path(state).display()
        ));
    }
    match NodeConfig::default_for(name).save(state) {
        Ok(()) => 0,
        Err(e) => fail(&e.to_string()),
    }
}

// REQ-FLT-003
async fn daemon(state: &Path, json_logs: bool) -> i32 {
    let telemetry = Telemetry::new();
    if let Err(e) = init_logging(&telemetry, json_logs) {
        return fail(&format!("logging: {e}"));
    }
    let cfg = match NodeConfig::load(state) {
        Ok(c) => c,
        Err(e) => return fail(&e.to_string()),
    };
    let opts = NodeOptions {
        telemetry: Some(telemetry),
        ..NodeOptions::default()
    };
    let node = match Node::open_with(state, cfg, opts) {
        Ok(n) => n,
        Err(e) => return fail(&e.to_string()),
    };
    if let Err(e) = node.start().await {
        return fail(&e.to_string());
    }
    if let Err(e) = plaza_node::control::serve(&node).await {
        return fail(&e.to_string());
    }
    if let Err(e) = update::write_health(state, update::installed_release(state)) {
        tracing::warn!(error = %e, "cannot write the health file");
    }
    let code = tokio::select! {
        code = node.wait_exit() => code,
        () = signal() => 0,
    };
    node.stop().await;
    code
}

async fn signal() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        if let Ok(mut term) = signal(SignalKind::terminate()) {
            tokio::select! {
                _ = term.recv() => {}
                _ = tokio::signal::ctrl_c() => {}
            }
            return;
        }
    }
    if tokio::signal::ctrl_c().await.is_err() {
        std::future::pending::<()>().await;
    }
}

fn fail(message: &str) -> i32 {
    tracing::error!(message, "plazad failed");
    eprintln!("plazad: {message}");
    1
}
