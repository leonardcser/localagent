use super::habits::Habit;
use super::*;
use chrono::Datelike;
use tempfile::TempDir;

fn app() -> (TempDir, Shared) {
    let dir = tempfile::tempdir().unwrap();
    let app = crate::App::open(dir.path()).unwrap();
    (dir, app)
}

async fn run(app: &Shared, name: &str, items: V) -> V {
    let batch: Batch =
        serde_json::from_value(json!({"timezone":"Europe/Zurich","items":items})).unwrap();
    match batch
        .run(app, name, &smelt_sdk::CancellationToken::new())
        .await
    {
        Ok(mut v) => v["results"].take(),
        Err(e) => serde_json::from_str::<V>(&e.to_string()).unwrap()["results"].take(),
    }
}

/// Today and the days around it, as the agent's tools count them.
fn today() -> chrono::NaiveDate {
    Clock::default()
        .ending(time::DEFAULT_DAY_END)
        .today()
        .unwrap()
}

fn day(offset: i64) -> String {
    (today() + Duration::days(offset)).to_string()
}

#[tokio::test]
async fn failures_do_not_replay_successful_items() {
    let (_dir, app) = app();
    let rows = run(
        &app,
        "tasks",
        json!([false,{"action":"create","title":"Study","due":"2024-03-04T10:00","tags":["Work::Books"]},{"action":"create","title":"Bad","due":"tomorrow"}]),
    )
    .await;
    assert_eq!(rows[2]["index"], 2);
    assert!(rows[0]["error"].is_string() && rows[2]["error"].is_string());
    let study = &rows[1]["result"];
    assert_eq!(study["due"], "2024-03-04T10:00:00+01:00");
    assert_eq!(study["tags"], json!(["Work::Books"]));
    let id = &study["id"];
    run(
        &app,
        "tasks",
        json!([{"action":"create","title":"Notes","parentId":id},{"action":"update","id":id,"progress":30,"priority":"high"}]),
    )
    .await;
    let q = run(
        &app,
        "tasks",
        json!([{"action":"list","parentId":id},{"action":"list","priority":"medium","dueBefore":"2024-03-04","tag":"Work"}]),
    )
    .await;
    assert_eq!(q[0]["result"][0]["title"], "Notes");
    assert_eq!(q[1]["result"][0]["progress"], 30);
    assert_eq!(q[1]["result"][0]["status"], "doing");
    let rows = run(
        &app,
        "calendar",
        json!([
        {"action":"create","start":"2024-03-04T09:00","end":"2024-03-04T11:00","title":"Meeting"},
        {"action":"create","start":"2024-03-04T10:00","end":"2024-03-04T10:30","taskId":id},
        {"action":"create","start":"2024-03-31T02:15","end":"2024-03-31T04:00","title":"Missing hour"},
        {"action":"list","start":"2024-03-04T08:00","end":"2024-03-04T14:00"}]),
    )
    .await;
    assert!(rows[2]["error"].is_string());
    assert_eq!(rows[1]["result"]["title"], "Study");
    let agenda = &rows[3]["result"];
    assert_eq!(agenda["tasks"][0]["id"], *id);
    assert_eq!(agenda["free"][1]["start"], "2024-03-04T11:00:00+01:00");
    assert_eq!(agenda["entries"][0]["overlaps"], json!(["Study"]));
    run(
        &app,
        "links",
        json!([{"action":"create","url":"https://example.org","tags":["Work::Books"]}]),
    )
    .await;
    let tags = run(
        &app,
        "tags",
        json!([{"action":"color","name":"Work","hue":140},{"action":"rename","name":"Work","to":"Study"},{"action":"list"}]),
    )
    .await;
    assert_eq!(
        tags[2]["result"],
        json!([{"tag":"Study","hue":140,"tasks":0,"entries":0,"links":0},
               {"tag":"Study::Books","tasks":1,"entries":0,"links":1}])
    );
}

#[tokio::test]
async fn tasks_and_tags_move_beside_siblings() {
    let (_dir, app) = app();
    let rows = run(
        &app,
        "tasks",
        json!([{"action":"create","title":"A"},{"action":"create","title":"B"},{"action":"create","title":"C"}]),
    )
    .await;
    let (a, c) = (&rows[0]["result"]["id"], &rows[2]["result"]["id"]);
    run(&app, "tasks", json!([{"action":"move","id":c,"after":a}])).await;
    let list = run(&app, "tasks", json!([{"action":"list"}])).await;
    let titles: Vec<_> = list[0]["result"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["title"].clone())
        .collect();
    assert_eq!(titles, ["A", "C", "B"]);
    let tags = run(
        &app,
        "tags",
        json!([{"action":"create","name":"Home"},{"action":"create","name":"Work"},
               {"action":"move","name":"Work","before":"Home"},{"action":"rename","name":"Work","to":"Home::Office"},
               {"action":"rename","name":"Home","to":"Home::Office::Desk"}]),
    )
    .await;
    assert_eq!(tags[3]["result"]["tag"], "Home::Office");
    assert!(tags[4]["error"].is_string());
}

