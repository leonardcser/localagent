use super::*;
use crate::{agent::Role, media, schedule};
use smelt_sdk::Content;

#[tokio::test]
async fn independent_turns_can_run_while_chat_is_busy() {
    let (_dir, app, log) = fixture(
        vec![
            json!({"content":"Voice answer"}),
            json!({"content":"CLI answer"}),
        ],
        2,
    )
    .await;
    let _chat = app.turns.chat.lock().await;
    tokio::time::timeout(std::time::Duration::from_secs(3), async {
        assert_eq!(
            agent::deliver(&app, Role::Voice, Content::text("voice request"))
                .await
                .unwrap(),
            "Voice answer"
        );
        assert_eq!(
            agent::cli(&app, "cli request".into()).await.unwrap(),
            "CLI answer"
        );
    })
    .await
    .unwrap();
    assert!(
        !log.lock().unwrap()[1]["messages"]
            .to_string()
            .contains("voice request")
    );
    assert_eq!(app.db.list("sessions").unwrap().len(), 2);
}
#[tokio::test]
async fn completed_tool_survives_round_limit_and_restart_without_a_reply() {
    let (dir, app, requests) = fixture(
        vec![
            tool(
                "tasks",
                json!({"items":[{"action":"create","title":"Read"}]}),
            ),
            json!({"content":"Read"}),
        ],
        1,
    )
    .await;
    let err = agent::deliver(&app, Role::Chat, Content::text("add task"))
        .await
        .unwrap_err();
    assert!(matches!(
        err.root_cause().downcast_ref::<smelt_sdk::TurnError>(),
        Some(smelt_sdk::TurnError::BudgetExhausted(
            smelt_sdk::BudgetKind::Rounds
        ))
    ));
    assert_eq!(
        app.db.history(i64::MAX, 10, 0).unwrap()["messages"],
        json!([])
    );
    let model = app.model.clone();
    let previous = Arc::downgrade(&app);
    drop(app);
    assert!(previous.upgrade().is_none(), "cached agents retained App");

    let mut app = App::open(dir.path()).unwrap();
    Arc::get_mut(&mut app).unwrap().model = model;
    assert_eq!(
        app.db
            .transaction(|db, _| crate::planning::open_tasks(db))
            .unwrap()
            .len(),
        1
    );
    agent::deliver(&app, Role::Chat, Content::text("what task?"))
        .await
        .unwrap();
    let log = requests.lock().unwrap();
    let messages = &log[1]["messages"];
    assert_eq!(messages[1]["content"], "add task");
    assert_eq!(messages[2]["tool_calls"][0]["function"]["name"], "tasks");
    assert_eq!(messages[3]["role"], "tool");
    assert_eq!(
        messages[3]["tool_call_id"],
        messages[2]["tool_calls"][0]["id"]
    );
    assert_eq!(messages[4]["content"], "what task?");
}

#[tokio::test]
async fn checkin_rejects_unknown_links_and_stops_at_daily_cap() {
    let (dir,app,log)=fixture(vec![tool("checkin",json!({"action":"send","reason":"news","stories":["https://unknown"],"message":"[News](https://unknown)"})),tool("checkin",json!({"action":"send","reason":"news","stories":["https://valid"],"message":"[News](https://valid)"}))],3).await;
    let msg = crate::checkin::decide(&app, json!({"news":[{"url":"https://valid"}]}))
        .await
        .unwrap();
    assert_eq!(msg, "[News](https://valid)");
    assert_eq!(log.lock().unwrap().len(), 2);
    let mut reopened = App::open(dir.path()).unwrap();
    let a = Arc::get_mut(&mut reopened).unwrap();
    a.cfg.max_daily_messages = 1;
    a.model = app.model.clone();
    crate::checkin::run(&reopened).await.unwrap();
    assert_eq!(log.lock().unwrap().len(), 2);
}
#[tokio::test]
async fn failed_delivery_leaves_cron_job_and_history_untouched_for_restart() {
    let (dir, app, _) = fixture(
        vec![json!({"content":"First"}), json!({"content":"Retry"})],
        3,
    )
    .await;
    app.db
        .put("cron", "job", &json!({"id":"job","message":"test","due":0}))
        .unwrap();
    app.db.transaction(|db,_|{db.execute_batch("CREATE TEMP TRIGGER fail_delivery BEFORE INSERT ON messages BEGIN SELECT RAISE(ABORT,'disk failure'); END;")?;Ok(())}).unwrap();
    assert!(schedule::tick(&app).await.is_err());
    assert!(app.db.get("cron", "job").unwrap().is_some());
    assert!(app.db.get("sessions", "events").unwrap().is_none());
    let model = app.model.clone();
    drop(app);
    let mut app = App::open(dir.path()).unwrap();
    Arc::get_mut(&mut app).unwrap().model = model;
    schedule::tick(&app).await.unwrap();
    schedule::tick(&app).await.unwrap();
    let history = app.db.history(i64::MAX, 10, 0).unwrap();
    assert_eq!(history["messages"].as_array().unwrap().len(), 1);
    assert_eq!(history["messages"][0]["content"], "Retry");
}
#[tokio::test]
async fn image_request_survives_restart_and_publishes_once() {
    let url = serve(Router::new().route(
        "/generate",
        post(
            |headers: axum::http::HeaderMap, Json(v): Json<V>| async move {
                assert!(headers.contains_key("idempotency-key"));
                assert_eq!(v["prompt"], "Forest");
                Json(json!({"images":["YWJj"]}))
            },
        ),
    ))
    .await;
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::open(dir.path()).unwrap();
    Arc::get_mut(&mut app).unwrap().cfg.image.url = url.clone();
    let job = media::generate(&app, json!({"prompt":"Forest"}))
        .await
        .unwrap();
    let id = job["id"].as_str().unwrap();
    let mut stored = app.db.get("images", id).unwrap().unwrap();
    stored["status"] = json!("generating");
    app.db.put("images", id, &stored).unwrap();
    drop(app);
    let mut app = App::open(dir.path()).unwrap();
    Arc::get_mut(&mut app).unwrap().cfg.image.url = url;
    media::drain(&app).await.unwrap();
    media::drain(&app).await.unwrap();
    assert_eq!(app.db.get("images", id).unwrap().unwrap()["status"], "done");
    assert!(app.db.list("image_requests").unwrap().is_empty());
    let history = app.db.history(i64::MAX, 10, 0).unwrap();
    assert_eq!(history["messages"].as_array().unwrap().len(), 1);
    assert_eq!(
        history["messages"][0]["media"][0],
        format!("/api/image/result/{id}/0")
    );
}
#[tokio::test]
async fn reminders_catch_up_only_recent_tasks_and_advance_after_commit() {
    let (_dir, app, _) = fixture(vec![], 1).await;
    let now = chrono::Local::now();
    app.db
        .put(
            "settings",
            "checkpoint",
            &json!((now - chrono::Duration::days(3)).timestamp_millis()),
        )
        .unwrap();
    for hours in [2, 30] {
        let due = (now - chrono::Duration::hours(hours)).timestamp_millis();
        crate::planning::create_task(&app.db, json!({"title":"Due","dueAt":due,"reminders":[0]}))
            .unwrap();
    }
    schedule::tick(&app).await.unwrap();
    schedule::tick(&app).await.unwrap();
    let h = app.db.history(i64::MAX, 10, 0).unwrap();
    assert_eq!(h["messages"].as_array().unwrap().len(), 1);
}
