use super::calendars::{Account, AccountPatch, Calendar};
use super::entries::{Entry, Filter, Override};
use super::goals::Goal;
use super::habits::{DayInput, DayOff, Habit};
use super::links::Link;
use super::notes::Note;
use super::projects::Project;
use super::sessions::{Session, SessionPatch};
use super::tags::Tag;
use super::tasks::TaskPatch;
use super::*;
use crate::{
    Shared,
    gateway::{Api, Error},
};
use axum::{
    Json, Router,
    extract::{FromRequestParts, Multipart, Path, Query, State},
    http::request::Parts,
    response::{IntoResponse, Response},
    routing::{get, post, put},
};

/// The `X-Timezone` of the browser making a change, server time without
/// one, with the user's day end.
impl FromRequestParts<Shared> for Clock {
    type Rejection = Error;
    async fn from_request_parts(parts: &mut Parts, app: &Shared) -> Result<Self, Error> {
        let zone = parts
            .headers
            .get("x-timezone")
            .map(|v| v.to_str())
            .transpose()?;
        Ok(app.db.transaction(|db, _| Clock::load(db, zone))?)
    }
}

pub fn routes() -> Router<Shared> {
    Router::new()
        .route("/tasks", get(task_list).post(create::<Task>))
        .route(
            "/tasks/{id}",
            get(one::<Task>).put(update::<Task>).delete(remove::<Task>),
        )
        .route("/tasks/focus-target", put(focus_target))
        .route("/day-end", get(day_end).put(set_day_end))
        .route("/tasks/batch/update", post(update_many))
        .route("/tasks/batch/delete", post(delete_many))
        .route("/tags", get(tag_list).post(create::<Tag>))
        .route("/tags/{id}", put(update::<Tag>).delete(remove::<Tag>))
        .route("/calendars", get(calendar_list).post(create::<Calendar>))
        .route(
            "/calendars/{id}",
            put(update::<Calendar>).delete(remove::<Calendar>),
        )
        .route("/calendars/{id}/sync", post(sync_calendar))
        .route("/calendars/{id}/import", post(import))
        .route("/calendar-accounts", post(connect))
        .route(
            "/calendar-accounts/{id}",
            axum::routing::delete(remove::<Account>),
        )
        .route("/calendar-accounts/{id}/calendars", get(remote_calendars))
        .route("/entries", get(entry_list).post(create::<Entry>))
        .route(
            "/entries/{id}",
            get(one::<Entry>)
                .put(update::<Entry>)
                .delete(remove::<Entry>),
        )
        .route(
            "/entries/{id}/occurrences/{recurrence}",
            put(change_occurrence).delete(restore_occurrence),
        )
        .route("/habits", get(habit_list).post(create::<Habit>))
        .route(
            "/habits/{id}",
            get(one::<Habit>)
                .put(update::<Habit>)
                .delete(remove::<Habit>),
        )
        .route("/habits/{id}/days/{day}", put(record_day))
        .route("/habits/{id}/slots/{slot}/stack", put(stack))
        .route("/habits/target", put(target))
        .route("/habits/evening", put(evening))
        .route("/days-off", post(create::<DayOff>))
        .route(
            "/days-off/{id}",
            put(update::<DayOff>).delete(remove::<DayOff>),
        )
        .route("/goals", get(goal_list).post(create::<Goal>))
        .route(
            "/goals/{id}",
            get(one::<Goal>).put(update::<Goal>).delete(remove::<Goal>),
        )
        .route("/goals/{id}/days/{day}", put(log_goal))
        .route("/goals/{id}/next", post(next_period))
        .route("/sessions", get(session_list).post(create::<Session>))
        .route("/sessions/start", post(start_session))
        .route("/sessions/stop", post(stop_session))
        .route("/sessions/totals", get(session_totals))
        .route(
            "/sessions/{id}",
            put(update::<Session>).delete(remove::<Session>),
        )
        .route("/projects", get(project_list).post(create::<Project>))
        .route(
            "/projects/{id}",
            get(one::<Project>)
                .put(update::<Project>)
                .delete(remove::<Project>),
        )
        .route(
            "/projects/{id}/image",
            get(project_image)
                .put(upload_project_image)
                .delete(remove_project_image),
        )
        .route("/projects/{id}/image/site", post(project_site_image))
        .route("/site-icon", get(site_icon))
        .route("/notes", get(note_list).post(create::<Note>))
        .route("/notes/{id}", put(update::<Note>).delete(remove::<Note>))
        .route("/notes/{id}/task", post(note_to_task))
        .route("/links", get(link_list).post(create::<Link>))
        .route(
            "/links/{id}",
            get(one::<Link>).put(update::<Link>).delete(remove::<Link>),
        )
}
async fn create<R: Resource>(
    State(a): State<Shared>,
    clock: Clock,
    Json(p): Json<R::Patch>,
) -> Api<Json<R>> {
    Ok(Json(save::<R>(&a.db, &clock, None, p)?))
}
async fn one<R: Resource>(State(a): State<Shared>, Path(id): Path<String>) -> Api<Json<R>> {
    Ok(Json(a.db.transaction(|db, _| find(db, &id))?))
}
async fn update<R: Resource>(
    State(a): State<Shared>,
    clock: Clock,
    Path(id): Path<String>,
    Json(p): Json<R::Patch>,
) -> Api<Json<R>> {
    Ok(Json(save::<R>(&a.db, &clock, Some(&id), p)?))
}
async fn remove<R: Resource>(State(a): State<Shared>, Path(id): Path<String>) -> Api<Json<R>> {
    Ok(Json(delete::<R>(&a.db, &id)?))
}

