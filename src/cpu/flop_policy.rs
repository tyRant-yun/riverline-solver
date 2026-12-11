//! Exact fixed-profile and information-set best-response oracle for small flop trees.
use crate::{
    cards::{mask, rank, Card, Combo},
    ir::{three_street::FlopTree, two_street::TurnTree, Action, Kind, Tree},
    turn_policy::{checked_hands, PublicNode, Values},
};
use std::{cell::RefCell, cmp::Ordering, collections::HashMap};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FlopSite {
    Flop(usize),
    AfterTurnCard {
        flop_terminal: usize,
        turn_card: Card,
        site: PublicNode,
    },
}
type Hand = (Combo, f64);
type Policy<'a> = dyn Fn(FlopSite, usize, Combo, &[Action]) -> Vec<f64> + 'a;

pub(crate) enum Node {
    Decision {
        site: FlopSite,
        seat: usize,
        actions: Vec<Action>,
        children: Vec<usize>,
    },
    Chance {
        denominator: f64,
        children: Vec<(Card, usize)>,
    },
    Fold {
        seat: usize,
        amount: f64,
    },
    Show {
        board: [Card; 5],
        amount: f64,
    },
}
pub(crate) struct Arena(pub(crate) Vec<Node>);
impl Arena {
    fn add(&mut self, make: impl FnOnce(&mut Arena) -> Node) -> usize {
        let id = self.0.len();
        self.0.push(Node::Chance {
            denominator: 1.,
            children: vec![],
        });
        let node = make(self);
        self.0[id] = node;
        id
    }
    fn continuation(
        &mut self,
        model: &TurnTree,
        tree: &Tree,
        idx: usize,
        source: usize,
        board: [Card; 4],
        river: Option<(usize, Card)>,
    ) -> usize {
        self.add(|a| {
            let n = &tree.nodes()[idx];
            let half = f64::from(tree.pot) / 2.;
            match n.kind {
                Kind::Decision(seat) => Node::Decision {
                    site: FlopSite::AfterTurnCard {
                        flop_terminal: source,
                        turn_card: board[3],
                        site: river.map_or(PublicNode::Turn(idx), |(t, card)| PublicNode::River {
                            turn_terminal: t,
                            card,
                            node: idx,
                        }),
                    },
                    seat,
                    actions: n.edges.iter().map(|e| e.0).collect(),
                    children: n
                        .edges
                        .iter()
                        .map(|e| a.continuation(model, tree, e.1, source, board, river))
                        .collect(),
                },
                Kind::Folded(seat) => Node::Fold {
                    seat,
                    amount: half + f64::from(n.paid[seat]),
                },
                Kind::Showdown => {
                    if let Some((_, card)) = river {
                        Node::Show {
                            board: [board[0], board[1], board[2], board[3], card],
                            amount: half + f64::from(n.paid[0]),
                        }
                    } else {
                        Node::Chance {
                            denominator: 44.,
                            children: (0..52)
                                .filter_map(|card| {
                                    let e = model.river_edge(idx, card)?;
                                    let id = if let Some(r) = e.betting {
                                        a.continuation(
                                            model,
                                            r,
                                            0,
                                            source,
                                            board,
                                            Some((idx, card)),
                                        )
                                    } else {
                                        a.add(|_| Node::Show {
                                            board: [board[0], board[1], board[2], board[3], card],
                                            amount: half + f64::from(e.matched_turn),
                                        })
                                    };
                                    Some((card, id))
                                })
                                .collect(),
                        }
                    }
                }
            }
        })
    }
    pub(crate) fn turn_root(&mut self, model: &TurnTree) -> usize {
        self.continuation(model, &model.turn, 0, usize::MAX, model.board, None)
    }
    pub(crate) fn flop(&mut self, model: &FlopTree, idx: usize) -> Result<usize, String> {
        let id = self.0.len();
        self.0.push(Node::Chance {
            denominator: 1.,
            children: vec![],
        });
        let b = model.board();
        let n = &model.flop.nodes()[idx];
        let half = f64::from(model.flop.pot) / 2.;
        self.0[id] = match n.kind {
            Kind::Decision(seat) => Node::Decision {
                site: FlopSite::Flop(idx),
                seat,
                actions: n.edges.iter().map(|e| e.0).collect(),
                children: n
                    .edges
                    .iter()
                    .map(|e| self.flop(model, e.1))
                    .collect::<Result<_, _>>()?,
            },
            Kind::Folded(seat) => Node::Fold {
                seat,
                amount: half + f64::from(n.paid[seat]),
            },
            Kind::Showdown => {
                let mut ch = Vec::with_capacity(49);
                for t in 0..52 {
                    let Some(e) = model.turn_edge(idx, t) else {
                        continue;
                    };
                    let four = [b[0], b[1], b[2], t];
                    let at = if let Some(tree) = model.turn_tree(idx, t)? {
                        self.continuation(&tree, &tree.turn, 0, idx, four, None)
                    } else {
                        self.add(|a| Node::Chance {
                            denominator: 44.,
                            children: (0..52)
                                .filter(|r| !four.contains(r))
                                .map(|r| {
                                    (
                                        r,
                                        a.add(|_| Node::Show {
                                            board: [b[0], b[1], b[2], t, r],
                                            amount: half + f64::from(e.matched_flop),
                                        }),
                                    )
                                })
                                .collect(),
                        })
                    };
                    ch.push((t, at));
                }
                Node::Chance {
                    denominator: 45.,
                    children: ch,
                }
            }
        };
        Ok(id)
    }
}

