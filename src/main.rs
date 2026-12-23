mod agent;
mod checkin;
mod coding;
mod config;
mod gateway;
mod media;
mod nodes;
mod planning;
mod push;
mod schedule;
mod speech;
mod store;
#[cfg(test)]
mod tests;
mod tools;
mod voice;

use anyhow::Result;
use cap_std::fs::Dir;
use serde_json::Value as V;
use smelt_sdk::Client;
use std::{
    env,
    path::{Path, PathBuf},
    sync::Arc,
};

struct App {
    cfg: config::Config,
    db: store::Store,
    workspace: Dir,
    root: PathBuf,
    http: reqwest::Client,
    client: Client,
    model: smelt_sdk::ModelTarget,
    turns: agent::Sessions,
    images_ready: tokio::sync::Notify,
    push: push::Push,
    nodes: nodes::Registry,
    coding: coding::State,
}
type Shared = Arc<App>;
fn text<'a>(v: &'a V, k: &str) -> &'a str {
    v[k].as_str().unwrap_or_default()
}
impl App {
    fn open(root: &Path) -> Result<Shared> {
        let cfg = config::Config::load(root)?;
        let model = cfg.target()?;
        for dir in ["workspace/memory", "workspace/skills", "uploads"] {
            std::fs::create_dir_all(root.join(dir))?;
        }
        let workspace =
            Dir::open_ambient_dir(root.join("workspace"), cap_std::ambient_authority())?;
        let db = store::Store::open(&root.join("localagent.sqlite"))?;
        let http = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(180))
            .build()?;
        Ok(Arc::new(Self {
            cfg,
            db,
            workspace,
            root: root.into(),
            http,
            model,
            client: Client::new(),
            turns: Default::default(),
            images_ready: Default::default(),
            push: Default::default(),
            nodes: Default::default(),
            coding: Default::default(),
        }))
    }
}
#[tokio::main]
async fn main() -> Result<()> {
    let mut args = env::args().skip(1);
    let cmd = args.next().unwrap_or_else(|| "gateway".into());
    if !matches!(cmd.as_str(), "agent" | "gateway" | "checkin" | "node") {
        println!("localagent [gateway | agent [-m MESSAGE] | checkin | node]");
        return Ok(());
    }
    let root = env::var_os("LOCALAGENT_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(".localagent"));
    if cmd == "node" {
        return nodes::run(&root).await;
    }
    let mut app = App::open(&root)?;
    if cmd == "gateway" {
        let state = Arc::get_mut(&mut app).unwrap();
        state.nodes = nodes::Registry::new(&state.cfg.nodes)?;
    }
    match cmd.as_str() {
        "agent" => {
            use std::io::{BufRead, Write};
            if let Some(flag) = args.next() {
                anyhow::ensure!(flag == "-m", "expected -m MESSAGE");
                let prompt = args
                    .next()
                    .ok_or_else(|| anyhow::anyhow!("missing message"))?;
                println!("{}", agent::cli(&app, prompt).await?);
            } else {
                loop {
                    print!("> ");
                    std::io::stdout().flush()?;
                    let mut line = String::new();
                    if std::io::stdin().lock().read_line(&mut line)? == 0 || line.trim() == "/exit"
                    {
                        break;
                    }
                    if !line.trim().is_empty() {
                        println!("{}", agent::cli(&app, line).await?)
                    }
                }
            }
        }
        "checkin" => checkin::run(&app).await?,
        _ => gateway::serve(app).await?,
    }
    Ok(())
}
