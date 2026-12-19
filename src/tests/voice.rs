use super::*;
use futures_util::{SinkExt, StreamExt};
use tokio_tungstenite::{accept_async, connect_async, tungstenite::Message};

#[tokio::test]
async fn read_aloud_sends_only_speakable_content() {
    let (_dir, mut app, _) = fixture(vec![], 0).await;
    let seen: Requests = Default::default();
    let log = seen.clone();
    Arc::get_mut(&mut app).unwrap().cfg.tts.url = serve(Router::new().route(
        "/",
        post(move |Json(body): Json<V>| async move {
            log.lock().unwrap().push(body);
            "audio"
        }),
    ))
    .await;
    let url = format!("{}/api/tts", serve(gateway::router(app)).await);
    let http = reqwest::Client::new();
    let read = |text: &str| http.post(&url).json(&json!({"text":text})).send();
    let response = read("**Open** [calendar](task:123). ✅").await.unwrap();
    assert_eq!(response.text().await.unwrap(), "audio");
    assert_eq!(read("🎉").await.unwrap().status(), 204);
    let requests = seen.lock().unwrap();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0]["input"], "Open calendar.");
}

#[tokio::test]
async fn delayed_correction_revises_only_its_line_while_audio_continues() {
    tokio::time::timeout(std::time::Duration::from_secs(5), async {
        let (_dir, mut app, _) = fixture(vec![], 0).await;
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let release = Arc::new(tokio::sync::Notify::new());
        let wait = release.clone();
        let cfg = &mut Arc::get_mut(&mut app).unwrap().cfg;
        cfg.voice.url = format!("ws://{}", listener.local_addr().unwrap());
        cfg.stt.url = serve(Router::new().route(
            "/",
            post(move |mut form: axum::extract::Multipart| async move {
                let wav = form
                    .next_field()
                    .await
                    .unwrap()
                    .unwrap()
                    .bytes()
                    .await
                    .unwrap();
                assert_eq!(&wav[..4], b"RIFF");
                assert_eq!(&wav[44..], &[7; 16000]);
                let stream = form.next_field().await.unwrap().unwrap();
                assert_eq!(stream.name(), Some("stream"));
                assert_eq!(stream.text().await.unwrap(), "true");
                wait.notified().await;
                let data = concat!(
                    "data: {\"choices\":[{\"delta\":{\"content\":\" Call\"}}]}\r\n\r\n",
                    "data: {\"choices\":[{\"delta\":{\"content\":\" Zoë\"}}]}\n\n",
                    "data: [DONE]\n\n"
                );
                let split = data.find('ë').unwrap() + 1;
                let parts = [&data.as_bytes()[..split], &data.as_bytes()[split..]];
                let body = axum::body::Body::from_stream(futures_util::stream::iter(
                    parts.map(Ok::<_, std::io::Error>),
                ));
                ([("content-type", "text/event-stream")], body)
            }),
        ))
        .await;
        let url = serve(gateway::router(app.clone()))
            .await
            .replace("http://", "ws://");
        let (mut browser, _) = connect_async(format!("{url}/api/voice")).await.unwrap();
        let mut peer = accept_async(listener.accept().await.unwrap().0)
            .await
            .unwrap();
        peer.next().await.unwrap().unwrap();
        peer.send(Message::text(
            r#"{"type":"session.ready","input_sample_rate":16000,"output_sample_rate":48000}"#,
        ))
        .await
        .unwrap();
        for kind in ["starting", "session.ready"] {
            assert!(
                browser
                    .next()
                    .await
                    .unwrap()
                    .unwrap()
                    .to_text()
                    .unwrap()
                    .contains(kind)
            );
        }
        browser
            .send(Message::Binary(vec![7; 32000].into()))
            .await
            .unwrap();
        assert_eq!(peer.next().await.unwrap().unwrap().len(), 32000);
        for v in [
            json!({"type":"user.text","delta":"Call Joe","final":false}),
            json!({"type":"user.text","text":"Call Joe","final":true}),
            json!({"type":"user.text","delta":"Tomorrow","final":false}),
        ] {
            peer.send(Message::text(v.to_string())).await.unwrap();
            assert!(
                browser
                    .next()
                    .await
                    .unwrap()
                    .unwrap()
                    .to_text()
                    .unwrap()
                    .contains("user.text")
            );
        }
        peer.send(Message::Binary(vec![1, 2].into())).await.unwrap();
        assert_eq!(
            browser.next().await.unwrap().unwrap().into_data(),
            vec![1, 2]
        );
        release.notify_one();
        let update = browser.next().await.unwrap().unwrap();
        let v: V = serde_json::from_str(update.to_text().unwrap()).unwrap();
        assert_eq!(v, json!({"type":"user.revised","line":1,"text":"Call Zoë"}));
        browser.close(None).await.unwrap();
        while !agent::recent_chat(&app)
            .unwrap()
            .contains("User: Call Zoë\nUser: Tomorrow")
        {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("voice caption stream stalled");
}

#[tokio::test]
async fn only_accepted_voice_work_survives_hangup() {
    tokio::time::timeout(std::time::Duration::from_secs(5), async {
        let (_dir, mut app, calls) = fixture(
            vec![json!({"content":"Done"}), json!({"content":"Green"})],
            2,
        )
        .await;
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        Arc::get_mut(&mut app).unwrap().cfg.voice.url =
            format!("ws://{}", listener.local_addr().unwrap());
        let url = serve(gateway::router(app.clone()))
            .await
            .replace("http://", "ws://");
        let busy = app.turns.chat.lock().await;
        let (mut browser, _) = connect_async(format!("{url}/api/voice")).await.unwrap();
        let (stream, _) = listener.accept().await.unwrap();
        let mut peer = accept_async(stream).await.unwrap();
        peer.next().await.unwrap().unwrap();
        for v in [
            json!({"type":"session.ready","input_sample_rate":16000,"output_sample_rate":48000}),
            json!({"type":"tool_call","name":"unknown","arguments":{"text":"Do not run"}}),
            json!({"type":"tool_call","name":"delegate","arguments":{"text":"First"}}),
            json!({"type":"tool_call","name":"delegate","arguments":{"text":"Second"}}),
            json!({"type":"tool_call","name":"delegate","arguments":{"kind":"cancel","text":"Actually, stop, let me think for a moment."}}),
        ] {
            peer.send(Message::text(v.to_string())).await.unwrap();
        }
        for status in ["result failed", "result stopped", "result stopped"] {
            let result = peer.next().await.unwrap().unwrap();
            assert!(result.to_text().unwrap().contains(status));
        }
        for v in [
            json!({"type":"reply.done","text":"Stale result"}),
            json!({"type":"user.text","delta":"Continue","final":false}),
            json!({"type":"tool_call","name":"delegate","arguments":{"text":"Keep this"}}),
            json!({"type":"user.text","text":"The color is green.","final":true}),
            json!({"type":"reply.done","text":"Actually red.","reason":"yield"}),
        ] {
            peer.send(Message::text(v.to_string())).await.unwrap();
        }
        let mut interrupted = false;
        loop {
            let msg = browser.next().await.unwrap().unwrap().into_text().unwrap();
            assert!(!msg.contains("Stale result"));
            if msg.contains(r#""type":"yield""#) { interrupted = true; }
            if msg.contains("Actually red") { break; }
        }
        assert!(interrupted);
        browser.close(None).await.unwrap();
        assert!(browser.next().await.unwrap().unwrap().is_close());
        assert!(peer.next().await.unwrap().unwrap().is_close());
        drop(busy);
        loop {
            let recent = agent::recent_chat(&app).unwrap();
            if recent.contains("Done") && recent.contains("green") {
                assert!(!recent.contains("Actually red"));
                break;
            }
            tokio::task::yield_now().await;
        }
        agent::deliver(
            &app,
            agent::Role::Chat,
            smelt_sdk::Content::text("Which color?"),
        )
        .await
        .unwrap();
        let requests = calls.lock().unwrap();
        assert_eq!(requests.len(), 2);
        assert!(requests[0]["messages"].to_string().contains("Keep this"));
        assert!(
            requests[1]["messages"]
                .to_string()
                .contains("The color is green.")
        );
    })
    .await
    .expect("session failed to drain");
}

#[tokio::test]
async fn voice_and_chat_share_context_while_audio_continues() {
    tokio::time::timeout(std::time::Duration::from_secs(5), round_trip())
        .await
        .expect("voice session stalled");
}
async fn round_trip() {
    let (_dir, mut app, calls) = fixture(
        vec![
            json!({"content":"Your project is Atlas."}),
            tool(
                "tasks",
                json!({"items":[{"action":"create","title":"Call Michael"}]}),
            ),
            json!({"content":"Created **Call Michael**. ✅"}),
            json!({"content":"Call Michael"}),
        ],
        3,
    )
    .await;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let cfg = &mut Arc::get_mut(&mut app).unwrap().cfg;
    cfg.voice.url = format!("ws://{}", listener.local_addr().unwrap());
    let chat = |s| agent::deliver(&app, agent::Role::Chat, smelt_sdk::Content::text(s));
    chat("Which project?").await.unwrap();
    let busy = app.turns.chat.lock().await;
    let url = serve(gateway::router(app.clone()))
        .await
        .replace("http://", "ws://");
    let (mut browser, _) = connect_async(format!("{url}/api/voice")).await.unwrap();
    let (stream, _) = listener.accept().await.unwrap();
    let mut peer = accept_async(stream).await.unwrap();
    let config: V =
        serde_json::from_str(peer.next().await.unwrap().unwrap().to_text().unwrap()).unwrap();
    assert_eq!(config["type"], "session.start");
    assert_eq!(config["mode"], "delegation");
    assert!(config["instructions"].as_str().unwrap().contains("Atlas"));
    for v in [
        json!({"type":"session.ready","input_sample_rate":16000,"output_sample_rate":48000,"agent_event_queue":true}),
        json!({"type":"user.text","text":"Michael needs a call.","final":true}),
        json!({"type":"reply.done","text":"About Atlas?"}),
        json!({"type":"user.text","delta":"Yes.","final":false}),
        json!({"type":"tool_call","name":"delegate","arguments":{"text":"Create that task"}}),
    ] {
        peer.send(Message::text(v.to_string())).await.unwrap();
    }
    peer.send(Message::Binary(vec![5, 6].into())).await.unwrap();
    peer.send(Message::text(r#"{"type":"yield"}"#))
        .await
        .unwrap();
    let mut working = false;
    let mut heard = false;
    loop {
        match browser.next().await.unwrap().unwrap() {
            Message::Text(s) if s.contains("working") => working = true,
            Message::Text(s) if s.contains("yield") => break,
            Message::Binary(b) => {
                assert_eq!(&b[..], &[5, 6]);
                heard = true;
            }
            _ => {}
        }
    }
    assert!(working && heard);
    browser
        .send(Message::Binary(vec![42; 2560].into()))
        .await
        .unwrap();
    assert_eq!(
        peer.next().await.unwrap().unwrap().into_data(),
        vec![42; 2560]
    );
    assert_eq!(calls.lock().unwrap().len(), 1);
    drop(busy);
    let result: V =
        serde_json::from_str(peer.next().await.unwrap().unwrap().to_text().unwrap()).unwrap();
    assert_eq!(result["type"], "input.text");
    assert_eq!(result["role"], "tool");
    assert_eq!(result["text"], "result done\nCreated Call Michael.");
    assert_eq!(result["agent_event"]["kind"], "result");
    chat("What was that task?").await.unwrap();
    let calls = calls.lock().unwrap();
    let voice = calls[1]["messages"].to_string();
    for part in [
        "Your project is Atlas.",
        "Michael needs a call.",
        "About Atlas?",
        "Yes.",
        "Create that task",
    ] {
        assert!(voice.contains(part));
    }
    let follow_up = calls[3]["messages"].to_string();
    assert!(follow_up.contains("Created **Call Michael**. ✅"));
    assert!(follow_up.contains("tool_call_id"));
    assert_eq!(app.db.list("sessions").unwrap().len(), 1);
}
