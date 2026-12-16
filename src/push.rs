use crate::{Shared, text};
use anyhow::{Result, ensure};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde_json::{Value as V, json};
use std::{collections::HashMap, sync::Mutex, time::Instant};
use web_push::{
    ContentEncoding, IsahcWebPushClient, SubscriptionInfo, VapidSignatureBuilder, WebPushClient,
    WebPushMessageBuilder,
};

#[derive(Default)]
pub struct Push {
    active: Mutex<HashMap<String, Instant>>,
}
impl Push {
    pub fn active(&self, p: &V) {
        let mut a = self.active.lock().unwrap();
        let id = text(p, "client_id");
        if p["active"] == true {
            a.insert(id.into(), Instant::now());
        } else {
            a.remove(id);
        }
    }
    /// Notifies every device; a tap opens `url`.
    pub fn notify(&self, app: &Shared, body: &str, url: &str) {
        if !app.root.join("vapid.pem").is_file() {
            return;
        }
        {
            let mut a = self.active.lock().unwrap();
            a.retain(|_, t| t.elapsed().as_secs() < 90);
            if !a.is_empty() {
                return;
            }
        }
        let app = app.clone();
        let payload=json!({"title":"LocalAgent","body":body.chars().take(500).collect::<String>(),"url":url}).to_string();
        tokio::spawn(async move {
            if let Ok(subs) = app.db.list("push") {
                for sub in subs {
                    if send(&app, sub, &payload).await.is_err() {
                        eprintln!("notification delivery failed");
                    }
                }
            }
        });
    }
}
pub fn public_key(app: &Shared) -> Result<V> {
    let key =
        VapidSignatureBuilder::from_pem_no_sub(std::fs::File::open(app.root.join("vapid.pem"))?)?;
    Ok(json!({"key":URL_SAFE_NO_PAD.encode(key.get_public_key())}))
}
pub fn subscribe(app: &Shared, p: &V) -> Result<V> {
    let sub: SubscriptionInfo = serde_json::from_value(p.clone())?;
    let url = reqwest::Url::parse(&sub.endpoint)?;
    ensure!(
        url.scheme() == "https"
            && url.host_str().is_some_and(|host| matches!(
                host,
                "fcm.googleapis.com" | "updates.push.services.mozilla.com" | "web.push.apple.com"
            ) || host.ends_with(".notify.windows.com")),
        "unsupported push provider"
    );
    app.db.put("push", &sub.endpoint, p)?;
    Ok(json!({}))
}
async fn send(app: &Shared, v: V, payload: &str) -> Result<()> {
    let sub: SubscriptionInfo = serde_json::from_value(v)?;
    let mut sig =
        VapidSignatureBuilder::from_pem(std::fs::File::open(app.root.join("vapid.pem"))?, &sub)?;
    sig.add_claim("sub", "mailto:localagent@localhost");
    let mut msg = WebPushMessageBuilder::new(&sub);
    msg.set_vapid_signature(sig.build()?);
    msg.set_payload(ContentEncoding::Aes128Gcm, payload.as_bytes());
    IsahcWebPushClient::new()?.send(msg.build()?).await?;
    Ok(())
}
