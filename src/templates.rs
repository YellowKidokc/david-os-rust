//! templates — named call shapes. Edit the template; the next rendered call
//! changes. Every render lands in outbox/ as the finished call, and the
//! backside/ keeps the raw exchange per call id.
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone)]
pub struct CallTemplate {
    pub name: String,
    pub method: String,
    pub url: String,
    pub headers: String,   // JSON text
    pub body: String,      // JSON or text
    pub notes: String,
}

#[derive(Serialize)]
pub struct RenderedCall {
    pub template: String,
    pub method: String,
    pub url: String,
    pub headers: String,
    pub body: String,
    pub call_id: String,
}

pub struct Templates {
    pub file: PathBuf,
    pub outbox: PathBuf,
    pub backside: PathBuf,
}

impl Templates {
    pub fn new(dir: PathBuf) -> Self {
        let outbox = dir.join("outbox");
        let backside = dir.join("backside");
        std::fs::create_dir_all(&outbox).ok();
        std::fs::create_dir_all(&backside).ok();
        let file = dir.join("templates.json");
        if !file.exists() {
            let seed = vec![
                CallTemplate {
                    name: "page-engine.health".into(),
                    method: "GET".into(),
                    url: "http://127.0.0.1:8971/api/health".into(),
                    headers: "{}".into(),
                    body: String::new(),
                    notes: "Page Engine liveness".into(),
                },
                CallTemplate {
                    name: "ollama.chat".into(),
                    method: "POST".into(),
                    url: "http://localhost:11434/api/generate".into(),
                    headers: "{\"Content-Type\":\"application/json\"}".into(),
                    body: "{\"model\":\"{{model}}\",\"prompt\":\"{{prompt}}\",\"stream\":false}".into(),
                    notes: "local LLM via Ollama — set the model var in a layer or override".into(),
                },
            ];
            std::fs::write(&file, serde_json::to_string_pretty(&seed).unwrap()).ok();
        }
        Self { file, outbox, backside }
    }

    pub fn load(&self) -> Vec<CallTemplate> {
        std::fs::read_to_string(&self.file).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }

    pub fn save(&self, list: &[CallTemplate]) -> Result<(), String> {
        std::fs::write(&self.file, serde_json::to_string_pretty(list).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
    }

    pub fn render(&self, name: &str, overrides: &str) -> Result<RenderedCall, String> {
        let list = self.load();
        let t = list.iter().find(|t| t.name == name).ok_or_else(|| format!("no template {name}"))?;
        let mut r = RenderedCall {
            template: name.to_string(),
            method: t.method.clone(),
            url: t.url.clone(),
            headers: t.headers.clone(),
            body: t.body.clone(),
            call_id: format!("call-{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0)),
        };
        if !overrides.trim().is_empty() {
            let o: serde_json::Value = serde_json::from_str(overrides).map_err(|e| format!("overrides JSON: {e}"))?;
            if let Some(m) = o.get("method").and_then(|v| v.as_str()) { r.method = m.to_string(); }
            if let Some(u) = o.get("url").and_then(|v| v.as_str()) { r.url = u.to_string(); }
            if let Some(h) = o.get("headers").and_then(|v| v.as_str()) { r.headers = h.to_string(); }
            if let Some(b) = o.get("body").and_then(|v| v.as_str()) { r.body = b.to_string(); }
            // {{var}} substitution from overrides
            let mut s = serde_json::to_string(&r.body).unwrap_or_default();
            if let Some(obj) = o.as_object() {
                for (k, v) in obj {
                    let val = v.as_str().map(|x| x.to_string()).unwrap_or_else(|| v.to_string());
                    r.url = r.url.replace(&format!("{{{{{}}}}}", k), &val);
                    s = s.replace(&format!("{{{{{}}}}}", k), &val.replace('"', "\\\""));
                }
            }
            if s.starts_with('"') && s.ends_with('"') { s = s[1..s.len()-1].to_string(); }
            r.body = s;
        }
        let preview = serde_json::json!({"template": r.template, "call_id": r.call_id, "method": r.method, "url": r.url, "headers": r.headers, "body": r.body});
        std::fs::write(self.outbox.join(format!("{}.json", r.call_id)), serde_json::to_string_pretty(&preview).unwrap()).ok();
        Ok(r)
    }

    pub fn backside_write(&self, call_id: &str, exchange: &serde_json::Value) {
        std::fs::write(self.backside.join(format!("{call_id}.json")), serde_json::to_string_pretty(exchange).unwrap_or_default()).ok();
    }
}

