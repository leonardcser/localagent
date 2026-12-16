use super::*;

async fn send(req: reqwest::RequestBuilder) -> V {
    req.send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap()
}

#[tokio::test]
async fn http_patch_distinguishes_omitted_and_cleared_fields() {
    let (_dir, app, _) = fixture(vec![], 1).await;
    let base = serve(gateway::router(app.clone())).await;
    let client = reqwest::Client::new();
    let task = planning::create_task(
        &app.db,
        json!({"title":"Write","dueOn":"2026-01-01","priority":"high"}),
    )
    .unwrap();
    let url = format!("{base}/api/tasks/{}", task.id);
    let updated = send(client.put(&url).json(&json!({"progress":40,"dueOn":null}))).await;
    assert_eq!(updated["status"], "doing");
    assert_eq!(updated["priority"], "high");
    assert_eq!(updated.get("dueOn"), None);
    assert_eq!(updated["postponed"], json!(["2026-01-01"]));
    for invalid in [
        json!({"progress":120}),
        json!({"status":"todo","progress":30}),
        json!({"dueOn":"2026-01-01","dueAt":0}),
        json!({"typo":true}),
    ] {
        let status = client
            .put(&url)
            .json(&invalid)
            .send()
            .await
            .unwrap()
            .status();
        assert!(status.is_client_error(), "{invalid}");
    }
    let done = send(client.put(&url).json(&json!({"status":"done"}))).await;
    assert_eq!(done.get("progress"), None);
    assert!(done["closedAt"].is_i64());
}

#[tokio::test]
async fn deleting_a_tag_removes_its_subtree_everywhere() {
    let (_dir, app, _) = fixture(vec![], 1).await;
    let base = serve(gateway::router(app.clone())).await;
    let client = reqwest::Client::new();
    let work = send(
        client
            .post(format!("{base}/api/tags"))
            .json(&json!({"name":"Work","hue":40})),
    )
    .await;
    let docs = send(
        client
            .post(format!("{base}/api/tags"))
            .json(&json!({"name":"Docs","parentId":work["id"]})),
    )
    .await;
    let home = send(
        client
            .post(format!("{base}/api/tags"))
            .json(&json!({"name":"Home"})),
    )
    .await;
    assert_eq!(docs["path"], "Work::Docs");
    let duplicate = client
        .post(format!("{base}/api/tags"))
        .json(&json!({"name":"work"}))
        .send()
        .await
        .unwrap();
    assert!(duplicate.status().is_client_error());
    let cycle = client
        .put(format!("{base}/api/tags/{}", work["id"].as_str().unwrap()))
        .json(&json!({"parentId":docs["id"]}))
        .send()
        .await
        .unwrap();
    assert!(cycle.status().is_client_error());
    let task = planning::create_task(
        &app.db,
        json!({"title":"Call","tagIds":[docs["id"], home["id"]]}),
    )
    .unwrap();
    send(
        client
            .post(format!("{base}/api/links"))
            .json(&json!({"url":"https://example.com","tagIds":[docs["id"]]})),
    )
    .await;
    let links = send(client.get(format!(
        "{base}/api/links?tagId={}",
        work["id"].as_str().unwrap()
    )))
    .await;
    assert_eq!(links["links"].as_array().unwrap().len(), 1);
    send(client.delete(format!("{base}/api/tags/{}", work["id"].as_str().unwrap()))).await;
    let task = send(client.get(format!("{base}/api/tasks/{}", task.id))).await;
    assert_eq!(task["tagIds"], json!([home["id"]]));
    let tags = send(client.get(format!("{base}/api/tags"))).await;
    assert_eq!(tags["tags"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn repeating_entries_list_occurrences_with_single_changes() {
    let (_dir, app, _) = fixture(vec![], 1).await;
    let base = serve(gateway::router(app.clone())).await;
    let client = reqwest::Client::new();
    let entry = send(
        client
            .post(format!("{base}/api/entries"))
            .header("X-Timezone", "Europe/Zurich")
            .json(&json!({
                "title":"Standup","startAt":1_767_772_800_000_i64,"endAt":1_767_774_600_000_i64,
                "rrule":"FREQ=DAILY;COUNT=3"
            })),
    )
    .await;
    assert_eq!(entry["tz"], "Europe/Zurich");
    let id = entry["id"].as_str().unwrap();
    // 2026-01-07T08:00Z, then the next two days.
    send(
        client
            .put(format!(
                "{base}/api/entries/{id}/occurrences/20260108T080000Z"
            ))
            .json(&json!({"cancelled":true})),
    )
    .await;
    let range =
        |start: i64, end: i64| client.get(format!("{base}/api/entries?start={start}&end={end}"));
    let list = send(range(1_767_744_000_000, 1_768_003_200_000)).await;
    let starts: Vec<_> = list["occurrences"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| o["recurrenceId"].clone())
        .collect();
    assert_eq!(
        starts,
        [json!("20260107T080000Z"), json!("20260109T080000Z")]
    );
    // Ranges are half-open.
    let edge = send(range(1_767_774_600_000, 1_767_830_400_000)).await;
    assert_eq!(edge["occurrences"], json!([]));
}