type ShowdownRanks = RefCell<HashMap<([Card; 2], Combo), u32>>;

struct Walk<'a> {
    nodes: &'a [Node],
    ranks: &'a ShowdownRanks,
    policy: &'a Policy<'a>,
    hero: usize,
    hand: Combo,
    best: bool,
}
impl Walk<'_> {
    fn showdown_rank(&self, board: [Card; 5], hand: Combo) -> u32 {
        // Every terminal in this arena shares its flop. Betting paths with
        // the same runout must not recalculate the seven-card rank.
        let mut runout = [board[3], board[4]];
        runout.sort_unstable();
        *self
            .ranks
            .borrow_mut()
            .entry((runout, hand))
            .or_insert_with(|| rank(board, hand))
    }

    fn mix(
        &self,
        site: FlopSite,
        p: usize,
        hand: Combo,
        actions: &[Action],
    ) -> Result<Vec<f64>, String> {
        let q = (self.policy)(site, p, hand, actions);
        if q.len() != actions.len()
            || q.iter().any(|v| !v.is_finite() || *v < 0.)
            || (q.iter().sum::<f64>() - 1.).abs() > 1e-9
        {
            return Err("invalid flop policy distribution".into());
        }
        Ok(q)
    }
    fn run(&self, i: usize, other: &[Hand]) -> Result<f64, String> {
        if other.is_empty() {
            return Ok(0.);
        }
        Ok(match &self.nodes[i] {
            Node::Fold { seat, amount } => {
                (if *seat == self.hero {
                    -*amount
                } else {
                    *amount
                }) * other.iter().map(|h| h.1).sum::<f64>()
            }
            Node::Show { board, amount } => {
                let own = self.showdown_rank(*board, self.hand);
                amount
                    * other
                        .iter()
                        .map(|&(h, w)| match own.cmp(&self.showdown_rank(*board, h)) {
                            Ordering::Greater => w,
                            Ordering::Equal => 0.,
                            Ordering::Less => -w,
                        })
                        .sum::<f64>()
            }
            Node::Chance {
                denominator,
                children,
            } => {
                let mut value = 0.;
                for &(c, child) in children {
                    if self.hand.contains(&c) {
                        continue;
                    }
                    let live: Vec<_> = other
                        .iter()
                        .copied()
                        .filter(|h| !h.0.contains(&c))
                        .collect();
                    value += self.run(child, &live)? / denominator;
                }
                value
            }
            Node::Decision {
                site,
                seat,
                actions,
                children,
            } if *seat == self.hero => {
                // One action after aggregating compatible hidden hands, never max per hidden card.
                if self.best {
                    let mut best = f64::NEG_INFINITY;
                    for &child in children {
                        best = best.max(self.run(child, other)?);
                    }
                    best
                } else {
                    let p = self.mix(*site, *seat, self.hand, actions)?;
                    let mut v = 0.;
                    for (&child, p) in children.iter().zip(p) {
                        if p > 0. {
                            v += p * self.run(child, other)?;
                        }
                    }
                    v
                }
            }
            Node::Decision {
                site,
                seat,
                actions,
                children,
            } => {
                let mut split = vec![vec![]; children.len()];
                for &(h, w) in other {
                    for (branch, p) in split.iter_mut().zip(self.mix(*site, *seat, h, actions)?) {
                        if p > 0. && w * p > 0. {
                            branch.push((h, w * p));
                        }
                    }
                }
                let mut v = 0.;
                for (&child, range) in children.iter().zip(split) {
                    v += self.run(child, &range)?;
                }
                v
            }
        })
    }
}
pub fn evaluate_flop(
    model: &FlopTree,
    ranges: [&[Hand]; 2],
    policy: &Policy<'_>,
    pair_node_budget: usize,
) -> Result<Values, String> {
    let board_mask = model.board().iter().fold(0u64, |m, c| m | (1u64 << c));
    let rows = [
        checked_hands(ranges[0], board_mask)?,
        checked_hands(ranges[1], board_mask)?,
    ];
    let work = rows[0]
        .len()
        .checked_mul(rows[1].len())
        .and_then(|n| n.checked_mul(model.expanded_nodes))
        .ok_or("flop fixed-policy size overflow")?;
    if work > pair_node_budget || model.expanded_nodes > 250_000 {
        return Err("flop fixed-policy budget exceeded".into());
    }
    let mass: f64 = rows[0]
        .iter()
        .flat_map(|a| {
            rows[1]
                .iter()
                .filter(move |b| mask(a.0) & mask(b.0) == 0)
                .map(move |b| a.1 * b.1)
        })
        .sum();
    if mass <= 0. {
        return Err("no compatible positive deal mass".into());
    }
    let mut arena = Arena(Vec::with_capacity(model.expanded_nodes));
    let root = arena.flop(model, 0)?;
    if arena.0.len() != model.expanded_nodes {
        return Err(format!(
            "flop topology count mismatch: {} != {}",
            arena.0.len(),
            model.expanded_nodes
        ));
    }
    let mut v = Values {
        ev: [0.; 2],
        best_response: [0.; 2],
        half_nashconv: 0.,
    };
    let ranks = ShowdownRanks::default();
    for hero in 0..2 {
        for &(hand, w) in &rows[hero] {
            let other: Vec<_> = rows[1 - hero]
                .iter()
                .copied()
                .filter(|h| mask(h.0) & mask(hand) == 0)
                .collect();
            let mut cursor = Walk {
                nodes: &arena.0,
                ranks: &ranks,
                policy,
                hero,
                hand,
                best: false,
            };
            v.ev[hero] += (w / mass) * cursor.run(root, &other)?;
            cursor.best = true;
            v.best_response[hero] += (w / mass) * cursor.run(root, &other)?;
        }
    }
    v.half_nashconv = (v.best_response[0] + v.best_response[1]) / 2.;
    Ok(v)
}

