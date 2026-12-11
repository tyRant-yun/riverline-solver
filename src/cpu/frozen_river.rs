//! Exact reach-factored river evaluation, including reusable terminal rank plans.
use crate::{
    cards::{Card, Combo},
    ir::{Kind, Tree},
    terminal_mass::RiverTerminalPlan,
};
pub type SeatRows = [Vec<f64>; 2];
pub type PolicyRows = Vec<Vec<f64>>;
#[derive(Default)]
pub struct FrozenNode {
    /// Per seat/hand numerator in centered cbb, conditioned on opponents'
    /// action-to-node reach only (never multiplied by the hero's own reach).
    pub counterfactual: SeatRows,
    /// Only the acting seat has action rows (one vector per action).
    pub actions: Vec<Vec<f64>>,
}
pub fn evaluate_frozen_river(
    tree: &Tree,
    board: [Card; 5],
    hands: [&[Combo]; 2],
    reach: [&[f64]; 2],
    strategy: &[PolicyRows],
) -> Result<Vec<FrozenNode>, String> {
    let plans = [
        RiverTerminalPlan::new(board, hands[0], hands[1])?,
        RiverTerminalPlan::new(board, hands[1], hands[0])?,
    ];
    evaluate_with_plans(tree, hands, reach, strategy, &plans)
}

pub(crate) fn evaluate_with_plans(
    tree: &Tree,
    hands: [&[Combo]; 2],
    reach: [&[f64]; 2],
    strategy: &[PolicyRows],
    plans: &[RiverTerminalPlan; 2],
) -> Result<Vec<FrozenNode>, String> {
    let n = tree.nodes().len();
    let hands_total = hands[0].len().saturating_add(hands[1].len());
    if n == 0 || n > 8_192 || n.saturating_mul(hands_total) > 1_000_000 || strategy.len() != n {
        return Err("frozen river evaluation shape/budget exceeded".into());
    }
    for p in 0..2 {
        if reach[p].len() != hands[p].len()
            || reach[p]
                .iter()
                .any(|&w| !w.is_finite() || !(0. ..=1.).contains(&w))
        {
            return Err("invalid initial river reach".into());
        }
    }
    for (node, rows) in tree.nodes().iter().zip(strategy) {
        if let Kind::Decision(p) = node.kind {
            if rows.len() != hands[p].len()
                || rows.iter().any(|row| {
                    row.len() != node.edges.len()
                        || row
                            .iter()
                            .any(|&w| !w.is_finite() || !(0. ..=1.).contains(&w))
                        || (row.iter().sum::<f64>() - 1.).abs() > 1e-12
                })
            {
                return Err("invalid frozen strategy row".into());
            }
        } else if !rows.is_empty() {
            return Err("terminal cannot have strategy rows".into());
        }
    }
    let mut traces: Vec<_> = (0..n).map(|_| FrozenNode::default()).collect();
    struct Pass<'a> {
        tree: &'a Tree,
        plans: &'a [RiverTerminalPlan; 2],
        strategy: &'a [PolicyRows],
        traces: &'a mut [FrozenNode],
    }
    impl Pass<'_> {
        fn visit(&mut self, i: usize, reach: [&[f64]; 2]) -> Result<SeatRows, String> {
            let node = &self.tree.nodes()[i];
            let value = if let Kind::Decision(p) = node.kind {
                let q = 1 - p;
                let mut v = reach.map(|r| vec![0.; r.len()]);
                let mut actions = Vec::with_capacity(node.edges.len());
                for (a, &(_, id)) in node.edges.iter().enumerate() {
                    let w: Vec<_> = reach[p]
                        .iter()
                        .zip(&self.strategy[i])
                        .map(|(&r, row)| r * row[a])
                        .collect();
                    let mut next = reach;
                    next[p] = &w;
                    let mut child = self.visit(id, next)?;
                    for (h, &ch) in child[p].iter().enumerate() {
                        v[p][h] += self.strategy[i][h][a] * ch;
                    }
                    for (dst, &ch) in v[q].iter_mut().zip(&child[q]) {
                        *dst += ch;
                    }
                    actions.push(std::mem::take(&mut child[p]));
                }
                self.traces[i].actions = actions;
                v
            } else {
                let matched = node.paid[0].min(node.paid[1]);
                let amount = f64::from(self.tree.pot) / 2. + f64::from(matched);
                let arr = self.plans[0].evaluate(reach[1])?;
                let brr = self.plans[1].evaluate(reach[0])?;
                [arr, brr].map_indexed(|p, rows| {
                    rows.into_iter()
                        .map(|r| match node.kind {
                            Kind::Folded(f) => {
                                if f == p {
                                    -amount * r.compatible
                                } else {
                                    amount * r.compatible
                                }
                            }
                            Kind::Showdown => amount * r.showdown(),
                            Kind::Decision(_) => unreachable!(),
                        })
                        .collect()
                })
            };
            self.traces[i].counterfactual = value.clone();
            Ok(value)
        }
    }
    Pass {
        tree,
        plans,
        strategy,
        traces: &mut traces,
    }
    .visit(0, reach)?;
    Ok(traces)
}

