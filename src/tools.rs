use crate::{Shared, media, schedule, text};
use anyhow::{Context, Result, ensure};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value as V, json};
use smelt_sdk::{CombinedTools, Tool};
use std::{io::Write, path::Path, sync::Arc};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct FilePath {
    path: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct WriteFile {
    path: String,
    content: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct EditFile {
    path: String,
    old: String,
    new: String,
}

// Cached agents belong to App. Their handlers must not keep it alive.
fn local<A, R>(
    app: &Shared,
    name: &str,
    description: &str,
    handler: impl Fn(&Shared, A) -> Result<R> + Send + Sync + 'static,
) -> Result<Tool>
where
    A: DeserializeOwned + JsonSchema,
    R: Serialize + Send + 'static,
{
    let app = Arc::downgrade(app);
    Ok(Tool::sync(name, description, move |args, _| {
        handler(&app.upgrade().context("application closed")?, args)
    })?)
}

pub fn files(app: &Shared, destination: Option<String>) -> Result<CombinedTools> {
    let mut tools = CombinedTools::new().with(local(
        app,
        "read_file",
        "Read a workspace text file.",
        |app, p: FilePath| Ok(app.workspace.read_to_string(p.path)?),
    )?);
    for (name, description, append) in [
        ("write_file", "Replace a workspace file.", false),
        ("append_file", "Append to a workspace file.", true),
    ] {
        let destination = destination.clone();
        tools = tools.with(local(app, name, description, move |app, file| {
            write_file(app, file, append, destination.as_deref())
        })?);
    }
    Ok(tools)
}

fn write_file(
    app: &Shared,
    file: WriteFile,
    append: bool,
    destination: Option<&str>,
) -> Result<&'static str> {
    let path = Path::new(&file.path);
    if let Some(destination) = destination {
        ensure!(
            path == Path::new(destination),
            "only daily notes are writable"
        );
    }
    if let Some(parent) = path.parent().filter(|x| !x.as_os_str().is_empty()) {
        app.workspace.create_dir_all(parent)?;
    }
    let mut opts = cap_std::fs::OpenOptions::new();
    opts.create(true)
        .write(true)
        .append(append)
        .truncate(!append);
    app.workspace
        .open_with(path, &opts)?
        .write_all(file.content.as_bytes())?;
    Ok("Saved")
}

fn edit_file(app: &Shared, file: EditFile) -> Result<&'static str> {
    let s = app.workspace.read_to_string(&file.path)?;
    ensure!(
        !file.old.is_empty() && s.matches(&file.old).count() == 1,
        "need one exact match"
    );
    app.workspace
        .write(file.path, s.replacen(&file.old, &file.new, 1))?;
    Ok("Saved")
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Empty {}
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Stock {
    symbol: String,
}
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Upload {
    name: String,
}
#[derive(Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Image {
    prompt: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    model: Option<String>,
}
pub fn assistant(app: &Shared) -> Result<CombinedTools> {
    let mut tools = files(app, None)?
        .with(local(app, "list_dir", "List workspace directory.", |app, p: FilePath| {
            app.workspace.read_dir(p.path)?
                .map(|e| Ok(e?.file_name().to_string_lossy().into_owned()))
                .collect::<Result<Vec<_>>>()
        })?)
        .with(local(app, "edit_file", "Replace a single exact match.", edit_file)?)
        .with(local(app, "cron", "Schedule a future event with a 5-field cron expression or a single local ISO datetime (at).", schedule::cron)?);
    tools = tools.with(crate::planning::tools(app)?).with(remote(
        app,
        "stock",
        "Current Yahoo Finance quote. Use EURUSD=X for currency rates.",
        stock,
    )?);
    for name in ["tech_news", "ai_papers"] {
        tools = tools.with(remote(
            app,
            name,
            "Get current stories and links.",
            move |app, _: Empty| async move { stories(&app, name).await },
        )?);
    }
    if !app.nodes.is_empty() {
        tools = tools.with(crate::coding::tools(app)?);
    }
    if !app.cfg.location.url.is_empty() {
        tools = tools.with(remote(
            app,
            "get_user_location",
            "Retrieve the configured Home Assistant entity state.",
            |app, _: Empty| async move { location(&app).await },
        )?);
    }
    if !app.cfg.image.url.is_empty() {
        tools = tools.with(remote(
            app,
            "generate_image",
            "Generate and deliver an image in the chat.",
            |app, image: Image| async move { media::generate(&app, json!(image)).await },
        )?);
    }
    for (name, svc) in [
        ("pdf_to_text", &app.cfg.pdf),
        ("transcribe_audio", &app.cfg.stt),
    ] {
        if !svc.url.is_empty() {
            tools =
                tools.with(remote(
                    app,
                    name,
                    "Extract text from an upload by name.",
                    move |app, upload: Upload| async move {
                        media::extract(&app, name, &upload.name).await
                    },
                )?);
        }
    }
    Ok(tools)
}

pub(crate) fn remote<A, F>(
    app: &Shared,
    name: &str,
    description: &str,
    handler: impl Fn(Shared, A) -> F + Send + Sync + 'static,
) -> Result<Tool>
where
    A: DeserializeOwned + JsonSchema,
    F: Future<Output = Result<V>> + Send + 'static,
{
    let app = Arc::downgrade(app);
    Ok(Tool::new(name, description, move |args, _| {
        let request = app.upgrade().map(|app| handler(app, args));
        async move { request.context("application closed")?.await }
    })?)
}

async fn stock(app: Shared, Stock { symbol: sym }: Stock) -> Result<V> {
    ensure!(
        !sym.is_empty()
            && sym
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "=.-^".contains(c)),
        "invalid symbol"
    );
    let q: V = app
        .http
        .get(format!(
            "https://query1.finance.yahoo.com/v8/finance/chart/{sym}"
        ))
        .header("User-Agent", "Mozilla/5.0")
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    Ok(q["chart"]["result"][0]["meta"].clone())
}

pub async fn location(app: &Shared) -> Result<V> {
    let svc = &app.cfg.location;
    Ok(svc
        .request(
            &app.http,
            reqwest::Method::GET,
            &format!("/api/states/{}", svc.user),
        )?
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?)
}
pub async fn stories(app: &Shared, name: &str) -> Result<V> {
    let papers = name == "ai_papers";
    let url = if papers {
        "https://huggingface.co/api/daily_papers"
    } else {
        "https://hn.algolia.com/api/v1/search?tags=front_page"
    };
    let data: V = app
        .http
        .get(url)
        .timeout(std::time::Duration::from_secs(8))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let rows = if papers { &data } else { &data["hits"] };
    Ok(V::Array(rows.as_array().context("expected stories")?.iter().take(10).map(|r|if papers{json!({"title":r["title"],"url":format!("https://huggingface.co/papers/{}",text(&r["paper"],"id"))})}else{json!({"title":r["title"],"url":r["url"]})}).collect()))
}
