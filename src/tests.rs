use crate::{App, Shared, agent, gateway, planning};
use axum::{Json, Router, routing::post};
use serde_json::{Value as V, json};
use std::sync::{Arc, Mutex};
use tempfile::TempDir;
mod dictation;
mod nodes;
mod planner;
mod recovery;
mod voice;

async fn serve(router: Router) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    format!("http://{addr}")
}
type Requests = Arc<Mutex<Vec<V>>>;
/// Text only in requests that summarize a history, or save notes from it.
const SUMMARY: &str = "Summarize the earlier conversation";
const NOTES: &str = "save any important context";

/// A model that gives each reply once, in order. One with `to` waits for a
/// request that contains this text, for requests that run side by side.
async fn fixture(replies: Vec<V>, limit: usize) -> (TempDir, Shared, Requests) {
    let root = tempfile::tempdir().unwrap();
    let seen: Requests = Default::default();
    let log = seen.clone();
    let replies = Arc::new(Mutex::new(replies));
    let router = Router::new().route(
        "/v1/chat/completions",
        post(move |Json(req): Json<V>| {
            let stream = req["stream"] == true;
            let body = req.to_string();
            let mut replies = replies.lock().unwrap();
            let next = replies
                .iter()
                .position(|reply| reply["to"].as_str().is_none_or(|text| body.contains(text)));
            let delta = next.map_or_else(
                || json!({"content":"unexpected"}),
                |next| replies.remove(next),
            );
            log.lock().unwrap().push(req);
            async move {
                // A model that never answers, for a turn to be stopped mid-way.
                if delta["hang"] == true {
                    tokio::time::sleep(std::time::Duration::from_secs(60)).await;
                }
                let finish = if delta.get("tool_calls").is_some() {
                    "tool_calls"
                } else {
                    "stop"
                };
                if !stream {
                    let data = json!({"id":"test", "object":"chat.completion", "model":"test",
                    "choices":[{"index":0, "message":delta, "finish_reason":finish}]});
                    return ([("content-type", "application/json")], data.to_string());
                }
                let data = json!({"id":"test", "object":"chat.completion.chunk", "model":"test",
                "choices":[{"delta":delta,"index":0,"finish_reason":finish}]});
                (
                    [("content-type", "text/event-stream")],
                    format!("data: {data}\n\ndata: [DONE]\n\n"),
                )
            }
        }),
    );
    let url = serve(router).await;
    let mut app = App::open(root.path()).unwrap();
    let state = Arc::get_mut(&mut app).unwrap();
    state.cfg.max_iterations = limit;
    state.model =
        smelt_sdk::ModelTarget::new("openai-compatible", format!("{url}/v1"), "test", "test");
    (root, app, seen)
}
fn to(text: &str, mut reply: V) -> V {
    reply["to"] = json!(text);
    reply
}
fn tool(name: &str, args: V) -> V {
    json!({"role":"assistant","tool_calls":[{"index":0,"id":uuid::Uuid::new_v4().to_string(),"type":"function","function":{"name":name,"arguments":args.to_string()}}]})
}
#[tokio::test]
async fn assistant_creates_task_and_restores_history() {
    let (dir, app, requests) = fixture(
        vec![
            tool(
                "tasks",
                json!({"items":[{"action":"create","title":"Read"}]}),
            ),
            json!({"content":"Saved"}),
            json!({"content":"Read"}),
        ],
        4,
    )
    .await;
    assert_eq!(agent::cli(&app, "add task".into()).await.unwrap(), "Saved");
    let tasks = app
        .db
        .transaction(|db, _| planning::open_tasks(db))
        .unwrap();
    assert_eq!(tasks[0].title, "Read");
    let mut second = App::open(dir.path()).unwrap();
    Arc::get_mut(&mut second).unwrap().model = app.model.clone();
    assert_eq!(
        agent::cli(&second, "what task?".into()).await.unwrap(),
        "Read"
    );
    let log = requests.lock().unwrap();
    assert_eq!(log.len(), 3);
    assert!(
        log[2]["messages"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v["role"] == "tool")
    );
}
#[tokio::test]
async fn each_request_extends_the_last_across_chat_and_voice() {
    let (_dir, app, requests) = fixture(
        vec![
            tool("show", json!({"kind":"tasks","ids":["missing"]})),
            json!({"content":"Nothing to show"}),
            json!({"content":"On a call"}),
            json!({"content":"Back in chat"}),
        ],
        3,
    )
    .await;
    for (role, text) in [
        (agent::Role::Chat, "show my tasks"),
        (agent::Role::Voice, "hello"),
        (agent::Role::Chat, "bye"),
    ] {
        agent::deliver(&app, role, smelt_sdk::Content::text(text))
            .await
            .unwrap();
    }
    let log = requests.lock().unwrap();
    let messages: Vec<&Vec<V>> = log
        .iter()
        .map(|r| r["messages"].as_array().unwrap())
        .collect();
    assert_eq!(messages.len(), 4);
    for pair in messages.windows(2) {
        assert!(pair[1].starts_with(pair[0]), "prompt prefix changed");
    }
    let text = |i: usize| V::Array(messages[i].clone()).to_string();
    assert!(!messages[0][0].to_string().contains("Local time"));
    assert!(text(0).contains("Local time: "));
    assert!(text(1).contains("unknown task ids: missing"));
    assert!(text(2).contains("Live voice delegation"));
    assert!(text(3).contains("is no longer active"));
}

