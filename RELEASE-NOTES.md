# David-OS Rust v0.1

The Rust core for the API-call layer: a flexible call engine, script intake, and a GUI shell — with every behavior in editable JSON, no recompile required.

**Download `david-os-rust.exe` below** and run it. Requires Windows 10/11 (WebView2 is already installed on both).

## What's inside

- **API call** — any method/URL/headers/body, receipted per call.
- **Intake scripts** — point it at a folder of your `.py` / `.bat` (GitHub clones included); every script becomes a runnable action with captured stdout/stderr/exit.
- **Templates** — named call shapes; edit the template, the next rendered call changes. Finished calls land in `outbox/`, raw exchanges in `backside/`.
- **Base layers** — one change under *every* call: headers/body/`{{vars}}` injection, scoped to all calls or named templates.
- **Method rotator** — reads `.APICALLS\25_ROT\pools.json` (the crew's tested pools; Inversion always-on). Seeded draws: same seed, same draw.
- **Atoms** — six nerve working modules hosted as tabs: Canon Workbench, Claim Atom Builder, Axiom & Claim Builder, Reconciliation, Review Queue, Truth Capsule.
- **Receipts** — append-only JSONL, the ground truth of everything the engine did.

## The rule that matters

The binary is dumb and stable. All behavior lives in JSON under `%APPDATA%\david-os-rust\`, re-read on every call. **MANIFEST.md** (written on first run) is the owner's manual — any AI or human can change what the system does by editing those files, with zero recompile and zero reinstall. House rules: never delete; move with a receipt; David rules.

Source: https://github.com/YellowKidokc/david-os-rust
