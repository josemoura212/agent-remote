use std::convert::Infallible;
use std::sync::Arc;

use axum::extract::{Extension, Path, State};
use axum::http::StatusCode;
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use serde_json::{Value, json};
use tokio::sync::{broadcast, mpsc};
use tokio_stream::wrappers::{BroadcastStream, ReceiverStream};
use tokio_stream::{Stream, StreamExt};

use crate::terminal;

use super::guard::DeviceId;
use super::sessions::terminal_entry;
use super::{App, Failure, Shared};

// Revoking must cut open streams, including idle ones and clients that do not read.
fn until_revoked(
    app: Arc<App>,
    device: String,
    mut revoked: broadcast::Receiver<()>,
    events: impl Stream<Item = Value> + Send + 'static,
) -> ReceiverStream<Value> {
    let (sender, receiver) = mpsc::channel(1);
    tokio::spawn(async move {
        let forward = async {
            tokio::pin!(events);
            while let Some(event) = events.next().await {
                if sender.send(event).await.is_err() {
                    break;
                }
            }
        };
        let gone = async {
            // Subscribed before this check: a revocation in between cannot slip through.
            while app.auth.is_paired(&device) {
                if matches!(
                    revoked.recv().await,
                    Err(broadcast::error::RecvError::Closed)
                ) {
                    break;
                }
            }
        };
        tokio::select! {
            biased;
            () = gone => {}
            () = forward => {}
            () = sender.closed() => {}
        }
    });
    ReceiverStream::new(receiver)
}

fn sse(
    events: impl Stream<Item = Value> + Send + 'static,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let reset = tokio_stream::once(json!({ "type": "reset" }));
    let stream = reset
        .chain(events)
        .map(|event| Ok(Event::default().data(event.to_string())));
    Sse::new(stream).keep_alive(KeepAlive::default())
}

pub(super) async fn events(
    State(app): Shared,
    Extension(DeviceId(device)): Extension<DeviceId>,
    Path(id): Path<String>,
) -> Result<Response, Failure> {
    let revoked = app.auth.revocations();
    if let Some(session) = app.sessions.get(&id) {
        let (history, live) = session.log.subscribe();
        // A lagging subscriber ends the stream; the browser reconnects and gets the full history.
        let live = BroadcastStream::new(live).map_while(Result::ok);
        let events = tokio_stream::iter(history).chain(live);
        return Ok(sse(until_revoked(app, device, revoked, events)).into_response());
    }
    let entry = terminal_entry(&app, &id)
        .ok_or_else(|| Failure(StatusCode::NOT_FOUND, "Sessão não encontrada".into()))?;
    let (sender, receiver) = mpsc::channel(256);
    tokio::spawn(terminal::follow(entry.transcript(&app.config.home), sender));
    let events = ReceiverStream::new(receiver);
    Ok(sse(until_revoked(app, device, revoked, events)).into_response())
}
