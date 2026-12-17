//! pools — the crew's questioning methods, as a seeded rotator.
//!
//! SINGLE SOURCE OF TRUTH: `.APICALLS\25_ROT\pools.json` (the tested rotator
//! that feeds the ledger and heat map). This app READS that file; it never
//! writes it. Inversion is always on and comes from the file's "always" entry.
//! Same seed -> same draw (receipts record it, so a good draw can be redrawn).
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone)]
pub struct Method {
    pub id: String,
    pub name: String,
    pub pool: String,
    pub question: String,
}

#[derive(Deserialize)]
struct TheirPools {
    always: Option<TheirMethod>,
    pools: Option<std::collections::BTreeMap<String, Vec<TheirMethod>>>,
}

#[derive(Deserialize)]
struct TheirMethod {
    id: Option<String>,
    name: String,
    q: String,
}

pub fn seed_pools() -> Vec<Method> {
    // Fallback only — used when the 25_ROT file is unreachable. Never written to disk.
    vec![
        Method { id: "A1".into(), name: "Steelman the rival".into(), pool: "A".into(), question: "State the strongest version of the opposing view, then test whether the paper answers it.".into() },
        Method { id: "B1".into(), name: "First principles".into(), pool: "B".into(), question: "Strip every assumption. What is left that nobody gets to argue with?".into() },
        Method { id: "C1".into(), name: "Best explanation".into(), pool: "C".into(), question: "Compare accounts on scope, power, simplicity, fit, fewest ad hoc moves.".into() },
        Method { id: "D1".into(), name: "Structural match".into(), pool: "D".into(), question: "Same logical structure, or only shared words?".into() },
    ]
}

pub struct Rotator {
    pub source: PathBuf,   // the 25_ROT pools.json (read-only for this app)
}

impl Rotator {
    pub fn new(source: PathBuf) -> Self {
        Self { source }
    }

    pub fn load(&self) -> (Vec<Method>, Option<String>) {
        let Ok(text) = std::fs::read_to_string(&self.source) else {
            return (seed_pools(), Some(format!("{} unreachable — using bundled fallback (NEVER written back)", self.source.display())));
        };
        let Ok(theirs) = serde_json::from_str::<TheirPools>(&text) else {
            return (seed_pools(), Some("pools.json unreadable — using bundled fallback".into()));
        };
        let mut out = vec![];
        for (pool_key, methods) in theirs.pools.unwrap_or_default() {
            let short: String = pool_key.chars().take(1).collect();
            for m in methods {
                out.push(Method { id: m.id.unwrap_or_else(|| m.name.clone()), name: m.name, pool: short.clone(), question: m.q });
            }
        }
        if out.is_empty() {
            return (seed_pools(), Some("pools.json had no pools — using bundled fallback".into()));
        }
        out.sort_by(|a, b| a.id.cmp(&b.id));
        (out, None)
    }

    pub fn inversion(&self) -> String {
        if let Ok(text) = std::fs::read_to_string(&self.source) {
            if let Ok(t) = serde_json::from_str::<TheirPools>(&text) {
                if let Some(a) = t.always {
                    return a.q;
                }
            }
        }
        "What would have to be true for this to be false — and is that thing actually true?".into()
    }

    /// Draw n methods across the pools (simple LCG seeded — no deps).
    pub fn draw(&self, seed: u64, n: usize) -> (Vec<Method>, Option<String>) {
        let (pool, warning) = self.load();
        let mut state = seed.max(1);
        let mut next = move || {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (state >> 33) as usize
        };
        let mut chosen = vec![];
        let mut guard = 0;
        while chosen.len() < n.max(1).min(6) && guard < 100 {
            guard += 1;
            let m = &pool[next() % pool.len()];
            if !chosen.iter().any(|c: &Method| c.id == m.id) {
                chosen.push(m.clone());
            }
        }
        (chosen, warning)
    }
}
