//! The whole path against a real smelt: gateway, node, worker and approvals.
//! Only the model is fake. Run it after changing the pinned smelt revision:
//! `SMELT_BIN=/path/to/smelt cargo test --test smelt -- --ignored`
#![cfg(unix)]
use axum::{Json, Router, routing::post};
use futures_util::StreamExt;
use serde_json::{Value, json};
use smelt_control::public_status::{PublicState, PublicStatus};
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    time::Duration,
};
use tokio::{
    net::TcpListener,
    process::Command,
    time::{sleep, timeout},
};

/// Calls the tool a prompt spells out as `CALL name {arguments}`, then repeats
/// what the tool returned.
async fn model(Json(request): Json<Value>) -> ([(&'static str, &'static str); 1], String) {
    let messages = request["messages"].as_array().unwrap();
    let prompt: String = messages
        .iter()
        .rev()
        .take_while(|m| m["role"] == "user")
        .map(|m| m["content"].to_string())
        .collect();
    let last = messages.last().unwrap();
    let delta = if let Some((_, call)) = prompt.split_once("CALL ") {
        let call: String = serde_json::from_str(&format!("\"{}", &call[..=end(call)])).unwrap();
        let (name, arguments) = call.split_once(' ').unwrap();
        let mut arguments = serde_json::Deserializer::from_str(arguments).into_iter::<Value>();
        let arguments = arguments.next().unwrap().unwrap().to_string();
        json!({"tool_calls":[{"index":0,"id":uuid::Uuid::new_v4().to_string(),"type":"function",
            "function":{"name":name,"arguments":arguments}}]})
    } else if last["role"] == "tool" {
        json!({"content":format!("Tool said {}", last["content"])})
    } else {
        json!({"content":"Heard you."})
    };
    let reason = if delta.get("tool_calls").is_some() {
        "tool_calls"
    } else {
        "stop"
    };
    let chunk = json!({"id":"test","object":"chat.completion.chunk","model":"m",
        "choices":[{"index":0,"delta":delta,"finish_reason":reason}]});
    let body = format!("data: {chunk}\n\ndata: [DONE]\n\n");
    ([("content-type", "text/event-stream")], body)
}

/// The closing quote of a JSON string that is already open.
fn end(json: &str) -> usize {
    let mut escaped = false;
    json.bytes()
        .position(|b| {
            let close = b == b'"' && !escaped;
            escaped = b == b'\\' && !escaped;
            close
        })
        .unwrap()
}

struct Home(PathBuf);
impl Home {
    fn command(&self, program: impl AsRef<Path>) -> Command {
        let mut command = Command::new(program.as_ref());
        command
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap())
            .env("HOME", &self.0)
            .env("XDG_RUNTIME_DIR", self.0.join("runtime"))
            .env("XDG_CONFIG_HOME", self.0.join("config"))
            .env("NODE_TEST_KEY", "local-test-node-key-that-is-long-enough")
            .env("MODEL_KEY", "test")
            .kill_on_drop(true);
        command
    }
    fn localagent(&self, role: &str, config: &str, value: Value) -> tokio::process::Child {
        let root = self.0.join(role);
        fs::create_dir(&root).unwrap();
        fs::write(root.join(config), value.to_string()).unwrap();
        self.command(env!("CARGO_BIN_EXE_localagent"))
            .arg(role)
            .env("LOCALAGENT_HOME", &root)
            .spawn()
            .unwrap()
    }
    fn workers(&self) -> Vec<PublicStatus> {
        let Ok(files) = fs::read_dir(self.0.join("runtime/smelt/status")) else {
            return vec![];
        };
        files
            .filter_map(|file| fs::read(file.ok()?.path()).ok())
            .filter_map(|status| serde_json::from_slice(&status).ok())
            .collect()
    }
}
// Workers outlive the node on purpose, but not the test.
impl Drop for Home {
    fn drop(&mut self) {
        for worker in self.workers() {
            let _ = std::process::Command::new("kill")
                .arg(worker.pid.to_string())
                .status();
        }
    }
}

struct Chat {
    http: reqwest::Client,
    url: String,
    events: futures_util::stream::BoxStream<'static, Value>,
}
impl Chat {
    async fn open(url: String) -> Self {
        let http = reqwest::Client::new();
        let response = loop {
            if let Ok(response) = http.get(format!("{url}/events")).send().await {
                break response;
            }
            sleep(Duration::from_millis(50)).await;
        };
        let mut buffer = Vec::new();
        let events = response
            .bytes_stream()
            .flat_map(move |bytes| {
                buffer.extend_from_slice(&bytes.unwrap());
                let mut events = vec![];
                while let Some(at) = buffer.iter().position(|b| *b == b'\n') {
                    let line: Vec<u8> = buffer.drain(..=at).collect();
                    if let Some(data) = line.strip_prefix(b"data: ") {
                        events.push(serde_json::from_slice(data).unwrap());
                    }
                }
                futures_util::stream::iter(events)
            })
            .boxed();
        Self { http, url, events }
    }
    async fn call(&self, tool: &str, arguments: Value) {
        let body = json!({"content":format!("CALL {tool} {arguments}")});
        let sent = self.http.post(format!("{}/messages", self.url)).json(&body);
        sent.send().await.unwrap().error_for_status().unwrap();
    }
    async fn message(&mut self, containing: &str) -> String {
        loop {
            let event = self.events.next().await.unwrap();
            if let Some(content) = event["content"].as_str()
                && event["role"] != "user"
                && content.contains(containing)
            {
                return content.into();
            }
        }
    }
    async fn allow(&mut self, containing: &str) {
        let id = loop {
            let event = self.events.next().await.unwrap();
            let card = &event["pending"][0];
            if card["content"]
                .as_str()
                .is_some_and(|c| c.contains(containing))
            {
                break card["id"].as_str().unwrap().to_owned();
            }
        };
        let url = format!("{}/coding/{id}/decision", self.url);
        let decision = self.http.post(url).json(&json!({"allow":true}));
        decision.send().await.unwrap().error_for_status().unwrap();
    }
}

