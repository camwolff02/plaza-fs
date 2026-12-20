//! Development channel publishing tool.
//!
//! `plaza-dev` builds a signed dev-channel update directory from a frontend
//! build and an optional backend binary. It is part of the temporary
//! development channel (tickets pf-oirg and pf-gz91).

use plaza_fs::dev_channel::{
    DevConfig, build_manifest, current_frontend, encode_frontend_bundle, fetch_manifest,
    finalize_cli_backend_with_lock, flash_update, flash_update_with_lock, load_config,
    public_key_hex, recover_pending_backend_with_lock, rollback_frontend, save_config,
    sign_manifest, supervise_backend, try_lock_updates, verify_signed_manifest, write_file,
};
use std::error::Error;
use std::fs;

const USAGE: &str = "usage: plaza-dev <command>\n  configure <state-dir> <endpoint> <public-key> [--auto]\n  status|check|rollback|reload|restart <state-dir>\n  supervise <backend-executable> <state-dir>\n  supervisor-check                   verify the installed restart supervisor\n  apply|update <state-dir> [backend-executable [--cli-backend]]\n  public-key <seed-file>             print the public key for a seed file\n  publish --version <v> --frontend <dir> [--backend <file>] [--notes <text>] --key <seed-file> --out <dir>";

fn argument(arguments: &mut impl Iterator<Item = String>, name: &str) -> Result<String, String> {
    arguments.next().ok_or_else(|| format!("missing {name}"))
}

