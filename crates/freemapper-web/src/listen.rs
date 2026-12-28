// SPDX-License-Identifier: AGPL-3.0-or-later

//! The accept loop: `axum::serve` has neither a header timeout nor a cap on open connections (decision 0069).

use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use hyper::server::conn::http1;
use hyper_util::rt::{TokioIo, TokioTimer};
use hyper_util::server::graceful::GracefulShutdown;
use hyper_util::service::TowerToHyperService;
use tokio::net::TcpListener;
use tokio::sync::{Notify, Semaphore};

/// How many connections a server holds, and how long each may take to send a request head.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Limits {
    pub(crate) max_connections: usize,
    /// Also how long an idle kept-alive connection stays open.
    pub(crate) header_timeout: Duration,
}

impl Default for Limits {
    /// A browser opens at most 6 connections to one host.
    fn default() -> Self {
        Self {
            max_connections: 64,
            header_timeout: Duration::from_secs(15),
        }
    }
}

/// Serves `app` until `stop` is notified, then waits for the open connections.
///
/// A connection above the limit stays in the backlog of the operating system until one is free.
pub(crate) async fn run(listener: TcpListener, app: Router, stop: Arc<Notify>, limits: Limits) {
    let mut http = http1::Builder::new();
    http.timer(TokioTimer::new())
        .header_read_timeout(limits.header_timeout);
    let free = Arc::new(Semaphore::new(limits.max_connections));
    let open = GracefulShutdown::new();
    let stopped = stop.notified();
    tokio::pin!(stopped);
    loop {
        let next = async {
            let permit = Arc::clone(&free).acquire_owned().await;
            (permit, listener.accept().await)
        };
        let (permit, accepted) = tokio::select! {
            () = &mut stopped => break,
            next = next => next,
        };
        let Ok((stream, _)) = accepted else {
            // Out of file handles, for example: do not spin.
            tokio::time::sleep(Duration::from_millis(100)).await;
            continue;
        };
        let connection =
            http.serve_connection(TokioIo::new(stream), TowerToHyperService::new(app.clone()));
        let connection = open.watch(connection);
        tokio::spawn(async move {
            // A broken or timed-out connection concerns only its client.
            let _ = connection.await;
            drop(permit);
        });
    }
    drop(listener);
    open.shutdown().await;
}
