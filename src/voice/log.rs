//! A timeline of each call, without audio, to find out why one went wrong.
use anyhow::Result;
use serde_json::{Value as V, json};
use std::{
    fs::{self, File},
    io::Write,
    path::Path,
    time::Instant,
};

const KEEP: usize = 50;

pub struct Log {
    file: Option<File>,
    start: Instant,
}

impl Log {
    /// A call goes on without its log when the file cannot be created.
    pub fn open(root: &Path) -> Self {
        let file = create(&root.join("calls"))
            .inspect_err(|e| eprintln!("voice log: {e}"))
            .ok();
        Self {
            file,
            start: Instant::now(),
        }
    }

    pub fn write(&mut self, from: &str, event: &V) {
        let Some(file) = &mut self.file else { return };
        let line = json!({"ms":self.start.elapsed().as_millis() as u64,"from":from,"event":event});
        if let Err(e) = writeln!(file, "{line}") {
            eprintln!("voice log: {e}");
            self.file = None;
        }
    }
}

fn create(dir: &Path) -> Result<File> {
    fs::create_dir_all(dir)?;
    let mut old: Vec<_> = fs::read_dir(dir)?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "jsonl"))
        .collect();
    // Names are timestamps, so they sort by age.
    old.sort();
    for path in old.iter().take((old.len() + 1).saturating_sub(KEEP)) {
        fs::remove_file(path)?;
    }
    let name = chrono::Utc::now().format("%Y%m%dT%H%M%S%.3fZ.jsonl");
    Ok(File::create(dir.join(name.to_string()))?)
}
