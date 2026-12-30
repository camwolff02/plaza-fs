// SPDX-License-Identifier: AGPL-3.0-only
//! `plaza`: operates a local node through its Control API, or a remote node over fleet
//! with `--remote`, and operators and releases with local keys.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use data_encoding::HEXLOWER;
use plaza_cli::client::{ControlClient, encode_query};
use plaza_cli::output::print;
use plaza_net::{Net, NetConfig, RelayChoice};
use plaza_node::fleet::{FleetClient, OperatorIdentity};
use plaza_node::update;
use plaza_proto::ids::DeviceId;
use plaza_proto::keys::load_or_create;
use plaza_proto::v1::{self, fleet_request::Op};
use reqwest::Method;
use serde_json::{Value, json};

type Res = Result<(), Box<dyn std::error::Error>>;

#[derive(Parser)]
#[command(name = "plaza", version, about = "Operate a Plaza node")]
struct Cli {
    /// The node's state directory.
    #[arg(long, env = "PLAZA_STATE", global = true)]
    state: Option<PathBuf>,
    /// Print JSON instead of text.
    #[arg(long, global = true)]
    json: bool,
    /// Run the command on this remote node, by device id, as a fleet operator.
    #[arg(long, global = true, value_name = "DEVICE")]
    remote: Option<String>,
    #[command(flatten)]
    dial: Dial,
    #[command(subcommand)]
    command: Command,
}

/// How an operator reaches a remote node, for `fleet` and `--remote`.
#[derive(clap::Args)]
struct Dial {
    /// The directory with the operator keys.
    #[arg(long, env = "PLAZA_OPERATOR")]
    operator: Option<PathBuf>,
    /// The remote node's address; repeatable.
    #[arg(long = "addr")]
    addresses: Vec<String>,
    /// A relay URL to use; none by default.
    #[arg(long)]
    relay: Option<String>,
    /// Look the node up on the local network.
    #[arg(long)]
    lan: bool,
}

#[derive(Subcommand)]
enum Command {
    /// Show the node's identity and status.
    Status,
    /// List, add or remove folders.
    #[command(subcommand)]
    Folders(Folders),
    /// Share a folder with a persona, or create an invitation.
    #[command(alias = "invite")]
    Share {
        /// The folder id.
        folder: String,
        /// viewer, editor or manager.
        #[arg(long, default_value = "editor")]
        role: String,
        /// Limit the grant to this path.
        #[arg(long, default_value = "")]
        prefix: String,
        /// Unix seconds after which the grant ends; 0 never.
        #[arg(long, default_value_t = 0)]
        expires_at: i64,
        /// Grant this persona directly instead of creating an invitation.
        #[arg(long)]
        persona: Option<String>,
    },
    /// Revoke a grant.
    Revoke {
        /// The folder id.
        folder: String,
        /// The grant op id.
        op: String,
    },
    /// Show what an invitation offers, or join with it when a path is given.
    Join {
        /// The invitation text.
        invitation: String,
        /// Where to keep the folder; without it the invitation is only shown.
        path: Option<PathBuf>,
        /// The folder kind.
        #[arg(long, default_value = "send_receive")]
        kind: String,
    },
    /// List a directory of a folder.
    Ls {
        /// The folder id.
        folder: String,
        /// The directory, empty for the root.
        #[arg(default_value = "")]
        dir: String,
    },
    /// Write a file's content to stdout.
    Cat {
        /// The folder id.
        folder: String,
        /// The file path.
        path: String,
    },
    /// Write stdin, or a local file, to a path in a folder.
    Put {
        /// The folder id.
        folder: String,
        /// The file path in the folder.
        path: String,
        /// Read from this local file instead of stdin.
        #[arg(long)]
        from: Option<PathBuf>,
    },
    /// Show, request or release a write lease.
    #[command(subcommand)]
    Lease(Lease),
    /// List or add devices.
    #[command(subcommand)]
    Devices(Devices),
    /// Without a code, print a link code; with one, link this device to its persona.
    Link {
        /// The code shown on the other device.
        code: Option<String>,
        /// Link even though this device's persona has folders; its key is kept as a backup.
        #[arg(long)]
        force: bool,
    },
    /// Print events; `--follow` keeps waiting for new ones.
    Events {
        /// Print events after this sequence number.
        #[arg(long, default_value_t = 0)]
        since: u64,
        /// Keep waiting for new events.
        #[arg(long)]
        follow: bool,
    },
    /// Print counters and recent errors.
    Telemetry,
    /// Ask the node to stop.
    Shutdown,
    /// Administer remote nodes as an operator.
    #[command(subcommand)]
    Fleet(FleetCommand),
    /// Make or use release signing keys.
    #[command(subcommand)]
    Release(Release),
    /// Manage the operator identity.
    #[command(subcommand)]
    Operator(Operator),
}

