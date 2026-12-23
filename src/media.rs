mod dictation;

use crate::{Shared, gateway::Api, store, text};
use anyhow::{Context, Result, bail, ensure};
use axum::{
    Json, Router,
    body::Body,
    extract::{Multipart, Path, State},
    http::Method,
    response::{IntoResponse, Response},
    routing::{get, post},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use reqwest::multipart::{Form, Part};
use serde_json::{Value as V, json};
use smelt_sdk::Content;
use uuid::Uuid;

pub fn routes() -> Router<Shared> {
    Router::new()
        .route("/upload", post(upload))
        .route("/media/{name}", get(download))
        .route("/transcribe", post(transcribe).get(dictation::connect))
        .route("/tts", post(tts))
        .route("/image/models", get(models))
        .route("/image/unload", post(unload))
        .route("/image/generate", post(queue))
        .route("/image/edit", post(edit))
        .route("/image/upscale", post(upscale))
        .route("/image/jobs", get(jobs))
        .route("/image/jobs/{id}", get(job).delete(delete_job))
        .route(
            "/image/result/{id}/{index}",
            get(result).delete(delete_result),
        )
        .route("/image/source/{id}/{index}", get(source))
}
fn extension(name: &str) -> &str {
    name.rsplit_once('.').map_or("", |(_, ext)| ext)
}
fn mime(name: &str) -> &'static str {
    match extension(name) {
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "png" => "image/png",
        "gif" => "image/gif",
        "pdf" => "application/pdf",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "webm" => "audio/webm",
        _ => "application/octet-stream",
    }
}
fn path(app: &Shared, name: &str) -> Result<std::path::PathBuf> {
    ensure!(
        name.split_once('.')
            .is_some_and(|(id, ext)| Uuid::parse_str(id).is_ok()
                && ext.chars().all(|c| c.is_ascii_alphanumeric())),
        "invalid upload name"
    );
    Ok(app.root.join("uploads").join(name))
}
async fn file(mut m: Multipart) -> Result<(String, Vec<u8>)> {
    let f = m.next_field().await?.context("file required")?;
    let ext = extension(f.file_name().unwrap_or_default()).to_ascii_lowercase();
    let name = format!(
        "{}.{}",
        Uuid::new_v4(),
        if ext.is_empty() || ext.len() > 12 {
            "bin"
        } else {
            &ext
        }
    );
    Ok((name, f.bytes().await?.to_vec()))
}
async fn upload(State(a): State<Shared>, m: Multipart) -> Api {
    let (name, bytes) = file(m).await?;
    tokio::fs::write(path(&a, &name)?, bytes).await?;
    Ok(Json(json!({"name":name})))
}
async fn download(State(a): State<Shared>, Path(name): Path<String>) -> Api<Response> {
    let data = tokio::fs::read(path(&a, &name)?)
        .await
        .context("not found")?;
    Ok((
        [
            ("content-type", mime(&name)),
            ("x-content-type-options", "nosniff"),
        ],
        data,
    )
        .into_response())
}
pub async fn input(app: &Shared, s: &str, files: &[V]) -> Result<Content> {
    ensure!(!s.is_empty() || !files.is_empty(), "message required");
    ensure!(files.len() <= 8, "too many uploads");
    let mut prompt = s.to_owned();
    let mut images = vec![];
    let mut total = 0;
    for f in files {
        let name = f.as_str().context("invalid filename")?;
        let bytes = tokio::fs::read(path(app, name)?).await?;
        total += bytes.len();
        ensure!(total <= 32 * 1024 * 1024, "uploads too large");
        let ty = mime(name);
        if ty.starts_with("image/") {
            images.push((
                name.to_owned(),
                format!("data:{ty};base64,{}", STANDARD.encode(bytes)),
            ))
        } else {
            prompt.push_str(&format!("\nUpload: {name}"));
            if let Ok(t) = std::str::from_utf8(&bytes) {
                prompt.push('\n');
                prompt.extend(t.chars().take(32000));
            }
        }
    }
    Ok(Content::with_images(prompt, images))
}
async fn post_file(
    a: &Shared,
    svc: &crate::config::Service,
    name: &str,
    bytes: Vec<u8>,
    options: impl IntoIterator<Item = (&'static str, String)>,
) -> Result<reqwest::Response> {
    let file = Part::bytes(bytes)
        .file_name(name.to_owned())
        .mime_str(mime(name))?;
    let mut form = Form::new().part("file", file);
    if !svc.model.is_empty() {
        form = form.text("model", svc.model.clone());
    }
    for (key, value) in options {
        form = form.text(key, value);
    }
    let response = svc
        .request(&a.http, Method::POST, "")?
        .multipart(form)
        .send()
        .await?;
    Ok(response.error_for_status()?)
}
pub async fn recognize(
    a: &Shared,
    name: &str,
    audio: Vec<u8>,
    stream: bool,
) -> Result<reqwest::Response> {
    let hint = crate::coding::speech_vocabulary(a).map(|words| ("prompt", words));
    let stream = stream.then(|| ("stream", "true".into()));
    post_file(a, &a.cfg.stt, name, audio, hint.into_iter().chain(stream)).await
}

async fn extract_bytes(a: &Shared, tool: &str, name: &str, bytes: Vec<u8>) -> Result<V> {
    let response = if tool == "pdf_to_text" {
        post_file(a, &a.cfg.pdf, name, bytes, None).await?
    } else {
        recognize(a, name, bytes, false).await?
    };
    let body = response.text().await?;
    Ok(serde_json::from_str(&body).unwrap_or_else(|_| json!({"text":body})))
}
pub async fn extract(app: &Shared, tool: &str, name: &str) -> Result<V> {
    extract_bytes(app, tool, name, tokio::fs::read(path(app, name)?).await?).await
}
pub const PCM_SECOND: usize = 16_000 * 2; // 16 kHz mono PCM16

pub fn wav(samples: impl ExactSizeIterator<Item = u8>) -> Vec<u8> {
    let len = samples.len() as u32;
    let mut buf = Vec::with_capacity(44 + samples.len());
    buf.extend(b"RIFF");
    buf.extend((36 + len).to_le_bytes());
    buf.extend(b"WAVEfmt ");
    buf.extend(16u32.to_le_bytes());
    buf.extend(1u16.to_le_bytes()); // PCM
    buf.extend(1u16.to_le_bytes());
    buf.extend(16_000u32.to_le_bytes());
    buf.extend((PCM_SECOND as u32).to_le_bytes());
    buf.extend(2u16.to_le_bytes());
    buf.extend(16u16.to_le_bytes());
    buf.extend(b"data");
    buf.extend(len.to_le_bytes());
    buf.extend(samples);
    buf
}

async fn transcribe(State(a): State<Shared>, m: Multipart) -> Api {
    let (name, b) = file(m).await?;
    Ok(Json(extract_bytes(&a, "stt", &name, b).await?))
}
async fn tts(State(a): State<Shared>, Json(p): Json<V>) -> Api<Response> {
    let input = crate::speech::plain(text(&p, "text"));
    if input.is_empty() {
        return Ok(axum::http::StatusCode::NO_CONTENT.into_response());
    }
    let svc = &a.cfg.tts;
    let resp = svc
        .request(&a.http, Method::POST, "")?
        .json(&json!({"model":svc.model,"voice":svc.user,"input":input,"response_format":"wav"}))
        .send()
        .await?
        .error_for_status()?;
    Ok((
        [("content-type", "audio/wav")],
        Body::from_stream(resp.bytes_stream()),
    )
        .into_response())
}
async fn models(State(a): State<Shared>) -> Api {
    let r: V = a
        .cfg
        .image
        .request(&a.http, Method::GET, "/health")?
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    Ok(Json(
        json!({"generate":r["generate_models"],"edit":r["edit_models"],"upscale":r["upscale_models"],"loaded_model":r["loaded_model"]}),
    ))
}
async fn unload(State(a): State<Shared>) -> Api {
    let v: V = a
        .cfg
        .image
        .request(&a.http, Method::POST, "/unload")?
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    Ok(Json(v))
}
async fn jobs(State(a): State<Shared>) -> Api {
    let mut jobs = a.db.list("images")?;
    jobs.reverse();
    Ok(Json(json!({"jobs":jobs})))
}
async fn job(State(a): State<Shared>, Path(id): Path<String>) -> Api {
    Ok(Json(a.db.get("images", &id)?.context("not found")?))
}
async fn queue(State(a): State<Shared>, Json(p): Json<V>) -> Api {
    Ok(Json(start(a, "generate", p, vec![], false)?))
}
pub async fn generate(a: &Shared, p: V) -> Result<V> {
    start(a.clone(), "generate", p, vec![], true)
}
async fn edit(State(a): State<Shared>, m: Multipart) -> Api {
    Ok(Json(sources(a, m, "edit").await?))
}
async fn upscale(State(a): State<Shared>, m: Multipart) -> Api {
    Ok(Json(sources(a, m, "upscale").await?))
}
async fn sources(a: Shared, mut form: Multipart, kind: &'static str) -> Result<V> {
    let mut images = vec![];
    let mut p = json!({});
    while let Some(f) = form.next_field().await? {
        let k = f.name().unwrap_or_default().to_owned();
        if k == "images[]" {
            images.push(f.bytes().await?.to_vec());
        } else {
            let s = f.text().await?;
            p[k] = if let Ok(n) = s.parse::<serde_json::Number>() {
                V::Number(n)
            } else {
                json!(s)
            };
        }
    }
    ensure!(!images.is_empty(), "source required");
    start(a, kind, p, images, false)
}
fn start(a: Shared, kind: &'static str, mut p: V, sources: Vec<Vec<u8>>, chat: bool) -> Result<V> {
    ensure!(
        !a.cfg.image.url.is_empty() && p.is_object(),
        "image service or parameters missing"
    );
    ensure!(
        kind == "upscale" || !text(&p, "prompt").is_empty(),
        "prompt required"
    );
    let id = Uuid::new_v4().to_string();
    if p["model"].is_null() {
        p["model"] = json!(a.cfg.image.model)
    }
    let mut job = p.clone();
    for (k, v) in [("count", 1), ("width", 0), ("height", 0)] {
        if job[k].is_null() {
            job[k] = json!(v)
        }
    }
    job["id"] = json!(id);
    job["type"] = json!(kind);
    job["created_at"] = json!(chrono::Utc::now().to_rfc3339());
    job["status"] = json!("pending");
    job["source_images"] = json!(sources.len());
    job["image_count"] = json!(0);
    a.db.transaction(|db, _| {
        store::put(db, "images", &id, &job)?;
        store::put(
            db,
            "image_requests",
            &id,
            &json!({"id":id,"kind":kind,"params":p,"chat":chat}),
        )?;
        store::put(
            db,
            "sources",
            &id,
            &json!(
                sources
                    .iter()
                    .map(|b| STANDARD.encode(b))
                    .collect::<Vec<_>>()
            ),
        )
    })?;
    a.images_ready.notify_one();
    Ok(json!({"id":id,"status":"pending"}))
}
// One worker per gateway. Requests survive interruptions, including during rendering.
pub async fn worker(a: Shared) {
    loop {
        if let Err(e) = drain(&a).await {
            eprintln!("image queue: {e}");
        }
        tokio::select! {_=a.images_ready.notified()=>{},_=tokio::time::sleep(std::time::Duration::from_secs(30))=>{}}
    }
}
pub(crate) async fn drain(a: &Shared) -> Result<()> {
    for req in a.db.list("image_requests")? {
        let id = text(&req, "id").to_owned();
        let Some(mut job) = a.db.get("images", &id)? else {
            continue;
        };
        let chat = req["chat"] == true;
        let sources = a.db.transaction(|db, _| {
            if store::get(db, "image_requests", &id)?.is_none() {
                return Ok(None);
            }
            job["status"] = json!("generating");
            store::put(db, "images", &id, &job)?;
            store::get(db, "sources", &id)
        })?;
        let Some(sources) = sources else { continue };
        let res = async {
            let bytes = serde_json::from_value::<Vec<String>>(sources)?
                .into_iter()
                .map(|s| STANDARD.decode(s))
                .collect::<Result<Vec<_>, _>>()?;
            render(a, text(&req, "kind"), req["params"].clone(), bytes, &id).await
        }
        .await;
        a.db.transaction(|db, events| {
            if store::get(db, "image_requests", &id)?.is_none() {
                return Ok(());
            }
            let mut links = vec![];
            match res {
                Ok(v) => {
                    let images = &v["images"];
                    let count = images.as_array().unwrap().len();
                    store::put(db, "results", &id, images)?;
                    job["image_count"] = json!(count);
                    job["status"] = json!("done");
                    for k in ["width", "height"] {
                        if v[k].is_number() {
                            job[k] = v[k].clone()
                        }
                    }
                    links = (0..count)
                        .map(|i| format!("/api/image/result/{id}/{i}"))
                        .collect();
                }
                Err(e) => {
                    job["status"] = json!("error");
                    job["error"] = json!(e.to_string());
                }
            }
            store::put(db, "images", &id, &job)?;
            if chat {
                store::Store::insert_message(
                    db,
                    events,
                    "reply",
                    if links.is_empty() {
                        "Image generation failed"
                    } else {
                        ""
                    },
                    json!(links),
                    json!([]),
                )?;
            }
            store::remove(db, "image_requests", &id)
        })?;
    }
    Ok(())
}
async fn render(a: &Shared, kind: &str, p: V, sources: Vec<Vec<u8>>, id: &str) -> Result<V> {
    let mut req = a
        .cfg
        .image
        .request(&a.http, Method::POST, &format!("/{kind}"))?
        .header("Idempotency-Key", id);
    if sources.is_empty() {
        req = req.json(&p)
    } else {
        let mut form = Form::new();
        for (k, x) in p.as_object().unwrap() {
            form = form.text(
                k.clone(),
                x.as_str()
                    .map(str::to_owned)
                    .unwrap_or_else(|| x.to_string()),
            )
        }
        for b in sources {
            form = form.part("images", Part::bytes(b).file_name("source.png"))
        }
        req = req.multipart(form)
    }
    let r: V = req.send().await?.error_for_status()?.json().await?;
    ensure!(
        r["images"]
            .as_array()
            .is_some_and(|a| !a.is_empty() && a.iter().all(V::is_string)),
        "missing images"
    );
    Ok(r)
}
fn image(a: &Shared, kind: &str, id: &str, i: usize) -> Result<Response> {
    let v = a.db.get(kind, id)?.context("not found")?;
    let image = v[i].as_str().context("not found")?;
    let bytes = STANDARD.decode(image.rsplit(',').next().unwrap())?;
    Ok((
        [
            ("content-type", "image/png"),
            ("x-content-type-options", "nosniff"),
        ],
        bytes,
    )
        .into_response())
}
async fn result(State(a): State<Shared>, Path((id, i)): Path<(String, usize)>) -> Api<Response> {
    Ok(image(&a, "results", &id, i)?)
}
async fn source(State(a): State<Shared>, Path((id, i)): Path<(String, usize)>) -> Api<Response> {
    Ok(image(&a, "sources", &id, i)?)
}
fn delete(a: &Shared, id: &str, index: Option<usize>) -> Result<V> {
    a.db.transaction(|db, _| {
        let mut job = store::get(db, "images", id)?.context("not found")?;
        if let Some(i) = index {
            let mut v = store::get(db, "results", id)?.context("not found")?;
            let images = v.as_array_mut().unwrap();
            if i >= images.len() {
                bail!("not found")
            }
            images.remove(i);
            let n = images.len();
            if n > 0 {
                store::put(db, "results", id, &v)?;
                job["image_count"] = json!(n);
                store::put(db, "images", id, &job)?;
                return Ok(json!({"image_count":n}));
            }
        }
        for kind in ["images", "results", "sources", "image_requests"] {
            store::remove(db, kind, id)?;
        }
        Ok(json!({"image_count":0}))
    })
}
async fn delete_job(State(a): State<Shared>, Path(id): Path<String>) -> Api {
    Ok(Json(delete(&a, &id, None)?))
}
async fn delete_result(State(a): State<Shared>, Path((id, i)): Path<(String, usize)>) -> Api {
    Ok(Json(delete(&a, &id, Some(i))?))
}
