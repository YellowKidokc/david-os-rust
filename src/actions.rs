//! actions — intake and run the Python / batch scripts already on disk.
//! An action is a registered script; running it captures stdout/stderr/exit
//! as JSON with a receipt. Nothing is ever deleted; scripts keep their homes.
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Serialize, Deserialize, Clone)]
pub struct Action {
    pub name: String,
    pub kind: String,           // "python" | "bat"
    pub path: String,
    pub origin: String,         // where it was intake'd from
}

#[derive(Serialize)]
pub struct RunOutcome {
    pub action: String,
    pub exit_code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
    pub args: Vec<String>,
}

pub struct Registry {
    pub file: PathBuf,
}

impl Registry {
    pub fn new(dir: PathBuf) -> Self {
        std::fs::create_dir_all(&dir).ok();
        Self { file: dir.join("actions.json") }
    }

    pub fn load(&self) -> Vec<Action> {
        std::fs::read_to_string(&self.file)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    fn save(&self, actions: &[Action]) -> Result<(), String> {
        std::fs::write(&self.file, serde_json::to_string_pretty(actions).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())
    }

    /// Intake every *.py / *.bat under a folder (GitHub repos included) as actions.
    pub fn intake(&self, folder: &str) -> Result<usize, String> {
        let root = Path::new(folder);
        if !root.is_dir() {
            return Err(format!("not a folder: {folder}"));
        }
        let mut actions = self.load();
        let mut added = 0usize;
        for entry in walk(root, 4) {
            let ext = entry.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
            let kind = match ext.as_str() {
                "py" => "python",
                "bat" | "cmd" => "bat",
                _ => continue,
            };
            let name = entry.file_stem().and_then(|s| s.to_str()).unwrap_or("action").to_string();
            if actions.iter().any(|a| a.path == entry.to_string_lossy().as_ref()) {
                continue;
            }
            actions.push(Action { name, kind: kind.to_string(), path: entry.to_string_lossy().into_owned(), origin: folder.to_string() });
            added += 1;
        }
        actions.sort_by(|a, b| a.name.cmp(&b.name));
        self.save(&actions)?;
        Ok(added)
    }

    pub fn run(&self, name: &str, args: Vec<String>, receipts: &crate::receipts::Receipts) -> Result<RunOutcome, String> {
        let actions = self.load();
        let action = actions.iter().find(|a| a.name == name).ok_or_else(|| format!("no action named {name}"))?;
        let path = Path::new(&action.path);
        if !path.is_file() {
            return Err(format!("script missing: {}", action.path));
        }
        let mut cmd = if action.kind == "python" {
            let mut c = Command::new("python");
            c.arg("-B").arg(path);
            c
        } else {
            let mut c = Command::new("cmd");
            c.arg("/c").arg(path);
            c
        };
        let started = std::time::Instant::now();
        let out = cmd.args(&args).output().map_err(|e| format!("spawn failed: {e}"))?;
        let outcome = RunOutcome {
            action: name.to_string(),
            exit_code: out.status.code(),
            stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
            args,
        };
        receipts.write("run-action", serde_json::json!({
            "name": name, "kind": action.kind, "path": action.path,
            "exit_code": outcome.exit_code, "seconds": started.elapsed().as_secs_f64(),
            "stdout_head": outcome.stdout.chars().take(400).collect::<String>(),
        }));
        Ok(outcome)
    }
}

fn walk(root: &Path, depth: usize) -> Vec<PathBuf> {
    let mut out = vec![];
    if depth == 0 {
        return out;
    }
    if let Ok(entries) = std::fs::read_dir(root) {
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                let skip = [".git", "node_modules", "target", "__pycache__", ".venv", "dist"];
                if skip.iter().any(|s| p.ends_with(s)) {
                    continue;
                }
                out.extend(walk(&p, depth - 1));
            } else {
                out.push(p);
            }
        }
    }
    out
}
