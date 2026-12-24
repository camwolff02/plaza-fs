// SPDX-License-Identifier: AGPL-3.0-only
//! PXP sessions: one bidirectional stream of frames with multiplexed requests.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use plaza_proto::ProtoError;
use plaza_proto::frame::{MAX_FRAME_LEN, read_frame, write_frame};
use plaza_proto::ids::DeviceId;
use plaza_proto::v1::{self, frame::Message};
use prost::Message as _;
use tokio::io::AsyncWrite;
use tokio::sync::{OwnedSemaphorePermit, Semaphore, mpsc, oneshot};
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

use crate::error::{NetError, Result};
use crate::net::{Connection, RecvStream, SendStream};
use crate::util::lock;

const INBOUND_QUEUE: usize = 1024;
const OUTBOUND_QUEUE: usize = 256;
const QUEUE_BYTES: u32 = 64 * 1024 * 1024;
const _: () = assert!(QUEUE_BYTES >= MAX_FRAME_LEN);
const CLOSE_FLUSH_WAIT: Duration = Duration::from_secs(2);

/// Timing of a session; the defaults are the protocol values.
#[derive(Clone, Copy, Debug)]
pub struct SessionOptions {
    /// Send a Ping after this long without sending anything.
    pub ping_after: Duration,
    /// Treat the peer as dead after this long without any inbound frame.
    pub dead_after: Duration,
    /// Fail a request that gets no response in this time.
    pub request_timeout: Duration,
    /// The time allowed for the Hello exchange.
    pub handshake_timeout: Duration,
}

impl Default for SessionOptions {
    fn default() -> Self {
        Self {
            ping_after: Duration::from_secs(60),
            dead_after: Duration::from_secs(180),
            request_timeout: Duration::from_secs(60),
            handshake_timeout: Duration::from_secs(10),
        }
    }
}

enum Waiter {
    Request(oneshot::Sender<v1::Response>),
    Lease(oneshot::Sender<v1::LeaseResponse>),
}

#[derive(Default)]
struct Pending {
    waiters: HashMap<u64, Waiter>,
    closed: Option<String>,
}

enum Out {
    Frame(v1::Frame, Option<OwnedSemaphorePermit>),
    Close(v1::Frame),
}

type Inbound = (v1::Frame, OwnedSemaphorePermit);

struct Shared {
    remote: DeviceId,
    conn: Connection,
    opts: SessionOptions,
    next_id: AtomicU64,
    pending: Mutex<Pending>,
    out: mpsc::Sender<Out>,
    out_bytes: Arc<Semaphore>,
    shutdown: CancellationToken,
}

impl Shared {
    fn fail(&self, reason: &str) {
        {
            let mut pending = lock(&self.pending);
            if pending.closed.is_none() {
                pending.closed = Some(reason.to_string());
            }
            pending.waiters.clear();
        }
        self.shutdown.cancel();
        self.conn.close(reason);
    }

    fn closed_reason(&self) -> String {
        lock(&self.pending)
            .closed
            .clone()
            .unwrap_or_else(|| "connection lost".to_string())
    }

    fn register(&self, waiter: Waiter) -> Result<u64> {
        let mut pending = lock(&self.pending);
        if let Some(reason) = &pending.closed {
            return Err(NetError::Closed(reason.clone()));
        }
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        pending.waiters.insert(id, waiter);
        Ok(id)
    }

    fn take_waiter(&self, id: u64) -> Option<Waiter> {
        lock(&self.pending).waiters.remove(&id)
    }

    async fn send_frame(&self, frame: v1::Frame) -> Result<()> {
        let len = u64::try_from(frame.encoded_len()).unwrap_or(u64::MAX);
        if len > u64::from(MAX_FRAME_LEN) {
            return Err(NetError::Proto(ProtoError::FrameTooLarge(len)));
        }
        let permit = charge(&self.out_bytes, frame.encoded_len())
            .await
            .ok_or_else(|| NetError::Closed(self.closed_reason()))?;
        self.out
            .send(Out::Frame(frame, Some(permit)))
            .await
            .map_err(|_| NetError::Closed(self.closed_reason()))
    }
}

struct WaiterGuard<'a> {
    shared: &'a Shared,
    id: u64,
}

impl Drop for WaiterGuard<'_> {
    fn drop(&mut self) {
        self.shared.take_waiter(self.id);
    }
}

