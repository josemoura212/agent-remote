use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use axum::Router;
use hyper::server::conn::http1;
use hyper_util::rt::{TokioIo, TokioTimer};
use hyper_util::service::TowerToHyperService;
use tokio::net::TcpListener;
use tokio::sync::Semaphore;

const MAX_CONNECTIONS: usize = 128;
// A single peer must not take every slot and lock the owner's phone out.
const MAX_PER_PEER: usize = 32;
const HEADER_TIMEOUT: Duration = Duration::from_secs(10);
const ACCEPT_RETRY: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, Default)]
struct Peers {
    open: Arc<Mutex<HashMap<IpAddr, usize>>>,
    limit: usize,
}

#[derive(Debug)]
struct Seat {
    peers: Peers,
    address: IpAddr,
}

impl Peers {
    fn seat(&self, address: IpAddr) -> Option<Seat> {
        let mut open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        let count = open.entry(address).or_default();
        if *count >= self.limit {
            return None;
        }
        *count = count.saturating_add(1);
        drop(open);
        Some(Seat {
            peers: self.clone(),
            address,
        })
    }
}

impl Drop for Seat {
    fn drop(&mut self) {
        let mut open = self
            .peers
            .open
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(count) = open.get_mut(&self.address) {
            *count = count.saturating_sub(1);
            if *count == 0 {
                open.remove(&self.address);
            }
        }
    }
}

// axum::serve arms no header timeout: an unpaired peer could hold connections forever.
// Behind `tailscale serve` every connection comes from 127.0.0.1, so the per-peer count would be one cap for the whole
// tailnet and the owner's own streams would eat it. It is lifted to the global cap; forwarding headers are not trusted
// because any local process could forge them.
pub async fn serve(listener: TcpListener, router: Router, behind_proxy: bool) {
    let slots = Arc::new(Semaphore::new(MAX_CONNECTIONS));
    let peers = Peers {
        limit: if behind_proxy {
            MAX_CONNECTIONS
        } else {
            MAX_PER_PEER
        },
        ..Peers::default()
    };
    loop {
        // The semaphore is never closed.
        let Ok(slot) = Arc::clone(&slots).acquire_owned().await else {
            return;
        };
        let (stream, address) = match listener.accept().await {
            Ok(accepted) => accepted,
            Err(error) => {
                tracing::error!(%error, "connection rejected");
                tokio::time::sleep(ACCEPT_RETRY).await;
                continue;
            }
        };
        let Some(seat) = peers.seat(address.ip()) else {
            continue;
        };
        let service = TowerToHyperService::new(router.clone());
        tokio::spawn(async move {
            let connection = http1::Builder::new()
                .timer(TokioTimer::new())
                .header_read_timeout(HEADER_TIMEOUT)
                .serve_connection(TokioIo::new(stream), service);
            if let Err(error) = connection.await {
                tracing::debug!(%error, "connection closed");
            }
            drop((slot, seat));
        });
    }
}
