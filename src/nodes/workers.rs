//! Start only the configured smelt binary, in a folder directly inside `projects`.
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::{
    process::Command,
    time::{sleep, timeout},
};
use uuid::Uuid;

const RETENTION: u64 = 24 * 60 * 60;

/// Written once the worker runs, so a lost reply can be looked up.
#[derive(Serialize, Deserialize)]
struct Launched {
    project: String,
    target: String,
}

fn issued(id: Uuid) -> Option<u64> {
    if id.get_version_num() != 7 {
        return None;
    }
    id.get_timestamp().map(|ts| ts.to_unix().0)
}

pub(super) struct Workers {
    root: PathBuf,
    executable: PathBuf,
    key_env: String,
    projects: Option<PathBuf>,
}

impl Workers {
    pub fn new(
        root: &Path,
        executable: &Path,
        key_env: &str,
        projects: Option<&Path>,
    ) -> Result<Self> {
        if let Some(folder) = projects {
            ensure!(
                executable.is_absolute(),
                "set an absolute smelt executable to enable launches"
            );
            ensure!(
                folder.is_absolute() && folder.is_dir(),
                "projects must be an absolute path to a folder"
            );
        }
        Ok(Self {
            root: root.join("launches"),
            executable: executable.into(),
            key_env: key_env.into(),
            projects: projects.map(Into::into),
        })
    }
    /// Reads the folder each time, so new projects need no restart.
    pub fn projects(&self) -> Result<Vec<String>> {
        let Some(folder) = &self.projects else {
            return Ok(Vec::new());
        };
        let mut names = Vec::new();
        for entry in fs::read_dir(folder).context("read projects folder")? {
            let entry = entry?;
            if let Ok(name) = entry.file_name().into_string()
                && !name.starts_with('.')
                && entry.path().is_dir()
            {
                names.push(name);
            }
        }
        names.sort();
        Ok(names)
    }
    /// Only a listed name becomes a path, so it cannot leave the folder.
    fn directory(&self, project: &str) -> Result<PathBuf> {
        let listed = self.projects()?.iter().any(|name| name == project);
        let folder = self.projects.as_ref().filter(|_| listed);
        Ok(folder.context("unknown project")?.join(project))
    }
    /// The session a launch started. None if its outcome is unknown.
    pub fn status(&self, project: &str, request: &str) -> Result<Option<String>> {
        let id = Uuid::parse_str(request).context("invalid launch ID")?;
        let path = self.root.join(id.simple().to_string());
        let record = match fs::read(path) {
            // Empty until the worker runs.
            Ok(bytes) => serde_json::from_slice::<Launched>(&bytes).ok(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(e.into()),
        };
        Ok(record.filter(|r| r.project == project).map(|r| r.target))
    }

    // After pruning, the same ID must still be too old to start another worker.
    fn claim(&self, request: &str) -> Result<fs::File> {
        let now = chrono::Utc::now().timestamp() as u64;
        let cutoff = now - RETENTION;
        let id = Uuid::parse_str(request).context("invalid launch ID")?;
        ensure!(
            issued(id).is_some_and(|t| (cutoff..=now + 300).contains(&t)),
            "invalid or expired launch ID"
        );
        fs::create_dir_all(&self.root)?;
        for entry in fs::read_dir(&self.root)? {
            let entry = entry?;
            let name = entry.file_name();
            if name.len() == 32
                && name
                    .to_str()
                    .and_then(|n| Uuid::parse_str(n).ok())
                    .and_then(issued)
                    .is_some_and(|t| t < cutoff)
            {
                let _ = fs::remove_file(entry.path());
            }
        }
        fs::File::create_new(self.root.join(id.simple().to_string()))
            .context("launch already attempted or cannot record launch; list sessions")
    }

    /// Starts a worker and returns its session.
    pub async fn start(&self, project: &str, request: &str) -> Result<String> {
        let path = self.directory(project)?;
        let mut claim = self.claim(request)?;
        let mut cmd = Command::new(&self.executable);
        cmd.args(["--headless", "--control"])
            .env_remove(&self.key_env)
            .current_dir(path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(unix)]
        cmd.process_group(0);
        let mut child = cmd.spawn().context("start smelt worker")?;
        let pid = child.id().context("missing worker PID")?;
        let ready = timeout(Duration::from_secs(20), async {
            loop {
                if let Some(status) = child.try_wait()? {
                    anyhow::bail!("worker exited during startup ({status})")
                }
                if let Some(target) = session_of(pid)? {
                    ensure!(child.try_wait()?.is_none(), "worker exited during startup");
                    return Ok(target);
                }
                sleep(Duration::from_millis(150)).await;
            }
        })
        .await
        .context("worker startup timed out")
        .and_then(|result| result);
        let target = match ready {
            Ok(target) => target,
            Err(error) => {
                let _ = child.kill().await;
                return Err(error);
            }
        };
        // Reap the worker whenever it exits. It does not depend on this connection.
        tokio::spawn(async move {
            let _ = child.wait().await;
        });
        let record = Launched {
            project: project.into(),
            target,
        };
        std::io::Write::write_all(&mut claim, json!(record).to_string().as_bytes())
            .context("worker started but could not record target; list sessions")?;
        Ok(record.target)
    }
}

fn session_of(pid: u32) -> Result<Option<String>> {
    let live = smelt_control::list().map_err(anyhow::Error::msg)?;
    if let Some(worker) = live.incompatible.iter().find(|other| other.pid == pid) {
        anyhow::bail!("worker {worker}");
    }
    let worker = live.sessions.into_iter().find(|status| status.pid == pid);
    Ok(worker.map(|status| status.report.session.id))
}

#[tokio::test]
async fn only_listed_projects_and_fresh_launch_ids_reach_the_executable() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let projects = root.join("projects");
    for name in ["projects/demo", "projects/.hidden", "private"] {
        fs::create_dir_all(root.join(name)).unwrap();
    }
    fs::write(projects.join("notes.txt"), []).unwrap();
    let smelt = root.join("missing-smelt");
    let open = || Workers::new(root, &smelt, "TEST_NODE_KEY", Some(&projects)).unwrap();
    let workers = open();
    let request = Uuid::now_v7().simple().to_string();
    assert_eq!(workers.projects().unwrap(), ["demo"]);
    fs::create_dir(projects.join("new.site")).unwrap();
    assert_eq!(workers.projects().unwrap(), ["demo", "new.site"]);
    for outside in ["../private", ".hidden", "..", ""] {
        assert!(workers.start(outside, &request).await.is_err());
    }
    assert!(workers.start("demo", "../other").await.is_err());
    assert!(!root.join("launches").exists());
    assert!(workers.start("demo", &request).await.is_err());
    let reopened = open();
    let error = reopened.start("demo", &request).await.unwrap_err();
    assert!(error.to_string().contains("already attempted"));
    assert_eq!(reopened.status("demo", &request).unwrap(), None);
    let path = root.join("launches").join(&request);
    fs::write(path, r#"{"project":"demo","target":"live"}"#).unwrap();
    assert_eq!(reopened.status("other", &request).unwrap(), None);
    assert_eq!(
        reopened.status("demo", &request).unwrap(),
        Some("live".into())
    );
    let expired = "00000000000070008000000000000000";
    let old = root.join("launches").join(expired);
    fs::write(&old, []).unwrap();
    reopened
        .claim(&Uuid::now_v7().simple().to_string())
        .unwrap();
    assert!(!old.exists());
    assert!(reopened.claim(expired).is_err());
}
