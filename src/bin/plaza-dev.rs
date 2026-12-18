//! Development channel publishing tool.
//!
//! `plaza-dev` builds a signed dev-channel update directory from a frontend
//! build and an optional backend binary. It is part of the temporary
//! development channel (tickets pf-oirg and pf-gz91).

use plaza_fs::dev_channel::{
    build_manifest, encode_frontend_bundle, public_key_hex, sign_manifest, write_file,
};
use std::error::Error;
use std::fs;

const USAGE: &str = "usage: plaza-dev <command>\n  public-key <seed-file>             print the public key for a seed file\n  publish --version <v> --frontend <dir> [--backend <file>] [--notes <text>] --key <seed-file> --out <dir>";

fn argument(arguments: &mut impl Iterator<Item = String>, name: &str) -> Result<String, String> {
    arguments.next().ok_or_else(|| format!("missing {name}"))
}

fn run(arguments: Vec<String>) -> Result<String, String> {
    let mut arguments = arguments.into_iter();
    let command = argument(&mut arguments, "command")?;
    match command.as_str() {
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

fn main() -> Result<(), Box<dyn Error>> {
    match run(std::env::args().skip(1).collect()) {
        Ok(output) => {
            println!("{output}");
            Ok(())
        }
        Err(error) => Err(error.into()),
    }
}