/// An established PXP session. Share it behind an `Arc`; every method takes `&self`.
pub struct Session {
    shared: Arc<Shared>,
    inbound: tokio::sync::Mutex<mpsc::Receiver<Inbound>>,
    tasks: Vec<JoinHandle<()>>,
}

impl std::fmt::Debug for Session {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Session")
            .field("remote", &self.shared.remote)
            .finish_non_exhaustive()
    }
}

fn hello_frame(hello: v1::Hello) -> v1::Frame {
    v1::Frame {
        message: Some(Message::Hello(hello)),
    }
}

async fn read_hello(recv: &mut RecvStream) -> Result<v1::Hello> {
    match read_frame(recv).await? {
        Some(v1::Frame {
            message: Some(Message::Hello(hello)),
        }) => Ok(hello),
        Some(_) => Err(NetError::ExpectedHello),
        None => Err(NetError::Closed("peer closed during handshake".into())),
    }
}

fn byte_budget() -> Arc<Semaphore> {
    Arc::new(Semaphore::new(
        usize::try_from(QUEUE_BYTES).unwrap_or(usize::MAX),
    ))
}

async fn charge(budget: &Arc<Semaphore>, len: usize) -> Option<OwnedSemaphorePermit> {
    let n = u32::try_from(len).unwrap_or(u32::MAX).min(QUEUE_BYTES);
    Arc::clone(budget).acquire_many_owned(n).await.ok()
}

async fn write_within<W: AsyncWrite + Unpin>(
    send: &mut W,
    frame: &v1::Frame,
    limit: Duration,
) -> Result<()> {
    within(limit, "frame write", async {
        Ok(write_frame(send, frame).await?)
    })
    .await
}

async fn within<T>(
    limit: Duration,
    what: &'static str,
    fut: impl std::future::Future<Output = Result<T>>,
) -> Result<T> {
    tokio::time::timeout(limit, fut)
        .await
        .map_err(|_| NetError::Timeout { what })?
}

impl Session {
    /// Opens the stream, sends `local_hello` and reads the peer's Hello.
    ///
    /// Fails when the peer sends anything but a Hello, or when it is not done in 10 s.
    // REQ-NET-001
    pub async fn dial(conn: Connection, local_hello: v1::Hello) -> Result<(Self, v1::Hello)> {
        Self::dial_with(conn, local_hello, SessionOptions::default()).await
    }

    /// Like [`Self::dial`] with explicit timing.
    pub async fn dial_with(
        conn: Connection,
        local_hello: v1::Hello,
        opts: SessionOptions,
    ) -> Result<(Self, v1::Hello)> {
        let (send, recv, peer) = within(opts.handshake_timeout, "hello exchange", async {
            let (mut send, mut recv) = conn.open_bi().await?;
            write_frame(&mut send, &hello_frame(local_hello)).await?;
            let peer = read_hello(&mut recv).await?;
            Ok((send, recv, peer))
        })
        .await?;
        Ok((Self::start(conn, send, recv, opts), peer))
    }

    /// Waits for the peer's stream and Hello, then answers with `local_hello`.
    ///
    /// Fails when the peer sends anything but a Hello, or when it is not done in 10 s.
    // REQ-NET-001
    pub async fn accept(conn: Connection, local_hello: v1::Hello) -> Result<(Self, v1::Hello)> {
        Self::accept_with(conn, local_hello, SessionOptions::default()).await
    }

    /// Like [`Self::accept`] with explicit timing.
    pub async fn accept_with(
        conn: Connection,
        local_hello: v1::Hello,
        opts: SessionOptions,
    ) -> Result<(Self, v1::Hello)> {
        let (send, recv, peer) = within(opts.handshake_timeout, "hello exchange", async {
            let (mut send, mut recv) = conn.accept_bi().await?;
            let peer = read_hello(&mut recv).await?;
            write_frame(&mut send, &hello_frame(local_hello)).await?;
            Ok((send, recv, peer))
        })
        .await?;
        Ok((Self::start(conn, send, recv, opts), peer))
    }