#[tokio::test]
async fn chat_reports_invalid_and_corrected_tool_calls_live_and_in_history() {
    let (_dir, app, _) = fixture(
        vec![
            tool("cron", json!({"action":"create","at":"2099-01-01"})),
            tool(
                "cron",
                json!({"action":"create","at":"2099-01-01","message":"Renew"}),
            ),
            json!({"content":"Scheduled"}),
        ],
        3,
    )
    .await;
    let mut events = app.db.events.subscribe();
    agent::deliver(
        &app,
        agent::Role::Chat,
        smelt_sdk::Content::text("schedule renewal"),
    )
    .await
    .unwrap();
    assert_eq!(app.db.list("cron").unwrap().len(), 1);
    let mut activity = vec![];
    while let Ok(event) = events.try_recv() {
        if event["type"] == "activity" {
            activity.push(event["event"].clone());
        }
    }
    assert_eq!(activity.len(), 2);
    assert_eq!(activity[0]["message"], "cron: error");
    assert_eq!(activity[1]["message"], "cron: success");
    let detail = &activity[1]["detail"];
    assert_eq!(
        (&detail["status"], &detail["params"]["message"]),
        (&json!("success"), &json!("Renew"))
    );
    assert!(detail["result"].as_str().is_some_and(|r| !r.is_empty()));
    assert_eq!(
        app.db.history(i64::MAX, 1, 0).unwrap()["messages"][0]["activity"],
        json!(activity)
    );
}

