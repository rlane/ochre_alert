//! Socket input and output of one client, and the queue that connects it to the server task.

use futures_util::{SinkExt, StreamExt};
use rts_proto::{ClientMessage, ServerMessage, MAX_SKIRMISH_RECORDING_BYTES};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::{mpsc, oneshot};
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;
use tokio_tungstenite::tungstenite::Message;

/// Bounded outbound channel capacity per WebSocket connection.
const OUTBOUND_QUEUE_CAPACITY: usize = 256;

/// A client that sends more at once is disconnected. The largest message is a skirmish recording.
const MAX_MESSAGE_BYTES: usize = MAX_SKIRMISH_RECORDING_BYTES + 64;

/// What the socket tasks tell the server task.
pub(crate) enum InboundEvent {
    Connected {
        conn_id: u64,
        out_tx: mpsc::Sender<Vec<u8>>,
        close_tx: oneshot::Sender<()>,
    },
    Message {
        conn_id: u64,
        msg: ClientMessage,
    },
    Disconnected {
        conn_id: u64,
    },
}

/// Reads and writes one WebSocket until either side closes it.
pub(crate) async fn handle_ws_connection<S>(
    conn_id: u64,
    stream: S,
    inbound_tx: mpsc::UnboundedSender<InboundEvent>,
) where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let config = WebSocketConfig::default()
        .max_message_size(Some(MAX_MESSAGE_BYTES))
        .max_frame_size(Some(MAX_MESSAGE_BYTES));
    let accepted = tokio_tungstenite::accept_async_with_config(stream, Some(config)).await;
    let Ok(ws_stream) = accepted else {
        return;
    };

    let (mut ws_sink, mut ws_read) = ws_stream.split();
    let (out_tx, mut out_rx) = mpsc::channel::<Vec<u8>>(OUTBOUND_QUEUE_CAPACITY);
    let (close_tx, mut close_rx) = oneshot::channel::<()>();

    if inbound_tx
        .send(InboundEvent::Connected {
            conn_id,
            out_tx,
            close_tx,
        })
        .is_err()
    {
        return;
    }

    let writer_task = tokio::spawn(async move {
        while let Some(frame) = out_rx.recv().await {
            if ws_sink.send(Message::Binary(frame.into())).await.is_err() {
                break;
            }
        }
        let _ = ws_sink.close().await;
    });

    loop {
        tokio::select! {
            biased;
            _ = &mut close_rx => {
                break;
            }
            frame_opt = ws_read.next() => {
                let Some(frame_res) = frame_opt else {
                    break;
                };
                match frame_res {
                    Ok(Message::Binary(data)) => match ClientMessage::decode(&data) {
                        Ok(msg) => {
                            if inbound_tx
                                .send(InboundEvent::Message { conn_id, msg })
                                .is_err()
                            {
                                break;
                            }
                        }
                        Err(_) => {
                            // Malformed frame: ignore safely so server remains resilient
                        }
                    },
                    Ok(Message::Close(_)) => break,
                    Ok(Message::Ping(_))
                    | Ok(Message::Pong(_))
                    | Ok(Message::Text(_))
                    | Ok(Message::Frame(_)) => {}
                    Err(_) => break,
                }
            }
        }
    }

    writer_task.abort();
    let _ = inbound_tx.send(InboundEvent::Disconnected { conn_id });
}

/// The server task's end of a connection.
pub(crate) struct Connection {
    out_tx: mpsc::Sender<Vec<u8>>,
    /// Dropping this closes the socket.
    _close_tx: oneshot::Sender<()>,
    /// The lobby or match the client is in. `None` = it sees the list of lobbies.
    pub match_id: Option<u32>,
}

impl Connection {
    pub fn new(out_tx: mpsc::Sender<Vec<u8>>, close_tx: oneshot::Sender<()>) -> Self {
        Self {
            out_tx,
            _close_tx: close_tx,
            match_id: None,
        }
    }

    /// Queues an encoded message. Returns `false` if the client is too far behind to take it.
    pub fn send(&self, frame: Vec<u8>) -> bool {
        self.out_tx.try_send(frame).is_ok()
    }

    /// Delivers `msg` even if the client's queue is full, by waiting for room in a separate task.
    /// For one-off messages that nothing later repeats; the wait ends if the client disconnects.
    pub fn send_reliable(&self, msg: &ServerMessage) {
        if let Err(mpsc::error::TrySendError::Full(frame)) = self.out_tx.try_send(msg.encode()) {
            let tx = self.out_tx.clone();
            tokio::spawn(async move {
                let _ = tx.send(frame).await;
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn reliable_send_waits_for_queue_space() {
        let (out_tx, mut rx) = mpsc::channel(1);
        let conn = Connection::new(out_tx, oneshot::channel().0);
        assert!(conn.send(vec![1]));
        assert!(!conn.send(vec![2]));
        let msg = ServerMessage::MatchEnded {
            tick: 9,
            winning_team: 1,
            reason: rts_proto::MatchEndReason::Elimination,
            stats: vec![],
        };
        conn.send_reliable(&msg);
        assert_eq!(rx.recv().await.unwrap(), [1]);
        assert_eq!(rx.recv().await.unwrap(), msg.encode());
    }
}