#[tokio::test]
async fn calendar_changes_single_occurrences_and_imports_ics() {
    let (_dir, app) = app();
    let rows = run(
        &app,
        "calendar",
        json!([
            {"action":"create","title":"Gym","start":"2024-03-04T18:00","end":"2024-03-04T19:00","recurrence":"FREQ=WEEKLY;COUNT=3"},
            {"action":"create","title":"Holiday","start":"2024-03-06"},
            {"action":"import","ics":"BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:x@y\r\nDTSTART:20240305T120000Z\r\nDTEND:20240305T130000Z\r\nSUMMARY:Lunch\\, team\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n"},
            {"action":"addCalendar","name":"Feed","url":"webcal://127.0.0.1:9/feed.ics"},
        ]),
    )
    .await;
    assert_eq!(rows[1]["result"]["end"], "2024-03-07");
    assert_eq!(rows[2]["result"]["imported"], 1);
    let feed = &rows[3]["result"];
    assert_eq!(
        (feed["source"].clone(), feed["url"].clone()),
        (json!("ics"), json!("https://127.0.0.1:9/feed.ics"))
    );
    assert!(feed["syncError"].is_string());
    let gym = &rows[0]["result"]["id"];
    let rows = run(
        &app,
        "calendar",
        json!([
            {"action":"occurrence","id":gym,"recurrenceId":"20240311T170000Z","start":"2024-03-12T07:00","end":"2024-03-12T08:00"},
            {"action":"occurrence","id":gym,"recurrenceId":"20240318T170000Z","cancel":true},
            {"action":"occurrence","id":gym,"recurrenceId":"20240311T170000Z","title":"Swim"},
            {"action":"list","start":"2024-03-04","end":"2024-03-25"},
            {"action":"calendars"},
        ]),
    )
    .await;
    let agenda = &rows[3]["result"]["entries"];
    let titles: Vec<_> = agenda
        .as_array()
        .unwrap()
        .iter()
        .map(|r| (r["title"].clone(), r["start"].clone()))
        .collect();
    assert_eq!(
        titles,
        [
            (json!("Gym"), json!("2024-03-04T18:00:00+01:00")),
            (json!("Lunch, team"), json!("2024-03-05T13:00:00+01:00")),
            (json!("Holiday"), V::Null),
            (json!("Swim"), json!("2024-03-12T07:00:00+01:00")),
        ]
    );
    let calendars = &rows[4]["result"]["calendars"];
    assert_eq!(calendars.as_array().unwrap().len(), 2);
    let rows = run(
        &app,
        "calendar",
        json!([{"action":"list","calendarId":calendars[0]["id"]}]),
    )
    .await;
    assert_eq!(rows[0]["result"]["entries"].as_array().unwrap().len(), 3);
}

#[tokio::test]
async fn habit_checks_respect_days_off_and_historical_goals() {
    let (_dir, app) = app();
    let rows = run(
        &app,
        "habits",
        json!([
        {"action":"create","day":"2024-03-04","title":"Read","amountGoal":20,"amountStep":5,"weekdays":["Mon","Wed"]},
        {"action":"create","title":"Invalid","every":2,"weeklyGoal":2},
        {"action":"pause","id":"typo"},{"action":"target","target":75}]),
    )
    .await;
    assert!(rows[1]["error"].is_string() && rows[2]["error"].is_string());
    let id = &rows[0]["result"]["id"];
    run(
        &app,
        "habits",
        json!([{"action":"check","id":id,"day":"2024-03-04","amount":15}]),
    )
    .await;
    assert_eq!(
        app.db
            .transaction(|db, _| opportunities(db, "2024-03-04".parse()?))
            .unwrap(),
        ["Read"]
    );
    let rows = run(
        &app,
        "habits",
        json!([
        {"action":"update","id":id,"amountGoal":30},
        {"action":"check","id":id,"day":"2024-03-04","delta":5},
        {"action":"check","id":id,"day":"2024-03-05","done":true},
        {"action":"dayOff","id":id,"day":"2024-03-06","resumeDay":"2024-03-07"},
        {"action":"check","id":id,"day":"2024-03-06","done":true},
        {"action":"dayOff","day":"2024-03-08","resumeDay":"2024-03-12","note":"Hackathon"},
        {"action":"list","day":"2024-03-13","days":10},
        {"action":"dayOff","id":id,"day":"2024-03-16","resumeDay":"2024-03-20"},
        {"action":"archive","id":id,"day":"2024-03-14"},
        {"action":"restore","id":id,"day":"2024-03-18"},
        {"action":"list","id":id,"day":"2024-03-18"}]),
    )
    .await;
    assert!(rows[2]["error"].is_string() && rows[4]["error"].is_string());
    assert_eq!(rows[6]["result"]["habits"][0]["streak"], 1);
    assert_eq!(
        rows[9]["result"]["days"]["2024-03-04"],
        json!({"amount":20,"goal":20})
    );
    let off: Vec<_> = rows[10]["result"]["daysOff"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| {
            (
                d["startOn"].clone(),
                d["endOn"].clone(),
                d.get("habitId").is_some(),
            )
        })
        .collect();
    assert_eq!(
        off,
        [
            (json!("2024-03-06"), json!("2024-03-07"), true),
            (json!("2024-03-08"), json!("2024-03-12"), false),
            (json!("2024-03-14"), json!("2024-03-20"), true),
        ]
    );
    let rows = run(
        &app,
        "habits",
        json!([
        {"action":"updateDayOff","id":rows[5]["result"]["id"],"resumeDay":"2024-03-10"},
        {"action":"deleteDayOff","id":rows[3]["result"]["id"]},
        {"action":"evening","review":"22:00"},
        {"action":"list","id":id,"day":"2024-03-18"}]),
    )
    .await;
    assert_eq!(rows[0]["result"]["endOn"], "2024-03-10");
    let list = &rows[3]["result"];
    let off: Vec<_> = list["daysOff"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["startOn"].clone())
        .collect();
    assert_eq!(off, ["2024-03-08", "2024-03-14"]);
    assert_eq!(
        (&list["evening"], &list["focusTarget"]),
        (&json!({"atStake":"20:00","review":"22:00"}), &json!(2))
    );
}