#[tokio::test]
async fn checkin_retries_invalid_decision_and_stops_without_followup() {
    let (_dir, app, requests) = fixture(
        vec![
            tool("checkin", json!({"action":"send","reason":"due"})),
            tool(
                "checkin",
                json!({"action":"send","reason":"due","message":"Due today"}),
            ),
        ],
        2,
    )
    .await;
    let msg = crate::checkin::decide(&app, json!({})).await.unwrap();
    assert_eq!(msg, "Due today");
    let log = requests.lock().unwrap();
    assert_eq!(log.len(), 2);
    assert_eq!(log[0]["tools"].as_array().unwrap().len(), 1);
    assert!(app.db.list("sessions").unwrap().is_empty());
    assert_eq!(
        app.db.history(i64::MAX, 10, 0).unwrap()["messages"][0]["source"],
        "heartbeat"
    );
}
#[tokio::test]
async fn skipped_checkin_is_silent() {
    let (_dir, app, requests) = fixture(
        vec![
            json!({"content":"Nothing to report."}),
            tool("checkin", json!({"action":"skip","reason":"quiet"})),
        ],
        2,
    )
    .await;
    assert!(
        crate::checkin::decide(&app, json!({}))
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(requests.lock().unwrap().len(), 2);
    assert_eq!(
        app.db.history(i64::MAX, 10, 0).unwrap()["messages"],
        json!([])
    );
}
#[tokio::test]
async fn iteration_budget_and_workspace_boundary() {
    let (dir, app, requests) = fixture(
        vec![tool(
            "write_file",
            json!({"path":"../outside","content":"no"}),
        )],
        1,
    )
    .await;
    let err = agent::cli(&app, "write".into()).await.unwrap_err();
    assert!(matches!(
        err.root_cause().downcast_ref::<smelt_sdk::TurnError>(),
        Some(smelt_sdk::TurnError::BudgetExhausted(
            smelt_sdk::BudgetKind::Rounds
        ))
    ));
    assert!(!dir.path().join("outside").exists());
    assert_eq!(requests.lock().unwrap().len(), 1);
}
#[tokio::test]
async fn compaction_saves_only_retiring_history_before_replying() {
    let path = format!("memory/{}.md", chrono::Local::now().format("%Y%m%d"));
    let (_dir, mut app, requests) = fixture(
        vec![
            to(
                NOTES,
                tool("append_file", json!({"path":path,"content":"Prefers tea"})),
            ),
            to(NOTES, json!({"content":"Noted"})),
            to(SUMMARY, json!({"content":"Earlier: prefers tea"})),
            json!({"content":"Tea"}),
        ],
        1,
    )
    .await;
    Arc::get_mut(&mut app).unwrap().model.config.context_window = Some(40_000);
    let mut history = Vec::new();
    for i in 0..5 {
        history.push(smelt_sdk::Message::user(smelt_sdk::Content::text(format!(
            "entry {i}: {}",
            "tea ".repeat(7000)
        ))));
        history.push(smelt_sdk::Message::assistant(
            Some(smelt_sdk::Content::text("OK")),
            None,
            None,
        ));
    }
    app.db
        .put(
            "sessions",
            "cli",
            &json!(smelt_sdk::protocol::history_from_messages(history)),
        )
        .unwrap();
    assert_eq!(agent::cli(&app, "what drink?".into()).await.unwrap(), "Tea");
    assert_eq!(app.workspace.read_to_string(&path).unwrap(), "Prefers tea");
    let log = requests.lock().unwrap();
    assert_eq!(log.len(), 4);
    for text in [NOTES, SUMMARY] {
        let request = log.iter().find(|r| r.to_string().contains(text)).unwrap();
        let messages = request["messages"].to_string();
        assert!(messages.contains("entry 0") && !messages.contains("entry 4"));
        let files_only = request["tools"].as_array().unwrap().len() == 3;
        assert_eq!(files_only, text == NOTES);
    }
    let saved = app.db.get("sessions", "cli").unwrap().unwrap().to_string();
    assert!(saved.contains("Earlier: prefers tea") && saved.contains("entry 4"));
    assert!(!saved.contains("entry 0"));
}

/// Chat history of forty exchanges, `tokens` long by the SDK's estimate.
fn long_chat(app: &Shared, tokens: usize) {
    let history = (0..40)
        .flat_map(|i| {
            let text = format!("entry {i}: {}", "tea ".repeat(tokens / 40));
            [
                smelt_sdk::Message::user(smelt_sdk::Content::text(text)),
                smelt_sdk::Message::assistant(Some(smelt_sdk::Content::text("OK")), None, None),
            ]
        })
        .collect();
    let history = smelt_sdk::protocol::history_from_messages(history);
    app.db.put("sessions", "chat", &json!(history)).unwrap();
}
async fn summarized_chat(app: &Shared) -> String {
    tokio::time::timeout(std::time::Duration::from_secs(20), async {
        loop {
            let saved = app.db.get("sessions", "chat").unwrap().unwrap().to_string();
            if saved.contains("Earlier: prefers tea") {
                break saved;
            }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("chat history was not summarized")
}
#[tokio::test]
async fn long_chat_answers_first_and_is_summarized_afterwards() {
    let (_dir, mut app, requests) = fixture(
        vec![
            json!({"content":"Tea"}),
            to(NOTES, json!({"content":"Noted"})),
            to(SUMMARY, json!({"content":"Earlier: prefers tea"})),
        ],
        2,
    )
    .await;
    Arc::get_mut(&mut app).unwrap().model.config.context_window = Some(200_000);
    long_chat(&app, 110_000);
    let question = smelt_sdk::Content::text("what drink?");
    let reply = agent::deliver(&app, agent::Role::Chat, question).await;
    assert_eq!(reply.unwrap(), "Tea");
    let saved = summarized_chat(&app).await;
    assert!(!saved.contains("entry 0") && saved.contains("entry 39"));
    assert!(saved.contains("what drink?") && saved.contains("Tea"));
    let log = requests.lock().unwrap();
    assert!(log[0]["messages"].to_string().contains("what drink?"));
}
#[tokio::test]
async fn stopping_a_turn_that_waits_for_a_summary_still_shortens_the_chat() {
    let (_dir, mut app, requests) = fixture(
        vec![
            to(SUMMARY, json!({"hang": true})),
            to(SUMMARY, json!({"content":"Earlier: prefers tea"})),
        ],
        2,
    )
    .await;
    Arc::get_mut(&mut app).unwrap().model.config.context_window = Some(200_000);
    long_chat(&app, 160_000);
    let turn = tokio::spawn({
        let app = app.clone();
        async move {
            let question = smelt_sdk::Content::text("what drink?");
            agent::deliver(&app, agent::Role::Chat, question).await
        }
    });
    let summarizing = || {
        let requests = requests.lock().unwrap();
        requests.iter().any(|r| r.to_string().contains(SUMMARY))
    };
    while !summarizing() {
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    assert!(agent::stop(&app));
    assert!(turn.await.unwrap().unwrap_err().is::<agent::Stopped>());
    let saved = summarized_chat(&app).await;
    assert!(!saved.contains("entry 0") && saved.contains("entry 39"));
    assert!(!saved.contains("what drink?"));
}

#[tokio::test]
async fn stopping_takes_back_an_untouched_message_and_keeps_actions() {
    let hang = json!({"hang": true});
    let (_dir, app, _) = fixture(
        vec![
            hang.clone(),
            tool(
                "tasks",
                json!({"items":[{"action":"create","title":"Milk"}]}),
            ),
            hang,
        ],
        4,
    )
    .await;
    let mut events = app.db.events.subscribe();
    let base = serve(gateway::router(app.clone())).await;
    let http = reqwest::Client::new();
    let send = |content: &'static str| {
        http.post(format!("{base}/api/messages"))
            .json(&json!({"content": content}))
            .send()
    };
    let stop = || async {
        let res: V = http
            .post(format!("{base}/api/stop"))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(res["stopped"], true);
    };
    let mut until = async |kind: &str| loop {
        let event = events.recv().await.unwrap();
        if event["type"] == kind {
            break event;
        }
    };

    let first: V = send("hi").await.unwrap().json().await.unwrap();
    until("status").await;
    stop().await;
    assert_eq!(until("retracted").await["id"], first["id"]);
    assert_eq!(
        app.db.history(i64::MAX, 10, 0).unwrap()["messages"],
        json!([])
    );
    assert!(app.db.get("sessions", "chat").unwrap().is_none());

    send("add milk").await.unwrap();
    until("activity").await;
    stop().await;
    let stopped = until("message").await;
    let messages = app.db.history(i64::MAX, 10, 0).unwrap()["messages"].clone();
    assert_eq!(messages[0]["content"], "add milk");
    assert_eq!(messages[1]["source"], "stopped");
    assert_eq!(messages[1]["id"], stopped["id"]);
    assert_eq!(messages[1]["activity"][0]["message"], "tasks: success");
    let tasks = app
        .db
        .transaction(|db, _| planning::open_tasks(db))
        .unwrap();
    assert_eq!(tasks[0].title, "Milk");
    assert!(app.db.get("sessions", "chat").unwrap().is_some());
}
#[tokio::test]
async fn gateway_honors_client_ids_and_cross_origin_boundary() {
    let (_dir, app, _) = fixture(vec![], 2).await;
    let base = serve(gateway::router(app)).await;
    let http = reqwest::Client::new();
    let url = format!("{base}/api/tasks");
    let task = json!({"id":"abcde01234567890","title":"Milk"});
    assert_eq!(
        http.post(&url)
            .header("origin", "https://example.com")
            .json(&task)
            .send()
            .await
            .unwrap()
            .status(),
        403
    );
    // The browser's own verdict wins over Origin and Host, which a proxy may rewrite.
    let site = |site: &'static str| {
        http.post(&url)
            .header("origin", "https://tunnel.example")
            .header("sec-fetch-site", site)
            .json(&task)
    };
    assert_eq!(site("cross-site").send().await.unwrap().status(), 403);
    assert_eq!(site("same-site").send().await.unwrap().status(), 403);
    let created: V = site("same-origin")
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(created["id"], task["id"]);
    http.put(format!("{url}/abcde01234567890"))
        .json(&json!({"status":"done"}))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap();
    let list: V = http.get(url).send().await.unwrap().json().await.unwrap();
    assert_eq!(list["tasks"][0]["status"], "done");
}
#[tokio::test]
async fn scheduler_delivers_reminders_and_one_time_events_once() {
    let (_dir, app, requests) = fixture(vec![json!({"content":"Take a break"})], 2).await;
    let past = chrono::Local::now() - chrono::Duration::seconds(5);
    planning::create_task(
        &app.db,
        json!({"title":"Meeting", "dueAt":past.timestamp_millis(), "reminders":[0]}),
    )
    .unwrap();
    app.db
        .put(
            "cron",
            "event",
            &json!({"id":"event", "message":"Break", "due":past.timestamp_millis()}),
        )
        .unwrap();
    crate::schedule::tick(&app).await.unwrap();
    crate::schedule::tick(&app).await.unwrap();
    assert_eq!(requests.lock().unwrap().len(), 1);
    assert!(app.db.list("cron").unwrap().is_empty());
    let history = app.db.history(i64::MAX, 10, 0).unwrap();
    assert_eq!(history["messages"].as_array().unwrap().len(), 2);
    assert_eq!(history["messages"][0]["source"], "reminder");
    assert_eq!(history["messages"][1]["source"], "cron");
}
