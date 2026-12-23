//! Exercise the standalone node against a session published the way smelt does.
#![cfg(unix)]
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use smelt_control::public_status::StatusPublisher;
use std::{
    fs,
    os::unix::fs::{DirBuilderExt, MetadataExt},
    path::Path,
    time::Duration,
};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    net::{TcpListener, TcpStream, UnixListener},
    process::Command,
    time::timeout,
};
use tokio_tungstenite::{WebSocketStream, accept_async, tungstenite::Message};

const PID: u32 = 7;

/// A session that only answers `last`.
fn session(runtime: &Path) -> StatusPublisher {
    let mut status = StatusPublisher::new_in(runtime, PID).unwrap();
    let report = json!({
        "control":{"headless":true,"approvals":true,"requests":["a:tool:1"]},
        "messages":true, "state":"busy", "focused":false, "running_procs":0, "running_agents":0,
        "activity":{"turn":7,"last_finished_turn":6,"last_finished_at_ms":1,"queued":2,"history_count":15},
        "workspace":{"cwd":"/private","root":"/private","project":"demo"},
        "session":{"id":"live","title":"Demo","created_at_ms":1}
    });
    status
        .publish(serde_json::from_value(report).unwrap())
        .unwrap();
    let uid = fs::metadata(runtime).unwrap().uid();
    let sockets = runtime.join(format!("smelt-live-{uid}"));
    fs::DirBuilder::new().mode(0o700).create(&sockets).unwrap();
    let listener = UnixListener::bind(sockets.join(format!("{PID}.sock"))).unwrap();
    tokio::spawn(async move {
        loop {
            let mut stream = BufReader::new(listener.accept().await.unwrap().0);
            let mut line = String::new();
            stream.read_line(&mut line).await.unwrap();
            let request: Value = serde_json::from_str(&line).unwrap();
            assert_eq!(request["session"], "live");
            assert_eq!(request["operation"]["method"], "last");
            stream.write_all(b"{\"Ok\":\"All good\"}\n").await.unwrap();
        }
    });
    status
}

async fn report(socket: &mut WebSocketStream<TcpStream>) -> Value {
    let frame = socket.next().await.unwrap().unwrap();
    serde_json::from_str(frame.to_text().unwrap()).unwrap()
}

#[tokio::test]
async fn node_reconnects_and_refuses_unknown_requests_and_writes() {
    let root = tempfile::tempdir().unwrap();
    let runtime = tempfile::tempdir().unwrap();
    let _status = session(runtime.path());
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("ws://{}/api/nodes/dev/v1", listener.local_addr().unwrap());
    let config = json!({"url":url, "key_env":"NODE_TEST_KEY"});
    fs::write(root.path().join("node.json"), config.to_string()).unwrap();
    let _node = Command::new(env!("CARGO_BIN_EXE_localagent"))
        .arg("node")
        .env("LOCALAGENT_HOME", root.path())
        .env("XDG_RUNTIME_DIR", runtime.path())
        .env("NODE_TEST_KEY", "local-test-node-key-that-is-long-enough")
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    timeout(Duration::from_secs(8), async {
        for _ in 0..2 {
            let mut socket = accept_async(listener.accept().await.unwrap().0)
                .await
                .unwrap();
            let sessions = report(&mut socket).await;
            let row = &sessions["Live"]["sessions"][0];
            assert_eq!(row["target"], "live");
            assert_eq!(row["project"], "demo");
            assert_eq!(row["turn"], 7);
            assert_eq!(row["pending_permissions"], 1);
            assert!(!sessions.to_string().contains("private"));
            let write =
                json!({"target":"live","request":"req","change":{"action":"send","text":"no"}});
            let last = json!({"target":"live","read":{"action":"last"}});
            let later = json!({"target":"live","request":"req","change":{"action":"later"}});
            let unknown = json!({"Err":"unknown request; update and restart the node"});
            for (call, result) in [
                (json!({"Control":later}), unknown),
                (json!({"Control":write}), json!({"Err":"node is read-only"})),
                (json!({"Read":last}), json!({"Ok":"All good"})),
            ] {
                let request = json!({"id":1,"call":call}).to_string();
                socket.send(Message::text(request)).await.unwrap();
                assert_eq!(
                    report(&mut socket).await,
                    json!({"Reply":{"id":1,"result":result}})
                );
            }
            socket.close(None).await.unwrap();
        }
    })
    .await
    .unwrap();
}
