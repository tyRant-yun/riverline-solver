//! Exact terminal traversal for river/turn, at the queried node's cashflow origin.
use crate::turn::{query_turn, Step};
use postflop_solver::PostFlopGame;
use serde_json::{json, Value};
pub fn attribute(game: &mut PostFlopGame, path: &[Step], limit: usize) -> Result<Value, String> {
    if !(1..=4096).contains(&limit) {
        return Err("unsupported-input: attribution node budget".into());
    }
    let root = query_turn(game, path)?;
    if root.board.len() < 4 || root.terminal {
        return Err(
            "unsupported-input: attribution supports turn/river nonterminal origins".into(),
        );
    }
    let mut probabilities: [Vec<[f64; 6]>; 2] = [
        vec![[0.0; 6]; root.private_cards[0].len()],
        vec![[0.0; 6]; root.private_cards[1].len()],
    ];
    let mut contributions = probabilities.clone();
    // Path, exact chance factor, aggressive/passive hero history, prior nonfold decisions.
    let mut pending = vec![(
        path.to_vec(),
        1.0,
        [false; 2],
        [false; 2],
        [0usize; 2],
        None,
    )];
    let mut visited = 0;
    while let Some((at, chance, active, passive, decisions, fold)) = pending.pop() {
        visited += 1;
        if visited > limit {
            return Err("resource-limit: attribution traversal node budget".into());
        }
        let n = query_turn(game, &at)?;
        if n.terminal {
            for p in 0..2 {
                let category = match fold {
                    Some(actor) if actor == p => 0,
                    Some(actor) => {
                        if decisions[actor] == 0 {
                            1
                        } else {
                            2
                        }
                    }
                    None => {
                        if active[p] {
                            5
                        } else if passive[p] {
                            4
                        } else {
                            3
                        }
                    }
                };
                for i in 0..n.private_cards[p].len() {
                    let denominator = root.compatible_weights[p][i] as f64;
                    if denominator <= 0.0 {
                        continue;
                    }
                    let probability = chance * n.compatible_weights[p][i] as f64 / denominator;
                    let payoff = n.ev[p][i] as f64 - (n.invested[p] - root.invested[p]) as f64;
                    probabilities[p][i][category] += probability;
                    contributions[p][i][category] += probability * payoff;
                }
            }
        } else if n.kind == "chance" {
            let factor = chance / (48 - n.board.len()) as f64;
            for card in n.chance_cards {
                let mut child = at.clone();
                child.push(Step::Deal { card: card.card });
                pending.push((child, factor, active, passive, decisions, fold));
            }
        } else {
            let actor = n.player.ok_or("artifact-error: missing decision actor")?;
            for (index, action) in n.actions.iter().enumerate() {
                let mut child = at.clone();
                child.push(Step::Action { index });
                let mut a = active;
                let mut p = passive;
                let mut d = decisions;
                let f = if action == "Fold" {
                    Some(actor)
                } else {
                    d[actor] += 1;
                    None
                };
                if action.starts_with("Bet(")
                    || action.starts_with("Raise(")
                    || action.starts_with("AllIn(")
                {
                    a[actor] = true;
                }
                if action == "Call" {
                    p[actor] = true;
                }
                pending.push((child, chance, a, p, d, f));
            }
        }
    }
    let mut sides = Vec::new();
    for p in 0..2 {
        let mut rows = Vec::new();
        for i in 0..root.private_cards[p].len() {
            if root.compatible_weights[p][i] <= 0.0 {
                rows.push(json!({"combo":root.private_cards[p][i],"coverage":"zero-reach","probabilities":null,"contributions":null}));
                continue;
            }
            let probability: f64 = probabilities[p][i].iter().sum();
            let total: f64 = contributions[p][i].iter().sum();
            let expected = root.ev[p][i] as f64;
            if (probability - 1.0).abs() > 0.0001
                || (total - expected).abs() > 0.01 + 0.00001 * expected.abs()
            {
                return Err(format!("numerical-error: attribution conservation player={p} combo={i} probability={probability} EV={total} expected={expected}"));
            }
            rows.push(json!({"combo":root.private_cards[p][i],"coverage":"available","probabilities":probabilities[p][i],"contributions":contributions[p][i],"totalEv":total,"nodeEv":expected}));
        }
        sides.push(json!({"player":p,"rows":rows}));
    }
    Ok(
        json!({"path":path,"categories":["hero-fold","opponent-first-decision-fold","opponent-later-fold","no-new-investment-showdown","passive-investment-showdown","aggressive-investment-showdown"],"sides":sides,"visitedNodes":visited,"exact":true,"origin":"current-node-gross-return-minus-future-own-investment","probabilityTolerance":0.0001,"evAbsoluteToleranceCentibb":0.01,"evRelativeTolerance":0.00001}),
    )
}
