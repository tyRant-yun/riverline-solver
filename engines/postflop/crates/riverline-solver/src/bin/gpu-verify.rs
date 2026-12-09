//! Independent fixed-upstream BR for GPU-published strategies; never solves.
use postflop_solver::*;
use serde::Deserialize;
use std::io::{self, Read};
use std::time::Instant;
mod gpu_support;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Header {
    input: serde_json::Value,
    hands: [Vec<String>; 2],
    rivers: Vec<Option<String>>,
    turn: bool,
    sizes: usize,
    groups: usize,
}
fn set(node: &mut PostFlopNode, path: &[usize], values: &[f32]) -> Result<(), String> {
    if let Some((&first, rest)) = path.split_first() {
        if first >= node.num_actions() {
            return Err("invalid projection path".into());
        }
        return set(&mut node.play(first), rest, values);
    }
    if node.strategy().len() != values.len() {
        return Err("strategy projection length".into());
    }
    node.strategy_mut().copy_from_slice(values);
    Ok(())
}
fn iso(game: &PostFlopGame, node: &PostFlopNode, path: &[usize]) -> bool {
    if let Some((&first, rest)) = path.split_first() {
        iso(game, &node.play(first), rest)
    } else {
        !game.isomorphic_chances(node).is_empty()
    }
}
fn project(
    game: &mut PostFlopGame,
    h: &Header,
    pol: &[Vec<f32>; 2],
    history: &[usize],
    path: &[usize],
) -> Result<usize, String> {
    game.apply_history(history);
    if game.is_terminal_node() {
        return Ok(0);
    }
    let actions = game.available_actions();
    if game.is_chance_node() {
        if iso(game, &game.root(), path) {
            return Err("uncovered verifier projection: chance isomorphism".into());
        }
        let mut count = 0;
        for (index, action) in actions.iter().enumerate() {
            let Action::Chance(card) = action else {
                return Err("unexpected chance action".into());
            };
            let mut next = history.to_vec();
            next.push(*card as usize);
            let mut child = path.to_vec();
            child.push(index);
            count += project(game, h, pol, &next, &child)?;
        }
        return Ok(count);
    }
    let actor = game.current_player();
    let n = h.hands[actor].len();
    let board = game.current_board();
    let k = h.sizes;
    let local = h.groups * if actor == 0 { (k + 1) * n } else { k * 2 * n };
    let values = if actions.len() == 1 {
        vec![1.; n]
    } else {
        let base = if h.turn && board.len() == 4 {
            local
        } else {
            let river = if h.turn {
                Some(card_to_string(*board.last().ok_or("missing board")?)?)
            } else {
                None
            };
            let r = h
                .rivers
                .iter()
                .position(|x| *x == river)
                .ok_or("river projection mismatch")?;
            let branch = usize::from(h.turn && history.first() == Some(&1));
            let group = branch * h.rivers.len() + r;
            if actor == 0 {
                if actions.len() != k + 1 {
                    return Err("OOP action projection".into());
                }
                group * (k + 1) * n
            } else {
                let bet = history.last().copied().ok_or("missing bet")?;
                if bet == 0 || bet > k || actions.len() != 2 {
                    return Err("IP action projection".into());
                }
                (group * k + bet - 1) * 2 * n
            }
        };
        let end = base + actions.len() * n;
        if end > pol[actor].len() {
            return Err("projection outside policy".into());
        }
        pol[actor][base..end].to_vec()
    };
    for i in 0..n {
        let mut sum = 0.;
        for a in 0..actions.len() {
            let x = values[a * n + i];
            if !x.is_finite() || !(0.0..=1.0).contains(&x) {
                return Err("invalid GPU probability".into());
            }
            sum += x;
        }
        if (sum - 1.).abs() > 1e-4 {
            return Err("GPU simplex mismatch".into());
        }
    }
    set(&mut game.root(), path, &values)?;
    let mut count = 1;
    for index in 0..actions.len() {
        let mut next = history.to_vec();
        next.push(index);
        let mut child = path.to_vec();
        child.push(index);
        count += project(game, h, pol, &next, &child)?;
    }
    Ok(count)
}
fn run() -> Result<(), String> {
    let start = Instant::now();
    let mut bytes = vec![];
    io::stdin()
        .take(64 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > 64 * 1024 * 1024 {
        return Err("verification request too large".into());
    }
    let split = bytes
        .iter()
        .position(|&b| b == b'\n')
        .ok_or("missing verifier header")?;
    if split > 1024 * 1024 {
        return Err("verifier header bound".into());
    }
    let h: Header = serde_json::from_slice(&bytes[..split]).map_err(|e| e.to_string())?;
    if h.input
        .get("locks")
        .and_then(|x| x.as_array())
        .is_some_and(|x| !x.is_empty())
    {
        return Err("unsupported locked GPU verification".into());
    }
    if !(1..=3).contains(&h.sizes)
        || h.rivers.is_empty()
        || h.rivers.len() > 48
        || h.groups != h.rivers.len() * if h.turn { 2 } else { 1 }
    {
        return Err("invalid verifier layout".into());
    }
    let mut cursor = split + 1;
    let mut pol: [Vec<f32>; 2] = [vec![], vec![]];
    for values in &mut pol {
        let n = u32::from_le_bytes(
            bytes
                .get(cursor..cursor + 4)
                .ok_or("missing policy length")?
                .try_into()
                .map_err(|_| "policy length")?,
        ) as usize;
        cursor += 4;
        let end = cursor
            .checked_add(n.checked_mul(4).ok_or("policy size overflow")?)
            .ok_or("policy size overflow")?;
        for chunk in bytes
            .get(cursor..end)
            .ok_or("short policy")?
            .chunks_exact(4)
        {
            values.push(f32::from_le_bytes(
                chunk.try_into().map_err(|_| "policy word")?,
            ));
        }
        cursor = end;
    }
    if cursor != bytes.len() {
        return Err("trailing verifier data".into());
    }
    for (p, policy) in pol.iter().enumerate() {
        let expected = h.groups * h.hands[p].len() * if p == 0 { h.sizes + 1 } else { h.sizes * 2 }
            + if h.turn { h.hands[p].len() * 2 } else { 0 };
        if policy.len() != expected {
            return Err("GPU policy layout mismatch".into());
        }
    }
    let mut game = match h.input["schemaVersion"].as_u64() {
        Some(1) => riverline_solver::build(
            &serde_json::from_value(h.input.clone()).map_err(|e| e.to_string())?,
        )?,
        Some(3 | 4) => riverline_solver::turn::build_turn(
            &serde_json::from_value(h.input.clone()).map_err(|e| e.to_string())?,
        )?,
        Some(8) => riverline_solver::general_postflop::build_general_postflop(
            &serde_json::from_value(h.input.clone()).map_err(|e| e.to_string())?,
        )?,
        _ => return Err("unsupported verifier model".into()),
    };
    for p in 0..2 {
        if holes_to_strings(game.private_cards(p))? != h.hands[p] {
            return Err("GPU/private card ordering mismatch".into());
        }
    }
    if h.turn != (game.current_board().len() == 4) {
        return Err("GPU street mismatch".into());
    }
    game.allocate_memory(false);
    let nodes = project(&mut game, &h, &pol, &[], &[])?;
    let quality = compute_exploitability(&game);
    let ev = compute_current_ev(&game);
    println!(
        "{}",
        serde_json::json!({"checker":"fixed-upstream-br-projected-gpu-strategy/1","halfNashConvCentibb":quality,"centeredRootEvCentibb":ev,"nodes":nodes,"elapsedMs":start.elapsed().as_secs_f64()*1000.,"peakWorkingSetBytes":gpu_support::peak_working_set()})
    );
    Ok(())
}
fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