#[tokio::test]
async fn reports_use_local_days_and_weight_habit_opportunities() {
    let (_dir, app) = app();
    run(
        &app,
        "calendar",
        json!([{"action":"create","title":"Trip","start":"2024-03-30T23:30","end":"2024-04-01T00:15"}]),
    )
    .await;
    run(
        &app,
        "habits",
        json!([
        {"action":"create","day":"2024-03-04","title":"Avoid","negative":true,"weekdays":["Mon","Tue"]},
        {"action":"create","day":"2024-03-05","title":"Read","weekdays":["Tue"]}]),
    )
    .await;
    let rows = run(
        &app,
        "statistics",
        json!([{"days":1,"end":"2024-03-31","hours":true},{"days":7,"end":"2024-03-11","daily":true}]),
    )
    .await;
    assert_eq!(
        rows[0]["result"]["current"]["scheduled"]["eventMinutes"],
        1380.0
    );
    assert_eq!(rows[0]["result"]["previous"]["scheduled"]["minutes"], 30.0);
    let band = &rows[1]["result"]["current"]["daily"][1]["rollingWeek"]["habitPercent"];
    assert_eq!(band, &json!({"mean":200.0/3.0,"lower":62.5,"upper":87.5}));
}

#[tokio::test]
async fn agent_orders_habits_and_picks_drawable_icons() {
    let (_dir, app) = app();
    let rows = run(
        &app,
        "habits",
        json!([
            {"action":"create","title":"Read","icon":"book","hue":280},
            {"action":"create","title":"Run","icon":"running"},
            {"action":"create","title":"Walk","icon":"footprints","hue":-1},
        ]),
    )
    .await;
    assert_eq!(rows[1]["error"], "unknown icon running");
    let walk = &rows[2]["result"];
    assert_eq!(walk["hue"], json!(null));
    let rows = run(
        &app,
        "habits",
        json!([{"action":"move","id":walk["id"],"before":rows[0]["result"]["id"]},{"action":"list"}]),
    )
    .await;
    assert_eq!(rows[0]["error"], json!(null));
    let list = &rows[1]["result"]["habits"];
    assert_eq!(list[0]["habit"]["title"], "Walk");
    assert_eq!(list[1]["habit"]["icon"], "book");
    assert_eq!(list[1]["habit"]["hue"], 280);
}

#[tokio::test]
async fn a_habit_done_at_two_times_is_met_once_both_are_checked() {
    let (_dir, app) = app();
    let rows = run(
        &app,
        "habits",
        json!([{"action":"create","title":"Skincare","day":"2024-03-01",
            "slots":[{"label":"Morning"},{"label":"Evening"}]}]),
    )
    .await;
    let id = rows[0]["result"]["id"].clone();
    assert_eq!(rows[0]["result"]["amountGoal"], 2);
    let rows = run(
        &app,
        "habits",
        json!([
            {"action":"check","id":id,"day":"2024-03-01","done":true},
            {"action":"check","id":id,"day":"2024-03-02","done":true,"slot":0},
            {"action":"check","id":id,"day":"2024-03-02","done":true,"slot":1},
            {"action":"check","id":id,"day":"2024-03-03","done":true,"slot":1},
            {"action":"check","id":id,"day":"2024-03-03","amount":1},
            {"action":"list","id":id,"day":"2024-03-03","days":3},
        ]),
    )
    .await;
    assert_eq!(rows[3]["result"], json!({"amount":1,"goal":2,"checked":2}));
    assert_eq!(rows[4]["error"], "check times of day with done and slot");
    let row = &rows[5]["result"]["habits"][0];
    assert_eq!(row["streak"], 2);
    assert_eq!(
        row["slotRates"],
        json!([{"label":"Morning","percent":66},{"label":"Evening","percent":100}])
    );
}

#[tokio::test]
async fn letting_a_habit_go_settles_the_day_as_a_miss() {
    let (_dir, app) = app();
    let rows = run(
        &app,
        "habits",
        json!([{"action":"create","title":"Run","day":"2024-03-01"}]),
    )
    .await;
    let id = rows[0]["result"]["id"].clone();
    let rows = run(
        &app,
        "habits",
        json!([
            {"action":"check","id":id,"day":"2024-03-01","done":true},
            {"action":"check","id":id,"day":"2024-03-02","done":true},
            {"action":"list","id":id,"day":"2024-03-03"},
            {"action":"check","id":id,"day":"2024-03-03","miss":true},
            {"action":"list","id":id,"day":"2024-03-03"},
            {"action":"check","id":id,"day":"2024-03-03","done":true},
        ]),
    )
    .await;
    // Still open today: the streak waits.
    assert_eq!(rows[2]["result"]["habits"][0]["missedLast"], false);
    let row = &rows[4]["result"]["habits"][0];
    assert_eq!(
        (row["streak"].clone(), row["missedLast"].clone()),
        (json!(2), json!(true))
    );
    assert_eq!(rows[5]["result"], json!({"amount":1,"goal":1}));
}

#[tokio::test]
async fn a_slip_ends_the_streak_of_a_habit_to_quit_only() {
    let (_dir, app) = app();
    let rows = run(
        &app,
        "habits",
        json!([
            {"action":"create","title":"Smoking","negative":true,"day":"2024-03-01"},
            {"action":"create","title":"Procrastinate","negative":true,"quit":false,"day":"2024-03-01"},
            {"action":"create","title":"Run","quit":true},
        ]),
    )
    .await;
    assert_eq!(rows[0]["result"]["quit"], true);
    assert_eq!(rows[1]["result"]["quit"], false);
    assert!(rows[2]["error"].is_string());
    let (quit, cut) = (&rows[0]["result"]["id"], &rows[1]["result"]["id"]);
    let rows = run(
        &app,
        "habits",
        json!([
            {"action":"check","id":quit,"day":"2024-03-03","done":false},
            {"action":"check","id":cut,"day":"2024-03-03","done":false},
            {"action":"list","day":"2024-03-04"},
        ]),
    )
    .await;
    let streaks: Vec<_> = rows[2]["result"]["habits"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| (r["habit"]["title"].clone(), r["streak"].clone()))
        .collect();
    assert_eq!(
        streaks,
        [
            (json!("Smoking"), json!(1)),
            (json!("Procrastinate"), json!(3))
        ]
    );
}

