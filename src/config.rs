use anyhow::{Context, Result};
use serde::Deserialize;
use smelt_sdk::ModelTarget;
use std::{env, net::SocketAddr, path::Path};

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Service {
    pub url: String,
    pub key_env: String,
    pub model: String,
    pub user: String,
}
impl Service {
    pub fn key(&self) -> Result<Option<String>> {
        if self.key_env.is_empty() {
            return Ok(None);
        }
        env::var(&self.key_env)
            .map(Some)
            .context("missing service key")
    }
    pub fn request(
        &self,
        http: &reqwest::Client,
        method: reqwest::Method,
        path: &str,
    ) -> Result<reqwest::RequestBuilder> {
        anyhow::ensure!(!self.url.is_empty(), "service is disabled");
        let req = http.request(
            method,
            format!("{}{}", self.url.trim_end_matches('/'), path),
        );
        Ok(match self.key()? {
            Some(key) => req.bearer_auth(key),
            None => req,
        })
    }
}
#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub listen: SocketAddr,
    pub provider: String,
    pub api_base: String,
    pub key_env: String,
    pub model: String,
    pub max_iterations: usize,
    pub max_tokens: u32,
    pub context_window: Option<u32>,
    pub temperature: f64,
    pub checkin_minutes: u64,
    pub max_daily_messages: usize,
    pub active_hours: [u32; 2],
    pub image: Service,
    pub stt: Service,
    pub tts: Service,
    pub voice: Service,
    pub pdf: Service,
    pub location: Service,
    pub nodes: std::collections::BTreeMap<String, crate::nodes::Access>,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            listen: "127.0.0.1:18791".parse().unwrap(),
            provider: "openai-compatible".into(),
            api_base: "http://127.0.0.1:11434/v1".into(),
            key_env: String::new(),
            model: "llama3.2:latest".into(),
            max_iterations: 20,
            max_tokens: 8192,
            context_window: None,
            temperature: 0.7,
            checkin_minutes: 0,
            max_daily_messages: 3,
            active_hours: [8, 22],
            image: Service::default(),
            stt: Service::default(),
            tts: Service::default(),
            voice: Service::default(),
            pdf: Service::default(),
            location: Service::default(),
            nodes: Default::default(),
        }
    }
}
impl Config {
    pub fn load(root: &Path) -> Result<Self> {
        let path = root.join("config.json");
        let mut c: Self = if path.try_exists()? {
            serde_json::from_slice(&std::fs::read(path)?)?
        } else {
            Self::default()
        };
        if let Ok(v) = env::var("LOCALAGENT_LISTEN") {
            c.listen = v.parse()?;
        }
        if let Ok(v) = env::var("LOCALAGENT_MODEL") {
            c.model = v;
        }
        if let Ok(v) = env::var("LOCALAGENT_API_BASE") {
            c.api_base = v;
        }
        anyhow::ensure!(
            c.max_iterations > 0
                && c.context_window != Some(0)
                && c.active_hours[0] < 24
                && c.active_hours[1] <= 24
                && c.checkin_minutes <= 1440,
            "invalid limits"
        );
        Ok(c)
    }
    pub fn target(&self) -> Result<ModelTarget> {
        let key = if self.key_env.is_empty() {
            String::new()
        } else {
            env::var(&self.key_env).context("missing model key")?
        };
        let mut m = ModelTarget::new(
            self.provider.clone(),
            self.api_base.clone(),
            key,
            self.model.clone(),
        );
        m.config.max_tokens = Some(self.max_tokens);
        m.config.context_window = self.context_window;
        m.config.temperature = Some(self.temperature);
        Ok(m)
    }
}
