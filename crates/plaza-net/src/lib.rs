// SPDX-License-Identifier: AGPL-3.0-only
//! Encrypted transport, PXP sessions and peer discovery for Plaza.

mod addr;
pub mod discovery;
mod error;
mod net;
pub mod pxp;
mod util;

pub use error::{NetError, Result};
pub use net::{
    ALPN_FLEET, ALPN_LINK, ALPN_PXP, Connection, DEFAULT_DISCOVERY_PORT, Incoming, Net, NetConfig,
    RecvStream, RelayChoice, SendStream,
};
