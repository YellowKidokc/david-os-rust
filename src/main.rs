//! David-OS Rust — the API-call engine, script intake, and GUI shell.
//!
//! DESIGN RULE (David, 2026-12-17): any AI must be able to crawl in and change
//! behavior through DATA FILES ONLY — never a recompile, never a reinstall.
//! All behavior lives in JSON under the data dir; the binary re-reads them on
//! every use. MANIFEST.md is written at startup as the owner's manual.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod actions;
mod api;
mod layers;
mod pools;
mod receipts;
mod templates;

use std::path::PathBuf;
use std::sync::Mutex;

struct State {
    receipts: receipts::Receipts,
    registry: actions::Registry,
    layers: layers::LayerStack,
    templates: templates::Templates,
    rotator: pools::Rotator,
    data_dir: std::path::PathBuf,
}

#[tauri::command]
fn api_call(method: String, url: String, headers: String, body: String, timeout_s: u64, state: tauri::State<'_, Mutex<State>>) -> Result<serde_json::Value, String> {
    let st = state.lock().map_err(|e| e.to_string())?;
    // base layer under every call: one change there propagates to all calls (or its targets)
    let (url, headers, body) = st.layers.apply("all", &url, &headers, &body);
    let started = std::time::Instant::now();
    let result = api::call(&method, &url, &headers, &body, timeout_s);
    match result {
        Ok(r) => {
            st.receipts.write("api-call", serde_json::json!({
                "method": method, "url": url, "status": r.status,
                "seconds": started.elapsed().as_secs_f64(),
                "body_head": r.body.to_string().chars().take(300).collect::<String>(),
            }));
            Ok(serde_json::json!({"ok": true, "status": r.status, "body": r.body}))
        }
        Err(e) => {
            st.receipts.write("api-call-failed", serde_json::json!({"method": method, "url": url, "error": e}));
            Ok(serde_json::json!({"ok": false, "error": e}))
        }
    }
}

#[tauri::command]
fn intake_folder(folder: String, state: tauri::State<'_, Mutex<State>>) -> Result<serde_json::Value, String> {
    let st = state.lock().map_err(|e| e.to_string())?;
    let added = st.registry.intake(&folder)?;
    st.receipts.write("intake", serde_json::json!({"folder": folder, "added": added}));
    Ok(serde_json::json!({"added": added, "total": st.registry.load().len()}))
}

#[tauri::command]
fn list_actions(state: tauri::State<'_, Mutex<State>>) -> Result<serde_json::Value, String> {
    let st = state.lock().map_err(|e| e.to_string())?;
    Ok(serde_json::json!(st.registry.load()))
}

#[tauri::command]
fn run_action(name: String, args: Vec<String>, state: tauri::State<'_, Mutex<State>>) -> Result<serde_json::Value, String> {
    let st = state.lock().map_err(|e| e.to_string())?;
    let outcome = st.registry.run(&name, args, &st.receipts)?;
    Ok(serde_json::to_value(&outcome).map_err(|e| e.to_string())?)
}

#[tauri::command]
fn list_receipts(n: usize, state: tauri::State<'_, Mutex<State>>) -> Result<serde_json::Value, String> {
    let st = state.lock().map_err(|e| e.to_string())?;
    Ok(serde_json::json!(st.receipts.tail(n)))
}

// ---- config surface (the AI-editable layer — hot-reloaded from disk per use) ----

#[tauri::command]
fn get_layers(state: tauri::State<'_, Mutex<State>>) -> Result<serde_json::Value, String> {
    let st = state.lock().map_err(|e| e.to_string())?;
    Ok(serde_json::json!(st.layers.load()))
}

#[tauri::command]
fn set_layers(layers_json: String, state: tauri::State<'_, Mutex<State>>) -> Result<serde_json::Value, String> {
    let list: Vec<layers::Layer> = serde_json::from_str(&layers_json).map_err(|e| format!("layers JSON: {e}"))?;
    let st = state.lock().map_err(|e| e.to_string())?;
    st.layers.save(&list)?;
    st.receipts.write("set-layers", serde_json::json!({"count": list.len()}));
    Ok(serde_json::json!({"ok": true, "count": list.len()}))
}

#[tauri::command]
fn list_templates(state: tauri::State<'_, Mutex<State>>) -> Result<serde_json::Value, String> {
    let st = state.lock().map_err(|e| e.to_string())?;
    Ok(serde_json::json!(st.templates.load()))
}

#[tauri::command]
fn save_template(template: String, state: tauri::State<'_, Mutex<State>>) -> Result<serde_json::Value, String> {
    let t: templates::CallTemplate = serde_json::from_str(&template).map_err(|e| format!("template JSON: {e}"))?;
    let st = state.lock().map_err(|e| e.to_string())?;
    let mut list = st.templates.load();
    list.retain(|x| x.name != t.name);
    list.push(t.clone());
    st.templates.save(&list)?;
    st.receipts.write("save-template", serde_json::json!({"name": t.name}));
    Ok(serde_json::json!({"ok": true}))
}

