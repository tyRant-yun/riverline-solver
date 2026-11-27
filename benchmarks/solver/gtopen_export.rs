//! Riverline research exporter for fixed GTOpen b589576. The upstream engine is unchanged.
//! Copy to that checkout's crates/solver/examples/riverline_export.rs, then build this example.
use serde_json::{json, Value};
use solver::preflop::{
    equity::{class_label, EquityTable, NUM_CLASSES},
    removal::conditioned_mass,
    PreflopConfig, PreflopSolver,
};
use std::{fs, sync::Arc, time::Instant};

fn table() -> Arc<EquityTable> {
    let path = if std::path::Path::new("cache/preflop_eq169.bin").exists() {
        "cache/preflop_eq169.bin"
    } else {
        "../../cache/preflop_eq169.bin"
    };
    let bytes = fs::read(path).expect("fixed equity cache required");
    assert_eq!(bytes.len(), 4 + NUM_CLASSES * NUM_CLASSES * 4);
    let samples = u32::from_le_bytes(bytes[..4].try_into().unwrap());
    Arc::new(EquityTable::load_or_build(path, samples))
}

/// Upstream diagnostics add sunk investment after a counterfactual traversal.
/// With HU blockers enabled, divide the chip delta by each class's compatible
/// opponent mass BEFORE adding sunk investment. A zero denominator stays unknown.
fn conditional_evs(s: &PreflopSolver, path: &[usize]) -> Result<Vec<Vec<Option<f64>>>, String> {
    let (index, reaches) = s.walk(path)?;
    let nd = &s.nodes[index];
    let p = nd.actor as usize;
    let q = 1 - p;
    let total: f32 = reaches[q].iter().sum();
    if total <= 0.0 {
        return Err("zero opponent reach".into());
    }
    let norm: Vec<f32> = reaches[q].iter().map(|x| x / total).collect();
    let mut mass = [1.0; NUM_CLASSES];
    if s.cfg.card_removal {
        conditioned_mass(&norm, &mut mass);
    }
    let raw = s.diagnostic_action_evs(path, false)?;
    Ok(raw
        .into_iter()
        .map(|row| {
            row.into_iter()
                .enumerate()
                .map(|(h, v)| {
                    if mass[h] <= 1e-12 {
                        None
                    } else {
                        Some((v - nd.invested[p]) / mass[h] + nd.invested[p])
                    }
                })
                .collect()
        })
        .collect())
}

fn collect(s: &PreflopSolver, path: &mut Vec<usize>, out: &mut Vec<Value>) {
    let view = s.node_view(path).expect("known tree path");
    if view.kind != "action" {
        return;
    }
    let action_count = view.actions.len();
    let evs = if view.strategy.is_some() {
        conditional_evs(s, path).ok()
    } else {
        None
    };
    let (_, reaches) = s.walk(path).unwrap();
    let mut compatible = [0.0; NUM_CLASSES];
    conditioned_mass(&reaches[1], &mut compatible);
    let physical_probability: f64 = reaches[0]
        .iter()
        .zip(compatible)
        .map(|(&r, m)| r as f64 * m)
        .sum();
    out.push(json!({"path":path,"view":view,"physicalBranchProbability":physical_probability,
        "actionEvBb":evs,"evOrigin":"current-node/sunk; HU compatible opponent mass normalized; saved average continuation"}));
    for a in 0..action_count {
        path.push(a);
        collect(s, path, out);
        path.pop();
    }
}