#[derive(Subcommand)]
enum Folders {
    /// List folders.
    List,
    /// Show one folder with its members and devices.
    Show {
        /// The folder id.
        folder: String,
    },
    /// Create a folder owned by this persona.
    Add {
        /// The label.
        label: String,
        /// The folder root.
        path: PathBuf,
        /// send_receive, send_only, receive_only or on_demand.
        #[arg(long, default_value = "send_receive")]
        kind: String,
        /// open or leased.
        #[arg(long, default_value = "open")]
        write_mode: String,
    },
    /// Stop syncing a folder; files stay.
    Remove {
        /// The folder id.
        folder: String,
    },
}

#[derive(Subcommand)]
enum Lease {
    /// Show who holds the lease.
    Show {
        /// The folder id.
        folder: String,
        /// The file path.
        path: String,
    },
    /// Ask for the lease.
    Request {
        /// The folder id.
        folder: String,
        /// The file path.
        path: String,
    },
    /// Give the lease up.
    Release {
        /// The folder id.
        folder: String,
        /// The file path.
        path: String,
    },
}

#[derive(Subcommand)]
enum Devices {
    /// List known devices.
    List,
    /// Add a device to dial.
    Add {
        /// The device id.
        id: String,
        /// An address, `ip:port` or `relay:<url>`; repeatable.
        #[arg(long = "addr")]
        addresses: Vec<String>,
        /// A name to show.
        #[arg(long, default_value = "")]
        name: String,
    },
}

#[derive(Subcommand)]
enum FleetCommand {
    /// Show a node's status.
    Status {
        /// The node's device id.
        device: String,
    },
    /// Show a node's telemetry ring.
    Telemetry {
        /// The node's device id.
        device: String,
        /// Events after this sequence number.
        #[arg(long, default_value_t = 0)]
        since: u64,
        /// The most events to return.
        #[arg(long, default_value_t = 100)]
        max: u32,
    },
    /// Ask a node to rescan.
    Rescan {
        /// The node's device id.
        device: String,
        /// A folder id; all folders when absent.
        #[arg(long)]
        folder: Option<String>,
    },
    /// Restart a node's daemon.
    Restart {
        /// The node's device id.
        device: String,
    },
    /// Offer a signed release to a node.
    Update {
        /// The node's device id.
        device: String,
        /// The signed manifest file.
        #[arg(long)]
        manifest: PathBuf,
        /// The binary file.
        #[arg(long)]
        binary: PathBuf,
    },
}

#[derive(Subcommand)]
enum Release {
    /// Create a release key and print its public key.
    Keygen {
        /// Where to keep the secret key.
        #[arg(long)]
        out: PathBuf,
    },
    /// Sign a manifest for a binary.
    Sign {
        /// The release secret key.
        #[arg(long)]
        key: PathBuf,
        /// The binary.
        #[arg(long)]
        binary: PathBuf,
        /// The release number; must grow with every release.
        #[arg(long)]
        release_number: u64,
        /// The version string.
        #[arg(long, default_value = env!("CARGO_PKG_VERSION"))]
        version: String,
        /// The target triple; this machine's by default.
        #[arg(long)]
        target: Option<String>,
        /// Release notes.
        #[arg(long, default_value = "")]
        notes: String,
        /// Where to write the signed manifest.
        #[arg(long)]
        out: PathBuf,
    },
}

