//! Bounded two-street frozen profile, independent of solver admission/training.
use crate::{
    cards::{mask, Card, Combo},
    frozen_river::{evaluate_frozen_river, FrozenNode, PolicyRows, SeatRows},
    ir::{two_street::TurnTree, Action, Kind},
    terminal_mass::RiverTerminalPlan,
    turn_policy::PublicNode,
};
use std::collections::{BTreeMap, BTreeSet};

const RIVER_DENOMINATOR: f64 = 44.;
type Strategy<'a> = dyn Fn(PublicNode, usize, Combo, &[(Action, usize)]) -> Vec<f64> + 'a;

pub struct FrozenTurn {
    pub turn: Vec<FrozenNode>,
    /// River nodes contain conditional values, before the 1/44 deal weight.
    /// Blocked hero and opponent hands have zero contribution on this card.
    pub river: BTreeMap<(usize, Card), Vec<FrozenNode>>,
}

pub fn evaluate_frozen_turn(
    model: &TurnTree,
    hands: [&[Combo]; 2],
    reach: [&[f64]; 2],
    policy: &Strategy<'_>,
) -> Result<FrozenTurn, String> {
    let n = model.turn.nodes().len();
    let board_mask = model.board.iter().fold(0u64, |m, &c| m | (1u64 << c));
    let width = hands[0].len().saturating_add(hands[1].len());
    if n == 0
        || model.expanded_nodes > 100_000
        || model.expanded_nodes.saturating_mul(width) > 1_000_000
    {
        return Err("frozen turn evaluation shape/budget exceeded".into());
    }
    for p in 0..2 {
        let mut seen = BTreeSet::new();
        if hands[p].is_empty()
            || reach[p].len() != hands[p].len()
            || reach[p]
                .iter()
                .any(|&w| !w.is_finite() || !(0. ..=1.).contains(&w))
            || hands[p].iter().any(|&[a, b]| {
                a >= 52
                    || b >= 52
                    || a == b
                    || (board_mask & mask([a, b])) != 0
                    || !seen.insert((a.min(b), a.max(b)))
            })
        {
            return Err("invalid frozen turn hand or reach".into());
        }
    }
    struct Pass<'a> {
        model: &'a TurnTree,
        hands: [&'a [Combo]; 2],
        policy: &'a Strategy<'a>,
        out: FrozenTurn,
    }
    impl Pass<'_> {
        fn visit(&mut self, i: usize, reach: [&[f64]; 2]) -> Result<SeatRows, String> {
            let n = &self.model.turn.nodes()[i];
            let zero = || reach.map(|r| vec![0.; r.len()]);
            let cfv = match n.kind {
                Kind::Decision(p) => {
                    let rows: PolicyRows = self.hands[p]
                        .iter()
                        .map(|&h| (self.policy)(PublicNode::Turn(i), p, h, &n.edges))
                        .collect();
                    if rows.iter().any(|r| {
                        r.len() != n.edges.len()
                            || r.iter()
                                .any(|&x| !x.is_finite() || !(0. ..=1.).contains(&x))
                            || (r.iter().sum::<f64>() - 1.).abs() > 1e-12
                    }) {
                        return Err("invalid frozen turn strategy row".into());
                    }
                    let mut out = zero();
                    let mut actions = Vec::with_capacity(n.edges.len());
                    for (a, &(_, child)) in n.edges.iter().enumerate() {
                        let mut next = reach;
                        let own: Vec<_> =
                            reach[p].iter().zip(&rows).map(|(&w, r)| w * r[a]).collect();
                        next[p] = &own;
                        let mut v = self.visit(child, next)?;
                        for (j, &x) in v[p].iter().enumerate() {
                            out[p][j] += rows[j][a] * x;
                        }
                        for (y, &x) in out[1 - p].iter_mut().zip(&v[1 - p]) {
                            *y += x;
                        }
                        actions.push(std::mem::take(&mut v[p]));
                    }
                    self.out.turn[i].actions = actions;
                    out
                }
                Kind::Folded(folder) => std::array::from_fn(|p| {
                    let half = f64::from(self.model.turn.pot) / 2. + f64::from(n.paid[folder]);
                    let signed = if p == folder { -half } else { half };
                    self.hands[p]
                        .iter()
                        .map(|&h| {
                            signed
                                * self.hands[1 - p]
                                    .iter()
                                    .zip(reach[1 - p])
                                    .filter(|(v, _)| mask(h) & mask(**v) == 0)
                                    .map(|(_, &w)| w)
                                    .sum::<f64>()
                        })
                        .collect()
                }),
                Kind::Showdown => {
                    let mut out = zero();
                    let [a, b, c, d] = self.model.board;
                    for card in 0..52 {
                        let Some(edge) = self.model.river_edge(i, card) else {
                            continue;
                        };
                        let board = [a, b, c, d, card];
                        let allowed: SeatRows = std::array::from_fn(|p| {
                            self.hands[p]
                                .iter()
                                .zip(reach[p])
                                .map(|(h, &w)| if h.contains(&card) { 0. } else { w })
                                .collect()
                        });
                        let weights = [&allowed[0][..], &allowed[1][..]];
                        let nodes = if let Some(tree) = edge.betting {
                            let strategy: Vec<_> = tree
                                .nodes()
                                .iter()
                                .enumerate()
                                .map(|(node, n)| {
                                    if let Kind::Decision(p) = n.kind {
                                        self.hands[p]
                                            .iter()
                                            .map(|&h| {
                                                (self.policy)(
                                                    PublicNode::River {
                                                        turn_terminal: i,
                                                        card,
                                                        node,
                                                    },
                                                    p,
                                                    h,
                                                    &n.edges,
                                                )
                                            })
                                            .collect()
                                    } else {
                                        vec![]
                                    }
                                })
                                .collect();
                            evaluate_frozen_river(tree, board, self.hands, weights, &strategy)?
                        } else {
                            let half =
                                f64::from(self.model.turn.pot) / 2. + f64::from(edge.matched_turn);
                            let rows =
                                |p: usize| -> Result<Vec<f64>, String> {
                                    Ok(RiverTerminalPlan::new(
                                        board,
                                        self.hands[p],
                                        self.hands[1 - p],
                                    )?
                                    .evaluate(weights[1 - p])?
                                    .into_iter()
                                    .map(|r| half * r.showdown())
                                    .collect())
                                };
                            vec![FrozenNode {
                                counterfactual: [rows(0)?, rows(1)?],
                                actions: vec![],
                            }]
                        };
                        for (o, v) in out.iter_mut().zip(&nodes[0].counterfactual) {
                            for (y, &x) in o.iter_mut().zip(v) {
                                *y += x / RIVER_DENOMINATOR;
                            }
                        }
                        self.out.river.insert((i, card), nodes);
                    }
                    out
                }
            };
            self.out.turn[i].counterfactual = cfv.clone();
            Ok(cfv)
        }
    }
    let mut pass = Pass {
        model,
        hands,
        policy,
        out: FrozenTurn {
            turn: (0..n).map(|_| FrozenNode::default()).collect(),
            river: BTreeMap::new(),
        },
    };
    pass.visit(0, reach)?;
    Ok(pass.out)
}
