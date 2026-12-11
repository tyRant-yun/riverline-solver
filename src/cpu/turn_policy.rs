//! Fixed-profile and best-response evaluation for small exact turn trees.
use crate::cards::{mask, rank, Card, Combo};
use crate::ir::two_street::TurnTree;
use crate::ir::{Action, Kind, Tree};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum PublicNode {
    Turn(usize),
    River {
        turn_terminal: usize,
        card: Card,
        node: usize,
    },
}
#[derive(Debug)]
pub struct Values {
    pub ev: [f64; 2],
    pub best_response: [f64; 2],
    pub half_nashconv: f64,
}
type Hand = (Combo, f64);
type Policy<'a> = dyn Fn(PublicNode, usize, Combo, &[(Action, usize)]) -> Vec<f64> + 'a;

pub(crate) fn checked_hands(input: &[Hand], board_mask: u64) -> Result<Vec<Hand>, String> {
    let mut keys = BTreeSet::new();
    let max = input.iter().map(|h| h.1).fold(0., f64::max);
    let mut result = Vec::new();
    for &(mut cards, w) in input {
        cards.sort_unstable();
        if cards[1] >= 52
            || cards[0] == cards[1]
            || !w.is_finite()
            || w < 0.
            || mask(cards) & board_mask != 0
            || !keys.insert(cards)
        {
            return Err("invalid combo or weight".into());
        }
        if w > 0. {
            let scaled = w / max;
            if scaled == 0. {
                return Err("scaled positive hand weight underflow".into());
            }
            result.push((cards, scaled));
        }
    }
    Ok(result)
}
struct Walk<'a> {
    model: &'a TurnTree,
    policy: &'a Policy<'a>,
    hero: usize,
    own: Combo,
    best: bool,
}
impl Walk<'_> {
    fn row(
        &self,
        node: PublicNode,
        actor: usize,
        hand: Combo,
        edges: &[(Action, usize)],
    ) -> Result<Vec<f64>, String> {
        let p = (self.policy)(node, actor, hand, edges);
        if p.len() != edges.len()
            || p.iter().any(|x| !x.is_finite() || *x < 0.)
            || (p.iter().sum::<f64>() - 1.).abs() > 1e-12
        {
            return Err(format!("invalid policy row at {node:?}"));
        }
        Ok(p)
    }
    fn run(&self, location: PublicNode, tree: &Tree, villains: &[Hand]) -> Result<f64, String> {
        if villains.is_empty() {
            return Ok(0.);
        }
        let idx = match location {
            PublicNode::Turn(i) | PublicNode::River { node: i, .. } => i,
        };
        let n = &tree.nodes()[idx];
        let half = f64::from(tree.pot) / 2.;
        match n.kind {
            Kind::Folded(folder) => {
                let s = if folder == self.hero { -1. } else { 1. };
                Ok(s * (half + f64::from(n.paid[folder]))
                    * villains.iter().map(|x| x.1).sum::<f64>())
            }
            Kind::Showdown => match location {
                PublicNode::River { card, .. } => {
                    Ok(self.showdown(card, half + f64::from(n.paid[0]), villains))
                }
                PublicNode::Turn(turn_terminal) => {
                    let mut total = 0.;
                    for card in 0..52 {
                        let Some(edge) = self.model.river_edge(turn_terminal, card) else {
                            continue;
                        };
                        if mask(self.own) & (1u64 << card) != 0 {
                            continue;
                        }
                        let compatible: Vec<_> = villains
                            .iter()
                            .filter(|(hand, _)| mask(*hand) & (1u64 << card) == 0)
                            .map(|(hand, m)| (*hand, *m / 44.))
                            .collect();
                        total += if let Some(river) = edge.betting {
                            self.run(
                                PublicNode::River {
                                    turn_terminal,
                                    card,
                                    node: 0,
                                },
                                river,
                                &compatible,
                            )?
                        } else {
                            self.showdown(card, half + f64::from(edge.matched_turn), &compatible)
                        };
                    }
                    Ok(total)
                }
            },
            Kind::Decision(actor) => {
                let next = |i| match location {
                    PublicNode::Turn(_) => PublicNode::Turn(i),
                    PublicNode::River {
                        turn_terminal,
                        card,
                        ..
                    } => PublicNode::River {
                        turn_terminal,
                        card,
                        node: i,
                    },
                };
                if actor == self.hero {
                    // Each child value already integrates all compatible hidden
                    // opponent hands. Never choose an action per hidden deal.
                    if self.best {
                        let mut peak = f64::NEG_INFINITY;
                        for &(_, i) in &n.edges {
                            peak = peak.max(self.run(next(i), tree, villains)?);
                        }
                        Ok(peak)
                    } else {
                        let p = self.row(location, actor, self.own, &n.edges)?;
                        let mut value = 0.;
                        for (&(_, i), p) in n.edges.iter().zip(p) {
                            if p > 0. {
                                value += p * self.run(next(i), tree, villains)?;
                            }
                        }
                        Ok(value)
                    }
                } else {
                    let mut branch = vec![Vec::new(); n.edges.len()];
                    for &(hand, w) in villains {
                        for (list, p) in branch
                            .iter_mut()
                            .zip(self.row(location, actor, hand, &n.edges)?)
                        {
                            if p > 0. {
                                list.push((hand, w * p));
                            }
                        }
                    }
                    let mut value = 0.;
                    for (&(_, i), posterior) in n.edges.iter().zip(branch) {
                        value += self.run(next(i), tree, &posterior)?;
                    }
                    Ok(value)
                }
            }
        }
    }
    fn showdown(&self, river: Card, half: f64, villains: &[Hand]) -> f64 {
        let [a, b, c, d] = self.model.board;
        let full = [a, b, c, d, river];
        let own = rank(full, self.own);
        half * villains
            .iter()
            .map(|&(v, w)| match own.cmp(&rank(full, v)) {
                std::cmp::Ordering::Greater => w,
                std::cmp::Ordering::Less => -w,
                std::cmp::Ordering::Equal => 0.,
            })
            .sum::<f64>()
    }
}