#[derive(Subcommand)]
enum Operator {
    /// Create the operator keys and print the persona id to list in `fleet.operators`.
    Init {
        /// The directory for the keys.
        #[arg(long, env = "PLAZA_OPERATOR")]
        dir: PathBuf,
    },
}

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("plaza: {e}");
            ExitCode::FAILURE
        }
    }
}

async fn run(cli: Cli) -> Res {
    let json = cli.json;
    match cli.command {
        Command::Release(_) | Command::Operator(_) | Command::Fleet(_) if cli.remote.is_some() => {
            return Err("this command runs on this machine and does not take --remote".into());
        }
        Command::Release(r) => return release(r, json),
        Command::Operator(Operator::Init { dir }) => {
            let op = OperatorIdentity::load_or_create(&dir)?;
            return Ok(print(
                &json!({ "persona_id": op.persona_id().to_string() }),
                json,
            )?);
        }
        Command::Fleet(f) => return fleet(&cli.dial, f, json).await,
        Command::Status
        | Command::Folders(_)
        | Command::Share { .. }
        | Command::Revoke { .. }
        | Command::Join { .. }
        | Command::Ls { .. }
        | Command::Cat { .. }
        | Command::Put { .. }
        | Command::Lease(_)
        | Command::Devices(_)
        | Command::Link { .. }
        | Command::Events { .. }
        | Command::Telemetry
        | Command::Shutdown => {}
    }
    let remote = cli.remote.is_some();
    let c = match &cli.remote {
        Some(device) => remote_client(&cli.dial, device).await?,
        None => ControlClient::from_state(&cli.state.ok_or("--state or PLAZA_STATE is required")?)?,
    };
    let done = command(&c, cli.command, remote, json).await;
    c.close().await;
    done
}

async fn command(c: &ControlClient, command: Command, remote: bool, json: bool) -> Res {
    let out = |v: Value| print(&v, json);
    match command {
        Command::Status => out(c.json(Method::GET, "/v1/system", None).await?)?,
        Command::Folders(Folders::List) => out(c.json(Method::GET, "/v1/folders", None).await?)?,
        Command::Folders(Folders::Show { folder }) => {
            out(c
                .json(Method::GET, &format!("/v1/folders/{folder}"), None)
                .await?)?;
        }
        Command::Folders(Folders::Add {
            label,
            path,
            kind,
            write_mode,
        }) => {
            let path = node_path(path, remote)?;
            let body =
                json!({ "label": label, "path": path, "kind": kind, "write_mode": write_mode });
            out(c.json(Method::POST, "/v1/folders", Some(&body)).await?)?;
        }
        Command::Folders(Folders::Remove { folder }) => {
            c.json(Method::DELETE, &format!("/v1/folders/{folder}"), None)
                .await?;
        }
        Command::Share {
            folder,
            role,
            prefix,
            expires_at,
            persona,
        } => {
            let body = json!({ "role": role, "path_prefix": prefix, "expires_at": expires_at, "persona_id": persona });
            out(c
                .json(
                    Method::POST,
                    &format!("/v1/folders/{folder}/share"),
                    Some(&body),
                )
                .await?)?;
        }
        Command::Revoke { folder, op } => {
            let body = json!({ "op_id": op });
            c.json(
                Method::POST,
                &format!("/v1/folders/{folder}/revoke"),
                Some(&body),
            )
            .await?;
        }
        Command::Join {
            invitation,
            path: None,
            ..
        } => {
            let body = json!({ "invitation": invitation });
            out(c
                .json(Method::POST, "/v1/invitations/inspect", Some(&body))
                .await?)?;
        }
        Command::Join {
            invitation,
            path: Some(path),
            kind,
        } => {
            let path = node_path(path, remote)?;
            let body = json!({ "invitation": invitation, "path": path, "kind": kind });
            out(c.json(Method::POST, "/v1/join", Some(&body)).await?)?;
        }
        Command::Ls { folder, dir } => {
            out(c
                .json(
                    Method::GET,
                    &format!("/v1/folders/{folder}/files?path={}", encode_query(&dir)),
                    None,
                )
                .await?)?;
        }
        Command::Cat { folder, path } => {
            let data = c
                .get_bytes(&format!(
                    "/v1/folders/{folder}/content?path={}",
                    encode_query(&path)
                ))
                .await?;
            std::io::stdout().lock().write_all(&data)?;
        }
        Command::Put { folder, path, from } => {
            let data = match from {
                Some(f) => std::fs::read(f)?,
                None => {
                    let mut buf = Vec::new();
                    std::io::stdin().lock().read_to_end(&mut buf)?;
                    buf
                }
            };
            c.put_bytes(
                &format!("/v1/folders/{folder}/content?path={}", encode_query(&path)),
                data,
            )
            .await?;
        }
        Command::Lease(l) => lease(c, l, json).await?,
        Command::Devices(Devices::List) => out(c.json(Method::GET, "/v1/devices", None).await?)?,
        Command::Devices(Devices::Add {
            id,
            addresses,
            name,
        }) => {
            let body = json!({ "id": id, "addresses": addresses, "name": name });
            out(c.json(Method::POST, "/v1/devices", Some(&body)).await?)?;
        }
        Command::Link { code: None, .. } => {
            out(c.json(Method::POST, "/v1/devices/link-code", None).await?)?
        }
        Command::Link {
            code: Some(code),
            force,
        } => {
            let body = json!({ "code": code, "force": force });
            out(c
                .json(Method::POST, "/v1/devices/link", Some(&body))
                .await?)?;
        }
        Command::Events { since, follow } => events(c, since, follow, json).await?,
        Command::Telemetry => out(c.json(Method::GET, "/v1/telemetry", None).await?)?,
        Command::Shutdown => {
            c.json(Method::POST, "/v1/shutdown", None).await?;
        }
        Command::Fleet(_) | Command::Release(_) | Command::Operator(_) => {}
    }
    Ok(())
}

