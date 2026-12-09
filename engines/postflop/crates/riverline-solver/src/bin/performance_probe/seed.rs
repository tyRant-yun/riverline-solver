//! Experiment-only initialization, not strategy locking or an accepted solution.
use postflop_solver::*;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::fs;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Seed {
    schema_version: u32,
    input_sha256: String,
    model_sha256: String,
    nodes: Vec<NodeSeed>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct NodeSeed {
    path: Vec<usize>,
    private_cards: Vec<String>,
    probabilities: Vec<f32>,
}

fn apply_node(
    game: &PostFlopGame,
    node: &mut impl GameNode,
    seed: &NodeSeed,
) -> Result<(), String> {
    let p = node.player();
    let hands = holes_to_strings(game.private_cards(p))?;
    let n = hands.len();
    if hands != seed.private_cards || node.num_actions() != 2 || seed.probabilities.len() != n * 2 {
        return Err("seed card/action mapping mismatch".into());
    }
    for i in 0..n {
        let (a, b) = (seed.probabilities[i], seed.probabilities[n + i]);
        if !a.is_finite()
            || !b.is_finite()
            || !(0.0..=1.0).contains(&a)
            || !(0.0..=1.0).contains(&b)
            || (a + b - 1.).abs() > 1e-5
        {
            return Err("seed violates legal probability simplex".into());
        }
    }
    // Seed both current regret matching and the cumulative average. The normal
    // DCFR t=0 discount still applies; no iteration age or lock is fabricated.
    node.strategy_mut().copy_from_slice(&seed.probabilities);
    node.regrets_mut().copy_from_slice(&seed.probabilities);
    Ok(())
}

pub fn apply(game: &PostFlopGame, input: &[u8], path: &str) -> Result<String, String> {
    let bytes = fs::read(path).map_err(|e| e.to_string())?;
    if bytes.len() > 1024 * 1024 {
        return Err("seed exceeds 1MiB".into());
    }
    let seed: Seed = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    let input_value: serde_json::Value =
        serde_json::from_slice(input).map_err(|e| e.to_string())?;
    if input_value["schemaVersion"] != 1
        || seed.schema_version != 1
        || seed.input_sha256 != format!("{:x}", Sha256::digest(input))
        || seed.model_sha256.len() != 64
        || !seed.model_sha256.bytes().all(|b| b.is_ascii_hexdigit())
        || seed.nodes.len() != 2
        || seed.nodes[0].path != Vec::<usize>::new()
        || seed.nodes[1].path != [1]
    {
        return Err("seed input/model/domain identity mismatch".into());
    }
    let mut root = game.root();
    apply_node(game, &mut *root, &seed.nodes[0])?;
    let mut response = root.play(1);
    apply_node(game, &mut *response, &seed.nodes[1])?;
    Ok(seed.model_sha256)
}