#[tokio::test]
async fn a_habit_every_few_days_stays_due_until_done() {
    let (_dir, app) = app();
    let rows = run(
        &app,
        "habits",
        json!([{"action":"create","title":"Water plants","every":2,"day":"2024-03-01"}]),
    )
    .await;
    let id = &rows[0]["result"]["id"];
    let rows = run(
        &app,
        "habits",
        json!([
            {"action":"check","id":id,"day":"2024-03-01","done":true},
            {"action":"check","id":id,"day":"2024-03-02","done":true},
            {"action":"check","id":id,"day":"2024-03-04","done":true},
            {"action":"list","id":id,"day":"2024-03-07","days":7},
        ]),
    )
    .await;
    assert!(rows[1]["error"].is_string());
    let row = &rows[3]["result"]["habits"][0];
    let due: Vec<_> = row["habit"]["days"]
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect();
    // Done on the 1st and, a day late, the 4th; due again on the 6th, still on the 7th.
    assert_eq!(
        due,
        [
            "2024-03-01",
            "2024-03-03",
            "2024-03-04",
            "2024-03-06",
            "2024-03-07"
        ]
    );
    // The late 3rd is forgiven; the 6th was missed.
    assert_eq!(
        (row["streak"].clone(), row["missedLast"].clone()),
        (json!(2), json!(true))
    );
}

#[tokio::test]
async fn weekly_goals_keep_planned_days_and_times_of_day_stack() {
    let (_dir, app) = app();
    let rows = run(
        &app,
        "habits",
        json!([
            {"action":"create","title":"Gym","weeklyGoal":3,"weekdays":["Mon","Wed","Fri"]},
            {"action":"create","title":"Shower"},
            {"action":"create","title":"Skincare","slots":[{"label":"Morning"},{"label":"Evening"}]},
            {"action":"create","title":"Teeth"},
            {"action":"create","title":"Plants","every":3,"weeklyGoal":2},
        ]),
    )
    .await;
    assert_eq!(
        (
            rows[0]["result"]["weeklyGoal"].clone(),
            rows[0]["result"]["weekdays"].clone()
        ),
        (json!(3), json!(0b10101))
    );
    assert!(rows[4]["error"].is_string());
    let [shower, skincare, teeth] = [1, 2, 3].map(|i| rows[i]["result"]["id"].clone());
    let rows = run(
        &app,
        "habits",
        json!([
            {"action":"stack","id":skincare,"onto":shower},
            {"action":"stack","id":teeth,"onto":skincare},
            {"action":"unstack","id":skincare},
            {"action":"delete","id":teeth},
        ]),
    )
    .await;
    let stack = &rows[0]["result"]["slots"][0]["stack"];
    assert!(stack.is_string());
    assert_eq!(rows[0]["result"]["slots"][1].get("stack"), None);
    assert_eq!(&rows[1]["result"]["slots"][0]["stack"], stack);
    assert_eq!(rows[2]["result"]["slots"][0].get("stack"), None);
    // The last one left in a stack is no longer stacked, even when the others are gone.
    let list = run(&app, "habits", json!([{"action":"list"}])).await;
    let stacks: Vec<_> = list[0]["result"]["habits"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|r| r["habit"]["slots"][0].get("stack"))
        .collect();
    assert!(stacks.is_empty(), "{stacks:?}");
}