async fn lease(c: &ControlClient, l: Lease, json: bool) -> Res {
    let (folder, path, action) = match l {
        Lease::Show { folder, path } => {
            let dir = path.rsplit_once('/').map_or("", |(d, _)| d);
            let list = c
                .json(
                    Method::GET,
                    &format!("/v1/folders/{folder}/files?path={}", encode_query(dir)),
                    None,
                )
                .await?;
            let entry = list
                .as_array()
                .and_then(|a| a.iter().find(|e| e["path"] == path.as_str()))
                .ok_or("no such file")?;
            return Ok(print(&entry["lease"], json)?);
        }
        Lease::Request { folder, path } => (folder, path, "acquire"),
        Lease::Release { folder, path } => (folder, path, "release"),
    };
    let body = json!({ "path": path, "action": action });
    print(
        &c.json(
            Method::POST,
            &format!("/v1/folders/{folder}/lease"),
            Some(&body),
        )
        .await?,
        json,
    )?;
    Ok(())
}

async fn events(c: &ControlClient, mut since: u64, follow: bool, json: bool) -> Res {
    loop {
        let timeout = if follow { 60 } else { 0 };
        let batch = c
            .json(
                Method::GET,
                &format!("/v1/events?since={since}&timeout={timeout}"),
                None,
            )
            .await?;
        let items = batch.as_array().cloned().unwrap_or_default();
        for e in &items {
            since = since.max(e["seq"].as_u64().unwrap_or(since));
            print(&Value::Array(vec![e.clone()]), json)?;
        }
        if !follow {
            return Ok(());
        }
    }
}

fn node_path(path: PathBuf, remote: bool) -> Result<PathBuf, std::io::Error> {
    if remote {
        Ok(path)
    } else {
        std::path::absolute(&path)
    }
}

async fn dial(d: &Dial) -> Result<(OperatorIdentity, Net), Box<dyn std::error::Error>> {
    let operator = d
        .operator
        .as_ref()
        .ok_or("--operator or PLAZA_OPERATOR is required")?;
    let op = OperatorIdentity::load_or_create(operator)?;
    let mut cfg = NetConfig::new(op.device.clone());
    cfg.relay = d
        .relay
        .clone()
        .map_or(RelayChoice::Disabled, |u| RelayChoice::Custom(vec![u]));
    cfg.local_discovery = d.lan;
    let net = Net::bind(cfg).await?;
    Ok((op, net))
}