#[tauri::command]
fn render_template(name: String, overrides: String, state: tauri::State<'_, Mutex<State>>) -> Result<serde_json::Value, String> {
    let st = state.lock().map_err(|e| e.to_string())?;
    let r = st.templates.render(&name, &overrides)?;
    st.receipts.write("render-template", serde_json::json!({"name": name, "call_id": r.call_id}));
    Ok(serde_json::to_value(&r).map_err(|e| e.to_string())?)
}

#[tauri::command]
fn run_template(name: String, overrides: String, timeout_s: u64, state: tauri::State<'_, Mutex<State>>) -> Result<serde_json::Value, String> {
    let (r, layers_snapshot) = {
        let st = state.lock().map_err(|e| e.to_string())?;
        let r = st.templates.render(&name, &overrides)?;
        (r, st.layers.file.clone())
    };
    let stack = layers::LayerStack { file: layers_snapshot };
    let (url, headers, body) = stack.apply(&name, &r.url, &r.headers, &r.body);
    let started = std::time::Instant::now();
    let result = api::call(&r.method, &url, &headers, &body, timeout_s);
    let response = match result {
        Ok(resp) => serde_json::json!({"ok": true, "status": resp.status, "body": resp.body}),
        Err(e) => serde_json::json!({"ok": false, "error": e}),
    };
    let st = state.lock().map_err(|e| e.to_string())?;
    let exchange = serde_json::json!({
        "call_id": r.call_id, "template": name, "method": r.method, "url": url,
        "headers": headers, "body": body, "response": response,
        "seconds": started.elapsed().as_secs_f64(),
    });
    st.templates.backside_write(&r.call_id, &exchange);
    st.receipts.write("run-template", serde_json::json!({"name": name, "call_id": r.call_id, "seconds": started.elapsed().as_secs_f64()}));
    Ok(response)
}

#[tauri::command]
fn list_pools(state: tauri::State<'_, Mutex<State>>) -> Result<serde_json::Value, String> {
    let st = state.lock().map_err(|e| e.to_string())?;
    let (methods, warning) = st.rotator.load();
    Ok(serde_json::json!({
        "always_on": st.rotator.inversion(),
        "source": st.rotator.source.display().to_string(),
        "warning": warning,
        "methods": methods,
    }))
}

#[tauri::command]
fn draw_methods(seed: u64, n: usize, state: tauri::State<'_, Mutex<State>>) -> Result<serde_json::Value, String> {
    let st = state.lock().map_err(|e| e.to_string())?;
    let (chosen, warning) = st.rotator.draw(seed, n);
    st.receipts.write("draw-methods", serde_json::json!({"seed": seed, "n": n, "drawn": chosen.iter().map(|m| &m.id).collect::<Vec<_>>()}));
    Ok(serde_json::json!({"always_on": st.rotator.inversion(), "drawn": chosen, "warning": warning}))
}

fn write_manifest(dir: &std::path::Path) {
    let manifest = r#"# David-OS Rust — MANIFEST (auto-written; safe to edit nothing here)

The binary is DUMB AND STABLE. All behavior lives in the JSON files below.
Edit them while the app runs — every call re-reads them. No recompile. No reinstall.
An AI connecting to this system should change ONLY these files, then watch receipts.jsonl.

| file | what it controls | shape |
|---|---|---|
| layers.json      | the base layer under EVERY api call: headers/body/vars injected per call; targets:["all"] or template names | [{name,targets,headers,body,vars,enabled}] |
| templates.json   | named call shapes; edit -> next render changes; {{var}} placeholders filled from overrides | [{name,method,url,headers,body,notes}] |
| pools.json       | the questioning methods for the rotator (Inversion is always on, not in the file) | [{name,pool,question}] |
| actions.json     | intake'd python/bat scripts runnable from the GUI | [{name,kind,path,origin}] |
| receipts.jsonl   | append-only log of every call/run/render/draw — the ground truth | one JSON object per line |
| outbox/          | every rendered call, as the finished call (call-<id>.json) | rendered JSON |
| backside/        | per-call raw exchanges (request+response) the front doesn't need | call-<id>.json |

House rules: never delete; move with a receipt; scripts execute in place; David rules.
"#;
    std::fs::write(dir.join("MANIFEST.md"), manifest).ok();
}

fn main() {
    let data_dir = dirs_data();
    write_manifest(&data_dir);
    let state = Mutex::new(State {
        receipts: receipts::Receipts::new(data_dir.clone()),
        registry: actions::Registry::new(data_dir.clone()),
        layers: layers::LayerStack::new(data_dir.clone()),
        templates: templates::Templates::new(data_dir.clone()),
        rotator: pools::Rotator::new(PathBuf::from(r"\\192.168.2.50\h_hp\Obsidian\.APICALLS\25_ROT\pools.json")),
        data_dir,
    });
    tauri::Builder::default()
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            api_call, intake_folder, list_actions, run_action, list_receipts,
            get_layers, set_layers, list_templates, save_template, render_template, run_template,
            list_pools, draw_methods
        ])
        .run(tauri::generate_context!())
        .expect("error while running David-OS Rust");
}

fn dirs_data() -> std::path::PathBuf {
    let base = std::env::var("APPDATA").unwrap_or_else(|_| String::from("."));
    std::path::PathBuf::from(base).join("david-os-rust")
}