/// Each table's columns and the indexes, as SQLite describes them.
fn shape(db: &rusqlite::Connection) -> Vec<String> {
    let mut out: Vec<String> = db
        .prepare("SELECT m.type||' '||m.name||' '||coalesce(p.name||' '||p.type||' '||p.\"notnull\"||' '||coalesce(p.dflt_value,''),'')
                  FROM sqlite_master m LEFT JOIN pragma_table_info(m.name) p ON m.type='table'
                  WHERE m.name NOT LIKE 'sqlite_%'")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    out.sort();
    out
}

#[test]
fn databases_at_an_older_version_are_upgraded() {
    let dir = TempDir::new().unwrap();
    let old = dir.path().join("old.sqlite");
    let db = rusqlite::Connection::open(&old).unwrap();
    db.execute_batch(include_str!("testdata/schema-1.sql"))
        .unwrap();
    db.pragma_update(None, "user_version", 1).unwrap();
    drop(db);
    drop(crate::store::Store::open(&old).unwrap());
    let fresh = dir.path().join("fresh.sqlite");
    drop(crate::store::Store::open(&fresh).unwrap());
    let open = |p| rusqlite::Connection::open(p).unwrap();
    assert_eq!(shape(&open(&old)), shape(&open(&fresh)));
}

#[test]
fn habit_icons_match_the_web_picker() {
    let source = include_str!("../../web/src/lib/features/icons/icons.ts");
    let mut web: Vec<&str> = source
        .split("icons: {")
        .skip(1)
        .flat_map(|theme| theme.split('}').next().unwrap().split(','))
        .filter_map(|entry| entry.split(':').next())
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .collect();
    let mut server = super::ICONS.to_vec();
    web.sort_unstable();
    server.sort_unstable();
    assert_eq!(web, server);
}

#[tokio::test]
async fn agent_rates_a_day_against_its_bar() {
    let (_dir, app) = app();
    let rows = run(
        &app,
        "habits",
        json!([
            {"action":"create","title":"Productive work","icon":"work","rating":true,"amountGoal":3},
            {"action":"create","title":"Too strict","rating":true,"amountGoal":6},
        ]),
    )
    .await;
    assert!(rows[1]["error"].is_string());
    let id = &rows[0]["result"]["id"];
    let rows = run(
        &app,
        "habits",
        json!([
            {"action":"check","id":id,"done":true},
            {"action":"check","id":id,"amount":6},
            {"action":"check","id":id,"amount":4},
            {"action":"list","id":id},
        ]),
    )
    .await;
    assert!(rows[0]["error"].is_string() && rows[1]["error"].is_string());
    assert_eq!(rows[2]["result"], json!({"amount":4,"goal":3}));
    assert_eq!(rows[3]["result"]["habits"][0]["done"], true);
}

#[tokio::test]
async fn pushing_back_a_day_that_came_counts_as_a_postpone() {
    let (_dir, app) = app();
    let rows = run(
        &app,
        "tasks",
        json!([{"action":"create","title":"Letter","due":day(-1),"deadline":day(5),"recurrence":"FREQ=WEEKLY"}]),
    )
    .await;
    let id = &rows[0]["result"]["id"];
    let rows = run(
        &app,
        "tasks",
        json!([
            {"action":"update","id":id,"due":day(1)},
            {"action":"update","id":id,"due":day(2)},
            {"action":"update","id":id,"deadline":"next week"},
            {"action":"complete","id":id},
            {"action":"complete","id":id},
        ]),
    )
    .await;
    assert_eq!(rows[0]["result"]["postponed"], json!([day(-1)]));
    assert_eq!(rows[1]["result"]["postponed"], json!([day(-1)]));
    assert!(rows[2]["error"].is_string());
    let next = run(&app, "tasks", json!([{"action":"list","status":"todo"}])).await;
    let next = next[0]["result"].as_array().unwrap();
    assert_eq!(next.len(), 1, "completing twice spawns one copy");
    assert_ne!(next[0]["id"], *id);
    assert_eq!(next[0]["due"], day(9));
    assert_eq!(next[0]["deadline"], day(12));
    assert_eq!(next[0]["postponed"], json!([]));
}

#[test]
fn bad_updates_roll_back_and_deleting_a_task_removes_its_blocks() {
    let db = Store::open(":memory:".as_ref()).unwrap();
    let task = crate::planning::create_task(&db, json!({"title":"one"})).unwrap();
    let block = save::<Entry>(
        &db,
        &Clock::default(),
        None,
        serde_json::from_value(json!({"taskId":task.id,"startAt":0,"endAt":60_000})).unwrap(),
    )
    .unwrap();
    assert!(
        save::<Task>(
            &db,
            &Clock::default(),
            Some(&task.id),
            serde_json::from_value(json!({"title":""})).unwrap()
        )
        .is_err()
    );
    assert_eq!(
        db.transaction(|db, _| find::<Task>(db, &task.id))
            .unwrap()
            .title,
        "one"
    );
    delete::<Task>(&db, &task.id).unwrap();
    assert!(
        db.transaction(|db, _| find::<Entry>(db, &block.id))
            .is_err()
    );
}

#[test]
fn habit_days_keep_the_goal_recorded_on_that_day() {
    let db = Store::open(":memory:".as_ref()).unwrap();
    let habit = save::<Habit>(
        &db,
        &Clock::default(),
        None,
        serde_json::from_value(json!({"title":"Water","amountGoal":8,"startOn":"2025-12-01"}))
            .unwrap(),
    )
    .unwrap();
    habits::record(
        &db,
        &habit.id,
        "2026-01-01",
        serde_json::from_value(json!({"amount":8})).unwrap(),
    )
    .unwrap();
    let saved = save::<Habit>(
        &db,
        &Clock::default(),
        Some(&habit.id),
        serde_json::from_value(json!({"amountGoal":10})).unwrap(),
    )
    .unwrap();
    assert_eq!(
        json!(saved)["days"]["2026-01-01"],
        json!({"goal":8,"amount":8})
    );
}

#[tokio::test]
async fn evening_nudges_name_what_is_at_stake_and_what_to_review() {
    use crate::planning::evening::Nudge;
    let (_dir, app) = app();
    let today: NaiveDate = "2024-03-06".parse().unwrap();
    let message = |n: Nudge| app.db.transaction(|db, _| n.message(db, today)).unwrap();
    assert_eq!(message(Nudge::AtStake), None);
    let rows = run(
        &app,
        "habits",
        json!([
            {"action":"create","title":"Piano","day":"2024-03-04"},
            {"action":"create","title":"Work","day":"2024-03-04","rating":true,"amountGoal":3}
        ]),
    )
    .await;
    let piano = &rows[0]["result"]["id"];
    run(
        &app,
        "habits",
        json!([
            {"action":"check","id":piano,"day":"2024-03-04","done":true},
            {"action":"check","id":piano,"day":"2024-03-05","done":true}
        ]),
    )
    .await;
    run(
        &app,
        "tasks",
        json!([
            {"action":"create","title":"Letter","due":"2024-03-06"},
            {"action":"create","title":"Taxes","deadline":"2024-03-07","priority":"high"}
        ]),
    )
    .await;
    assert_eq!(
        message(Nudge::AtStake).unwrap(),
        "Piano still open, 2 days on the line. Still to do: Taxes and Letter."
    );
    assert_eq!(
        message(Nudge::Review).unwrap(),
        "Day review: rate Work and pick tomorrow's focus."
    );
    let letter = run(&app, "tasks", json!([{"action":"list","search":"Letter"}])).await[0]["result"][0]["id"].clone();
    run(
        &app,
        "tasks",
        json!([
            {"action":"focus","id":letter,"day":"2024-03-06"},
            {"action":"focus","id":letter,"day":"2024-03-07"}
        ]),
    )
    .await;
    assert_eq!(
        message(Nudge::AtStake).unwrap(),
        "Piano still open, 2 days on the line. Focus still open: Letter."
    );
    assert_eq!(message(Nudge::Review).unwrap(), "Day review: rate Work.");
}

#[tokio::test]
async fn goals_keep_to_their_period_and_measure_progress() {
    let (_dir, app) = app();
    let rows = run(
        &app,
        "goals",
        json!([
            {"action":"create","title":"Get fit","horizon":"year","start":"2024-03-06","why":"Hike in summer"},
            {"action":"create","title":"Run 10 km","horizon":"week","start":"2024-03-06","target":10,"unit":"km","stretch":true},
            {"action":"create","title":"Launch","horizon":"custom","start":"2024-03-01","end":"2024-03-15","measure":"tasks"},
            {"action":"create","title":"No end","horizon":"custom"}
        ]),
    )
    .await;
    let year = &rows[0]["result"];
    assert_eq!(
        (&year["start"], &year["end"]),
        (&json!("2024-01-01"), &json!("2024-12-31"))
    );
    let run10 = &rows[1]["result"];
    assert_eq!(
        (&run10["start"], &run10["end"], &run10["measure"]),
        (&json!("2024-03-04"), &json!("2024-03-10"), &json!("number"))
    );
    assert!(rows[3]["error"].as_str().unwrap().contains("end day"));
    let (year, run10, launch) = (
        year["id"].clone(),
        run10["id"].clone(),
        rows[2]["result"]["id"].clone(),
    );
    let rows = run(
        &app,
        "goals",
        json!([
            {"action":"update","id":run10,"parentId":year},
            {"action":"log","id":run10,"day":"2024-03-05","delta":3},
            {"action":"log","id":run10,"day":"2024-03-05","delta":2.5},
            {"action":"update","id":year,"parentId":run10},
            {"action":"next","id":run10}
        ]),
    )
    .await;
    assert_eq!(
        rows[2]["result"]["progress"],
        json!({"done":5.5,"total":10.0,"percent":55.0})
    );
    assert!(
        rows[3]["error"]
            .as_str()
            .unwrap()
            .contains("support itself")
    );
    // A week long over moves on to the current week, not the one after it.
    let today = today();
    let monday = today - chrono::Days::new(today.weekday().num_days_from_monday().into());
    assert_eq!(
        (
            &rows[4]["result"]["start"],
            &rows[4]["result"]["progress"]["done"]
        ),
        (&json!(monday.to_string()), &json!(5.5))
    );
    let rows = run(
        &app,
        "tasks",
        json!([
            {"action":"create","title":"Site","goalId":launch},
            {"action":"create","title":"Post","goalId":launch,"status":"done"}
        ]),
    )
    .await;
    run(
        &app,
        "tasks",
        json!([{"action":"create","title":"Copy","parentId":rows[0]["result"]["id"]}]),
    )
    .await;
    let rows = run(&app, "goals", json!([{"action":"list","id":launch}])).await;
    let launch_view = &rows[0]["result"][0];
    assert_eq!(
        launch_view["progress"],
        json!({"done":1.0,"total":3.0,"percent":33.0})
    );
    assert_eq!(launch_view["tasks"], json!(["Site (todo)", "Post (done)"]));
    let rows = run(
        &app,
        "goals",
        json!([{"action":"achieve","id":launch},{"action":"delete","id":launch},{"action":"list","status":"all"}]),
    )
    .await;
    assert_eq!(rows[0]["result"]["status"], "achieved");
    assert_eq!(rows[2]["result"].as_array().unwrap().len(), 2);
    let tasks = run(&app, "tasks", json!([{"action":"list","search":"Site"}])).await;
    assert_eq!(tasks[0]["result"][0].get("goalId"), None);
}

#[tokio::test]
async fn focus_tasks_win_the_day_without_perfection() {
    let (_dir, app) = app();
    let today = day(0);
    let rows = run(
        &app,
        "tasks",
        json!([
            {"action":"create","title":"Write"},
            {"action":"create","title":"Call"},
            {"action":"create","title":"Review"},
            {"action":"create","title":"Extra"},
            {"action":"create","title":"Errand","due":today}
        ]),
    )
    .await;
    let ids: Vec<_> = rows
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["result"]["id"].clone())
        .collect();
    let rows = run(
        &app,
        "tasks",
        json!([
            {"action":"focus","id":ids[0]},
            {"action":"focus","id":ids[1]},
            {"action":"focus","id":ids[2]},
            {"action":"focus","id":ids[3]},
            {"action":"complete","id":ids[0]},
            {"action":"update","id":ids[4],"due":day(1)},
            {"action":"list","focus":today}
        ]),
    )
    .await;
    assert!(rows[3]["error"].as_str().unwrap().contains("3 focus tasks"));
    assert_eq!(rows[6]["result"].as_array().unwrap().len(), 3);
    let won = || async {
        run(&app, "statistics", json!([{"days":1}])).await[0]["result"]["current"].clone()
    };
    let stats = won().await;
    assert_eq!(
        stats["focus"],
        json!({"days":1,"tasks":3,"done":1,"daysMet":0})
    );
    assert_eq!(stats["daysWon"], 0);
    run(&app, "tasks", json!([{"action":"complete","id":ids[1]}])).await;
    // Two of three focus tasks win it, though another task was pushed back.
    let stats = won().await;
    assert_eq!(
        (stats["daysWon"].clone(), stats["tasks"]["broken"].clone()),
        (json!(1), json!(1))
    );
}

