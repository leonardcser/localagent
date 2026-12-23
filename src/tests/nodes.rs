use super::{voice::Engine, *};
use crate::{
    coding::{Call, Change, Read, session::sample},
    nodes::Registry,
};
use futures_util::{SinkExt, StreamExt};
use std::time::Duration;
use tokio::time::timeout;
use tokio_tungstenite::{
    MaybeTlsStream, WebSocketStream, connect_async,
    tungstenite::{Message, client::IntoClientRequest, http::header::AUTHORIZATION},
};

type Socket = WebSocketStream<MaybeTlsStream<tokio::net::TcpStream>>;
const KEY: &str = "only-for-local-gateway-fixtures-1234";

async fn open(url: &str, control: bool) -> Socket {
    let mut request = format!("{}/api/nodes/dev/v1", url.replace("http:", "ws:"))
        .into_client_request()
        .unwrap();
    let denied = connect_async(request.clone()).await.unwrap_err();
    assert!(
        matches!(denied, tokio_tungstenite::tungstenite::Error::Http(response) if response.status()==401)
    );
    request
        .headers_mut()
        .insert(AUTHORIZATION, format!("Bearer {KEY}").parse().unwrap());
    if control {
        request
            .headers_mut()
            .insert("x-localagent-control", "1".parse().unwrap());
    }
    connect_async(request).await.unwrap().0
}

async fn connect(url: &str, control: bool) -> Socket {
    let mut socket = open(url, control).await;
    assert!(matches!(
        socket.next().await.unwrap().unwrap(),
        Message::Ping(_)
    ));
    socket.flush().await.unwrap();
    socket
}