    fn start(conn: Connection, send: SendStream, recv: RecvStream, opts: SessionOptions) -> Self {
        let (out_tx, out_rx) = mpsc::channel(OUTBOUND_QUEUE);
        let (in_tx, in_rx) = mpsc::channel(INBOUND_QUEUE);
        let shared = Arc::new(Shared {
            remote: conn.remote(),
            conn,
            opts,
            next_id: AtomicU64::new(1),
            pending: Mutex::new(Pending::default()),
            out: out_tx,
            out_bytes: byte_budget(),
            shutdown: CancellationToken::new(),
        });
        let tasks = vec![
            tokio::spawn(write_loop(Arc::clone(&shared), send, out_rx)),
            tokio::spawn(read_loop(Arc::clone(&shared), recv, in_tx, byte_budget())),
        ];
        Self {
            shared,
            inbound: tokio::sync::Mutex::new(in_rx),
            tasks,
        }
    }

    /// The authenticated remote device.
    pub fn remote(&self) -> DeviceId {
        self.shared.remote
    }

    /// Sends a frame that is not a request.
    ///
    /// Fails when the session is closed or the frame exceeds the frame limit.
    pub async fn send(&self, frame: v1::Frame) -> Result<()> {
        self.shared.send_frame(frame).await
    }

    /// Sends `req` under a fresh id and waits for its response. Many may be in flight.
    ///
    /// Fails when the session closes or no response arrives in the request timeout.
    // REQ-NET-001
    pub async fn request(&self, mut req: v1::Request) -> Result<v1::Response> {
        let (tx, rx) = oneshot::channel();
        let id = self.shared.register(Waiter::Request(tx))?;
        let _guard = WaiterGuard {
            shared: &self.shared,
            id,
        };
        req.id = id;
        self.shared
            .send_frame(v1::Frame {
                message: Some(Message::Request(req)),
            })
            .await?;
        self.await_reply(id, rx).await
    }

    /// Like [`Self::request`] for a lease request.
    ///
    /// Fails when the session closes or no response arrives in the request timeout.
    pub async fn lease_request(&self, mut req: v1::LeaseRequest) -> Result<v1::LeaseResponse> {
        let (tx, rx) = oneshot::channel();
        let id = self.shared.register(Waiter::Lease(tx))?;
        let _guard = WaiterGuard {
            shared: &self.shared,
            id,
        };
        req.id = id;
        self.shared
            .send_frame(v1::Frame {
                message: Some(Message::LeaseRequest(req)),
            })
            .await?;
        self.await_reply(id, rx).await
    }

    async fn await_reply<T>(&self, id: u64, rx: oneshot::Receiver<T>) -> Result<T> {
        match tokio::time::timeout(self.shared.opts.request_timeout, rx).await {
            Ok(Ok(reply)) => Ok(reply),
            Ok(Err(_)) => Err(NetError::Closed(self.shared.closed_reason())),
            Err(_) => Err(NetError::RequestTimeout { id }),
        }
    }

    /// The next inbound frame other than a Response, LeaseResponse or Ping, or `None` once the
    /// session has ended. Callers must keep reading, or the peer's frames back up.
    pub async fn next_inbound(&self) -> Option<v1::Frame> {
        self.inbound
            .lock()
            .await
            .recv()
            .await
            .map(|(frame, _)| frame)
    }

    /// Sends a Close frame with `reason`, then ends the session.
    pub async fn close(&self, reason: &str) {
        let frame = v1::Frame {
            message: Some(Message::Close(v1::Close {
                reason: reason.to_string(),
            })),
        };
        let queued =
            tokio::time::timeout(CLOSE_FLUSH_WAIT, self.shared.out.send(Out::Close(frame)));
        if matches!(queued.await, Ok(Ok(()))) {
            let wait = CLOSE_FLUSH_WAIT.saturating_add(CLOSE_FLUSH_WAIT);
            let _ = tokio::time::timeout(wait, self.shared.shutdown.cancelled()).await;
        }
        self.shared.fail("closed locally");
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.shared.fail("session dropped");
        for task in &self.tasks {
            task.abort();
        }
    }
}