/// Evaluate a pure fixed-policy lookup. A policy is keyed only by public node,
/// acting seat and own hand. The budget bounds this diagnostic, not memory bytes.
pub fn evaluate(
    model: &TurnTree,
    ranges: [&[Hand]; 2],
    policy: &Policy<'_>,
    pair_node_budget: usize,
) -> Result<Values, String> {
    let board_mask = model.board.iter().fold(0u64, |m, c| m | (1u64 << c));
    let rows = [
        checked_hands(ranges[0], board_mask)?,
        checked_hands(ranges[1], board_mask)?,
    ];
    let ops = rows[0]
        .len()
        .checked_mul(rows[1].len())
        .and_then(|n| n.checked_mul(model.expanded_nodes))
        .ok_or("pair-node count overflow")?;
    if ops > pair_node_budget {
        return Err("fixed-policy pair-node budget exceeded".into());
    }
    let mut mass = 0.;
    for &(a, wa) in &rows[0] {
        for &(b, wb) in &rows[1] {
            if mask(a) & mask(b) == 0 {
                let joint = wa * wb;
                if joint == 0. {
                    return Err("positive joint reach underflow".into());
                }
                mass += joint;
            }
        }
    }
    if mass <= 0. {
        return Err("no compatible positive deal mass".into());
    }
    let mut out = Values {
        ev: [0.; 2],
        best_response: [0.; 2],
        half_nashconv: 0.,
    };
    for hero in 0..2 {
        for &(own, w) in &rows[hero] {
            let villain: Vec<_> = rows[1 - hero]
                .iter()
                .copied()
                .filter(|(v, _)| mask(own) & mask(*v) == 0)
                .collect();
            let mut walk = Walk {
                model,
                policy,
                hero,
                own,
                best: false,
            };
            out.ev[hero] += (w / mass) * walk.run(PublicNode::Turn(0), &model.turn, &villain)?;
            walk.best = true;
            out.best_response[hero] +=
                (w / mass) * walk.run(PublicNode::Turn(0), &model.turn, &villain)?;
        }
    }
    out.half_nashconv = (out.best_response[0] + out.best_response[1]) / 2.;
    Ok(out)
}

