//! Minimal local command line for the persisted Plaza core prototype.

use plaza_fs::{
    Authority, ContentId, DeviceId, RelativePath, Repository, RepositoryId, RepositoryStore, Scope,
    daemon::Daemon,
};
use std::collections::BTreeSet;
use std::error::Error;
use std::path::PathBuf;

fn argument(
    arguments: &mut impl Iterator<Item = String>,
    name: &'static str,
) -> Result<String, String> {
    arguments.next().ok_or_else(|| format!("missing {name}"))
}

fn device(value: String) -> Result<DeviceId, String> {
    DeviceId::new(value).map_err(|error| error.to_string())
}

fn path(value: String) -> Result<RelativePath, String> {
    RelativePath::new(value).map_err(|error| error.to_string())
}

fn open(store_root: String) -> Result<(RepositoryStore, Daemon), String> {
    let store = RepositoryStore::new(PathBuf::from(store_root));
    let daemon = Daemon::open(&store).map_err(|error| error.to_string())?;
    Ok((store, daemon))
}

fn run(mut arguments: impl Iterator<Item = String>) -> Result<String, String> {
    let command = argument(&mut arguments, "command")?;
    match command.as_str() {
        "init" => {
            let store_root = argument(&mut arguments, "store directory")?;
            let repository = RepositoryId::new(argument(&mut arguments, "repository id")?)
                .map_err(|error| error.to_string())?;
            let founder = device(argument(&mut arguments, "founder device id")?)?;
            let store = RepositoryStore::new(PathBuf::from(store_root));
            let daemon = Daemon::new(Repository::new(repository, founder));
            daemon.save(&store).map_err(|error| error.to_string())?;
            Ok("initialized".to_owned())
        }
        "commit" => {
            let store_root = argument(&mut arguments, "store directory")?;
            let actor = device(argument(&mut arguments, "actor device id")?)?;
            let file = path(argument(&mut arguments, "relative path")?)?;
            let content = ContentId::new(argument(&mut arguments, "content id")?)
                .map_err(|error| error.to_string())?;
            let (store, mut daemon) = open(store_root)?;
            daemon
                .commit(&actor, file, content, BTreeSet::new())
                .map_err(|error| error.to_string())?;
            daemon.save(&store).map_err(|error| error.to_string())?;
            Ok("committed".to_owned())
        }
        "grant-read" => {
            let store_root = argument(&mut arguments, "store directory")?;
            let actor = device(argument(&mut arguments, "actor device id")?)?;
            let recipient = device(argument(&mut arguments, "recipient device id")?)?;
            let file = path(argument(&mut arguments, "relative path")?)?;
            let (store, mut daemon) = open(store_root)?;
            let mut authorities = BTreeSet::new();
            authorities.insert(Authority::Read);
            let grant = daemon
                .grant(&actor, Scope::File(file), recipient, authorities)
                .map_err(|error| error.to_string())?;
            daemon.save(&store).map_err(|error| error.to_string())?;
            Ok(format!("granted {}", grant.id.as_str()))
        }
        "heads" => {
            let store_root = argument(&mut arguments, "store directory")?;
            let actor = device(argument(&mut arguments, "actor device id")?)?;
            let file = path(argument(&mut arguments, "relative path")?)?;
            let (_, daemon) = open(store_root)?;
            let heads = daemon
                .heads(&actor, &file)
                .map_err(|error| error.to_string())?;
            Ok(format!("{} head(s)", heads.len()))
        }
        "backup" => {
            let store_root = argument(&mut arguments, "store directory")?;
            let actor = device(argument(&mut arguments, "actor device id")?)?;
            let name = argument(&mut arguments, "backup name")?;
            let (store, mut daemon) = open(store_root)?;
            let snapshot = daemon
                .backup(&actor, name)
                .map_err(|error| error.to_string())?;
            daemon.save(&store).map_err(|error| error.to_string())?;
            Ok(format!("backed up {}", snapshot.name))
        }
        _ => Err("commands: init, commit, grant-read, heads, backup".to_owned()),
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    match run(std::env::args().skip(1)) {
        Ok(output) => {
            println!("{output}");
            Ok(())
        }
        Err(error) => Err(error.into()),
    }
}
