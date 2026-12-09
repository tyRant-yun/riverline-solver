//! Experimental internal locked-game identity; not an accepted release schema.
use crate::general_postflop::{
    build_compressed_postflop, build_general_postflop, GeneralPostflopInput,
};
use crate::turn::{locate_turn, Step};
use crate::*;
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MultiStreetLock {
    pub path: Vec<Step>,
    pub player: usize,
    pub allocations: BTreeMap<String, Vec<f32>>,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LockedInput {
    pub protocol_version: String,
    pub base: GeneralPostflopInput,
    pub constraints: Vec<MultiStreetLock>,
}
pub fn run_locked(
    input: LockedInput,
    cancelled: impl Fn() -> bool,
) -> Result<(PostFlopGame, Report<LockedInput>), String> {
    if input.protocol_version != "riverline-locked-general-experimental/1"
        || input.constraints.is_empty()
        || input.constraints.len() > 128
        || !input.base.locks.is_empty()
    {
        return Err("unsupported-input: experimental lock identity/constraints".into());
    }
    let start = Instant::now();
    let compressed = input.base.schema_version == 9;
    let mut game = if compressed {
        build_compressed_postflop(&input.base)?
    } else {
        build_general_postflop(&input.base)?
    };
    let memory_bytes = if compressed {
        game.memory_usage().1
    } else {
        game.memory_usage().0
    };
    game.allocate_memory(compressed);
    let mut seen = HashSet::new();
    for constraint in &input.constraints {
        let key = serde_json::to_string(&constraint.path).map_err(|e| e.to_string())?;
        if !seen.insert(key) || constraint.allocations.is_empty() || constraint.player > 1 {
            return Err("unsupported-input: duplicate path/empty allocation/player".into());
        }
        locate_turn(&mut game, &constraint.path)?;
        if game.is_terminal_node()
            || game.is_chance_node()
            || game.current_player() != constraint.player
        {
            return Err("unsupported-input: lock must target actor decision".into());
        }
        game.cache_normalized_weights();
        let player = constraint.player;
        let hands = game.private_cards(player);
        let count = hands.len();
        let actions = game.available_actions().len();
        let mut values = vec![-1.0; count * actions];
        let mut combos = HashSet::new();
        for (combo, probabilities) in &constraint.allocations {
            let parsed = parse_combo(combo)?;
            if !combos.insert(parsed) {
                return Err("unsupported-input: duplicate combo alias".into());
            }
            let i = hands
                .iter()
                .position(|&h| h == parsed)
                .ok_or("unsupported-input: absent combo")?;
            if game.normalized_weights(player)[i] <= 0.0 {
                return Err("unsupported-input: blocked or zero-reach locked combo".into());
            }
            if probabilities.len() != actions
                || probabilities
                    .iter()
                    .any(|p| !p.is_finite() || !(0.0..=1.0).contains(p))
                || (probabilities.iter().sum::<f32>() - 1.0).abs() > 1e-6
            {
                return Err("unsupported-input: invalid complete probability column".into());
            }
            for (a, &v) in probabilities.iter().enumerate() {
                values[a * count + i] = v;
            }
        }
        game.lock_current_strategy(&values);
    }
    game.back_to_root();
    let limits = &input.base.limits;
    let mut iterations = 0;
    let mut exploitability = compute_exploitability(&game);
    while iterations < limits.max_iterations && exploitability > limits.target_exploitability {
        if cancelled() {
            return Err("cancelled".into());
        }
        if start.elapsed().as_secs() >= limits.max_seconds {
            return Err("budget-exceeded: time".into());
        }
        solve_step(&game, iterations);
        iterations += 1;
        if iterations % 10 == 0 || iterations == limits.max_iterations {
            exploitability = compute_exploitability(&game);
        }
    }
    if cancelled() {
        return Err("cancelled".into());
    }
    let centered_root_ev = compute_current_ev(&game);
    finalize(&mut game);
    let report = Report {
        engine_commit: ENGINE_COMMIT.into(),
        algorithm: "upstream-dcfr-gamma3-v1".into(),
        input: input.clone(),
        iterations,
        exploitability,
        centered_root_ev,
        memory_bytes,
        elapsed_ms: start.elapsed().as_millis(),
        private_cards: [
            holes_to_strings(game.private_cards(0))?,
            holes_to_strings(game.private_cards(1))?,
        ],
        nodes: vec![],
        stop_reason: if exploitability <= limits.target_exploitability {
            "quality-target"
        } else {
            "iteration-limit"
        }
        .into(),
        quality_scope: "constrained-game-upstream-half-nashconv".into(),
        value_model: Some("experimental-locked-general/1".into()),
        target_model: Some("experimental-locked-general/1".into()),
    };
    Ok((game, report))
}
