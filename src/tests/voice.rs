use super::*;
use futures_util::{SinkExt, StreamExt};
use tokio::net::{TcpListener, TcpStream};
use tokio_tungstenite::{
    MaybeTlsStream, WebSocketStream, accept_async, connect_async, tungstenite::Message,
};

/// A voice engine as strict as AmphionLive about the lines it is given to speak.
pub(super) struct Engine(WebSocketStream<TcpStream>);
impl Engine {
    pub async fn listen(app: &mut Shared) -> TcpListener {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        Arc::get_mut(app).unwrap().cfg.voice.url = format!("ws://{address}");
        listener
    }

    /// Starts a call at the gateway. Returns what the engine was told first.
    pub async fn call(
        url: &str,
        listener: &TcpListener,
    ) -> (WebSocketStream<MaybeTlsStream<TcpStream>>, Self, V) {
        let url = format!("{}/api/voice", url.replace("http:", "ws:"));
        let (browser, _) = connect_async(url).await.unwrap();
        let stream = listener.accept().await.unwrap().0;
        let mut engine = Self(accept_async(stream).await.unwrap());
        let start = engine.hear().await;
        engine
            .say(json!({"type":"session.ready","input_sample_rate":16000,
                "output_sample_rate":48000,"result_speech":true,"agent_event_queue":true}))
            .await;
        (browser, engine, start)
    }

    pub async fn say(&mut self, event: V) {
        let frame = Message::text(event.to_string());
        self.0.send(frame).await.unwrap();
    }

    pub async fn hear(&mut self) -> V {
        let frame = self.0.next().await.unwrap().unwrap();
        let v: V = serde_json::from_str(frame.to_text().unwrap()).unwrap();
        if let Some(line) = v.get("spoken") {
            let length = line.as_str().unwrap().chars().count();
            let result = v["text"].as_str().unwrap().starts_with("result ");
            let accepted = v["role"] == "tool" && result && (1..=600).contains(&length);
            assert!(accepted, "the engine would hang up: {v}");
        }
        v
    }
}