async fn request(socket: &mut Socket) -> V {
    timeout(Duration::from_secs(5), async {
        loop {
            let frame = socket.next().await.unwrap().unwrap();
            if frame.is_ping() {
                socket.flush().await.unwrap();
                continue;
            }
            return serde_json::from_str(frame.to_text().unwrap()).unwrap();
        }
    })
    .await
    .unwrap()
}
async fn send(socket: &mut Socket, report: V) {
    socket
        .send(Message::text(report.to_string()))
        .await
        .unwrap();
}
async fn respond(socket: &mut Socket, request: &V, result: V) {
    let reply = json!({"id":request["id"], "result":{"Ok":result}});
    send(socket, json!({"Reply":reply})).await;
}
async fn fail(socket: &mut Socket, request: &V, error: &str) {
    let reply = json!({"id":request["id"], "result":{"Err":error}});
    send(socket, json!({"Reply":reply})).await;
}
/// Reports the live sessions and waits until the gateway knows them.
async fn publish(app: &Shared, socket: &mut Socket, rows: V) {
    send(socket, json!({"Live":{"sessions":rows,"incompatible":[]}})).await;
    timeout(Duration::from_secs(2), async {
        while !app
            .nodes
            .inventory("dev")
            .is_ok_and(|known| json!(known.sessions) == rows)
        {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
}
fn read(target: &str, read: V) -> V {
    json!({"Read":{"target":target,"read":read}})
}

#[test]
fn node_protocol_rejects_unlisted_methods_and_extra_parameters() {
    for call in [
        json!({"Read":{"target":"live","read":{"action":"run","command":"projects"}}}),
        json!({"Read":{"target":"live","read":{"action":"cancel","turn":1}}}),
        json!({"Read":{"target":"live","read":{"action":"get"},"wait":true}}),
        json!({"Control":{"request":"req","target":"live","change":{"action":"answer"}}}),
        json!({"Control":{"request":"req","target":"live","change":{"action":"cancel","turn":1,"force":true}}}),
        json!({"Control":{"request":"req","target":"live","change":{"action":"close","force":true}}}),
    ] {
        assert!(serde_json::from_value::<Call>(call).is_err());
    }
}

#[tokio::test]
async fn authenticated_node_correlates_replies_and_fails_inflight_calls_on_disconnect() {
    let (_dir, mut app, _) = fixture(vec![], 1).await;
    Arc::get_mut(&mut app).unwrap().nodes = Registry::test_node("dev", KEY);
    let url = serve(gateway::router(app.clone())).await;
    let last = || {
        let call = Call::Read {
            target: "one".into(),
            read: Read::Last {},
        };
        app.nodes.call::<V>("dev", call)
    };
    assert!(last().await.is_err());
    let mut peer = connect(&url, false).await;
    assert!(
        app.nodes
            .call::<V>(
                "dev",
                Call::Control {
                    request: "req".into(),
                    target: "one".into(),
                    change: Change::Cancel { turn: 1 }
                }
            )
            .await
            .unwrap_err()
            .to_string()
            .contains("read-only")
    );
    let (first, second, _) = tokio::join!(biased; last(), last(), async {
        let one = request(&mut peer).await;
        let two = request(&mut peer).await;
        respond(&mut peer, &two, json!(2)).await;
        respond(&mut peer, &one, json!(1)).await;
    });
    assert_eq!(first.unwrap(), 1);
    assert_eq!(second.unwrap(), 2);
    let (lost, _) = tokio::join!(last(), async {
        request(&mut peer).await;
        peer.close(None).await.unwrap();
    });
    assert!(lost.unwrap_err().to_string().contains("outcome unknown"));
    let mut replacement = connect(&url, false).await;
    assert!(
        timeout(Duration::from_millis(40), replacement.next())
            .await
            .is_err()
    );
}

#[tokio::test]
async fn speech_recognition_gets_the_names_of_connected_projects() {
    let (_dir, mut app, _) = fixture(vec![], 1).await;
    let state = Arc::get_mut(&mut app).unwrap();
    state.nodes = Registry::test_node("dev", KEY);
    let hints = Arc::new(std::sync::Mutex::new(Vec::new()));
    let seen = hints.clone();
    state.cfg.stt.url = serve(Router::new().route(
        "/",
        post(move |mut form: axum::extract::Multipart| async move {
            let mut hint = None;
            while let Some(field) = form.next_field().await.unwrap() {
                if field.name() == Some("prompt") {
                    hint = Some(field.text().await.unwrap());
                }
            }
            seen.lock().unwrap().push(hint);
        }),
    ))
    .await;
    let url = serve(gateway::router(app.clone())).await;
    let transcribe = || crate::media::recognize(&app, "audio.wav", vec![0], false);
    transcribe().await.unwrap();
    let mut peer = connect(&url, false).await;
    let rows = [
        "localagent",
        "localagent",
        "/private/path",
        "remote-configs",
    ]
    .map(|project| sample(json!({"project":project,"title":"private"})));
    publish(&app, &mut peer, json!(rows)).await;
    transcribe().await.unwrap();
    assert_eq!(
        *hints.lock().unwrap(),
        [
            None,
            Some("agent-mux, localagent, remote-configs, smelt".into())
        ]
    );
}

#[tokio::test]
async fn finished_sessions_are_ranked_before_limiting_and_last_reads_the_exact_answer() {
    let filters =
        json!({"action":"list", "node":"dev", "project":"Demo", "sort":"finished", "limit":1});
    let (_dir, mut app, log) = fixture(
        vec![
            tool("coding_sessions", filters),
            tool("coding_sessions", json!({"action":"last", "session":2})),
            json!({"content":"Tests passed."}),
        ],
        4,
    )
    .await;
    Arc::get_mut(&mut app).unwrap().nodes = Registry::test_node("dev", KEY);
    let url = serve(gateway::router(app.clone())).await;
    let mut peer = connect(&url, false).await;
    let rows = [
        json!({"target":"a", "last_finished_at_ms":10, "updated_at_ms":50}),
        json!({"target":"b", "state":"needs_attention", "last_finished_at_ms":20}),
        json!({"target":"c", "reason":"interrupted"}),
        json!({"target":"d", "project":"other", "last_finished_at_ms":40}),
    ];
    publish(&app, &mut peer, json!(rows.map(sample))).await;
    let turn = agent::deliver(
        &app,
        agent::Role::Chat,
        smelt_sdk::Content::text("What did the latest finished Demo session say?"),
    );
    let (answer, _) = tokio::join!(turn, async {
        let last = request(&mut peer).await;
        assert_eq!(last["call"], read("b", json!({"action":"last"})));
        respond(
            &mut peer,
            &last,
            json!("Tests passed. Full detailed output follows."),
        )
        .await;
    });
    assert_eq!(answer.unwrap(), "Tests passed.");
    let log = log.lock().unwrap();
    let output = |i: usize| {
        log[i]["messages"].as_array().unwrap().last().unwrap()["content"]
            .as_str()
            .unwrap()
    };
    let list: V = serde_json::from_str(output(1)).unwrap();
    assert_eq!(list["total"], 2);
    assert_eq!(list["sessions"].as_array().unwrap().len(), 1);
    assert_eq!(list["sessions"][0]["session"], 2);
    assert!(list["sessions"][0].get("target").is_none());
    assert!(output(2).contains("Full detailed output follows."));
}

#[tokio::test]
async fn watching_a_spoken_project_name_reports_its_next_turn() {
    let watch = |project: &str| {
        tool(
            "coding_sessions",
            json!({"action":"watch", "project":project}),
        )
    };
    let (_dir, mut app, log) = fixture(
        vec![
            watch("remote config"),
            watch("Remote Configs"),
            json!({"content":"Watching."}),
        ],
        4,
    )
    .await;
    Arc::get_mut(&mut app).unwrap().nodes = Registry::test_node("dev", KEY);
    let url = serve(gateway::router(app.clone())).await;
    let mut peer = connect(&url, false).await;
    let rows = |turn: u64| {
        let row = json!({"target":"a", "project":"remote-configs", "last_finished_turn":turn});
        json!([sample(row)])
    };
    publish(&app, &mut peer, rows(4)).await;
    let ask = smelt_sdk::Content::text("Tell me when remote configs is done");
    agent::deliver(&app, agent::Role::Chat, ask).await.unwrap();
    {
        let log = log.lock().unwrap();
        let output = |i: usize| {
            log[i]["messages"].as_array().unwrap().last().unwrap()["content"].to_string()
        };
        assert!(output(1).contains("no matching live session"));
        assert!(output(2).contains(r#"\"watching\":[1]"#));
    }
    let mut events = app.db.events.subscribe();
    publish(&app, &mut peer, rows(5)).await;
    let turns = request(&mut peer).await;
    assert_eq!(
        turns["call"],
        read("a", json!({"action":"turns","after":4}))
    );
    let finished = json!({"turn":5,"outcome":"complete","started_at_ms":1,"finished_at_ms":2});
    let page = json!({"turns":[finished],"more":false,"expired_through":null});
    respond(&mut peer, &turns, page).await;
    let event = timeout(Duration::from_secs(3), events.recv()).await;
    assert_eq!(
        event.unwrap().unwrap()["content"],
        "Coding watch #1 · dev · remote-configs\nTurn 5: complete."
    );
    assert!(app.db.list("coding-watch").unwrap().is_empty());
}

#[tokio::test]
async fn permission_cards_follow_smelt_and_sign_only_the_tapped_choice() {
    let seed = "09".repeat(32);
    let public = smelt_control::public_key(&seed).unwrap();
    let (_dir, mut app, _) = fixture(vec![], 1).await;
    Arc::get_mut(&mut app).unwrap().nodes =
        Registry::test_node("dev", KEY).with_approval_seed("dev", seed);
    let url = serve(gateway::router(app.clone())).await;
    let mut peer = open(&url, true).await;
    let rows = |updated: u64| {
        json!(["broken", "live"].map(|target| {
            sample(json!({"target":target,"approvals":true,"pending_permissions":1,"updated_at_ms":updated}))
        }))
    };
    let detail = |file: &str| json!({"request":"a:tool:1","tool":"probe","args":{"file":file},"provider":null,"access":"full"});
    let pending = || app.coding.confirmations.snapshot()["pending"].clone();
    let decide = async |id: &V| {
        app.http
            .post(format!(
                "{url}/api/coding/{}/decision",
                id.as_str().unwrap()
            ))
            .json(&json!({"allow":false}))
            .send()
            .await
            .unwrap()
            .status()
    };
    // Every refresh asks each waiting session, once the previous one is done.
    let mut updated = 0;
    let mut refresh = async |peer: &mut Socket| {
        updated += 1;
        publish(&app, peer, rows(updated)).await;
        let broken = request(peer).await;
        assert_eq!(broken["call"], read("broken", json!({"action":"requests"})));
        fail(peer, &broken, "unreadable").await;
        let live = request(peer).await;
        assert_eq!(live["call"], read("live", json!({"action":"requests"})));
        live
    };

    let live = refresh(&mut peer).await;
    respond(&mut peer, &live, json!([detail("first")])).await;
    let live = refresh(&mut peer).await;
    let first = pending();
    assert_eq!(first.as_array().unwrap().len(), 1);
    assert_eq!(first[0]["permission"], true);
    // Words in a call never sign a decision.
    assert!(crate::coding::answer(&app, first[0]["id"].as_str().unwrap(), true).is_err());
    assert_eq!(pending(), first);
    let content = first[0]["content"].as_str().unwrap();
    assert!(content.contains("first") && !content.contains("a:tool:1"));

    // Changed details need a new decision.
    respond(&mut peer, &live, json!([detail("second")])).await;
    let live = refresh(&mut peer).await;
    let second = pending();
    assert!(second[0]["content"].as_str().unwrap().contains("second"));
    assert!(decide(&first[0]["id"]).await.is_client_error());

    // A failed read says nothing about the request.
    fail(&mut peer, &live, "unreadable").await;
    let live = refresh(&mut peer).await;
    assert_eq!(pending(), second);
    respond(&mut peer, &live, json!([detail("second")])).await;

    let (status, ()) = tokio::join!(decide(&second[0]["id"]), async {
        let answer = request(&mut peer).await;
        // smelt still lists the request while it handles the decision.
        let live = refresh(&mut peer).await;
        respond(&mut peer, &live, json!([detail("second")])).await;
        let live = refresh(&mut peer).await;
        assert_eq!(pending(), json!([]));
        respond(&mut peer, &live, json!([])).await;
        let signed = &answer["call"]["Answer"];
        assert_eq!(signed["allow"], false);
        smelt_control::approval::verify(
            smelt_control::approval::decode(&public).unwrap(),
            signed["target"].as_str().unwrap(),
            &serde_json::from_value(detail("second")).unwrap(),
            false,
            signed["signature"].as_str().unwrap(),
        )
        .unwrap();
        respond(&mut peer, &answer, json!({"accepted":true})).await;
    });
    assert!(status.is_success());
    assert!(decide(&second[0]["id"]).await.is_client_error());
}

#[tokio::test]
async fn interrupted_launch_recovers_the_exact_worker_without_sending_a_prompt() {
    let (_dir, mut app, _) = fixture(vec![], 1).await;
    Arc::get_mut(&mut app).unwrap().nodes = Registry::test_node("dev", KEY);
    let url = serve(gateway::router(app.clone())).await;
    let mut events = app.db.events.subscribe();
    app.db
        .put(
            "coding-launch",
            "claim",
            &json!({"id":"claim","node":"dev","project":"demo","deadline":0,"prompt":true}),
        )
        .unwrap();
    let mut peer = connect(&url, true).await;
    send(
        &mut peer,
        json!({"Live":{"sessions":[sample(json!({"target":"original"}))],"incompatible":[]}}),
    )
    .await;
    let lookup = request(&mut peer).await;
    assert_eq!(
        lookup["call"],
        json!({"LaunchStatus":{"project":"demo","request":"claim"}})
    );
    respond(&mut peer, &lookup, json!("original")).await;
    let event = timeout(Duration::from_secs(3), events.recv())
        .await
        .unwrap()
        .unwrap();
    let notice = event["content"].as_str().unwrap();
    assert!(notice.contains("#1") && notice.contains("instruction was not sent"));
    assert!(app.db.list("coding-launch").unwrap().is_empty());
    assert!(app.db.list("coding-submission").unwrap().is_empty());
}

#[tokio::test]
async fn voice_send_tracks_the_approved_request_before_dispatch() {
    let submission = "sub_000000000000002a";
    for (allow, lose_ack, wait) in [
        (false, false, None),
        (true, false, None),
        (true, true, None),
        (true, false, Some("complete")),
        (true, false, Some("elapsed")),
    ] {
        let mut args = json!({"session":1, "change":{"action":"send", "text":"Check docs"}});
        if wait.is_some() {
            args["wait"] = json!(true);
        }
        let (_dir, mut app, log) = fixture(
            vec![
                tool("coding_sessions", json!({"action":"list"})),
                tool("coding_control", args),
                json!({"content":"Done"}),
            ],
            4,
        )
        .await;
        Arc::get_mut(&mut app).unwrap().nodes = Registry::test_node("dev", KEY);
        let url = serve(gateway::router(app.clone())).await;
        let mut peer = connect(&url, true).await;
        let rows = json!([sample(json!({}))]);
        publish(&app, &mut peer, rows.clone()).await;
        let mut events = app.db.events.subscribe();
        let turn = agent::deliver(
            &app,
            agent::Role::Voice,
            smelt_sdk::Content::text("check docs"),
        );
        let (result, _) = timeout(Duration::from_secs(8), async {
            tokio::join!(turn, async {
                let get = request(&mut peer).await;
                assert_eq!(get["call"], read("live", json!({"action":"get"})));
                respond(&mut peer, &get, details(json!({}))).await;
                let card = loop {
                    let e = events.recv().await.unwrap();
                    if e["type"] == "confirmations" {
                        assert_eq!(e, app.coding.confirmations.snapshot());
                        break e["pending"][0].clone();
                    }
                };
                assert!(card["content"].as_str().unwrap().contains("Check docs"));
                let id = card["id"].as_str().unwrap();
                assert!(
                    app.db.history(i64::MAX, 10, 0).unwrap()["messages"]
                        .as_array()
                        .unwrap()
                        .is_empty()
                );
                let decision = || {
                    app.http
                        .post(format!("{url}/api/coding/{id}/decision"))
                        .json(&json!({"allow":allow}))
                        .send()
                };
                assert!(decision().await.unwrap().status().is_success());
                assert!(decision().await.unwrap().status().is_client_error());
                assert_eq!(app.coding.confirmations.snapshot()["pending"], json!([]));
                if allow {
                    let write = request(&mut peer).await;
                    assert_eq!(write["call"]["Control"]["target"], "live");
                    assert_eq!(write["call"]["Control"]["request"], id);
                    let pending = &app.db.list("coding-submission").unwrap()[0];
                    assert_eq!(pending["key"], id);
                    assert!(pending["submission"].is_null());
                    if lose_ack {
                        peer.close(None).await.unwrap();
                    } else {
                        respond(&mut peer, &write, json!(submission)).await;
                        if let Some(outcome) = wait {
                            let result = request(&mut peer).await;
                            let expected = json!({"action":"wait","submission":submission});
                            assert_eq!(result["call"], read("live", expected));
                            let stored = &app.db.list("coding-submission").unwrap()[0];
                            assert_eq!(stored["submission"], submission);
                            if outcome == "complete" {
                                let answer =
                                    json!({"state":"complete","turn":2,"text":"inline answer"});
                                respond(&mut peer, &result, answer).await;
                            } else {
                                fail(&mut peer, &result, "timed out").await;
                            }
                        }
                    }
                }
            })
        })
        .await
        .unwrap();
        assert_eq!(result.unwrap(), "Done");
        if let Some(outcome) = wait {
            let messages = log.lock().unwrap()[2]["messages"].to_string();
            if outcome == "complete" {
                assert!(messages.contains("inline answer"));
                assert!(app.db.list("coding-submission").unwrap().is_empty());
                assert!(
                    !app.db
                        .history(i64::MAX, 10, 0)
                        .unwrap()
                        .to_string()
                        .contains("Coding task finished")
                );
                continue;
            }
            assert!(messages.contains("pending"));
        }
        assert_eq!(
            app.db.list("coding-submission").unwrap().len(),
            usize::from(allow)
        );
        assert_eq!(log.lock().unwrap().len(), 3);
        if allow {
            let receipt = &app.db.list("coding-submission").unwrap()[0];
            if lose_ack {
                peer = connect(&url, true).await;
            } else {
                assert_eq!(receipt["submission"], submission);
            }
            send(
                &mut peer,
                json!({"Live":{"sessions":rows,"incompatible":[]}}),
            )
            .await;
            if lose_ack {
                let lookup = request(&mut peer).await;
                let expected = json!({"action":"lookup", "key":receipt["key"]});
                assert_eq!(lookup["call"], read("live", expected));
                respond(&mut peer, &lookup, json!(submission)).await;
            }
            let check = request(&mut peer).await;
            let expected = json!({"action":"submission", "submission":submission});
            assert_eq!(check["call"], read("live", expected));
            let stored = &app.db.list("coding-submission").unwrap()[0];
            assert_eq!(stored["submission"], submission);
            let status = json!({"state":"complete","turn":2,"text":null});
            respond(&mut peer, &check, status).await;
            timeout(Duration::from_secs(5), async {
                loop {
                    let event = events.recv().await.unwrap();
                    if event["content"] == "Coding task finished: #1 · dev · demo" {
                        break;
                    }
                }
            })
            .await
            .unwrap();
            assert!(app.db.list("coding-submission").unwrap().is_empty());
        }
    }
}

/// A session as it describes itself, with `fields` on top.
fn details(fields: V) -> V {
    let mut all = json!({"context":{"tokens":null,"window":null,"stale":false,"recalculating":false},
        "cost_usd":0.0,"read_only":false,"ephemeral":false,"unflushed":false});
    let fields = fields.as_object().unwrap().clone();
    all.as_object_mut().unwrap().extend(fields);
    sample(all)
}

#[tokio::test]
async fn a_spoken_yes_closes_a_session_and_a_no_leaves_it_open() {
    for (words, closes) in [("Yes, please.", true), ("No.", false)] {
        let close = json!({"session":1, "change":{"action":"close"}});
        let (_dir, mut app, log) = fixture(
            vec![
                tool("coding_sessions", json!({"action":"list"})),
                tool("coding_control", close),
                json!({"content":"All settled."}),
            ],
            4,
        )
        .await;
        let listener = Engine::listen(&mut app).await;
        Arc::get_mut(&mut app).unwrap().nodes = Registry::test_node("dev", KEY);
        let url = serve(gateway::router(app.clone())).await;
        let mut peer = connect(&url, true).await;
        publish(&app, &mut peer, json!([sample(json!({}))])).await;
        let (mut browser, mut engine, _) = Engine::call(&url, &listener).await;
        // The call goes on only while the browser takes its events.
        tokio::spawn(async move { while browser.next().await.is_some() {} });
        timeout(Duration::from_secs(5), async {
            let remove = json!({"text":"Remove the demo session"});
            engine
                .say(json!({"type":"tool_call","name":"delegate","arguments":remove}))
                .await;
            let get = request(&mut peer).await;
            assert_eq!(get["call"], read("live", json!({"action":"get"})));
            respond(&mut peer, &get, details(json!({}))).await;

            let asked = engine.hear().await;
            let question = "Close and remove session 1, demo on dev. Its conversation stays saved. Should I go ahead?";
            assert_eq!(asked["spoken"], question);
            for v in [
                json!({"type":"input.read","role":"tool"}),
                json!({"type":"reply.started"}),
                json!({"type":"reply.done","text":question,"reason":"eos"}),
                json!({"type":"user.text","delta":words,"final":false}),
                // The voice model passes the answer on, before the line is final.
                json!({"type":"tool_call","name":"delegate","arguments":{"text":words}}),
                json!({"type":"user.text","text":words,"final":true}),
            ] {
                engine.say(v).await;
            }
            if closes {
                let write = request(&mut peer).await;
                assert_eq!(write["call"]["Control"]["target"], "live");
                assert_eq!(write["call"]["Control"]["change"], json!({"action":"close"}));
                respond(&mut peer, &write, json!({"accepted":true})).await;
            }
            let result = engine.hear().await;
            assert_eq!(result["spoken"], "All settled.");
        })
        .await
        .expect("call stalled");
        assert_eq!(app.coding.confirmations.snapshot()["pending"], json!([]));
        let log = log.lock().unwrap();
        // The relayed answer is not a request of its own.
        assert_eq!(log.len(), 3);
        let outcome = log[2]["messages"].to_string();
        let expected = if closes {
            "accepted"
        } else {
            "user declined the change"
        };
        assert!(outcome.contains(expected), "{outcome}");
    }
}

#[tokio::test]
async fn a_session_with_work_is_not_offered_for_closing() {
    let close = json!({"session":1, "change":{"action":"close"}});
    let (_dir, mut app, log) = fixture(
        vec![
            tool("coding_sessions", json!({"action":"list"})),
            tool("coding_control", close),
            json!({"content":"It is busy."}),
        ],
        4,
    )
    .await;
    Arc::get_mut(&mut app).unwrap().nodes = Registry::test_node("dev", KEY);
    let url = serve(gateway::router(app.clone())).await;
    let mut peer = connect(&url, true).await;
    publish(&app, &mut peer, json!([sample(json!({}))])).await;
    let ask = smelt_sdk::Content::text("Remove session 1");
    let turn = agent::deliver(&app, agent::Role::Chat, ask);
    let (reply, ()) = timeout(Duration::from_secs(5), async {
        tokio::join!(turn, async {
            let get = request(&mut peer).await;
            let busy = details(json!({"state":"busy","turn":3}));
            respond(&mut peer, &get, busy).await;
        })
    })
    .await
    .unwrap();
    assert_eq!(reply.unwrap(), "It is busy.");
    let messages = log.lock().unwrap()[2]["messages"].to_string();
    assert!(messages.contains("session still has work"), "{messages}");
}