fn main() {
    for (key, _) in std::env::vars() {
        assert!(
            !key.starts_with("PREFLOP_") && key != "LEAF_NET" && key != "REALIZATION_FIT",
            "unrecorded model override: {key}"
        );
    }
    // Exact no-rake total under physically compatible deals; native HU card
    // removal already supplies the class weights, so extra leaf blocking is off.
    std::env::set_var("PREFLOP_LEAF_PIN", "exact");
    std::env::set_var("PREFLOP_LEAF_PIN_SUM", "dealt");
    std::env::set_var("PREFLOP_LEAF_BLOCKING", "off");
    let args: Vec<String> = std::env::args().collect();
    assert_eq!(
        args.len(),
        4,
        "riverline_export config.json iterations output.json"
    );
    rayon::ThreadPoolBuilder::new()
        .num_threads(1)
        .build_global()
        .unwrap();
    let config: PreflopConfig = serde_json::from_slice(&fs::read(&args[1]).unwrap()).unwrap();
    assert_eq!(config.positions, ["SB", "BB"]);
    assert_eq!(config.posts, [0.5, 1.0]);
    assert_eq!(config.rake_pct, 0.0);
    assert_eq!(config.ante, 0.0);
    assert_eq!(config.bb_ante, 0.0);
    assert!(config.card_removal && config.limp && config.add_allin);
    assert_eq!(config.realization, "leafnet");
    assert_eq!(config.leaf_net.as_deref(), Some("v4"));
    assert!(config.max_raises >= 5);
    let iterations: u32 = args[2].parse().unwrap();
    assert!(iterations > 0);
    let start = Instant::now();
    let mut s = PreflopSolver::new(config, table()).unwrap();
    let mut trajectory = Vec::new();
    for _ in 0..iterations {
        s.iterate();
        if s.iteration % 100 == 99 || s.iteration == iterations {
            let (gaps, evs, drift) = s.consistent_gaps_and_evs().unwrap();
            let checkpoint = json!({"iteration":s.iteration,"gapsBb":gaps,"evsBb":evs,"leafDriftPotFraction":drift});
            eprintln!(
                "{}",
                json!({"checkpoint":checkpoint,"elapsedSeconds":start.elapsed().as_secs_f64()})
            );
            trajectory.push(checkpoint);
        }
    }
    s.leaf_settle(false);
    let (gaps, evs) = s.gaps_and_evs();
    let (leaf_nodes, _, corrections) = s.leaf_terminals().expect("learned model installed");
    let leaf_stats = json!({"terminals":leaf_nodes.len(),"nonzeroCorrections":corrections.iter().filter(|&&v|v!=0.0).count(),"maxAbsoluteCorrection":corrections.iter().fold(0.0f32,|a,&b|a.max(b.abs()))});
    assert!(
        !leaf_nodes.is_empty() && corrections.iter().any(|&v| v != 0.0),
        "learned model produced no corrections"
    );
    let mut nodes = Vec::new();
    collect(&s, &mut Vec::new(), &mut nodes);
    let output = json!({"schema":"riverline-gtopen-raw/2","upstreamCommit":"b589576b2ee19b9ca7ed188d25571c5e49e6a805",
        "leafBookkeeping":{"pin":"exact","sum":"dealt","blocking":false},
        "modelGrade":"approximate-leafnet-class-model","config":s.cfg,"iteration":s.iteration,
        "classes":(0..NUM_CLASSES).map(class_label).collect::<Vec<_>>(),"gapsBb":gaps,"evsBb":evs,
        "leafRefreshes":s.leaf_refreshes(),"leafStats":leaf_stats,"trajectory":trajectory,"nodes":nodes});
    fs::write(&args[3], serde_json::to_vec(&output).unwrap()).unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;
    use solver::preflop::{
        equity::{class_index, class_parts},
        BucketPolicy,
    };

    fn compatible(hero: usize, opponent: usize) -> usize {
        let (hi, lo, suited) = class_parts(hero);
        let cards = [(hi, 0), (lo, if suited { 0 } else { 1 })];
        let (a, b, s) = class_parts(opponent);
        let mut n = 0;
        for x in 0..4 {
            for y in 0..4 {
                if !(if a == b {
                    x < y
                } else if s {
                    x == y
                } else {
                    x != y
                }) {
                    continue;
                }
                if !cards.contains(&(a, x)) && !cards.contains(&(b, y)) {
                    n += 1;
                }
            }
        }
        n
    }

    #[test]
    fn blocker_normalization_matches_independent_fold_and_locked_allin_oracle() {
        let cfg: PreflopConfig = serde_json::from_value(json!({
            "positions":["SB","BB"],"posts":[0.5,1.0],"stack":10.0,"limp":false,
            "open_raises":[10.0],"raise_mults":[],"max_raises":1,"add_allin":true,
            "realization":"raw","rake_pct":0.0,"card_removal":true
        }))
        .unwrap();
        let eq = table();
        let mut s = PreflopSolver::new(cfg, eq.clone()).unwrap();
        let jam = s.nodes[0]
            .actions
            .iter()
            .position(|a| a.kind == "jam" || a.kind == "raise")
            .unwrap();
        let kk = class_index(11, 11, false);
        let mut calls = vec![0.0; NUM_CLASSES];
        calls[kk] = 1.0;
        s.lock_point(
            &[jam],
            Some(BucketPolicy {
                call: calls,
                raise: vec![0.0; NUM_CLASSES],
                jam: vec![0.0; NUM_CLASSES],
                raise_size: "min".into(),
                raise_sizes: vec![],
                raise_multiples: vec![],
            }),
        )
        .unwrap();
        let before = s.arena_snapshot();
        let ev = conditional_evs(&s, &[]).unwrap();
        for h in 0..NUM_CLASSES {
            let call_probability = compatible(h, kk) as f64 / 1225.0;
            let expected = (1.0 - call_probability) * 1.5
                + call_probability * (20.0 * eq.eq(h, kk) as f64 - 9.5);
            assert!((ev[jam][h].unwrap() - expected).abs() < 2e-5, "class {h}");
            assert!(ev[0][h].unwrap().abs() < 2e-6);
        }
        let facing = conditional_evs(&s, &[jam]).unwrap();
        assert!(facing[0].iter().all(|v| v.unwrap().abs() < 2e-6));
        assert_eq!(before, s.arena_snapshot());
    }
}