trait SeatMap<T> {
    fn map_indexed<U>(self, f: impl FnMut(usize, T) -> U) -> [U; 2];
}
impl<T> SeatMap<T> for [T; 2] {
    fn map_indexed<U>(self, mut f: impl FnMut(usize, T) -> U) -> [U; 2] {
        let [a, b] = self;
        [f(0, a), f(1, b)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        cards::{card, combo, rank},
        ir::Rules,
    };

    fn oracle(
        tree: &Tree,
        i: usize,
        seat: usize,
        ranks: [u32; 2],
        hand_ids: [usize; 2],
        policy: &[PolicyRows],
    ) -> f64 {
        let n = &tree.nodes()[i];
        let half = f64::from(tree.pot) / 2.;
        match n.kind {
            Kind::Folded(p) => {
                let value = half + f64::from(n.paid[p]);
                if seat == p {
                    -value
                } else {
                    value
                }
            }
            Kind::Showdown => {
                let value = half + f64::from(n.paid[seat]);
                match ranks[seat].cmp(&ranks[1 - seat]) {
                    std::cmp::Ordering::Greater => value,
                    std::cmp::Ordering::Less => -value,
                    std::cmp::Ordering::Equal => 0.,
                }
            }
            Kind::Decision(p) => n
                .edges
                .iter()
                .zip(&policy[i][hand_ids[p]])
                .map(|(&(_, child), &w)| w * oracle(tree, child, seat, ranks, hand_ids, policy))
                .sum(),
        }
    }
    #[test]
    fn frozen_actions_and_every_hand_match_independent_pair_walk() {
        let cfg = Rules {
            pot: 199,
            stacks: [70, 200],
            minimum: 10,
            raise_cap: 1,
            bets: [vec![1500, 3000], vec![1500, 3000]],
            raises: [vec![1250, 10000], vec![2500, 10000]],
        };
        let tree = Tree::build(&cfg).unwrap();
        let h = [
            ["AcAd", "7c8c", "2c8s", "QdTs", "6h6s", "AhTh"]
                .map(|x| combo(x).unwrap())
                .to_vec(),
            ["KcKd", "Kc9c", "8cQs", "QdTs", "AhKh"]
                .map(|x| combo(x).unwrap())
                .to_vec(),
        ];
        let init = [
            vec![1., 0.4, 0.5, 0.2, 0., 0.9],
            vec![0.15, 0.3, 0.57, 0.4, 0.95],
        ];
        let mut row_count = 0;
        for board in [
            ["2c", "3d", "7h", "9s", "Jc"],
            ["As", "Ks", "Qs", "Js", "Ts"],
        ]
        .map(|b| b.map(|c| card(c).unwrap()))
        {
            for salt in 0..4 {
                let policy: Vec<PolicyRows> = tree
                    .nodes()
                    .iter()
                    .enumerate()
                    .map(|(i, n)| {
                        let Kind::Decision(p) = n.kind else {
                            return vec![];
                        };
                        (0..h[p].len())
                            .map(|j| {
                                let mut w: Vec<_> = (0..n.edges.len())
                                    .map(|a| ((a + j * 3 + i * 7 + salt) % 7) as f64)
                                    .collect();
                                let total = w.iter().sum::<f64>();
                                if total > 0. {
                                    w.iter_mut().for_each(|x| *x /= total);
                                } else {
                                    w[0] = 1.;
                                }
                                w
                            })
                            .collect()
                    })
                    .collect();
                let ev = evaluate_frozen_river(
                    &tree,
                    board,
                    [&h[0], &h[1]],
                    [&init[0], &init[1]],
                    &policy,
                )
                .unwrap();
                let mut pending = vec![(0, init.clone())];
                while let Some((i, mass)) = pending.pop() {
                    let node = &tree.nodes()[i];
                    let mut joint_ev = [0.; 2];
                    for hero in 0..2 {
                        for (hi, hand) in h[hero].iter().enumerate() {
                            let expected = |start: usize| {
                                if hand.iter().any(|c| board.contains(c)) {
                                    return 0.;
                                }
                                h[1 - hero]
                                    .iter()
                                    .enumerate()
                                    .filter(|(_, op)| {
                                        op.iter().all(|c| !board.contains(c) && !hand.contains(c))
                                    })
                                    .map(|(oi, opp)| {
                                        let mut ranks = [0; 2];
                                        let mut ids = [0; 2];
                                        ranks[hero] = rank(board, *hand);
                                        ranks[1 - hero] = rank(board, *opp);
                                        ids[hero] = hi;
                                        ids[1 - hero] = oi;
                                        mass[1 - hero][oi]
                                            * oracle(&tree, start, hero, ranks, ids, &policy)
                                    })
                                    .sum::<f64>()
                            };
                            let f = ev[i].counterfactual[hero][hi];
                            assert!(
                                (f - expected(i)).abs() < 1e-9,
                                "node={i} seat={hero} hand={hi}"
                            );
                            joint_ev[hero] += mass[hero][hi] * f;
                            row_count += 1;
                            if matches!(node.kind,Kind::Decision(p) if p==hero) {
                                for (a, &(_, child)) in node.edges.iter().enumerate() {
                                    assert!((ev[i].actions[a][hi] - expected(child)).abs() < 1e-9);
                                    row_count += 1;
                                }
                            }
                        }
                    }
                    assert!(
                        (joint_ev[0] + joint_ev[1]).abs() < 1e-9,
                        "failed conservation at {i}"
                    );
                    if let Kind::Decision(p) = node.kind {
                        for (a, &(_, child)) in node.edges.iter().enumerate() {
                            let mut m = mass.clone();
                            for (j, w) in m[p].iter_mut().enumerate() {
                                *w *= policy[i][j][a];
                            }
                            pending.push((child, m));
                        }
                    }
                }
            }
        }
        assert!(row_count > 1_000);
        println!("validated {row_count} per-hand node/action CFVs");
    }
}