#[tokio::test]
#[ignore = "needs a real smelt in SMELT_BIN"]
async fn chat_starts_approves_follows_and_closes_a_session() {
    let smelt = std::env::var("SMELT_BIN").expect("SMELT_BIN is an absolute path");
    let root = tempfile::tempdir().unwrap();
    let home = Home(root.path().canonicalize().unwrap());
    let demo = home.0.join("projects/demo");
    for directory in ["runtime", "config/smelt", "projects/demo"] {
        fs::create_dir_all(home.0.join(directory)).unwrap();
    }
    let private = fs::Permissions::from_mode(0o700);
    fs::set_permissions(home.0.join("runtime"), private).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let models = format!("http://{}/v1", listener.local_addr().unwrap());
    let router = Router::new().route("/v1/chat/completions", post(model));
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let seed = "2a".repeat(32);
    fs::write(home.0.join("seed"), &seed).unwrap();
    let init = format!(
        "smelt.settings.autoupgrade = 'off'\n\
         smelt.settings.control_approver = '{}'\n\
         smelt.provider.register('test', {{ type = 'openai-compatible', api_base = '{models}', \
         api_key_env = 'MODEL_KEY', models = {{ 'm' }} }})\n",
        smelt_control::public_key(&seed).unwrap()
    );
    fs::write(home.0.join("config/smelt/init.lua"), init).unwrap();

    let free = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = free.local_addr().unwrap();
    drop(free);
    let node = json!({"key_env":"NODE_TEST_KEY", "allow_control":true, "approval_key_file":home.0.join("seed")});
    let config = json!({"listen":address, "api_base":models, "model":"m", "nodes":{"dev":node}});
    let _gateway = home.localagent("gateway", "config.json", config);
    let url = format!("ws://{address}/api/nodes/dev/v1");
    let config = json!({"url":url, "key_env":"NODE_TEST_KEY", "allow_control":true, "smelt":smelt, "projects":home.0.join("projects")});
    let mut chat = Chat::open(format!("http://{address}/api")).await;
    let _node = home.localagent("node", "node.json", config);

    timeout(Duration::from_secs(30), async {
        loop {
            chat.call("coding_sessions", json!({"action":"projects"}))
                .await;
            if chat.message("Tool said").await.contains("demo") {
                break;
            }
        }
        let text = r#"CALL bash {"command":"echo made-by-smelt | tee out.txt","access":"write"}"#;
        let start = json!({"node":"dev","project":"Demo","text":text});
        chat.call("coding_control", json!({"start":start})).await;
        chat.allow("Start headless smelt").await;
        chat.allow("Tool: bash").await;
        let notice = chat.message("Coding task finished").await;
        assert!(notice.contains("made-by-smelt"), "{notice}");
        assert_eq!(
            fs::read_to_string(demo.join("out.txt")).unwrap(),
            "made-by-smelt\n"
        );

        // An idle session enters its state again only when it restarts.
        let idle = || {
            home.workers()
                .pop()
                .filter(|w| w.report.state != PublicState::Busy)
        };
        let before = until(idle).await;
        let session = &before.report.session.id;
        // smelt refuses while it still saves the last turn.
        let mut restart = home.command(&smelt);
        restart.args(["session", "restart", session]);
        while !restart.status().await.unwrap().success() {
            sleep(Duration::from_millis(50)).await;
        }
        let after = until(|| idle().filter(|w| w.state_since_ms != before.state_since_ms)).await;
        assert_eq!(after.report.session.id, *session);
        let send =
            json!({"session":1,"change":{"action":"send","text":"Still there?"},"wait":true});
        chat.call("coding_control", send).await;
        chat.allow("Still there?").await;
        let reply = chat.message("Tool said").await;
        assert!(reply.contains("Heard you."), "{reply}");

        let worker = home.workers().pop().unwrap().pid;
        loop {
            // smelt refuses while it still saves the last turn.
            let close = json!({"session":1,"change":{"action":"close"}});
            chat.call("coding_control", close).await;
            chat.allow("Close session").await;
            if chat.message("Tool said").await.contains("accepted") {
                break;
            }
        }
        until(|| (!Path::new(&format!("/proc/{worker}")).exists()).then_some(())).await;
        loop {
            chat.call("coding_sessions", json!({"action":"list"})).await;
            if chat.message("Tool said").await.contains(r#"\"total\":0"#) {
                break;
            }
        }
    })
    .await
    .unwrap();
}

async fn until<T>(check: impl Fn() -> Option<T>) -> T {
    loop {
        if let Some(found) = check() {
            return found;
        }
        sleep(Duration::from_millis(20)).await;
    }
}
