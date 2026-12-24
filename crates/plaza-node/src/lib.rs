// SPDX-License-Identifier: AGPL-3.0-only
//! The Plaza node: the frontend-agnostic Rust API over sync and networking, the Control
//! API server and WebDAV gateway, fleet administration and the update stager.
//!
//! Open a [`Node`] on a state directory, [`Node::start`] it, then serve
//! [`control::serve`] for local clients. Specs: `spec/pxp-v1.md`, `spec/identity-v1.md`,
//! `spec/control-v1.md` and `spec/fleet-v1.md`.

pub mod api;
pub mod config;
pub mod control;
mod dav;
pub mod embedded;
pub mod error;
mod files;
pub mod fleet;
mod folders;
pub mod identity;
mod link;
mod node;
mod session;
mod sharing;
pub mod telemetry;
pub mod update;

pub use error::{ErrorCode, NodeError, Result};
pub use files::LeaseAction;
pub use folders::FolderPatch;
pub use link::{LINK_PREFIX, LINK_TTL_S};
pub use node::{MAX_EVENT_WAIT, Node, NodeOptions, STORE_FILE};
pub use plaza_store::{FolderKind, WriteMode};