async fn task_list(State(a): State<Shared>) -> Api {
    a.db.transaction(|db, _| {
        Ok(Json(json!({
            "tasks": tasks::list(db)?,
            "focusTarget": tasks::focus_target(db)?,
        })))
    })
    .map_err(Into::into)
}
#[derive(Deserialize)]
struct FocusTarget {
    target: u8,
}
async fn focus_target(State(a): State<Shared>, Json(p): Json<FocusTarget>) -> Api {
    Ok(Json(tasks::set_focus_target(&a.db, p.target)?))
}
async fn day_end(State(a): State<Shared>) -> Api {
    Ok(Json(time::day_end_view(
        a.db.transaction(|db, _| time::day_end(db))?,
    )))
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DayEnd {
    day_end: String,
}
async fn set_day_end(State(a): State<Shared>, Json(p): Json<DayEnd>) -> Api {
    Ok(Json(time::set_day_end(&a.db, &p.day_end)?))
}
#[derive(Deserialize)]
struct Ids {
    ids: Vec<String>,
}
#[derive(Deserialize)]
struct Update {
    ids: Vec<String>,
    patch: TaskPatch,
}
/// Applies a change to each task on its own; failures are reported per id.
fn each<T: Serialize>(ids: Vec<String>, key: &str, apply: impl Fn(&str) -> Result<T>) -> Json<V> {
    let mut errors = vec![];
    let mut values = vec![];
    for id in ids {
        match apply(&id) {
            Ok(v) => values.push(v),
            Err(e) => errors.push(format!("{id}: {e}")),
        }
    }
    Json(json!({(key):values,"errors":errors}))
}
async fn update_many(State(a): State<Shared>, clock: Clock, Json(p): Json<Update>) -> Json<V> {
    each(p.ids, "updated", |id| {
        save::<Task>(&a.db, &clock, Some(id), p.patch.clone())
    })
}
async fn delete_many(State(a): State<Shared>, Json(p): Json<Ids>) -> Json<V> {
    each(p.ids, "deleted", |id| Ok(delete::<Task>(&a.db, id)?.id))
}

async fn tag_list(State(a): State<Shared>) -> Api {
    Ok(Json(
        json!({"tags":a.db.transaction(|db, _| tags::list(db))?}),
    ))
}

async fn calendar_list(State(a): State<Shared>) -> Api {
    a.db.transaction(|db, _| {
        Ok(Json(json!({
            "calendars": calendars::list(db)?,
            "accounts": calendars::accounts(db)?,
        })))
    })
    .map_err(Into::into)
}
async fn sync_calendar(State(a): State<Shared>, Path(id): Path<String>) -> Api<Json<Calendar>> {
    Ok(Json(sync::refresh(&a, &id).await?))
}
#[derive(Deserialize)]
struct Ics {
    ics: String,
}
async fn import(State(a): State<Shared>, Path(id): Path<String>, Json(p): Json<Ics>) -> Api {
    Ok(Json(sync::import(&a.db, &id, &p.ics)?))
}
/// Signs in to a CalDAV server; the account is kept only if it lists calendars.
async fn connect(State(a): State<Shared>, clock: Clock, Json(p): Json<AccountPatch>) -> Api {
    let account =
        a.db.transaction(|db, e| Account::apply(db, e, &clock, None, p))?;
    let found = sync::discover(&a.http, &account).await?;
    a.db.transaction(|db, e| {
        account.save(db)?;
        account.emit(e, "created");
        Ok(())
    })?;
    Ok(Json(json!({"account":account,"calendars":found})))
}
async fn remote_calendars(State(a): State<Shared>, Path(id): Path<String>) -> Api {
    let account = a.db.transaction(|db, _| find::<Account>(db, &id))?;
    Ok(Json(
        json!({"calendars":sync::discover(&a.http, &account).await?}),
    ))
}

async fn entry_list(State(a): State<Shared>, Query(f): Query<Filter>) -> Api {
    let (list, occurrences) = a.db.transaction(|db, _| entries::range(db, &f))?;
    Ok(Json(json!({"entries":list,"occurrences":occurrences})))
}
async fn change_occurrence(
    State(a): State<Shared>,
    Path((id, rid)): Path<(String, String)>,
    Json(change): Json<Override>,
) -> Api<Json<Entry>> {
    Ok(Json(a.db.transaction(|db, e| {
        entries::set_override(db, e, &id, Some(change), &rid)
    })?))
}
async fn restore_occurrence(
    State(a): State<Shared>,
    Path((id, rid)): Path<(String, String)>,
) -> Api<Json<Entry>> {
    Ok(Json(a.db.transaction(|db, e| {
        entries::set_override(db, e, &id, None, &rid)
    })?))
}

async fn habit_list(State(a): State<Shared>) -> Api {
    Ok(Json(habits::overview(&a.db)?))
}
async fn record_day(
    State(a): State<Shared>,
    Path((id, day)): Path<(String, String)>,
    Json(p): Json<DayInput>,
) -> Api {
    Ok(Json(habits::record(&a.db, &id, &day, p)?))
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SlotRef {
    habit_id: String,
    slot: usize,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Stack {
    /// The time of day to stack onto; null takes it out of its stack.
    onto: Option<SlotRef>,
}
async fn stack(
    State(a): State<Shared>,
    clock: Clock,
    Path((id, slot)): Path<(String, usize)>,
    Json(p): Json<Stack>,
) -> Api<Json<Habit>> {
    let onto = p.onto.as_ref().map(|o| (o.habit_id.as_str(), o.slot));
    Ok(Json(habits::stack(&a.db, &clock, &id, slot, onto)?))
}
#[derive(Deserialize)]
struct Target {
    target: u8,
}
async fn target(State(a): State<Shared>, Json(p): Json<Target>) -> Api {
    Ok(Json(habits::set_target(&a.db, p.target)?))
}
async fn evening(State(a): State<Shared>, Json(p): Json<Evening>) -> Api {
    Ok(Json(evening::set_evening(&a.db, p)?))
}

async fn goal_list(State(a): State<Shared>) -> Api {
    Ok(Json(
        json!({"goals":a.db.transaction(|db, _| goals::list(db))?}),
    ))
}
#[derive(Deserialize)]
struct GoalDay {
    amount: f64,
}
async fn log_goal(
    State(a): State<Shared>,
    Path((id, day)): Path<(String, String)>,
    Json(p): Json<GoalDay>,
) -> Api<Json<Goal>> {
    Ok(Json(goals::log(&a.db, &id, &day, p.amount)?))
}
async fn next_period(
    State(a): State<Shared>,
    clock: Clock,
    Path(id): Path<String>,
) -> Api<Json<Goal>> {
    Ok(Json(goals::next_period(&a.db, &clock, &id)?))
}

#[derive(Deserialize)]
struct Range {
    start: i64,
    end: i64,
}
async fn session_list(State(a): State<Shared>, Query(r): Query<Range>) -> Api {
    let list =
        a.db.transaction(|db, _| sessions::list(db, r.start, r.end))?;
    Ok(Json(json!({"sessions":list})))
}
async fn session_totals(State(a): State<Shared>, clock: Clock) -> Api {
    Ok(Json(
        a.db.transaction(|db, _| sessions::totals(db, &clock))?,
    ))
}
async fn start_session(
    State(a): State<Shared>,
    clock: Clock,
    Json(p): Json<SessionPatch>,
) -> Api<Json<Session>> {
    Ok(Json(sessions::start(&a.db, &clock, p)?))
}
async fn stop_session(State(a): State<Shared>) -> Api {
    Ok(Json(json!({"session":sessions::stop(&a.db)?})))
}

async fn project_list(State(a): State<Shared>) -> Api {
    Ok(Json(
        json!({"projects":a.db.transaction(|db, _| projects::list(db))?}),
    ))
}
async fn note_list(State(a): State<Shared>) -> Api {
    Ok(Json(
        json!({"notes":a.db.transaction(|db, _| notes::list(db))?}),
    ))
}
async fn note_to_task(
    State(a): State<Shared>,
    clock: Clock,
    Path(id): Path<String>,
) -> Api<Json<Task>> {
    Ok(Json(a.db.transaction(|db, events| {
        notes::to_task(db, events, &clock, &id)
    })?))
}

/// A picture, cached for `max_age` seconds.
fn picture((kind, data): favicons::Image, max_age: u32) -> Response {
    (
        [
            ("content-type", kind),
            ("x-content-type-options", "nosniff".into()),
            ("cache-control", format!("private, max-age={max_age}")),
        ],
        data,
    )
        .into_response()
}
/// The address carries the picture's version, so it never goes stale.
async fn project_image(State(a): State<Shared>, Path(id): Path<String>) -> Api<Response> {
    let image = a.db.transaction(|db, _| projects::image(db, &id))?;
    Ok(picture(image.context("not found")?, 31_536_000))
}
async fn upload_project_image(
    State(a): State<Shared>,
    Path(id): Path<String>,
    mut form: Multipart,
) -> Api<Json<Project>> {
    let data = form
        .next_field()
        .await?
        .context("file required")?
        .bytes()
        .await?
        .to_vec();
    let kind = favicons::sniff(&data).context("use a PNG, JPEG, GIF, WebP or ICO picture")?;
    Ok(Json(projects::set_image(
        &a.db,
        &id,
        Some((kind.into(), data)),
    )?))
}
async fn remove_project_image(
    State(a): State<Shared>,
    Path(id): Path<String>,
) -> Api<Json<Project>> {
    Ok(Json(projects::set_image(&a.db, &id, None)?))
}
#[derive(Deserialize)]
struct SiteQuery {
    url: String,
}
/// Shows the icon of the site at `url` instead of the project's icon.
async fn project_site_image(
    State(a): State<Shared>,
    Path(id): Path<String>,
    Json(q): Json<SiteQuery>,
) -> Api<Json<Project>> {
    let image = favicons::icon(&a.db, &a.http, &q.url)
        .await?
        .context("that site has no icon")?;
    Ok(Json(projects::set_image(&a.db, &id, Some(image))?))
}
/// A website's icon, for showing next to links to it.
async fn site_icon(State(a): State<Shared>, Query(q): Query<SiteQuery>) -> Api<Response> {
    let image = favicons::icon(&a.db, &a.http, &q.url).await?;
    Ok(picture(image.context("not found")?, 604_800))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LinkQuery {
    tag_id: Option<String>,
}
async fn link_list(State(a): State<Shared>, Query(q): Query<LinkQuery>) -> Api {
    let list =
        a.db.transaction(|db, _| links::list(db, q.tag_id.as_deref(), None))?;
    Ok(Json(json!({"links":list})))
}