// REQ-FLT-005
async fn remote_client(
    d: &Dial,
    device: &str,
) -> Result<ControlClient, Box<dyn std::error::Error>> {
    let device: DeviceId = device.parse()?;
    let (op, net) = dial(d).await?;
    let fleet = FleetClient::connect(&net, device, &d.addresses, &op).await?;
    Ok(ControlClient::remote(net, fleet))
}

// REQ-FLT-001, REQ-FLT-002
async fn fleet(d: &Dial, command: FleetCommand, json: bool) -> Res {
    let (op, net) = dial(d).await?;
    let (device, request) = match command {
        FleetCommand::Status { device } => (device, Op::Status(v1::StatusQuery {})),
        FleetCommand::Telemetry { device, since, max } => (
            device,
            Op::Telemetry(v1::TelemetryQuery {
                since_event: since,
                max_events: max,
            }),
        ),
        FleetCommand::Rescan { device, folder } => {
            let folder = match folder {
                Some(text) => text
                    .parse::<plaza_proto::ids::FolderId>()?
                    .as_bytes()
                    .to_vec(),
                None => Vec::new(),
            };
            (device, Op::Rescan(v1::RescanCommand { folder }))
        }
        FleetCommand::Restart { device } => (device, Op::Restart(v1::RestartCommand {})),
        FleetCommand::Update {
            device,
            manifest,
            binary,
        } => {
            let offer = v1::UpdateOffer {
                manifest: std::fs::read(manifest)?,
                binary: std::fs::read(binary)?,
            };
            (device, Op::Update(offer))
        }
    };
    let device: DeviceId = device.parse()?;
    let mut client = FleetClient::connect(&net, device, &d.addresses, &op).await?;
    let answer = client.call(request).await;
    client.close();
    net.close().await;
    print(&answer?, json)?;
    Ok(())
}

fn release(r: Release, json: bool) -> Res {
    match r {
        Release::Keygen { out } => {
            let key = load_or_create(&out)?;
            print(
                &json!({ "public_key": HEXLOWER.encode(&key.public()) }),
                json,
            )?;
        }
        Release::Sign {
            key,
            binary,
            release_number,
            version,
            target,
            notes,
            out,
        } => {
            let sk = load_or_create(&existing(&key)?)?;
            let bin = std::fs::read(&binary)?;
            let target = target.unwrap_or_else(|| update::own_target().to_owned());
            let now = plaza_node::telemetry::unix_now();
            let signed =
                update::sign_release(&sk, &version, release_number, &target, &bin, &notes, now);
            std::fs::write(&out, signed)?;
            print(
                &json!({ "manifest": out, "release_number": release_number, "target": target }),
                json,
            )?;
        }
    }
    Ok(())
}

fn existing(path: &Path) -> Result<PathBuf, String> {
    if path.is_file() {
        Ok(path.to_path_buf())
    } else {
        Err(format!("{} does not exist", path.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    // verifies REQ-FLT-005
    #[test]
    fn remote_and_dial_options_parse_for_any_command() {
        Cli::command().debug_assert();
        let device = DeviceId::new([7; 32]).to_string();
        let cli = Cli::try_parse_from([
            "plaza",
            "--remote",
            &device,
            "--addr",
            "127.0.0.1:1",
            "folders",
            "list",
        ])
        .unwrap();
        assert_eq!(cli.remote.as_deref(), Some(device.as_str()));
        assert_eq!(cli.dial.addresses, ["127.0.0.1:1"]);
        let later = Cli::try_parse_from(["plaza", "status", "--remote", &device]).unwrap();
        assert!(later.remote.is_some());
    }

    // verifies REQ-FLT-005
    #[tokio::test]
    async fn local_only_commands_refuse_remote() {
        let device = DeviceId::new([7; 32]).to_string();
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("k");
        let cli = Cli::try_parse_from([
            "plaza",
            "--remote",
            &device,
            "release",
            "keygen",
            "--out",
            out.to_str().unwrap(),
        ])
        .unwrap();
        let err = run(cli).await.unwrap_err();
        assert!(err.to_string().contains("--remote"), "{err}");
    }
}