fn probe_cli_backend(executable: &std::path::Path) -> bool {
    let Ok(mut child) = std::process::Command::new(executable)
        .arg("--dev-health-check")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
    else {
        return false;
    };
    let started = std::time::Instant::now();
    while started.elapsed() < std::time::Duration::from_secs(10) {
        match child.try_wait() {
            Ok(Some(status)) => {
                return status.success()
                    && child
                        .wait_with_output()
                        .is_ok_and(|output| output.stdout == b"plaza-dev-health-v1\n");
            }
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(100)),
            Err(_) => break,
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    false
}

async fn run(arguments: Vec<String>) -> Result<String, String> {
    let mut arguments = arguments.into_iter();
    let command = argument(&mut arguments, "command")?;
    match command.as_str() {
        "configure" => {
            let root = argument(&mut arguments, "state directory")?;
            let endpoint = argument(&mut arguments, "endpoint")?;
            let public_key = argument(&mut arguments, "public key")?;
            let auto = match arguments.next().as_deref() {
                None => false,
                Some("--auto") => true,
                Some(_) => return Err("expected --auto".to_owned()),
            };
            if arguments.next().is_some() {
                return Err("unexpected argument".to_owned());
            }
            let config = DevConfig {
                endpoint: Some(endpoint),
                public_key: Some(public_key),
                auto,
            };
            save_config(std::path::Path::new(&root), &config).map_err(|error| error.to_string())?;
            Ok("configured".to_owned())
        }
        "supervise" => {
            let executable = argument(&mut arguments, "backend executable")?;
            let root = argument(&mut arguments, "state directory")?;
            let root = std::path::Path::new(&root);
            let (mut child, healthy) = supervise_backend(
                std::path::Path::new(&executable),
                root,
                std::time::Duration::from_secs(5),
            )
            .map_err(|error| error.to_string())?;
            for name in ["supervisor.pending", "restart.pending"] {
                match fs::remove_file(root.join(name)) {
                    Ok(()) => {}
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                    Err(error) => return Err(error.to_string()),
                }
            }
            fs::write(
                root.join("reload.ack"),
                if healthy {
                    b"restarted\n".as_slice()
                } else {
                    b"rolled-back\n".as_slice()
                },
            )
            .map_err(|error| error.to_string())?;
            let status = child.wait().map_err(|error| error.to_string())?;
            if !status.success() {
                return Err(format!("backend exited with {status}"));
            }
            Ok("backend exited".to_owned())
        }
        "supervisor-check" => {
            if arguments.next().is_some() {
                return Err("unexpected argument".to_owned());
            }
            Ok("plaza-supervisor-v1".to_owned())
        }
        "reload" | "restart" => {
            let root = argument(&mut arguments, "state directory")?;
            let root = std::path::Path::new(&root);
            if !root.is_dir() {
                return Err("development channel state directory does not exist".to_owned());
            }
            let acknowledgement = root.join("reload.ack");
            match fs::remove_file(&acknowledgement) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(error.to_string()),
            };
            let temporary = root.join(format!(".request-{}", std::process::id()));
            let mut options = fs::OpenOptions::new();
            options.write(true).create_new(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt as _;
                options.mode(0o600);
            }
            let mut file = options
                .open(&temporary)
                .map_err(|error| error.to_string())?;
            use std::io::Write as _;
            writeln!(file, "{command}").map_err(|error| error.to_string())?;
            fs::rename(&temporary, root.join("reload.request"))
                .map_err(|error| error.to_string())?;
            let expected = if command == "reload" {
                "reloaded\n"
            } else {
                "restarted\n"
            };
            for _ in 0..150 {
                match fs::read_to_string(&acknowledgement).ok().as_deref() {
                    Some(value) if value == expected => return Ok(format!("{command} completed")),
                    Some("rolled-back\n") => {
                        return Err("backend update rolled back after failed startup".to_owned());
                    }
                    Some("restart-failed\n") => {
                        return Err("development-channel supervisor failed to start".to_owned());
                    }
                    _ => {}
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            Err(format!("{command} request was not acknowledged"))
        }
        "status" => {
            let root = argument(&mut arguments, "state directory")?;
            let config =
                load_config(std::path::Path::new(&root)).map_err(|error| error.to_string())?;
            Ok(format!(
                "{}",
                serde_json::json!({"endpoint": config.endpoint, "current": current_frontend(std::path::Path::new(&root)).map(|(version, _)| version)})
            ))
        }
        "rollback" => {
            let root = argument(&mut arguments, "state directory")?;
            let version = rollback_frontend(std::path::Path::new(&root))
                .map_err(|error| error.to_string())?;
            Ok(format!("{}", serde_json::json!({"current": version})))
        }
        "check" | "apply" | "update" => {
            let root = argument(&mut arguments, "state directory")?;
            let backend_path = arguments.next();
            let cli_backend = match arguments.next().as_deref() {
                None => false,
                Some("--cli-backend") if command != "check" && backend_path.is_some() => true,
                _ => return Err("expected --cli-backend after a backend executable".to_owned()),
            };
            if arguments.next().is_some() {
                return Err("unexpected argument".to_owned());
            }
            let root = std::path::Path::new(&root);
            let config = load_config(root).map_err(|error| error.to_string())?;
            let endpoint = config.endpoint.ok_or("missing endpoint")?;
            let key = config.public_key.ok_or("missing public key")?;
            let update_lock = if cli_backend {
                let lock = try_lock_updates(root).map_err(|error| error.to_string())?;
                let path = std::path::Path::new(
                    backend_path
                        .as_deref()
                        .ok_or("missing backend executable")?,
                );
                recover_pending_backend_with_lock(root, path, &lock)
                    .map_err(|error| error.to_string())?;
                Some(lock)
            } else {
                None
            };
            let manifest = if command == "check" {
                let bytes = fetch_manifest(&endpoint)
                    .await
                    .map_err(|error| error.to_string())?;
                verify_signed_manifest(&bytes, &key).map_err(|error| error.to_string())?
            } else {
                if let Some(lock) = update_lock.as_ref() {
                    flash_update_with_lock(
                        root,
                        &endpoint,
                        &key,
                        backend_path.as_deref().map(std::path::Path::new),
                        lock,
                    )
                    .await
                } else {
                    flash_update(
                        root,
                        &endpoint,
                        &key,
                        backend_path.as_deref().map(std::path::Path::new),
                    )
                    .await
                }
                .map_err(|error| error.to_string())?
            };
            if cli_backend && manifest.backend.is_some() {
                let path = std::path::Path::new(
                    backend_path
                        .as_deref()
                        .ok_or("missing backend executable")?,
                );
                let healthy = probe_cli_backend(path);
                let lock = update_lock.as_ref().ok_or("update lock is missing")?;
                finalize_cli_backend_with_lock(root, path, healthy, lock)
                    .map_err(|error| error.to_string())?;
            }
            Ok(format!(
                "{}",
                serde_json::json!({"version": manifest.version, "frontend": manifest.frontend.is_some(), "backend": manifest.backend.is_some()})
            ))
        }
        "public-key" => {
            let path = argument(&mut arguments, "seed file")?;
            let seed = fs::read_to_string(&path).map_err(|error| error.to_string())?;
            public_key_hex(seed.trim()).map_err(|error| error.to_string())
        }
        "publish" => {
            let mut version = None;
            let mut frontend = None;
            let mut backend = None;
            let mut notes = String::new();
            let mut key = None;
            let mut out = None;
            while let Some(flag) = arguments.next() {
                let value = argument(&mut arguments, &flag)?;
                match flag.as_str() {
                    "--version" => version = Some(value),
                    "--frontend" => frontend = Some(value),
                    "--backend" => backend = Some(value),
                    "--notes" => notes = value,
                    "--key" => key = Some(value),
                    "--out" => out = Some(value),
                    other => return Err(format!("unknown flag {other}")),
                }
            }
            let version = version.ok_or_else(|| "missing --version".to_owned())?;
            let frontend = frontend.ok_or_else(|| "missing --frontend".to_owned())?;
            let key = key.ok_or_else(|| "missing --key".to_owned())?;
            let out = out.ok_or_else(|| "missing --out".to_owned())?;
            let out_path = std::path::PathBuf::from(&out);
            let bundle = encode_frontend_bundle(std::path::Path::new(&frontend))
                .map_err(|error| error.to_string())?;
            write_file(&out_path.join("bundle.json"), &bundle)
                .map_err(|error| error.to_string())?;
            let backend_bytes = match backend {
                Some(path) => {
                    let bytes = fs::read(&path).map_err(|error| error.to_string())?;
                    write_file(&out_path.join("backend.bin"), &bytes)
                        .map_err(|error| error.to_string())?;
                    Some(bytes)
                }
                None => None,
            };
            let manifest =
                build_manifest(&version, &notes, Some(&bundle), backend_bytes.as_deref());
            let seed = fs::read_to_string(&key).map_err(|error| error.to_string())?;
            let signed =
                sign_manifest(&manifest, seed.trim()).map_err(|error| error.to_string())?;
            write_file(&out_path.join("manifest.json"), &signed)
                .map_err(|error| error.to_string())?;
            Ok(format!(
                "published {} to {} ({} bytes bundle)",
                version,
                out,
                bundle.len()
            ))
        }
        other => Err(format!("unknown command {other}\n{USAGE}")),
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    match run(std::env::args().skip(1).collect()).await {
        Ok(output) => {
            println!("{output}");
            Ok(())
        }
        Err(error) => Err(error.into()),
    }
}
