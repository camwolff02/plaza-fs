// SPDX-License-Identifier: AGPL-3.0-only
//! Length-prefixed protobuf framing for byte streams.

use prost::Message;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

use crate::error::{ProtoError, Result};
use crate::v1;

/// The largest accepted frame body, in bytes.
pub const MAX_FRAME_LEN: u32 = 32 * 1024 * 1024;

/// Writes `msg` as a big-endian u32 length followed by its protobuf encoding.
pub async fn write_msg<W, M>(w: &mut W, msg: &M) -> Result<()>
where
    W: AsyncWrite + Unpin,
    M: Message,
{
    let body = msg.encode_to_vec();
    let len = u32::try_from(body.len()).map_err(|_| ProtoError::FrameTooLarge(u64::MAX))?;
    if len > MAX_FRAME_LEN {
        return Err(ProtoError::FrameTooLarge(u64::from(len)));
    }
    let mut buf = Vec::with_capacity(body.len().saturating_add(4));
    buf.extend_from_slice(&len.to_be_bytes());
    buf.extend_from_slice(&body);
    w.write_all(&buf).await?;
    w.flush().await?;
    Ok(())
}

/// Reads one framed message. `Ok(None)` means the stream ended cleanly before a length.
pub async fn read_msg<R, M>(r: &mut R) -> Result<Option<M>>
where
    R: AsyncRead + Unpin,
    M: Message + Default,
{
    let mut first = [0u8; 1];
    if r.read(&mut first).await? == 0 {
        return Ok(None);
    }
    let mut rest = [0u8; 3];
    r.read_exact(&mut rest).await?;
    let [a] = first;
    let [b, c, d] = rest;
    let len = u32::from_be_bytes([a, b, c, d]);
    if len > MAX_FRAME_LEN {
        return Err(ProtoError::FrameTooLarge(u64::from(len)));
    }
    let mut body = Vec::new();
    let got = r.take(u64::from(len)).read_to_end(&mut body).await?;
    if u64::try_from(got).ok() != Some(u64::from(len)) {
        return Err(std::io::Error::from(std::io::ErrorKind::UnexpectedEof).into());
    }
    M::decode(body.as_slice())
        .map(Some)
        .map_err(|e| ProtoError::Decode(e.to_string()))
}

/// Writes one PXP frame.
pub async fn write_frame<W: AsyncWrite + Unpin>(w: &mut W, frame: &v1::Frame) -> Result<()> {
    write_msg(w, frame).await
}

/// Reads one PXP frame; `Ok(None)` on clean end of stream.
pub async fn read_frame<R: AsyncRead + Unpin>(r: &mut R) -> Result<Option<v1::Frame>> {
    read_msg(r).await
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::indexing_slicing,
        clippy::panic,
        clippy::as_conversions,
        clippy::arithmetic_side_effects,
        clippy::wildcard_enum_match_arm
    )]
    use super::*;

    fn ping() -> v1::Frame {
        v1::Frame {
            message: Some(v1::frame::Message::Ping(v1::Ping {})),
        }
    }

    #[tokio::test]
    async fn round_trip_and_eof() {
        let mut buf = Vec::new();
        write_frame(&mut buf, &ping()).await.unwrap();
        let close = v1::Frame {
            message: Some(v1::frame::Message::Close(v1::Close { reason: "x".into() })),
        };
        write_frame(&mut buf, &close).await.unwrap();
        let mut r = buf.as_slice();
        assert_eq!(read_frame(&mut r).await.unwrap(), Some(ping()));
        assert_eq!(read_frame(&mut r).await.unwrap(), Some(close));
        assert_eq!(read_frame(&mut r).await.unwrap(), None);
    }

    #[tokio::test]
    async fn over_limit_rejected() {
        let len = (MAX_FRAME_LEN + 1).to_be_bytes();
        let mut r = len.as_slice();
        assert!(matches!(
            read_frame(&mut r).await,
            Err(ProtoError::FrameTooLarge(_))
        ));
    }

    #[tokio::test]
    async fn truncated_rejected() {
        let mut buf = Vec::new();
        write_frame(
            &mut buf,
            &v1::Frame {
                message: Some(v1::frame::Message::Close(v1::Close {
                    reason: "abcdef".into(),
                })),
            },
        )
        .await
        .unwrap();
        buf.pop();
        let mut r = buf.as_slice();
        assert!(matches!(read_frame(&mut r).await, Err(ProtoError::Io(_))));
        let mut r = &buf[..2];
        assert!(matches!(read_frame(&mut r).await, Err(ProtoError::Io(_))));
    }

    #[tokio::test]
    async fn generic_messages() {
        let mut buf = Vec::new();
        let m = v1::FleetRequest { id: 4, op: None };
        write_msg(&mut buf, &m).await.unwrap();
        let mut r = buf.as_slice();
        assert_eq!(
            read_msg::<_, v1::FleetRequest>(&mut r).await.unwrap(),
            Some(m)
        );
    }
}
