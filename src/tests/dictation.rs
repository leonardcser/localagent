use super::*;
use futures_util::{SinkExt, StreamExt};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async, tungstenite::Message};

type Client = WebSocketStream<MaybeTlsStream<tokio::net::TcpStream>>;

async fn read(client: &mut Client) -> V {
    let msg = tokio::time::timeout(std::time::Duration::from_secs(2), client.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    serde_json::from_str(msg.to_text().unwrap()).unwrap()
}

// A pitched vowel with changing pitch and harmonics, not a constant DC offset.
async fn speak(client: &mut Client) {
    let mut phase = 0.0;
    for i in 0..14 {
        let mut frame = Vec::new();
        for k in 0..1280 {
            let t = (i * 1280 + k) as f32 / 16000.;
            phase += std::f32::consts::TAU * (150. + 25. * (t * 12.).sin()) / 16000.;
            let wave = phase.sin() + 0.5 * (phase * 3.).sin() + 0.4 * (phase * 8.).sin();
            frame.extend(((wave * 4000.) as i16).to_le_bytes());
        }
        client.send(Message::binary(frame)).await.unwrap();
    }
}

#[tokio::test]
async fn previews_are_replaced_and_only_complete_audio_is_acknowledged() {
    let (_dir, mut app, calls) = fixture(vec![], 0).await;
    Arc::get_mut(&mut app).unwrap().cfg.stt.url = serve(Router::new().route(
        "/",
        post(|mut form: axum::extract::Multipart| async move {
            let clip = form
                .next_field()
                .await
                .unwrap()
                .unwrap()
                .bytes()
                .await
                .unwrap();
            assert_eq!(&clip[..4], b"RIFF");
            Json(json!({"text":format!("{} bytes",clip.len()-44)}))
        }),
    ))
    .await;
    let url = serve(gateway::router(app))
        .await
        .replace("http://", "ws://");
    let (mut client, _) = connect_async(format!("{url}/api/transcribe"))
        .await
        .unwrap();
    let frame = 2560;
    speak(&mut client).await;
    assert_eq!(
        read(&mut client).await,
        json!({"type":"preview", "text":"35840 bytes"})
    );
    client.send(Message::binary(vec![9; 1000])).await.unwrap();
    client.send(Message::text("finish")).await.unwrap();
    assert_eq!(
        read(&mut client).await,
        json!({"type":"commit", "text":"36840 bytes"})
    );
    assert_eq!(
        read(&mut client).await,
        json!({"type":"done", "bytes":36840})
    );
    // A pause commits the current phrase without waiting for the user to stop.
    let (mut paused, _) = connect_async(format!("{url}/api/transcribe"))
        .await
        .unwrap();
    speak(&mut paused).await;
    assert_eq!(read(&mut paused).await["type"], "preview");
    for _ in 0..10 {
        paused.send(Message::binary(vec![0; frame])).await.unwrap();
    }
    assert_eq!(read(&mut paused).await["type"], "commit");
    paused.send(Message::text("finish")).await.unwrap();
    assert_eq!(read(&mut paused).await["type"], "done");

    // Quiet input still counts toward the receipt but is not a new utterance.
    let (mut silent, _) = connect_async(format!("{url}/api/transcribe"))
        .await
        .unwrap();
    for _ in 0..20 {
        silent.send(Message::binary(vec![0; frame])).await.unwrap();
    }
    silent.send(Message::text("finish")).await.unwrap();
    assert_eq!(
        read(&mut silent).await,
        json!({"type":"done", "bytes":51200})
    );
    assert!(calls.lock().unwrap().is_empty());
}

#[tokio::test]
async fn failed_final_decode_never_confirms_a_preview() {
    let (_dir, mut app, _) = fixture(vec![], 0).await;
    Arc::get_mut(&mut app).unwrap().cfg.stt.url = serve(Router::new().route(
        "/",
        post(|mut form: axum::extract::Multipart| async move {
            let clip = form
                .next_field()
                .await
                .unwrap()
                .unwrap()
                .bytes()
                .await
                .unwrap();
            if clip.len() == 14 * 2560 + 44 {
                Json(json!({"text":"incomplete"}))
            } else {
                Json(json!({"error":"failed"}))
            }
        }),
    ))
    .await;
    let url = serve(gateway::router(app))
        .await
        .replace("http://", "ws://");
    let (mut client, _) = connect_async(format!("{url}/api/transcribe"))
        .await
        .unwrap();
    speak(&mut client).await;
    assert_eq!(read(&mut client).await["type"], "preview");
    client.send(Message::binary(vec![7; 1000])).await.unwrap();
    client.send(Message::text("finish")).await.unwrap();
    let next = tokio::time::timeout(std::time::Duration::from_secs(2), client.next())
        .await
        .unwrap();
    assert!(matches!(next, None | Some(Err(_) | Ok(Message::Close(_)))));
}