#[tokio::test]
async fn sessions_run_one_at_a_time_and_stop_when_their_task_closes() {
    let (_dir, app) = app();
    let goal = run(
        &app,
        "goals",
        json!([{"action":"create","title":"Ship","horizon":"month"}]),
    )
    .await[0]["result"]["id"]
        .clone();
    let rows = run(
        &app,
        "tasks",
        json!([{"action":"create","title":"Draft","goalId":goal},{"action":"create","title":"Edit"}]),
    )
    .await;
    let (draft, edit) = (
        rows[0]["result"]["id"].clone(),
        rows[1]["result"]["id"].clone(),
    );
    let stamp = |m: i64| {
        (chrono::Local::now() - Duration::minutes(m))
            .format("%Y-%m-%dT%H:%M")
            .to_string()
    };
    let rows = run(
        &app,
        "sessions",
        json!([
            {"action":"start","taskId":draft},
            {"action":"start","taskId":edit,"note":"second pass"},
            {"action":"log","taskId":draft,"start":stamp(50),"end":stamp(20)},
            {"action":"log","title":"Bad","start":stamp(10),"end":stamp(20)},
            {"action":"list"}
        ]),
    )
    .await;
    assert!(rows[3]["error"].as_str().unwrap().contains("ends after"));
    let list = &rows[4]["result"]["sessions"];
    let running: Vec<_> = list
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| s["running"] == true)
        .collect();
    assert_eq!((running.len(), &running[0]["task"]), (1, &json!("Edit")));
    run(&app, "tasks", json!([{"action":"complete","id":edit}])).await;
    let rows = run(
        &app,
        "sessions",
        json!([{"action":"list","start":stamp(60)},{"action":"stop"}]),
    )
    .await;
    assert!(
        rows[0]["result"]["sessions"]
            .as_array()
            .unwrap()
            .iter()
            .all(|s| s.get("running").is_none())
    );
    assert_eq!(rows[1]["result"], json!({"running":false}));
    let logged = rows[0]["result"]["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["minutes"] == 30.0)
        .unwrap()["id"]
        .clone();
    let rows = run(
        &app,
        "sessions",
        json!([{"action":"update","id":logged,"title":"Reading"},{"action":"update","id":logged,"end":null}]),
    )
    .await;
    let s = &rows[0]["result"];
    assert_eq!((s.get("task"), &s["title"]), (None, &json!("Reading")));
    assert_eq!(rows[1]["result"]["running"], true);
    run(
        &app,
        "sessions",
        json!([{"action":"update","id":logged,"taskId":draft,"end":stamp(20)}]),
    )
    .await;
    let listed = run(&app, "goals", json!([{"action":"list","id":goal}])).await;
    assert_eq!(listed[0]["result"][0]["minutes"], 30.0);
    // Totals count finished sessions: the logged half hour and the brief start.
    let totals = app
        .db
        .transaction(|db, _| sessions::totals(db, &Clock::default()))
        .unwrap();
    let minutes = |v: &V| v.as_i64().unwrap() / 60_000;
    assert_eq!(minutes(&totals["tasks"][draft.as_str().unwrap()]), 30);
    assert_eq!(minutes(&totals["goals"][goal.as_str().unwrap()]), 30);
}