fn saved_history(app: &Shared) -> String {
    let history = app.db.get("sessions", "chat").unwrap();
    history.unwrap_or_default().to_string()
}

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
        let listener = Engine::listen(&mut app).await;
        let release = Arc::new(tokio::sync::Notify::new());
        let wait = release.clone();
        Arc::get_mut(&mut app).unwrap().cfg.stt.url = serve(Router::new().route(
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
        let url = serve(gateway::router(app.clone())).await;
        let (mut browser, mut engine, _) = Engine::call(&url, &listener).await;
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
        assert_eq!(engine.0.next().await.unwrap().unwrap().len(), 32000);
        for v in [
            json!({"type":"user.text","delta":"Call Joe","final":false}),
            json!({"type":"user.text","text":"Call Joe","final":true}),
            json!({"type":"user.text","delta":"Tomorrow","final":false}),
        ] {
            engine.say(v).await;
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
        let audio = Message::Binary(vec![1, 2].into());
        engine.0.send(audio).await.unwrap();
        assert_eq!(
            browser.next().await.unwrap().unwrap().into_data(),
            vec![1, 2]
        );
        release.notify_one();
        let update = browser.next().await.unwrap().unwrap();
        let v: V = serde_json::from_str(update.to_text().unwrap()).unwrap();
        assert_eq!(v, json!({"type":"user.revised","line":1,"text":"Call Zoë"}));
        browser.close(None).await.unwrap();
        while !saved_history(&app).contains("User: Call Zoë\\nUser: Tomorrow") {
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
        let listener = Engine::listen(&mut app).await;
        let url = serve(gateway::router(app.clone())).await;
        let busy = app.turns.chat.lock().await;
        let (mut browser, mut engine, _) = Engine::call(&url, &listener).await;
        for v in [
            json!({"type":"tool_call","name":"unknown","arguments":{"text":"Do not run"}}),
            json!({"type":"tool_call","name":"delegate","arguments":{"text":"First"}}),
            json!({"type":"tool_call","name":"delegate","arguments":{"text":"Second"}}),
            json!({"type":"tool_call","name":"delegate","arguments":{"kind":"cancel","text":"Actually, stop, let me think for a moment."}}),
        ] {
            engine.say(v).await;
        }
        for status in ["result failed", "result stopped", "result stopped"] {
            let result = engine.hear().await;
            assert!(result["text"].as_str().unwrap().starts_with(status));
        }
        for v in [
            json!({"type":"reply.done","text":"Stale result"}),
            json!({"type":"user.text","delta":"Continue","final":false}),
            json!({"type":"tool_call","name":"delegate","arguments":{"text":"Keep this"}}),
            json!({"type":"user.text","text":"The color is green.","final":true}),
            json!({"type":"reply.done","text":"Actually red.","reason":"yield"}),
        ] {
            engine.say(v).await;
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
        while !browser.next().await.unwrap().unwrap().is_close() {}
        assert!(engine.0.next().await.unwrap().unwrap().is_close());
        drop(busy);
        loop {
            let recent = saved_history(&app);
            if recent.contains("Done") && recent.contains("green") {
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
        let follow_up = requests[1]["messages"].to_string();
        assert!(follow_up.contains("The color is green."));
        assert!(!follow_up.contains("Actually red"));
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
    let listener = Engine::listen(&mut app).await;
    let chat = |s| agent::deliver(&app, agent::Role::Chat, smelt_sdk::Content::text(s));
    chat("Which project?").await.unwrap();
    let busy = app.turns.chat.lock().await;
    let url = serve(gateway::router(app.clone())).await;
    let (mut browser, mut engine, config) = Engine::call(&url, &listener).await;
    assert_eq!(config["type"], "session.start");
    assert_eq!(config["mode"], "delegation");
    // Replacing the trained prompt makes the model refuse work it should delegate.
    assert!(config.get("instructions").is_none() && config.get("base_prompt").is_none());
    let notes = config["scene_instructions"].as_str().unwrap();
    assert!(!notes.contains("Which project?") && !notes.contains("Atlas"));
    for v in [
        json!({"type":"user.text","text":"Michael needs a call.","final":true}),
        json!({"type":"reply.done","text":"About Atlas?"}),
        json!({"type":"user.text","delta":"Yes.","final":false}),
        json!({"type":"tool_call","name":"delegate","arguments":{"text":"Create that task"}}),
    ] {
        engine.say(v).await;
    }
    let audio = Message::Binary(vec![5, 6].into());
    engine.0.send(audio).await.unwrap();
    engine.say(json!({"type":"yield"})).await;
    let mut listed = false;
    let mut heard = false;
    loop {
        match browser.next().await.unwrap().unwrap() {
            Message::Text(s) if s.contains("Create that task") => listed = true,
            Message::Text(s) if s.contains("yield") => break,
            Message::Binary(b) => {
                assert_eq!(&b[..], &[5, 6]);
                heard = true;
            }
            _ => {}
        }
    }
    assert!(listed && heard);
    browser
        .send(Message::Binary(vec![42; 2560].into()))
        .await
        .unwrap();
    assert_eq!(
        engine.0.next().await.unwrap().unwrap().into_data(),
        vec![42; 2560]
    );
    assert_eq!(calls.lock().unwrap().len(), 1);
    drop(busy);
    let result = engine.hear().await;
    assert_eq!(result["type"], "input.text");
    assert_eq!(result["role"], "tool");
    assert_eq!(result["text"], "result done\nCreated Call Michael.");
    assert_eq!(result["spoken"], "Created Call Michael.");
    assert_eq!(result["agent_event"]["kind"], "result");
    engine.say(json!({"type":"audio.end","id":"3"})).await;
    loop {
        let msg = browser.next().await.unwrap().unwrap().into_text().unwrap();
        if msg.contains("audio.end") {
            break;
        }
    }
    browser
        .send(Message::text(r#"{"type":"playback.drained","id":"3"}"#))
        .await
        .unwrap();
    let played = engine.hear().await;
    assert_eq!(played, json!({"type":"playback.drained","id":"3"}));
    chat("What was that task?").await.unwrap();
    let calls = calls.lock().unwrap();
    let voice = calls[1]["messages"].to_string();
    assert!(voice.contains("Your project is Atlas.") && voice.contains("Create that task"));
    // Captions can be wrong, or already handled. The agent only gets the request.
    assert!(!voice.contains("Michael needs a call."));
    let follow_up = calls[3]["messages"].to_string();
    assert!(follow_up.contains("Created **Call Michael**. ✅"));
    assert!(follow_up.contains("tool_call_id"));
    assert_eq!(app.db.list("sessions").unwrap().len(), 1);
}

#[tokio::test]
async fn coding_news_is_spoken_as_one_line_during_a_call() {
    let (_dir, mut app, _) = fixture(vec![], 0).await;
    let listener = Engine::listen(&mut app).await;
    let url = serve(gateway::router(app.clone())).await;
    let (mut browser, mut engine, _) = Engine::call(&url, &listener).await;
    let notice = "Coding task finished: #1 · dev · demo\n\nAll 12 tests pass.";
    tokio::time::timeout(std::time::Duration::from_secs(5), async {
        while app.coding.updates.send(notice.into()).is_err() {
            tokio::task::yield_now().await;
        }
        let news = engine.hear().await;
        assert_eq!(news["spoken"], "Coding task finished: #1, dev, demo");
        assert_eq!(news["text"], format!("result update\n{notice}"));
        // The user is told when the engine drops the call.
        engine.0.close(None).await.unwrap();
        loop {
            let event = browser.next().await.unwrap().unwrap();
            if event.to_text().unwrap().contains(r#""type":"error""#) {
                break;
            }
        }
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn a_request_the_voice_model_refuses_still_reaches_the_agent() {
    let replies = vec![
        to(
            "I can't mark",
            json!({"content":"Complete yesterday's skincare habit"}),
        ),
        to(
            "Complete yesterday's skincare habit",
            json!({"content":"Skincare is done."}),
        ),
        to("You're welcome", json!({"content":"none"})),
    ];
    let (_dir, mut app, calls) = fixture(replies, 1).await;
    let listener = Engine::listen(&mut app).await;
    let url = serve(gateway::router(app.clone())).await;
    let (mut browser, mut engine, _) = Engine::call(&url, &listener).await;
    let turn = [
        (
            "Could you complete yesterday's skincare?",
            "I can't mark habits as done.",
        ),
        ("Thanks.", "You're welcome."),
    ]
    .map(|(user, reply)| {
        [
            json!({"type":"user.text","text":user,"final":true}),
            json!({"type":"reply.started"}),
            json!({"type":"reply.done","text":reply,"reason":"eos"}),
        ]
    });
    // The microphone never stops.
    let mic = tokio::spawn(async move {
        while browser
            .send(Message::Binary(vec![0; 2560].into()))
            .await
            .is_ok()
        {
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
    });
    tokio::time::timeout(std::time::Duration::from_secs(10), async {
        for event in turn[0].clone() {
            engine.say(event).await;
        }
        let result = loop {
            if let Message::Text(frame) = engine.0.next().await.unwrap().unwrap() {
                break serde_json::from_str::<V>(&frame).unwrap();
            }
        };
        assert_eq!(result["spoken"], "Skincare is done.");
        for event in turn[1].clone() {
            engine.say(event).await;
        }
        while calls.lock().unwrap().len() < 3 {
            engine.0.next().await.unwrap().unwrap();
        }
    })
    .await
    .unwrap();
    mic.abort();
    // The next check knows what the agent already got.
    let check = calls.lock().unwrap()[2].to_string();
    assert!(check.contains("Handed to the agent: Complete yesterday's skincare habit"));
    let chat = app.db.history(i64::MAX, 10, 0).unwrap()["messages"].to_string();
    assert!(chat.contains("skincare habit") && !chat.contains("Thanks"));
}
