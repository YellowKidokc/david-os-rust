//! layers — the base layer under every call. One change here propagates to
//! every API call (or to the targets it names). Layers inject headers, merge
//! body fields, and rewrite URL placeholders before any dispatch.
use serde_json::Value;
use std::path::PathBuf;

#[derive(serde::Serialize, serde::Deserialize, Clone)]
pub struct Layer {
    pub name: String,
    pub targets: Vec<String>,          // ["all"] or template/action names
    pub headers: serde_json::Map<String, Value>,
    pub body: Value,                   // merged into JSON bodies (objects merge)
    pub vars: serde_json::Map<String, Value>, // {{name}} substitution in url
    pub enabled: bool,
}

pub struct LayerStack {
    pub file: PathBuf,
}

impl LayerStack {
    pub fn new(dir: PathBuf) -> Self {
        std::fs::create_dir_all(&dir).ok();
        let file = dir.join("layers.json");
        if !file.exists() {
            let seed = vec![Layer {
                name: "naming-schema.v1".into(),
                targets: vec!["all".into()],
                headers: serde_json::Map::new(),
                body: Value::Null,
                vars: serde_json::Map::new(),
                enabled: false,
            }];
            std::fs::write(&file, serde_json::to_string_pretty(&seed).unwrap()).ok();
        }
        Self { file }
    }

    pub fn load(&self) -> Vec<Layer> {
        std::fs::read_to_string(&self.file).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }

    pub fn save(&self, layers: &[Layer]) -> Result<(), String> {
        std::fs::write(&self.file, serde_json::to_string_pretty(layers).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
    }

    /// Apply all enabled layers matching target. Returns (url, headers_json, body).
    pub fn apply(&self, target: &str, url: &str, headers: &str, body: &str) -> (String, String, String) {
        let mut url = url.to_string();
        let mut headers_val: Value = serde_json::from_str(headers).unwrap_or_else(|_| serde_json::json!({}));
        let mut body_val: Value = serde_json::from_str(body).unwrap_or(Value::String(body.to_string()));
        for layer in self.load() {
            if !layer.enabled || !(layer.targets.iter().any(|t| t == "all") || layer.targets.iter().any(|t| t == target)) {
                continue;
            }
            for (k, v) in &layer.vars {
                url = url.replace(&format!("{{{{{}}}}}", k), v.as_str().unwrap_or(""));
            }
            if let Some(hm) = headers_val.as_object_mut() {
                for (k, v) in &layer.headers {
                    hm.insert(k.clone(), v.clone());
                }
            }
            if let (Some(bm), Some(lm)) = (body_val.as_object_mut(), layer.body.as_object()) {
                for (k, v) in lm {
                    bm.insert(k.clone(), v.clone());
                }
            }
        }
        (url, headers_val.to_string(), body_val.to_string())
    }
}