#[test]
fn upgrading_keeps_entries_and_what_refers_to_them() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("old.sqlite");
    let db = rusqlite::Connection::open(&path).unwrap();
    db.execute_batch(include_str!("testdata/schema-1.sql"))
        .unwrap();
    db.execute_batch(
        "INSERT INTO calendars(id,rank,name,source,visible,created_at,updated_at) VALUES('c','a0','Home','local',1,0,0);
         INSERT INTO tags(id,name,rank,created_at,updated_at) VALUES('g','Work','a0',0,0);
         INSERT INTO entries(id,calendar_id,title,start_on,end_on,status,busy,reminders,first_at,last_at,created_at,updated_at)
           VALUES('e','c','Exam','2026-03-04','2026-03-05','confirmed',1,'[]',0,86400000,0,0);
         INSERT INTO entry_tags VALUES('e','g');
         INSERT INTO tasks(id,rank,title,status,priority,event_id,reminders,created_at,updated_at)
           VALUES('t','a0','Study','todo',0,'e','[]',0,0);",
    )
    .unwrap();
    db.pragma_update(None, "user_version", 1).unwrap();
    drop(db);
    let store = crate::store::Store::open(&path).unwrap();
    store
        .transaction(|db, _| {
            let event: Option<String> =
                db.query_row("SELECT event_id FROM tasks WHERE id='t'", [], |r| r.get(0))?;
            assert_eq!(event.as_deref(), Some("e"));
            assert!(
                db.prepare("SELECT 1 FROM entry_tags WHERE entry_id='e'")?
                    .exists([])?
            );
            // References to the rebuilt table still act on delete.
            db.execute("DELETE FROM entries WHERE id='e'", [])?;
            let event: Option<String> =
                db.query_row("SELECT event_id FROM tasks WHERE id='t'", [], |r| r.get(0))?;
            assert_eq!(event, None);
            assert!(!db.prepare("SELECT 1 FROM entry_tags")?.exists([])?);
            Ok(())
        })
        .unwrap();
}

