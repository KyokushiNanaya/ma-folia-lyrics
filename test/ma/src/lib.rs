// Drives the real Music Assistant worker against a local WebSocket peer.
#![cfg(test)]

use std::time::Duration;

use folia_ma::Settings;
use folia_ma::types::{Status, Update};
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{WebSocketStream, accept_async};

async fn send(ws: &mut WebSocketStream<TcpStream>, value: Value) {
    ws.send(Message::Text(value.to_string().into())).await.expect("send mock message");
}

async fn receive(ws: &mut WebSocketStream<TcpStream>) -> Value {
    loop {
        let message = tokio::time::timeout(Duration::from_secs(3), ws.next())
            .await
            .expect("mock client message timed out")
            .expect("mock socket closed")
            .expect("mock WebSocket error");
        if let Message::Text(text) = message {
            return serde_json::from_str(text.as_str()).expect("JSON command");
        }
    }
}

async fn next_update(receiver: &mut UnboundedReceiver<Update>) -> Update {
    tokio::time::timeout(Duration::from_secs(3), receiver.recv())
        .await
        .expect("worker update timed out")
        .expect("worker stopped unexpectedly")
}

fn queue(track_name: &str, elapsed: f64) -> Value {
    json!({
        "queue_id": "music-room",
        "active": true,
        "available": true,
        "display_name": "Music room",
        "items": 1,
        "state": "playing",
        "elapsed_time": elapsed,
        "elapsed_time_last_updated": 1_800_000_000.0,
        "playback_speed": 1.0,
        "current_item": {
            "queue_id": "music-room",
            "queue_item_id": format!("item-{track_name}"),
            "name": track_name,
            "duration": 180.0,
            "media_item": {"uri": "library://track/one", "name": track_name, "artists": [{"name": "Artist"}], "album": {"name": "Album"}}
        }
    })
}

#[tokio::test]
async fn observes_queue_and_fetches_missing_synced_lyrics() {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind mock");
    let address = listener.local_addr().expect("mock address");
    let peer = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.expect("accept mock");
        let mut ws = accept_async(stream).await.expect("WebSocket handshake");
        send(&mut ws, json!({"sdk_version": "2.0", "server_version": "2.10.16", "schema_version": 80})).await;
        let auth = receive(&mut ws).await;
        assert_eq!(auth["command"], "auth");
        assert_eq!(auth["args"]["token"], "test-token");
        send(&mut ws, json!({"message_id": "auth", "result": {"authenticated": true}})).await;
        let poll = receive(&mut ws).await;
        assert_eq!(poll["command"], "player_queues/get_active_queue");
        assert_eq!(poll["args"]["player_id"], "music-room");
        let poll_id = poll["message_id"].as_str().expect("poll id").to_owned();
        send(&mut ws, json!({"message_id": poll_id, "result": queue("First Song", 12.0)})).await;
        let lookup = receive(&mut ws).await;
        assert_eq!(lookup["command"], "music/item_by_uri");
        assert_eq!(lookup["args"]["allow_update_metadata"], true);
        let lookup_id = lookup["message_id"].as_str().expect("lookup id").to_owned();
        send(
            &mut ws,
            json!({
                "message_id": lookup_id,
                "result": {
                    "uri": "library://track/one",
                    "name": "First Song",
                    "artists": [{"name": "Artist"}],
                    "album": {"name": "Album"},
                    "metadata": {"lrc_lyrics": "[00:01.00]First line\n[00:03.00]Second line", "lyrics": null}
                }
            }),
        )
        .await;
        // A later metadata push updates the same item without a new queue transition.
        send(
            &mut ws,
            json!({
                "event": "media_item_updated",
                "object_id": "library://track/one",
                "data": {"uri": "library://track/one", "name": "First Song", "metadata": {"lrc_lyrics": "[00:01.00]Updated line"}}
            }),
        )
        .await;
        tokio::time::sleep(Duration::from_millis(400)).await;
    });
    let (output, mut input) = unbounded_channel();
    let worker = folia_ma::spawn(
        Settings {
            server_url: format!("ws://{address}/ws"),
            token: "test-token".to_owned(),
            player_id: "music-room".to_owned(),
            poll_interval: Duration::from_secs(1),
        },
        output,
    )
    .expect("start worker");

    let mut connected = false;
    let mut saw_queue = false;
    let mut lyrics = Vec::new();
    for _ in 0..12 {
        match next_update(&mut input).await {
            Update::Status(Status::Connected { server_version }) => {
                assert_eq!(server_version, "2.10.16");
                connected = true;
            }
            Update::Queue(queue) => {
                assert_eq!(queue.queue_id, "music-room");
                let Some(item) = queue.current_item else { continue };
                assert_eq!(item.title, "First Song");
                assert_eq!(item.queue_item_id, "item-First Song");
                saw_queue = true;
            }
            Update::Metadata(metadata) => {
                if let Some(lrc) = metadata.lyrics.lrc {
                    lyrics.push(lrc);
                }
            }
            Update::Status(Status::Unauthorized(message)) => {
                assert!(false, "unexpected authorization failure: {message}");
            }
            _ => {}
        }
        if lyrics.iter().any(|lrc| lrc.contains("Updated line")) {
            break;
        }
    }
    assert!(connected);
    assert!(saw_queue);
    assert!(lyrics.iter().any(|lrc| lrc.contains("First line")));
    assert!(lyrics.iter().any(|lrc| lrc.contains("Updated line")));
    drop(input);
    peer.await.expect("mock peer task");
    let _ = worker;
}

#[tokio::test]
async fn rejects_an_invalid_token_without_retrying_forever() {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind mock");
    let address = listener.local_addr().expect("mock address");
    tokio::spawn(async move {
        let (stream, _) = listener.accept().await.expect("accept mock");
        let mut ws = accept_async(stream).await.expect("WebSocket handshake");
        send(&mut ws, json!({"server_version": "2.10.16", "schema_version": 80})).await;
        let auth = receive(&mut ws).await;
        assert_eq!(auth["command"], "auth");
        send(&mut ws, json!({"message_id": "auth", "error_code": 401, "details": "Invalid or expired token"})).await;
        tokio::time::sleep(Duration::from_millis(200)).await;
    });
    let (output, mut input) = unbounded_channel();
    let _worker = folia_ma::spawn(
        Settings {
            server_url: format!("ws://{address}/ws"),
            token: "wrong-token".to_owned(),
            player_id: "music-room".to_owned(),
            poll_interval: Duration::from_secs(1),
        },
        output,
    )
    .expect("start worker");
    let mut denied = false;
    for _ in 0..4 {
        match next_update(&mut input).await {
            Update::Status(Status::Unauthorized(message)) => {
                assert!(message.contains("Invalid or expired token"));
                denied = true;
            }
            _ => {}
        }
        if denied {
            break;
        }
    }
    assert!(denied);
    assert!(tokio::time::timeout(Duration::from_secs(2), input.recv()).await.expect("worker should stop").is_none());
}
