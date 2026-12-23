use crate::{
    Shared,
    agent::{self, Role},
    media, push, schedule, text, voice,
};
use anyhow::Result;
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Path, Query, Request, State},
    http::{HeaderValue, Method, StatusCode, header::CACHE_CONTROL},
    middleware::{self, Next},
    response::{
        IntoResponse, Redirect, Response, Sse,
        sse::{Event, KeepAlive},
    },
    routing::{get, post},
};
use serde_json::{Value as V, json};
use tokio_stream::{StreamExt, wrappers::BroadcastStream};
use tower_http::services::{ServeDir, ServeFile};

pub struct Error(pub anyhow::Error);
impl<E: Into<anyhow::Error>> From<E> for Error {
    fn from(e: E) -> Self {
        Self(e.into())
    }
}
impl IntoResponse for Error {
    fn into_response(self) -> Response {
        let msg = self.0.to_string();
        let status = if msg == "not found" {
            StatusCode::NOT_FOUND
        } else {
            StatusCode::BAD_REQUEST
        };
        (status, Json(json!({"error":msg}))).into_response()
    }
}
pub type Api<T = Json<V>> = Result<T, Error>;
/// Hashed build files never change; everything else (the app shell, its
/// version, the service worker) is revalidated on each load, so a deploy is
/// seen at once and an open page never boots an old shell.
async fn cache_policy(req: Request, next: Next) -> Response {
    let immutable = req.uri().path().starts_with("/_app/immutable/");
    let mut res = next.run(req).await;
    let policy = if immutable {
        "public, max-age=31536000, immutable"
    } else {
        "no-cache"
    };
    res.headers_mut()
        .insert(CACHE_CONTROL, HeaderValue::from_static(policy));
    res
}
/// Refuses writes from other sites. Browsers say where a request comes from in
/// `Sec-Fetch-Site`, which proxies and tunnels leave intact even when they
/// rewrite `Host`; older browsers only send `Origin`, compared with `Host`.
async fn same_origin(req: Request, next: Next) -> Response {
    let h = req.headers();
    if req.method() != Method::GET || req.uri().path() == "/voice" {
        let foreign = match h.get("sec-fetch-site") {
            Some(site) => site != "same-origin" && site != "none",
            None => h.get("origin").is_some_and(|origin| {
                let host = h
                    .get("host")
                    .and_then(|s| s.to_str().ok())
                    .unwrap_or_default();
                ![format!("http://{host}"), format!("https://{host}")]
                    .iter()
                    .any(|o| origin == o.as_str())
            }),
        };
        if foreign {
            return (
                StatusCode::FORBIDDEN,
                Json(json!({"error":"cross-origin request"})),
            )
                .into_response();
        }
    }
    next.run(req).await
}
pub(crate) fn router(app: Shared) -> Router {
    let api = Router::new()
        .route("/session", get(|| async { Json(json!({"ok":true})) }))
        .route("/session/signin", get(|| async { Redirect::to("/") }))
        .route("/messages", post(message))
        .route(
            "/messages/{id}/dismiss",
            post(|State(a): State<Shared>, Path(id): Path<i64>| async move {
                a.db.dismiss(id)?;
                Api::Ok(Json(json!({})))
            }),
        )
        .route(
            "/stop",
            post(
                |State(a): State<Shared>| async move { Json(json!({"stopped": agent::stop(&a)})) },
            ),
        )
        .route("/history", get(history))
        .route("/events", get(events))
        .route(
            "/active",
            post(|State(a): State<Shared>, Json(p): Json<V>| async move {
                a.push.active(&p);
                Json(json!({}))
            }),
        )
        .route(
            "/push/vapid-public-key",
            get(|State(a): State<Shared>| async move { Api::Ok(Json(push::public_key(&a)?)) }),
        )
        .route(
            "/push/subscribe",
            post(|State(a): State<Shared>, Json(p): Json<V>| async move {
                Api::Ok(Json(push::subscribe(&a, &p)?))
            }),
        )
        .route("/voice", get(voice::connect))
        .route("/nodes/{name}/v1", get(crate::nodes::connect))
        .route("/coding/{id}/decision", post(crate::coding::decide))
        .merge(media::routes())
        .merge(crate::planning::routes())
        .fallback(|| async { (StatusCode::NOT_FOUND, Json(json!({"error":"not found"}))) })
        .layer(middleware::from_fn(same_origin));
    let web = Router::new()
        .fallback_service(
            ServeDir::new("build/web").fallback(ServeFile::new("build/web/index.html")),
        )
        .layer(middleware::from_fn(cache_policy));
    Router::new()
        .route("/health", get(|| async { Json(json!({"status":"ok"})) }))
        .nest("/api", api)
        .merge(web)
        .layer(DefaultBodyLimit::max(32 * 1024 * 1024))
        .with_state(app)
}
pub async fn serve(app: Shared) -> Result<()> {
    let listener = tokio::net::TcpListener::bind(app.cfg.listen).await?;
    eprintln!("LocalAgent: http://{}", listener.local_addr()?);
    tokio::spawn(schedule::start(app.clone()));
    tokio::spawn(crate::planning::sync(app.clone()));
    tokio::spawn(media::worker(app.clone()));
    axum::serve(listener, router(app))
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    Ok(())
}
async fn events(State(app): State<Shared>) -> impl IntoResponse {
    let stream = BroadcastStream::new(app.db.events.subscribe()).map(|v| {
        v.map(|v| Event::default().data(v.to_string()))
            .map_err(|_| std::io::Error::other("reconnect"))
    });
    let initial = tokio_stream::iter([
        json!({"type":"status","processing":app.turns.chat.try_lock().is_err()}),
        app.coding.confirmations.snapshot(),
    ])
    .map(|v| Ok(Event::default().data(v.to_string())));
    Sse::new(initial.chain(stream)).keep_alive(KeepAlive::default())
}
#[derive(serde::Deserialize)]
struct History {
    before: Option<i64>,
    limit: Option<usize>,
}
async fn history(State(a): State<Shared>, Query(q): Query<History>) -> Api {
    Ok(Json(a.db.history(
        q.before.unwrap_or(i64::MAX),
        q.limit.unwrap_or(50).clamp(1, 200),
        0,
    )?))
}
async fn message(State(app): State<Shared>, Json(body): Json<V>) -> Api {
    let content = text(&body, "content").trim();
    let files = body["media"].as_array().cloned().unwrap_or_default();
    let input = media::input(&app, content, &files).await?;
    let user = app.db.message("user", content, json!(files), json!([]))?;
    let id = user["id"].as_i64().unwrap_or_default();
    tokio::spawn(async move {
        let Err(e) = agent::deliver(&app, Role::Chat, input).await else {
            return;
        };
        let result = match e.downcast_ref::<agent::Stopped>() {
            // Stopped before acting: the agent never saw it, so take it back.
            Some(agent::Stopped { acted: false }) => app.db.retract(id),
            Some(agent::Stopped { acted: true }) => Ok(()),
            None => {
                eprintln!("chat: {e}");
                app.db
                    .message(
                        "system",
                        "Could not complete the request. Check the gateway logs.",
                        json!([]),
                        json!([]),
                    )
                    .map(drop)
            }
        };
        if let Err(e) = result {
            eprintln!("chat: {e}");
        }
    });
    Ok(Json(user))
}