#[tokio::test]
async fn projects_gather_tasks_notes_blocks_and_time() {
    let (_dir, app) = app();
    let project = run(
        &app,
        "projects",
        json!([{"action":"create","title":"LocalAgent","description":"A personal assistant","area":"Work"}]),
    )
    .await[0]["result"]["id"]
        .clone();
    let task = run(
        &app,
        "tasks",
        json!([{"action":"create","title":"Ship","projectId":project}]),
    )
    .await[0]["result"]["id"]
        .clone();
    let rows = run(
        &app,
        "tasks",
        json!([{"action":"create","title":"Write docs","parentId":task}]),
    )
    .await;
    let subtask = rows[0]["result"]["id"].clone();
    let rows = run(
        &app,
        "notes",
        json!([
            {"action":"create","text":"Voice capture\nfrom the lock screen","projectId":project},
            {"action":"create","text":"Learn the piano"},
            {"action":"list","projectId":"none"},
        ]),
    )
    .await;
    assert_eq!(rows[0]["result"]["project"], "LocalAgent");
    assert_eq!(rows[2]["result"][0]["text"], "Learn the piano");
    let rows = run(
        &app,
        "notes",
        json!([{"action":"task","id":rows[0]["result"]["id"]}]),
    )
    .await;
    let made = &rows[0]["result"];
    assert_eq!(
        (&made["title"], &made["notes"], &made["projectId"]),
        (
            &json!("Voice capture"),
            &json!("from the lock screen"),
            &project
        )
    );
    let listed = run(
        &app,
        "tasks",
        json!([{"action":"list","projectId":project}]),
    )
    .await;
    assert_eq!(listed[0]["result"].as_array().unwrap().len(), 3);

    let stamp = |m: i64| {
        (chrono::Local::now() - Duration::minutes(m))
            .format("%Y-%m-%dT%H:%M")
            .to_string()
    };
    let rows = run(
        &app,
        "calendar",
        json!([{"action":"create","projectId":project,"start":stamp(-60),"end":stamp(-120)}]),
    )
    .await;
    assert_eq!(rows[0]["result"]["title"], "LocalAgent");
    let rows = run(
        &app,
        "calendar",
        json!([{"action":"list","start":stamp(0),"end":stamp(-180)}]),
    )
    .await;
    assert_eq!(rows[0]["result"]["entries"][0]["projectId"], project);
    run(
        &app,
        "sessions",
        json!([
            {"action":"log","projectId":project,"start":stamp(90),"end":stamp(60)},
            {"action":"log","taskId":subtask,"start":stamp(50),"end":stamp(40)},
        ]),
    )
    .await;
    let rows = run(&app, "projects", json!([{"action":"list"}])).await;
    let p = &rows[0]["result"][0];
    assert_eq!(
        (&p["openTasks"], &p["notes"], &p["minutes"], &p["area"]),
        (&json!(3), &json!(0), &json!(40.0), &json!("Work"))
    );
    let context = app
        .db
        .transaction(|db, _| super::active_projects(db))
        .unwrap();
    assert!(context.contains("LocalAgent") && context.contains("3 open tasks"));

    let rows = run(
        &app,
        "links",
        json!([{"action":"create","url":"https://github.com/acme/localagent","projectId":project}]),
    )
    .await;
    let link = rows[0]["result"]["id"].clone();
    let png = ("image/png".to_string(), b"\x89PNG\r\n\x1a\n".to_vec());
    projects::set_image(&app.db, project.as_str().unwrap(), Some(png)).unwrap();
    let rows = run(&app, "projects", json!([{"action":"list","id":project}])).await;
    let p = &rows[0]["result"][0];
    assert_eq!((&p["picture"], &p["links"][0]["id"]), (&json!(true), &link));
    let rows = run(
        &app,
        "projects",
        json!([{"action":"picture","id":project,"url":null}]),
    )
    .await;
    assert_eq!(rows[0]["result"]["picture"], false);

    // Deleting it keeps its tasks and notes and takes its blocks.
    run(
        &app,
        "notes",
        json!([{"action":"create","text":"Dark mode","projectId":project}]),
    )
    .await;
    run(&app, "projects", json!([{"action":"delete","id":project}])).await;
    let rows = run(&app, "tasks", json!([{"action":"list","id":task}])).await;
    assert_eq!(rows[0]["result"][0].get("projectId"), None);
    let rows = run(&app, "notes", json!([{"action":"list","projectId":"none"}])).await;
    assert_eq!(rows[0]["result"].as_array().unwrap().len(), 2);
    let rows = run(&app, "links", json!([{"action":"list","projectId":"none"}])).await;
    assert_eq!(rows[0]["result"][0]["id"], link);
    let rows = run(
        &app,
        "calendar",
        json!([{"action":"list","start":stamp(0),"end":stamp(-180)}]),
    )
    .await;
    assert_eq!(rows[0]["result"]["entries"], json!([]));
}

#[tokio::test]
async fn note_made_a_task_keeps_its_mentions() {
    let (_dir, app) = app();
    let rows = run(
        &app,
        "notes",
        json!([{"action":"create","text":"Dark mode"}]),
    )
    .await;
    let idea = rows[0]["result"]["id"].as_str().unwrap().to_owned();
    let mention = format!("see [Dark mode](note:{idea})");
    let rows = run(&app, "notes", json!([{"action":"create","text":mention}])).await;
    let note = rows[0]["result"]["id"].clone();
    let rows = run(
        &app,
        "tasks",
        json!([{"action":"create","title":"Theme","notes":mention}]),
    )
    .await;
    let task = rows[0]["result"]["id"].clone();
    let rows = run(
        &app,
        "projects",
        json!([{"action":"create","title":"App","description":mention}]),
    )
    .await;
    let project = rows[0]["result"]["id"].clone();

    let rows = run(&app, "notes", json!([{"action":"task","id":idea}])).await;
    let made = format!(
        "see [Dark mode](task:{})",
        rows[0]["result"]["id"].as_str().unwrap()
    );
    let rows = run(&app, "notes", json!([{"action":"list","search":"see"}])).await;
    assert_eq!(rows[0]["result"][0]["id"], note);
    assert_eq!(rows[0]["result"][0]["text"], made);
    let rows = run(&app, "tasks", json!([{"action":"list","id":task}])).await;
    assert_eq!(rows[0]["result"][0]["notes"], made);
    let rows = run(&app, "projects", json!([{"action":"list","id":project}])).await;
    assert_eq!(rows[0]["result"][0]["description"], made);

    // A title reads without link syntax; the mention stays in the notes.
    let text = format!("{made} and [docs](https://x.dev)");
    let rows = run(
        &app,
        "notes",
        json!([{"action":"update","id":note,"text":text},{"action":"task","id":note}]),
    )
    .await;
    let task = &rows[1]["result"];
    assert_eq!(task["title"], "see Dark mode and [docs](https://x.dev)");
    assert_eq!(task["notes"], text);
}
