//! Bounded transport over the shared native node query, experiment artifacts only.
use postflop_solver::*;
use riverline_solver::{
    turn::{query_turn, Step},
    turn_page::Row,
};
use serde::Deserialize;
use serde_json::json;
use std::{collections::HashSet, fs, time::Instant};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Request {
    player: usize,
    indices: Vec<usize>,
    path: Vec<Step>,
}

pub fn run(native: &str, request: &str, output: &str) -> Result<(), String> {
    if std::path::Path::new(output).exists() {
        return Err("refusing to overwrite page".into());
    }
    let bytes = fs::read(request).map_err(|e| e.to_string())?;
    if bytes.len() > 65536 {
        return Err("page request exceeds bound".into());
    }
    let r: Request = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    if r.player > 1
        || r.indices.len() > 100
        || r.path.len() > 24
        || r.indices.iter().collect::<HashSet<_>>().len() != r.indices.len()
    {
        return Err("invalid page bounds".into());
    }
    let start = Instant::now();
    let (mut game, memo): (PostFlopGame, String) =
        load_data_from_file(native, Some(4 * 1024 * 1024 * 1024))?;
    if memo != "riverline-performance-experiment/1" {
        return Err("not an experiment native".into());
    }
    let load_ms = start.elapsed().as_secs_f64() * 1000.;
    let phase = Instant::now();
    let node = query_turn(&mut game, &r.path)?;
    let p = r.player;
    let n = node.private_cards[p].len();
    if r.indices.iter().any(|&i| i >= n) {
        return Err("page index outside range".into());
    }
    let actor = node.player == Some(p);
    let rows: Vec<Row> = r
        .indices
        .iter()
        .map(|&i| Row {
            index: i,
            combo: node.private_cards[p][i].clone(),
            weight: node.weights[p][i],
            compatible_mass: node.compatible_weights[p][i],
            equity: node.equity[p][i],
            ev: node.ev[p][i],
            strategy: actor.then(|| {
                (0..node.actions.len())
                    .map(|a| node.strategy[a * n + i])
                    .collect()
            }),
            action_ev: actor.then(|| {
                (0..node.actions.len())
                    .map(|a| node.action_ev[a * n + i])
                    .collect()
            }),
        })
        .collect();
    let value = json!({"schema":"performance-node-page/1","player":p,"path":r.path,"board":node.board,"actions":node.actions,"totalCombos":n,"rows":rows,"loadMs":load_ms,"queryMs":phase.elapsed().as_secs_f64()*1000.});
    fs::write(
        output,
        serde_json::to_vec(&value).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())
}
