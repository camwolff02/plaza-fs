//! Development channel publishing tool.
//!
//! `plaza-dev` builds a signed dev-channel update directory from a frontend
//! build and an optional backend binary. It is part of the temporary
//! development channel (tickets pf-oirg and pf-gz91).

use plaza_fs::dev_channel::{
    DevConfig, apply_backend, build_manifest, current_frontend, decode_frontend_bundle,
    encode_frontend_bundle, fetch_artifact, fetch_manifest, install_frontend, load_config,
    public_key_hex, rollback_frontend, save_config, sign_manifest, verify_signed_manifest,
    write_file,
};
use std::error::Error;
use std::fs;

const USAGE: &str = "usage: plaza-dev <command>\n  configure <state-dir> <endpoint> <public-key>\n  status|check|rollback <state-dir>\n  apply|update <state-dir> [backend-executable]\n  public-key <seed-file>             print the public key for a seed file\n  publish --version <v> --frontend <dir> [--backend <file>] [--notes <text>] --key <seed-file> --out <dir>";

fn argument(arguments: &mut impl Iterator<Item = String>, name: &str) -> Result<String, String> {
    arguments.next().ok_or_else(|| format!("missing {name}"))
}

async fn run(arguments: Vec<String>) -> Result<String, String> {
    let mut arguments = arguments.into_iter();
    let command = argument(&mut arguments, "command")?;
    match command.as_str() {
        "configure" => {
            let root = argument(&mut arguments, "state directory")?;
            let endpoint = argument(&mut arguments, "endpoint")?;
            let public_key = argument(&mut arguments, "public key")?;
            let config = DevConfig {
                endpoint: Some(endpoint),
                public_key: Some(public_key),
                auto: false,
            };
            save_config(std::path::Path::new(&root), &config).map_err(|error| error.to_string())?;
            Ok("configured".to_owned())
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
            let root = std::path::Path::new(&root);
            let config = load_config(root).map_err(|error| error.to_string())?;
            let endpoint = config.endpoint.ok_or("missing endpoint")?;
            let key = config.public_key.ok_or("missing public key")?;
            let bytes = fetch_manifest(&endpoint)
                .await
                .map_err(|error| error.to_string())?;
            let manifest =
                verify_signed_manifest(&bytes, &key).map_err(|error| error.to_string())?;
            if command != "check" {
                let frontend = match &manifest.frontend {
                    Some(artifact) => Some(
                        decode_frontend_bundle(
                            &fetch_artifact(&endpoint, artifact)
                                .await
                                .map_err(|error| error.to_string())?,
                        )
                        .map_err(|error| error.to_string())?,
                    ),
                    None => None,
                };
                let backend = match &manifest.backend {
                    Some(artifact) => Some(
                        fetch_artifact(&endpoint, artifact)
                            .await
                            .map_err(|error| error.to_string())?,
                    ),
                    None => None,
                };
                if backend.is_some() && frontend.is_some() {
                    return Err(
                        "combined frontend and backend updates are not supported by this command"
                            .to_owned(),
                    );
                }
                if backend.is_some() && backend_path.is_none() {
                    return Err("backend update requires an explicit executable path".to_owned());
                }
                if let Some(files) = frontend {
                    install_frontend(root, &manifest.version, &files)
                        .map_err(|error| error.to_string())?;
                }
                if let (Some(bytes), Some(path)) = (backend, backend_path) {
                    apply_backend(std::path::Path::new(&path), &bytes)
                        .map_err(|error| error.to_string())?;
                }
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
