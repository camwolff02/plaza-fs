// SPDX-License-Identifier: AGPL-3.0-only
//! Local and global peer discovery.

use plaza_proto::keys::SecretKey;
use plaza_proto::sign::{self, Context};
use plaza_proto::v1;

use crate::util::unix_now;

pub mod global;
pub mod local;

/// Signs an `Announcement` of `addresses` under the device key.
pub(crate) fn signed_announcement(
    secret: &SecretKey,
    addresses: Vec<String>,
    instance_id: u64,
) -> v1::Signed {
    let announcement = v1::Announcement {
        device: secret.public().to_vec(),
        addresses,
        instance_id,
        timestamp: unix_now(),
    };
    sign::sign_message(Context::Announce, secret, &announcement)
}