#[cfg(test)]
mod factored_turn_tests {
    use super::*;
    use crate::frozen_river::FrozenNode;
    use crate::{
        cards::{card, combo},
        frozen_turn::evaluate_frozen_turn,
        ir::Rules,
    };

    fn close(a: f64, b: f64, context: PublicNode) {
        assert!((a - b).abs() < 1e-9, "{context:?}: {a} != {b}");
    }

    #[test]
    fn factored_turn_and_river_rows_match_hidden_deal_oracle() {
        let board = ["2c", "3d", "7h", "9s"].map(|c| card(c).unwrap());
        let turn = Rules {
            pot: 199,
            stacks: [120, 200],
            minimum: 10,
            raise_cap: 1,
            bets: [vec![1500, 10000], vec![3000, 10000]],
            raises: [vec![1250, 10000], vec![2500, 10000]],
        };
        let river = Rules {
            bets: [vec![2000, 3000], vec![3000, 10000]],
            raises: turn.raises.clone(),
            pot: turn.pot,
            stacks: turn.stacks,
            minimum: turn.minimum,
            raise_cap: turn.raise_cap,
        };
        let model = TurnTree::build(board, &turn, &river, 12_000).unwrap();
        let h = [
            ["AcAd", "7c8c", "2d8s", "QdTs", "AhTh"].map(|x| combo(x).unwrap()),
            ["KcKd", "Kc9c", "8cQs", "QdTs", "AhKh"].map(|x| combo(x).unwrap()),
        ];
        let init = [[1., 0.43, 0., 0.0009, 0.83], [0.383, 1., 0.5, 0.23, 0.03]];
        let policy = |key: PublicNode, p: usize, h: Combo, edges: &[(Action, usize)]| {
            let offset = match key {
                PublicNode::Turn(i) => i,
                PublicNode::River {
                    turn_terminal,
                    card,
                    node,
                } => turn_terminal * 13 + usize::from(card) * 7 + node,
            } + usize::from(h[0])
                + usize::from(h[1]) * 3
                + p;
            let mut row: Vec<_> = (0..edges.len())
                .map(|j| ((offset + j * 11) % 17) as f64)
                .collect();
            let mut sum = row.iter().sum::<f64>();
            if sum == 0. {
                row[0] = 1.;
                sum = 1.;
            }
            for x in &mut row {
                *x /= sum;
            }
            row
        };
        let factored =
            evaluate_frozen_turn(&model, [&h[0], &h[1]], [&init[0], &init[1]], &policy).unwrap();
        let ranges = [
            h[0].into_iter().zip(init[0]).collect::<Vec<_>>(),
            h[1].into_iter().zip(init[1]).collect::<Vec<_>>(),
        ];
        let outcome = evaluate(&model, [&ranges[0], &ranges[1]], &policy, 400_000).unwrap();
        let mass: f64 = ranges[0]
            .iter()
            .flat_map(|(a, w)| {
                ranges[1]
                    .iter()
                    .filter(move |(b, _)| mask(*a) & mask(*b) == 0)
                    .map(move |x| w * x.1)
            })
            .sum();
        for (p, w) in init.iter().enumerate() {
            close(
                w.iter()
                    .zip(&factored.turn[0].counterfactual[p])
                    .map(|(w, x)| w * x / mass)
                    .sum::<f64>(),
                outcome.ev[p],
                PublicNode::Turn(0),
            );
        }

        // Follow every public path with the independent Walk's opponent lists.
        // No hero reach is applied to its own counterfactual rows.
        struct Trace<'a> {
            oracle: Walk<'a>,
            nodes: &'a crate::frozen_turn::FrozenTurn,
            hand: usize,
            checked: usize,
            allin: usize,
        }
        impl Trace<'_> {
            fn check_node(&mut self, key: PublicNode, tree: &Tree, idx: usize, villains: &[Hand]) {
                let f: &FrozenNode = match key {
                    PublicNode::Turn(_) => &self.nodes.turn[idx],
                    PublicNode::River {
                        turn_terminal,
                        card,
                        ..
                    } => &self.nodes.river[&(turn_terminal, card)][idx],
                };
                let blocked = match key {
                    PublicNode::Turn(_) => false,
                    PublicNode::River { card, .. } => self.oracle.own.contains(&card),
                };
                let value = if blocked {
                    0.
                } else {
                    self.oracle.run(key, tree, villains).unwrap()
                };
                close(f.counterfactual[self.oracle.hero][self.hand], value, key);
                self.checked += 1;
                let n = &tree.nodes()[idx];
                match n.kind {
                    Kind::Decision(p) => {
                        for (a, &(_, child)) in n.edges.iter().enumerate() {
                            let next = match key {
                                PublicNode::Turn(_) => PublicNode::Turn(child),
                                PublicNode::River {
                                    turn_terminal,
                                    card,
                                    ..
                                } => PublicNode::River {
                                    turn_terminal,
                                    card,
                                    node: child,
                                },
                            };
                            if p == self.oracle.hero {
                                let value = if blocked {
                                    0.
                                } else {
                                    self.oracle.run(next, tree, villains).unwrap()
                                };
                                close(f.actions[a][self.hand], value, key);
                                self.checked += 1;
                                self.check_node(next, tree, child, villains);
                            } else {
                                let post: Vec<_> = villains
                                    .iter()
                                    .map(|&(v, w)| {
                                        (v, w * self.oracle.row(key, p, v, &n.edges).unwrap()[a])
                                    })
                                    .collect();
                                self.check_node(next, tree, child, &post);
                            }
                        }
                    }
                    Kind::Showdown if matches!(key, PublicNode::Turn(_)) => {
                        let mut public_cards = 0;
                        for card in 0..52 {
                            let Some(edge) = self.oracle.model.river_edge(idx, card) else {
                                continue;
                            };
                            public_cards += 1;
                            let next = PublicNode::River {
                                turn_terminal: idx,
                                card,
                                node: 0,
                            };
                            let compatible: Vec<_> = villains
                                .iter()
                                .copied()
                                .filter(|(h, _)| !h.contains(&card))
                                .collect();
                            if let Some(river) = edge.betting {
                                self.check_node(next, river, 0, &compatible);
                            } else {
                                let amount =
                                    f64::from(tree.pot) / 2. + f64::from(edge.matched_turn);
                                let value = if self.oracle.own.contains(&card) {
                                    0.
                                } else {
                                    self.oracle.showdown(card, amount, &compatible)
                                };
                                close(
                                    self.nodes.river[&(idx, card)][0].counterfactual
                                        [self.oracle.hero][self.hand],
                                    value,
                                    next,
                                );
                                self.checked += 1;
                                self.allin += 1;
                            }
                        }
                        assert_eq!(public_cards, 48);
                    }
                    _ => {}
                }
            }
        }
        let mut checked = 0;
        let mut allin = 0;
        for p in 0..2 {
            for (i, &own) in h[p].iter().enumerate() {
                let villains: Vec<_> = ranges[1 - p]
                    .iter()
                    .copied()
                    .filter(|(v, _)| mask(own) & mask(*v) == 0)
                    .collect();
                let mut trace = Trace {
                    oracle: Walk {
                        model: &model,
                        policy: &policy,
                        hero: p,
                        own,
                        best: false,
                    },
                    nodes: &factored,
                    hand: i,
                    checked: 0,
                    allin: 0,
                };
                trace.check_node(PublicNode::Turn(0), &model.turn, 0, &villains);
                checked += trace.checked;
                allin += trace.allin;
            }
        }
        assert!(
            checked > 5_000 && allin > 0,
            "{checked} checks; {allin} all-in"
        );
        println!("{checked} independent per-hand node/action values, including {allin} all-in river values");
        assert!(evaluate_frozen_turn(
            &model,
            [&h[0], &h[1]],
            [&init[0], &init[1]],
            &|_, _, _, _| vec![]
        )
        .is_err());
    }
}
