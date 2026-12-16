// Local Music Assistant stand-in for manual visual checks. It serves one player with a looping set of timed lyrics.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio::net::TcpListener;
use tokio_tungstenite::accept_async;
use tokio_tungstenite::tungstenite::Message;

fn now() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |time| time.as_secs_f64())
}

fn queue(elapsed: f64) -> Value {
    json!({
        "queue_id": "demo",
        "active": true,
        "available": true,
        "display_name": "Demo room",
        "items": 1,
        "state": "playing",
        "elapsed_time": elapsed,
        "elapsed_time_last_updated": now(),
        "playback_speed": 1.0,
        "current_item": {
            "queue_item_id": "demo-item",
            "name": "Demo Song",
            "duration": 180.0,
            "media_item": {
                "uri": "library://demo/song",
                "name": "Demo Song",
                "duration": 180.0,
                "artists": [{"name": "ma-folia-lyrics"}],
                "album": {"name": "Display Test"},
                "metadata": {
                    "lrc_lyrics": "[00:01.00]Let the words move with the music\n[00:05.00]Every line follows the same clock\n[00:09.00]Through a quiet room the colours drift\n[00:13.00]Nothing here but the lyric and the light\n[00:17.00]Pause and the words wait beside you\n[00:21.00]Seek and the next line finds its place\n[00:25.00]Play and the melody carries on",
                    "lyrics": null
                }
            }
        }
    })
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let port = std::env::var("FOLIA_MOCK_PORT").unwrap_or_else(|_| "8123".to_owned());
    let listener = TcpListener::bind(format!("127.0.0.1:{port}")).await.expect("bind mock Music Assistant");
    println!("mock Music Assistant listening on ws://127.0.0.1:{port}/ws (player: demo)");
    loop {
        let (stream, _) = listener.accept().await.expect("accept");
        let mut ws = accept_async(stream).await.expect("WebSocket handshake");
        let _ = ws
            .send(Message::Text(
                json!({"server_id": "mock", "server_version": "2.10.16", "schema_version": 80, "sdk_version": "0"})
                    .to_string()
                    .into(),
            ))
            .await;
        let started = std::time::Instant::now();
        while let Some(Ok(message)) = ws.next().await {
            let Message::Text(raw) = message else { continue };
            let command: Value = match serde_json::from_str(raw.as_str()) {
                Ok(value) => value,
                Err(_) => continue,
            };
            let id = command["message_id"].as_str().unwrap_or_default().to_owned();
            let response = match command["command"].as_str() {
                Some("auth") => json!({"message_id": id, "result": {"authenticated": true}}),
                Some("player_queues/get_active_queue") => {
                    json!({"message_id": id, "result": queue(started.elapsed().as_secs_f64() + 1.0)})
                }
                Some("player_queues/get") => {
                    json!({"message_id": id, "result": queue(started.elapsed().as_secs_f64() + 1.0)})
                }
                _ => json!({"message_id": id, "error_code": 404, "details": "mock: unsupported command"}),
            };
            if ws.send(Message::Text(response.to_string().into())).await.is_err() {
                break;
            }
            let _ = ws.flush().await;
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    }
}
