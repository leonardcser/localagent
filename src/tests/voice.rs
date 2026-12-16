use super::*;
use futures_util::{SinkExt, StreamExt};
use tokio_tungstenite::{accept_async, connect_async, tungstenite::Message};

#[tokio::test]
async fn voice_round_trip_preserves_audio_and_stops_speaking_on_interruption() {
    tokio::time::timeout(std::time::Duration::from_secs(5), round_trip())
        .await
        .expect("voice session stalled");
}
async fn round_trip() {
    let (_dir, mut app, calls) = fixture(
        vec![
            json!({"role":"assistant","content":"AGENT"}),
            json!({"content":"Your next meeting is at noon."}),
        ],
        2,
    )
    .await;
    let stt = serve(Router::new().route(
        "/transcribe",
        post(|mut form: axum::extract::Multipart| async move {
            let field = form.next_field().await.unwrap().unwrap();
            let wav = field.bytes().await.unwrap();
            assert_eq!(&wav[..4], b"RIFF");
            assert_eq!(&wav[44..48], &[42; 4]);
            Json(json!({"text":"When is my next meeting?"}))
        }),
    ))
    .await;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let cfg = &mut Arc::get_mut(&mut app).unwrap().cfg;
    cfg.stt.url = format!("{stt}/transcribe");
    cfg.voice.url = format!("ws://{}", listener.local_addr().unwrap());
    let engine = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let mut peer = accept_async(stream).await.unwrap();
        peer.send(Message::text(r#"{"type":"hello"}"#))
            .await
            .unwrap();
        let config = peer.next().await.unwrap().unwrap();
        assert!(config.to_text().unwrap().contains("pcm16"));
        peer.send(Message::text(r#"{"type":"ready"}"#))
            .await
            .unwrap();
        let mut injected = None;
        while let Some(frame) = peer.next().await {
            let Message::Text(msg) = frame.unwrap() else {
                continue;
            };
            let v: V = serde_json::from_str(&msg).unwrap();
            match v["type"].as_str().unwrap() {
                "inject" => {
                    assert_eq!(v["text"], "Your next meeting is at noon.");
                    injected = Some(v["id"].clone());
                    peer.send(Message::Binary(vec![5, 6].into())).await.unwrap();
                }
                "cancel_inject" => {
                    assert_eq!(Some(v["id"].clone()), injected);
                    return;
                }
                _ => panic!("unexpected command"),
            }
        }
        panic!("engine disconnected without cancelling");
    });
    let url = serve(gateway::router(app))
        .await
        .replace("http://", "ws://");
    let (mut browser, _) = connect_async(format!("{url}/api/voice")).await.unwrap();
    while let Some(frame) = browser.next().await {
        match frame.unwrap() {
            Message::Text(s) if s.contains("ready") => {
                browser
                    .send(Message::Binary(vec![42; 3840].into()))
                    .await
                    .unwrap();
                for _ in 0..8 {
                    browser
                        .send(Message::Binary(vec![0; 3840].into()))
                        .await
                        .unwrap();
                }
            }
            Message::Binary(b) => {
                assert_eq!(&b[..], &[5, 6]);
                browser
                    .send(Message::Binary(vec![42; 3840].into()))
                    .await
                    .unwrap();
                break;
            }
            _ => {}
        }
    }
    engine.await.unwrap();
    assert_eq!(calls.lock().unwrap().len(), 2);
}
