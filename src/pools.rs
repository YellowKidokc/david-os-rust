//! pools — the crew's questioning methods, as a seeded rotator.
//! Inversion is always on; each draw pulls 2-3 methods from pools A-D.
//! Same seed → same draw (receipts record it, so a good draw can be redrawn on purpose).
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone)]
pub struct Method {
    pub name: String,
    pub pool: String,
    pub question: String,
}

pub const INVERSION: &str = "What would have to be true for this to be false — and is that thing actually true?";

pub fn seed_pools() -> Vec<Method> {
    let mut v = vec![];
    let add = |pool: &str, name: &str, q: &str, v: &mut Vec<Method>| v.push(Method { pool: pool.into(), name: name.into(), question: q.into() });
    add("A", "steelman", "State the strongest version of the rival account, then answer it.", &mut v);
    add("A", "weakest-link", "Walk the chain and name the one step everything rests on.", &mut v);
    add("A", "hidden-premise", "What does this assume that it never says?", &mut v);
    add("A", "circularity", "Does the conclusion sneak into the premises?", &mut v);
    add("A", "equivocation", "Does a key word change meaning partway through?", &mut v);
    add("A", "burden", "Who actually has to prove what here?", &mut v);
    add("B", "first-principles", "Strip every assumption. What's left that nobody gets to argue with?", &mut v);
    add("B", "second-order", "If this is right, what does it force downstream that nobody's mentioned?", &mut v);
    add("B", "category-check", "Is this the right kind of thing to be asking about at all?", &mut v);
    add("B", "origin", "Where did this question come from, and why is it framed this way?", &mut v);
    add("B", "limit-case", "Push it to zero or to infinity. Does it still hold?", &mut v);
    add("B", "five-whys", "Keep asking why until you hit bedrock or a wall.", &mut v);
    add("C", "ibe", "Compare by scope, power, simplicity, fit, fewest ad hoc moves.", &mut v);
    add("C", "bayesian", "How much more expected is this evidence if the claim is true than if it is false?", &mut v);
    add("C", "occam", "Advisory only — the simplest account is a hint, never a verdict alone.", &mut v);
    add("C", "prediction-split", "What does each side predict that the other doesn't?", &mut v);
    add("D", "structural-match", "Same logic, or just the same words?", &mut v);
    add("D", "constraint-test", "Does the mapping predict anything in both domains?", &mut v);
    add("D", "analogy-flag", "If it's only an analogy, label it as one.", &mut v);
    v
}

pub struct Rotator {
    pub file: PathBuf,
}

impl Rotator {
    pub fn new(dir: PathBuf) -> Self {
        std::fs::create_dir_all(&dir).ok();
        let file = dir.join("pools.json");
        if !file.exists() {
            std::fs::write(&file, serde_json::to_string_pretty(&seed_pools()).unwrap()).ok();
        }
        Self { file }
    }

    pub fn load(&self) -> Vec<Method> {
        std::fs::read_to_string(&self.file).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_else(seed_pools)
    }

    /// Draw n methods across the pools (simple LCG seeded — no deps).
    pub fn draw(&self, seed: u64, n: usize) -> Vec<Method> {
        let pool = self.load();
        let mut state = seed.max(1);
        let mut next = move || {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (state >> 33) as usize
        };
        let mut chosen = vec![];
        let mut guard = 0;
        while chosen.len() < n.min(6) && guard < 100 {
            guard += 1;
            let m = &pool[next() % pool.len()];
            if !chosen.iter().any(|c: &Method| c.name == m.name) {
                chosen.push(m.clone());
            }
        }
        chosen
    }
}
