// SPDX-License-Identifier: AGPL-3.0-only
//! The Plaza folder engine: scan, ignore rules, global view, pull, conflicts, versions,
//! the ACL log, access filters and write leases.
//!
//! Every sync decision goes through `plaza-core`. Blocks arrive through [`BlockSource`],
//! so this crate opens no sockets.

pub mod acl;
mod engine;
mod error;
pub mod filter;
mod fsutil;
mod global;
pub mod ignore;
mod lease;
mod puller;
mod scanner;
mod versioner;
pub mod watch;

#[cfg(test)]
mod tests;

pub use acl::{AclLog, AclView, Member, Subject};
pub use engine::{FolderEngine, FolderStatus};
pub use error::{Result, SourceError, SyncError};
pub use filter::{filter_incoming, filter_outgoing};
pub use ignore::Ignore;
pub use lease::LeaseInfo;
pub use puller::{BlockSource, FileError, PullReport};
pub use scanner::ScanReport;
pub use versioner::FileVersion;
pub use watch::watch;