async fn write_loop(shared: Arc<Shared>, mut send: SendStream, mut rx: mpsc::Receiver<Out>) {
    loop {
        let next = tokio::select! {
            biased;
            () = shared.shutdown.cancelled() => return,
            out = rx.recv() => out,
            () = tokio::time::sleep(shared.opts.ping_after) => {
                Some(Out::Frame(v1::Frame { message: Some(Message::Ping(v1::Ping {})) }, None))
            }
        };
        let (frame, closing, permit) = match next {
            Some(Out::Frame(f, permit)) => (f, false, permit),
            Some(Out::Close(f)) => (f, true, None),
            None => return,
        };
        let written = tokio::select! {
            () = shared.shutdown.cancelled() => return,
            w = write_within(&mut send, &frame, shared.opts.dead_after) => w,
        };
        drop(permit);
        if let Err(e) = written {
            shared.fail(&format!("write failed: {e}"));
            return;
        }
        if closing {
            let _ = send.finish();
            // Waiting only lets the peer read the Close frame; either outcome ends the session.
            let _ = tokio::time::timeout(CLOSE_FLUSH_WAIT, send.stopped()).await;
            shared.fail("closed locally");
            return;
        }
    }
}

// REQ-NET-005
async fn read_loop(
    shared: Arc<Shared>,
    mut recv: RecvStream,
    inbound: mpsc::Sender<Inbound>,
    budget: Arc<Semaphore>,
) {
    let reason = loop {
        let read = tokio::select! {
            () = shared.shutdown.cancelled() => return,
            r = tokio::time::timeout(shared.opts.dead_after, read_frame(&mut recv)) => r,
        };
        let frame = match read {
            Err(_) => break "no frame from peer within the dead-peer limit".to_string(),
            Ok(Ok(None)) => break "peer ended the stream".to_string(),
            Ok(Err(ProtoError::FrameTooLarge(n))) => {
                break format!("peer sent an oversized frame ({n} bytes)");
            }
            Ok(Err(e)) => break format!("read failed: {e}"),
            Ok(Ok(Some(frame))) => frame,
        };
        match frame.message {
            Some(Message::Response(r)) => match shared.take_waiter(r.id) {
                Some(Waiter::Request(tx)) => {
                    // The caller may have timed out and left; the answer is then unwanted.
                    let _ = tx.send(r);
                }
                Some(Waiter::Lease(_)) | None => tracing::debug!(id = r.id, "unmatched response"),
            },
            Some(Message::LeaseResponse(r)) => match shared.take_waiter(r.id) {
                Some(Waiter::Lease(tx)) => {
                    // The caller may have timed out and left; the answer is then unwanted.
                    let _ = tx.send(r);
                }
                Some(Waiter::Request(_)) | None => {
                    tracing::debug!(id = r.id, "unmatched lease response")
                }
            },
            Some(Message::Ping(_)) => {}
            other => {
                let frame = v1::Frame { message: other };
                let queued = tokio::select! {
                    () = shared.shutdown.cancelled() => return,
                    permit = charge(&budget, frame.encoded_len()) => match permit {
                        Some(p) => inbound.send((frame, p)).await.is_ok(),
                        None => false,
                    },
                };
                if !queued {
                    break "inbound queue closed".to_string();
                }
            }
        }
    };
    shared.fail(&reason);
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]
    use futures_util::FutureExt;

    use super::*;

    fn big_frame() -> v1::Frame {
        v1::Frame {
            message: Some(Message::Response(v1::Response {
                id: 1,
                data: vec![0; 1024 * 1024],
                code: 0,
            })),
        }
    }

    // verifies REQ-NET-005
    #[test]
    fn queued_frames_are_bounded_by_bytes() {
        let budget = byte_budget();
        let frames = QUEUE_BYTES / MAX_FRAME_LEN;
        let full = usize::try_from(MAX_FRAME_LEN).unwrap();
        let held: Vec<OwnedSemaphorePermit> = (0..frames)
            .map(|_| charge(&budget, full).now_or_never().flatten().unwrap())
            .collect();
        assert!(
            charge(&budget, 1).now_or_never().is_none(),
            "byte bound not held"
        );
        drop(held);
        assert!(charge(&budget, 1).now_or_never().flatten().is_some());
    }

    // verifies REQ-NET-005
    #[tokio::test]
    async fn a_write_to_a_peer_that_stops_reading_times_out() {
        let (mut send, _unread) = tokio::io::duplex(1024);
        let written = write_within(&mut send, &big_frame(), Duration::from_millis(50)).await;
        assert!(
            matches!(written, Err(NetError::Timeout { .. })),
            "{written:?}"
        );
    }
}
