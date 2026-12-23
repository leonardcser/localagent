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

/// Byte counts of committed clips, up to the final acknowledgement.
async fn commits(client: &mut Client) -> Vec<usize> {
    let mut commits = vec![];
    loop {
        let msg = read(client).await;
        match msg["type"].as_str().unwrap() {
            "commit" => {
                let text = msg["text"].as_str().unwrap();
                commits.push(text.strip_suffix(" bytes").unwrap().parse().unwrap());
            }
            "done" => return commits,
            _ => {}
        }
    }
}

// A pitched vowel with changing pitch and harmonics, not a constant DC offset.
async fn speak(client: &mut Client, frames: usize) {
    let mut phase = 0.0;
    for i in 0..frames {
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
    speak(&mut client, 25).await;
    assert_eq!(
        read(&mut client).await,
        json!({"type":"preview", "text":"64000 bytes"})
    );
    client.send(Message::binary(vec![9; 1000])).await.unwrap();
    client.send(Message::text("finish")).await.unwrap();
    assert_eq!(
        read(&mut client).await,
        json!({"type":"commit", "text":"65000 bytes"})
    );
    assert_eq!(
        read(&mut client).await,
        json!({"type":"done", "bytes":65000})
    );
    // Speech around a pause is decoded together, with the long silence shortened.
    let (mut paused, _) = connect_async(format!("{url}/api/transcribe"))
        .await
        .unwrap();
    speak(&mut paused, 25).await;
    for _ in 0..50 {
        paused.send(Message::binary(vec![0; frame])).await.unwrap();
    }
    speak(&mut paused, 25).await;
    paused.send(Message::text("finish")).await.unwrap();
    let commits = commits(&mut paused).await;
    assert_eq!(commits.len(), 1);
    assert!((50 * frame..65 * frame).contains(&commits[0]));

    // Long speech is split with context left on both sides.
    let (mut long, _) = connect_async(format!("{url}/api/transcribe"))
        .await
        .unwrap();
    speak(&mut long, 255).await;
    long.send(Message::text("finish")).await.unwrap();
    let commits = self::commits(&mut long).await;
    assert_eq!(commits.len(), 2);
    assert_eq!(commits.iter().sum::<usize>(), 255 * frame);
    assert!(commits.iter().all(|&bytes| bytes > 6 * 32000));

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
            if clip.len() == 25 * 2560 + 44 {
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
    speak(&mut client, 25).await;
    assert_eq!(read(&mut client).await["type"], "preview");
    client.send(Message::binary(vec![7; 1000])).await.unwrap();
    client.send(Message::text("finish")).await.unwrap();
    let next = tokio::time::timeout(std::time::Duration::from_secs(2), client.next())
        .await
        .unwrap();
    assert!(matches!(next, None | Some(Err(_) | Ok(Message::Close(_)))));
}