#[cfg(test)]
mod factored_flop_tests {
    use super::*;
    use crate::{
        cards::{card, combo},
        frozen_flop::{audit_frozen_flop, evaluate_frozen_flop},
        ir::Rules,
    };

    #[test]
    fn real_three_street_factored_rows_match_exact_hidden_deal_oracle() {
        let board = ["2c", "3d", "7h"].map(|s| card(s).unwrap());
        let h = [
            ["AcAd", "QcQd", "9c9d", "8h8s"].map(|s| combo(s).unwrap()),
            ["KcKd", "AcKs", "JcJd", "6h6s"].map(|s| combo(s).unwrap()),
        ];
        let w = [[1., 0.5, 0.4, 0.9], [1., 0.25, 0.5, 0.6]];
        let r = [
            h[0].into_iter().zip(w[0]).collect::<Vec<_>>(),
            h[1].into_iter().zip(w[1]).collect::<Vec<_>>(),
        ];
        let policy = |site: FlopSite, p: usize, hand: Combo, actions: &[Action]| {
            let size = match site {
                FlopSite::Flop(i) => i,
                FlopSite::AfterTurnCard {
                    flop_terminal,
                    turn_card,
                    site,
                } => {
                    flop_terminal * 13
                        + usize::from(turn_card) * 7
                        + match site {
                            PublicNode::Turn(i) => i,
                            PublicNode::River {
                                turn_terminal,
                                card,
                                node,
                            } => turn_terminal * 3 + usize::from(card) * 5 + node,
                        }
                }
            } + p
                + usize::from(hand[0]) * 3
                + usize::from(hand[1]);
            let mut z: Vec<_> = (0..actions.len())
                .map(|i| ((size + i * 7) % 13) as f64)
                .collect();
            let mut total: f64 = z.iter().sum();
            if total == 0. {
                z[0] = 1.;
                total = 1.;
            }
            for a in &mut z {
                *a /= total;
            }
            z
        };
        for (stack, first, rest) in [(300, 5000, 2500), (70, 10000, 10000)] {
            let menu = |size| Rules {
                pot: 200,
                stacks: [stack; 2],
                minimum: 10,
                raise_cap: 0,
                bets: [vec![size], vec![]],
                raises: [vec![], vec![]],
            };
            let model =
                FlopTree::build(board, &menu(first), &menu(rest), &menu(rest), 100_000).unwrap();
            let result =
                evaluate_frozen_flop(&model, [&h[0], &h[1]], [&w[0], &w[1]], &policy).unwrap();
            let outcome = evaluate_flop(&model, [&r[0], &r[1]], &policy, 2_000_000).unwrap();
            let new = audit_frozen_flop(&model, [&h[0], &h[1]], [&w[0], &w[1]], &policy).unwrap();
            for p in 0..2 {
                close(new.ev[p], outcome.ev[p], 0);
                close(new.best_response[p], outcome.best_response[p], 0);
            }
            close(new.half_nashconv, outcome.half_nashconv, 0);
            if stack == 300 {
                let extras = [
                    [("AhKh", 0.6), ("ThJh", 0.4), ("5c5d", 0.8), ("4h4s", 0.8)],
                    [("AsQs", 0.7), ("TcTd", 0.2), ("8c8d", 0.4), ("5h5s", 0.3)],
                ];
                let ext: [Vec<Hand>; 2] = std::array::from_fn(|p| {
                    r[p].iter()
                        .copied()
                        .chain(extras[p].into_iter().map(|(s, w)| (combo(s).unwrap(), w)))
                        .collect()
                });
                let hands = ext
                    .each_ref()
                    .map(|r| r.iter().map(|x| x.0).collect::<Vec<_>>());
                let weights = ext
                    .each_ref()
                    .map(|r| r.iter().map(|x| x.1).collect::<Vec<_>>());
                let got = audit_frozen_flop(
                    &model,
                    [&hands[0], &hands[1]],
                    [&weights[0], &weights[1]],
                    &policy,
                )
                .unwrap();
                let exact = evaluate_flop(&model, [&ext[0], &ext[1]], &policy, 4_000_000).unwrap();
                for p in 0..2 {
                    close(got.ev[p], exact.ev[p], 0);
                    close(got.best_response[p], exact.best_response[p], 0);
                }
                close(got.half_nashconv, exact.half_nashconv, 0);
                println!(
                    "8x8 frozen half NashConv {}, independent oracle {}",
                    got.half_nashconv, exact.half_nashconv
                );
            }
            let total: f64 = r[0]
                .iter()
                .flat_map(|a| {
                    r[1].iter()
                        .filter(move |b| mask(a.0) & mask(b.0) == 0)
                        .map(move |b| a.1 * b.1)
                })
                .sum();
            let mut arena = Arena(vec![]);
            arena.flop(&model, 0).unwrap();
            let ranks = ShowdownRanks::default();
            let mut checks = 0;
            fn close(actual: f64, expected: f64, node: usize) {
                assert!(
                    (actual - expected).abs() < 1e-9,
                    "node {node}: {actual} != {expected}"
                );
            }
            for p in 0..2 {
                close(
                    w[p].iter()
                        .zip(&result[0].counterfactual[p])
                        .map(|(w, v)| w * v)
                        .sum::<f64>()
                        / total,
                    outcome.ev[p],
                    0,
                );
                for (j, &hand) in h[p].iter().enumerate() {
                    let walk = Walk {
                        nodes: &arena.0,
                        ranks: &ranks,
                        policy: &policy,
                        hero: p,
                        hand,
                        best: false,
                    };
                    let range: Vec<_> = r[1 - p]
                        .iter()
                        .copied()
                        .filter(|(v, _)| mask(*v) & mask(hand) == 0)
                        .collect();
                    fn compare(
                        walk: &Walk<'_>,
                        trace: &[crate::frozen_river::FrozenNode],
                        i: usize,
                        j: usize,
                        other: &[Hand],
                        blocked: bool,
                        checks: &mut usize,
                    ) {
                        let p = walk.hero;
                        let expected = if blocked {
                            0.
                        } else {
                            walk.run(i, other).unwrap()
                        };
                        close(trace[i].counterfactual[p][j], expected, i);
                        *checks += 1;
                        match &walk.nodes[i] {
                            Node::Chance { children, .. } => {
                                for &(card, child) in children {
                                    let live: Vec<_> = other
                                        .iter()
                                        .copied()
                                        .filter(|h| !h.0.contains(&card))
                                        .collect();
                                    compare(
                                        walk,
                                        trace,
                                        child,
                                        j,
                                        &live,
                                        blocked || walk.hand.contains(&card),
                                        checks,
                                    );
                                }
                            }
                            Node::Decision {
                                site,
                                seat,
                                children,
                                actions,
                            } => {
                                for (a, &child) in children.iter().enumerate() {
                                    if p == *seat {
                                        let expected = if blocked {
                                            0.
                                        } else {
                                            walk.run(child, other).unwrap()
                                        };
                                        close(trace[i].actions[a][j], expected, i);
                                        *checks += 1;
                                        compare(walk, trace, child, j, other, blocked, checks);
                                    } else {
                                        let next: Vec<_> = other
                                            .iter()
                                            .map(|&(h, w)| {
                                                (
                                                    h,
                                                    w * walk.mix(*site, *seat, h, actions).unwrap()
                                                        [a],
                                                )
                                            })
                                            .filter(|h| h.1 > 0.)
                                            .collect();
                                        compare(walk, trace, child, j, &next, blocked, checks);
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                    compare(&walk, &result, 0, j, &range, false, &mut checks);
                }
            }
            assert!(checks >= model.expanded_nodes * 8);
            println!(
                "stack {stack}: {} public nodes; {checks} independent per-hand node/action checks",
                model.expanded_nodes
            );
        }
        let menu = Rules {
            pot: 200,
            stacks: [70; 2],
            minimum: 10,
            raise_cap: 0,
            bets: [vec![], vec![]],
            raises: [vec![], vec![]],
        };
        let model = FlopTree::build(board, &menu, &menu, &menu, 100_000).unwrap();
        assert!(
            evaluate_frozen_flop(&model, [&h[0], &h[1]], [&w[0], &w[1]], &|_, _, _, _| vec![])
                .is_err()
        );
    }
}
