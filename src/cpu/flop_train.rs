//! Bounded simultaneous CFR+ over a real three-street public tree.
//! The separate fixed-policy oracle scores the trained average afterward.
use crate::{
    cards::{mask, rank, Combo},
    flop_policy::{evaluate_flop, Arena, FlopSite, Node},
    ir::three_street::FlopTree,
    turn_policy::{checked_hands, Values},
};
use std::cmp::Ordering;
use std::collections::BTreeMap;

type Hand = (Combo, f64);
struct Deal {
    index: [usize; 2],
    dead: u64,
    mass: f64,
    // Negative, tie, or positive for each unordered final two cards.
    // Returned chips and amounts stay on the public node, not per pair.
    showdown: Box<[i8; 52 * 52]>,
}
fn runout_key(a: u8, b: u8) -> usize {
    usize::from(a.min(b)) * 52 + usize::from(a.max(b))
}

/// Allocation payload and node-visit counts for a bounded diagnostic only.
#[derive(Debug)]
pub struct FlopShape {
    pub nodes: usize,
    pub pairs: usize,
    pub pair_node_upper_bound: usize,
    pub exact_pair_node_visits: usize,
    pub showdown_bytes: usize,
    pub arena_payload_bytes: usize,
    pub policy_banks_bytes: usize,
    pub forced_decisions: usize,
}

pub fn diagnose_flop_shape(model: &FlopTree, ranges: [&[Hand]; 2]) -> Result<FlopShape, String> {
    let board_mask = model.board().iter().fold(0u64, |m, c| m | (1u64 << c));
    let rows = [
        checked_hands(ranges[0], board_mask)?,
        checked_hands(ranges[1], board_mask)?,
    ];
    if rows.iter().any(|r| r.is_empty() || r.len() > 32) || model.expanded_nodes > 250_000 {
        return Err("shape diagnostic supports 1..=32 hands per seat and 250000 nodes".into());
    }
    let mut by_turn = [0; 52];
    let mut by_runout = [0; 52 * 52];
    let mut pairs = 0;
    for &(h0, w0) in &rows[0] {
        for &(h1, w1) in &rows[1] {
            if mask(h0) & mask(h1) != 0 {
                continue;
            }
            if w0 * w1 <= 0. {
                return Err("compatible pair mass underflow".into());
            }
            pairs += 1;
            let forbidden = mask(h0) | mask(h1) | board_mask;
            for t in 0..52 {
                if forbidden & (1u64 << t) != 0 {
                    continue;
                }
                by_turn[usize::from(t)] += 1;
                for r in t + 1..52 {
                    if forbidden & (1u64 << r) == 0 {
                        by_runout[runout_key(t, r)] += 1;
                    }
                }
            }
        }
    }
    if pairs == 0 {
        return Err("no compatible positive flop deal".into());
    }
    let mut arena = Arena(Vec::with_capacity(model.expanded_nodes));
    if arena.flop(model, 0)? != 0 || arena.0.len() != model.expanded_nodes {
        return Err("flop diagnostic topology mismatch".into());
    }
    let mut shape = FlopShape {
        nodes: arena.0.len(),
        pairs,
        pair_node_upper_bound: rows[0].len() * rows[1].len() * arena.0.len(),
        exact_pair_node_visits: 0,
        showdown_bytes: pairs * 52 * 52,
        arena_payload_bytes: arena.0.capacity() * size_of::<Node>(),
        policy_banks_bytes: 4 * arena.0.len() * size_of::<Vec<f64>>(),
        forced_decisions: 0,
    };
    let mut pending = vec![(0, [None, None], 0)];
    while let Some((i, run, street)) = pending.pop() {
        shape.exact_pair_node_visits += match run {
            [Some(t), Some(r)] => by_runout[runout_key(t, r)],
            [Some(t), None] => by_turn[usize::from(t)],
            [None, None] => pairs,
            [None, Some(_)] => return Err("invalid diagnostic chance path".into()),
        };
        match &arena.0[i] {
            Node::Decision {
                seat,
                actions,
                children,
                ..
            } => {
                shape.arena_payload_bytes += actions.capacity() * size_of::<crate::ir::Action>()
                    + children.capacity() * size_of::<usize>();
                if actions.len() == 1 {
                    shape.forced_decisions += 1;
                } else {
                    shape.policy_banks_bytes +=
                        4 * actions.len() * rows[*seat].len() * size_of::<f64>();
                }
                pending.extend(children.iter().map(|&child| (child, run, street)));
            }
            Node::Chance { children, .. } => {
                if street >= 2 {
                    return Err("excess chance depth in flop diagnostic".into());
                }
                shape.arena_payload_bytes += children.capacity() * size_of::<(u8, usize)>();
                pending.extend(children.iter().map(|&(c, child)| {
                    let mut next = run;
                    next[street] = Some(c);
                    (child, next, street + 1)
                }));
            }
            Node::Fold { .. } | Node::Show { .. } => {}
        }
    }
    Ok(shape)
}

pub struct FlopTrainer<'a> {
    model: &'a FlopTree,
    arena: Arena,
    rows: [Vec<Hand>; 2],
    deals: Vec<Deal>,
    regret: Vec<Vec<f64>>,
    average: Vec<Vec<f64>>,
    rounds: usize,
    budget: usize,
}
fn normalize(row: &[f64]) -> Vec<f64> {
    let total = row.iter().sum::<f64>();
    if total > 0. {
        row.iter().map(|&v| v / total).collect()
    } else {
        vec![1. / row.len() as f64; row.len()]
    }
}
struct Step<'a> {
    nodes: &'a [Node],
    deal: &'a Deal,
    mix: &'a [Vec<f64>],
    delta: &'a mut [Vec<f64>],
    avg: &'a mut [Vec<f64>],
    iteration: f64,
    active: Option<usize>,
}
impl Step<'_> {
    fn visit(&mut self, i: usize, chance: f64, reach: [f64; 2]) -> f64 {
        match &self.nodes[i] {
            Node::Fold { seat, amount } => {
                if *seat == 0 {
                    -*amount
                } else {
                    *amount
                }
            }
            Node::Show { board, amount } => {
                match self.deal.showdown[runout_key(board[3], board[4])] {
                    -1 => -*amount,
                    1 => *amount,
                    _ => 0.,
                }
            }
            Node::Chance {
                denominator,
                children,
            } => {
                let mut v = 0.;
                for &(c, j) in children {
                    if self.deal.dead & (1u64 << c) == 0 {
                        v += self.visit(j, chance / denominator, reach) / denominator;
                    }
                }
                v
            }
            Node::Decision { seat, children, .. } => {
                let p = *seat;
                let k = children.len();
                if k == 1 {
                    // Forced choices carry their reach unchanged and cannot gain regret.
                    return self.visit(children[0], chance, reach);
                }
                let off = self.deal.index[p] * k;
                let probs = &self.mix[i][off..off + k];
                let mut local = [0.; 16];
                let mut heap;
                let vals = if k <= local.len() {
                    &mut local[..k]
                } else {
                    heap = vec![0.; k];
                    &mut heap[..]
                };
                let mut mean = 0.;
                for ((&j, &prob), dst) in children.iter().zip(probs).zip(vals.iter_mut()) {
                    let mut next = reach;
                    next[p] *= prob;
                    let x = self.visit(j, chance, next);
                    *dst = x;
                    mean += prob * x;
                }
                let w = self.deal.mass * chance;
                let sign = if p == 0 { 1. } else { -1. };
                if self.active.is_none_or(|seat| seat == p) {
                    for a in 0..k {
                        self.delta[i][off + a] += sign * w * reach[1 - p] * (vals[a] - mean);
                        self.avg[i][off + a] += self.iteration * w * reach[p] * probs[a];
                    }
                }
                mean
            }
        }
    }
}
impl<'a> FlopTrainer<'a> {
    pub fn new(model: &'a FlopTree, ranges: [&[Hand]; 2], budget: usize) -> Result<Self, String> {
        let board_mask = model.board().iter().fold(0u64, |m, c| m | (1u64 << c));
        let rows = [
            checked_hands(ranges[0], board_mask)?,
            checked_hands(ranges[1], board_mask)?,
        ];
        let work = rows[0]
            .len()
            .checked_mul(rows[1].len())
            .and_then(|n| n.checked_mul(model.expanded_nodes))
            .ok_or("flop trainer work overflow")?;
        if work > budget || work > 1_000_000 || model.expanded_nodes > 250_000 {
            return Err("flop trainer pair-node budget exceeded".into());
        }
        let mut arena = Arena(Vec::with_capacity(model.expanded_nodes));
        if arena.flop(model, 0)? != 0 || arena.0.len() != model.expanded_nodes {
            return Err("flop trainer topology mismatch".into());
        }
        let mut deals = Vec::new();
        for (a, &(ha, wa)) in rows[0].iter().enumerate() {
            for (b, &(hb, wb)) in rows[1].iter().enumerate() {
                if mask(ha) & mask(hb) != 0 {
                    continue;
                }
                let dead = mask(ha) | mask(hb);
                let mass = wa * wb;
                if mass <= 0. {
                    return Err("compatible pair mass underflow".into());
                }
                let mut showdown = Box::new([0i8; 52 * 52]);
                for t in 0..52 {
                    if (dead | board_mask) & (1u64 << t) != 0 {
                        continue;
                    }
                    for r in t + 1..52 {
                        if (dead | board_mask) & (1u64 << r) != 0 {
                            continue;
                        }
                        let [c0, c1, c2] = model.board();
                        let board = [c0, c1, c2, t, r];
                        showdown[runout_key(t, r)] = match rank(board, ha).cmp(&rank(board, hb)) {
                            Ordering::Less => -1,
                            Ordering::Greater => 1,
                            Ordering::Equal => 0,
                        };
                    }
                }
                deals.push(Deal {
                    index: [a, b],
                    dead,
                    mass,
                    showdown,
                });
            }
        }
        if deals.is_empty() {
            return Err("no compatible positive flop deal".into());
        }
        let zero: Vec<_> = arena
            .0
            .iter()
            .map(|n| match n {
                Node::Decision { seat, actions, .. } if actions.len() > 1 => {
                    vec![0.; rows[*seat].len() * actions.len()]
                }
                _ => vec![],
            })
            .collect();
        Ok(Self {
            model,
            arena,
            rows,
            deals,
            regret: zero.clone(),
            average: zero,
            rounds: 0,
            budget,
        })
    }
    pub fn train(&mut self, rounds: usize) -> Result<(), String> {
        self.train_batches(rounds, &[None])
    }
    /// Offline comparison only; one round comprises two complete traversals.
    pub fn train_alternating_reference(&mut self, rounds: usize) -> Result<(), String> {
        self.train_batches(rounds, &[Some(0), Some(1)])
    }
    fn train_batches(&mut self, rounds: usize, passes: &[Option<usize>]) -> Result<(), String> {
        if rounds == 0 || rounds > 100 || self.rounds.saturating_add(rounds) > 20_000 {
            return Err("flop training batch out of bounds".into());
        }
        // Reuse per-batch buffers; topology and legal action widths are immutable.
        let scratch = || {
            self.regret
                .iter()
                .map(|r| vec![0.; r.len()])
                .collect::<Vec<_>>()
        };
        let mut mix = scratch();
        let mut delta = scratch();
        for _ in 0..rounds {
            self.rounds += 1;
            for &active in passes {
                for (i, n) in self.arena.0.iter().enumerate() {
                    delta[i].fill(0.);
                    if let Node::Decision { actions, .. } = n {
                        let k = actions.len();
                        for (row, dst) in self.regret[i].chunks(k).zip(mix[i].chunks_mut(k)) {
                            let total = row.iter().sum::<f64>();
                            if total > 0. {
                                for (&r, d) in row.iter().zip(dst) {
                                    *d = r / total;
                                }
                            } else {
                                dst.fill(1. / k as f64);
                            }
                        }
                    }
                }
                for d in &self.deals {
                    Step {
                        nodes: &self.arena.0,
                        deal: d,
                        mix: &mix,
                        delta: &mut delta,
                        avg: &mut self.average,
                        iteration: self.rounds as f64,
                        active,
                    }
                    .visit(0, 1., [1.; 2]);
                }
                for (r, d) in self
                    .regret
                    .iter_mut()
                    .flatten()
                    .zip(delta.iter().flatten().copied())
                {
                    *r = (*r + d).max(0.);
                }
            }
        }
        Ok(())
    }
    pub fn rounds(&self) -> usize {
        self.rounds
    }
    pub fn audit(&self) -> Result<Values, String> {
        let mut m = BTreeMap::new();
        for (i, n) in self.arena.0.iter().enumerate() {
            if let Node::Decision {
                site,
                seat,
                actions,
                ..
            } = n
            {
                if actions.len() == 1 {
                    continue;
                }
                for (&(hand, _), s) in self.rows[*seat]
                    .iter()
                    .zip(self.average[i].chunks(actions.len()))
                {
                    m.insert((*site, *seat, hand), normalize(s));
                }
            }
        }
        evaluate_flop(
            self.model,
            [&self.rows[0], &self.rows[1]],
            &|s: FlopSite, p, h, actions| {
                if actions.len() == 1 {
                    vec![1.]
                } else {
                    m[&(s, p, h)].clone()
                }
            },
            self.budget,
        )
    }
}

impl FlopTrainer<'_> {
    /// Bounded review snapshot. Keep temporary until its separate audit completes.
    pub fn write_reference(&self, mut out: impl std::io::Write) -> Result<(), String> {
        if self.rounds == 0 {
            return Err("no trained flop strategy to export".into());
        }
        let values = self.audit()?;
        write_flop_snapshot(
            self.model,
            &self.arena,
            [&self.rows[0], &self.rows[1]],
            |i, j, n| Some(&self.average[i][j * n..(j + 1) * n]),
            self.rounds,
            values,
            &mut out,
        )
    }
}

pub(crate) fn write_flop_snapshot<'a>(
    model: &FlopTree,
    arena: &Arena,
    rows: [&[Hand]; 2],
    average_row: impl Fn(usize, usize, usize) -> Option<&'a [f64]>,
    rounds: usize,
    v: Values,
    out: &mut impl std::io::Write,
) -> Result<(), String> {
    use crate::cards::label;
    (|| -> std::io::Result<()> {
        writeln!(out, "flop-policy\t1\t{}", rounds)?;
        writeln!(out, "game\t{}", model.flop.pot)?;
        for c in model.board() {
            writeln!(out, "board\t{c}")?;
        }
        for (p, row) in rows.iter().enumerate() {
            for (i, &(h, w)) in row.iter().enumerate() {
                writeln!(out, "hand\t{p}\t{i}\t{}\t{w}", label(h))?;
            }
        }
        for (i, n) in arena.0.iter().enumerate() {
            match n {
                Node::Decision {
                    seat,
                    actions,
                    children,
                    ..
                } => {
                    writeln!(out, "act\t{i}\t{seat}")?;
                    for (action, child) in actions.iter().zip(children) {
                        let label = match action {
                            crate::ir::Action::Check => "Check".into(),
                            crate::ir::Action::Call => "Call".into(),
                            crate::ir::Action::Fold => "Fold".into(),
                            crate::ir::Action::Bet(amount) => format!("Bet({amount})"),
                            crate::ir::Action::Raise(amount) => format!("Raise({amount})"),
                        };
                        writeln!(out, "action\t{i}\t{child}\t{label}")?;
                    }
                    if actions.len() == 1 {
                        for k in 0..rows[*seat].len() {
                            writeln!(out, "policy\t{i}\t{k}\t1")?;
                        }
                    } else {
                        for k in 0..rows[*seat].len() {
                            write!(out, "policy\t{i}\t{k}")?;
                            let n = actions.len();
                            let probabilities = average_row(i, k, n)
                                .map_or_else(|| vec![1. / n as f64; n], normalize);
                            for p in probabilities {
                                write!(out, "\t{p}")?;
                            }
                            writeln!(out)?;
                        }
                    }
                }
                Node::Chance {
                    denominator,
                    children,
                } => {
                    writeln!(out, "chance\t{i}\t{denominator}")?;
                    for (c, j) in children {
                        writeln!(out, "deal\t{i}\t{c}\t{j}")?;
                    }
                }
                Node::Fold { seat, amount } => writeln!(out, "fold\t{i}\t{seat}\t{amount}")?,
                Node::Show { board, amount } => {
                    write!(out, "show\t{i}\t{amount}")?;
                    for c in board {
                        write!(out, "\t{c}")?;
                    }
                    writeln!(out)?;
                }
            }
        }
        writeln!(
            out,
            "values\t{}\t{}\t{}\t{}\t{}",
            v.ev[0], v.ev[1], v.best_response[0], v.best_response[1], v.half_nashconv
        )?;
        out.flush()
    })()
    .map_err(|e| e.to_string())
}

#[cfg(test)]
mod factored_update_tests {
    use super::*;
    use crate::{
        cards::{card, combo},
        frozen_flop::evaluate_frozen_flop,
        ir::Rules,
    };

    use crate::flop_factored_train::Factored;

    #[test]
    fn factored_flop_updates_match_deal_recurrence_for_each_half_step() {
        let board = ["2c", "3d", "7h"].map(|c| card(c).unwrap());
        let cfg = |size| Rules {
            pot: 200,
            stacks: [300; 2],
            minimum: 10,
            raise_cap: 0,
            bets: [vec![size], vec![]],
            raises: [vec![], vec![]],
        };
        let flop = FlopTree::build(board, &cfg(5000), &cfg(2500), &cfg(2500), 100_000).unwrap();
        let ranges = [
            [("AcAd", 1.), ("QcQd", 0.5), ("9c9d", 0.4), ("8h8s", 0.9)]
                .map(|(c, w)| (combo(c).unwrap(), w)),
            [("KcKd", 1.), ("AcKs", 0.25), ("JcJd", 0.5), ("6h6s", 0.6)]
                .map(|(c, w)| (combo(c).unwrap(), w)),
        ];
        let trainer = FlopTrainer::new(&flop, [&ranges[0], &ranges[1]], 1_000_000).unwrap();
        let hand = trainer
            .rows
            .each_ref()
            .map(|r| r.iter().map(|x| x.0).collect::<Vec<_>>());
        let weight = trainer
            .rows
            .each_ref()
            .map(|r| r.iter().map(|x| x.1).collect::<Vec<_>>());
        let mut regret = trainer.regret.clone();
        let mut sums = trainer.average.clone();
        let mut locations = BTreeMap::new();
        for (i, n) in trainer.arena.0.iter().enumerate() {
            if let Node::Decision { site, .. } = n {
                assert!(locations.insert(*site, i).is_none());
            }
        }
        let initial = hand.each_ref().map(|h| vec![1.; h.len()]);
        let mut checked = 0;
        let mut mixed = 0;
        let mut forced = 0;
        let mut largest = [0f64; 2];
        // Different schedules exercise uniform first pass, one-sided updates, and
        // endogenous mixed strategies after repeatedly applying reference deltas.
        for (iteration, active) in [
            (1, None),
            (2, Some(0)),
            (2, Some(1)),
            (3, None),
            (4, Some(1)),
            (4, Some(0)),
            (5, None),
            (6, Some(0)),
            (6, Some(1)),
        ] {
            let mut mix = trainer.regret.clone();
            for (i, n) in trainer.arena.0.iter().enumerate() {
                if let Node::Decision { actions, .. } = n {
                    let k = actions.len();
                    if k == 1 {
                        forced += 1;
                    }
                    for (r, m) in regret[i].chunks(k).zip(mix[i].chunks_mut(k)) {
                        m.copy_from_slice(&normalize(r));
                        if r.iter().filter(|&&x| x > 1e-9).count() >= 2 {
                            mixed += 1;
                        }
                    }
                }
            }
            let values = evaluate_frozen_flop(
                &flop,
                [&hand[0], &hand[1]],
                [&weight[0], &weight[1]],
                &|site, p, h, a| {
                    if a.len() == 1 {
                        return vec![1.];
                    }
                    let j = hand[p].iter().position(|&x| x == h).unwrap() * a.len();
                    mix[locations[&site]][j..j + a.len()].to_vec()
                },
            )
            .unwrap();
            let mut got_delta = trainer.regret.clone();
            let mut got_avg = trainer.average.clone();
            Factored {
                nodes: &trainer.arena.0,
                rows: [&trainer.rows[0], &trainer.rows[1]],
                mix: &mix,
                values: Some(&values),
                active,
                iteration: f64::from(iteration),
                delta: &mut got_delta,
                avg: &mut got_avg,
                accumulate: false,
                packed: None,
            }
            .visit(0, 1., 0, [&initial[0], &initial[1]]);
            let mut delta = trainer.regret.clone();
            let mut avg = trainer.average.clone();
            for d in &trainer.deals {
                Step {
                    nodes: &trainer.arena.0,
                    deal: d,
                    mix: &mix,
                    delta: &mut delta,
                    avg: &mut avg,
                    iteration: f64::from(iteration),
                    active,
                }
                .visit(0, 1., [1.; 2]);
            }
            for i in 0..trainer.arena.0.len() {
                for j in 0..delta[i].len() {
                    let err = [
                        (got_delta[i][j] - delta[i][j]).abs(),
                        (got_avg[i][j] - avg[i][j]).abs(),
                    ];
                    for k in 0..2 {
                        largest[k] = largest[k].max(err[k]);
                    }
                    assert!(
                        err[0] < 1e-10 && err[1] < 1e-10,
                        "pass {iteration}/{active:?} node {i} cell {j}: {err:?}"
                    );
                    regret[i][j] = (regret[i][j] + delta[i][j]).max(0.);
                    sums[i][j] += avg[i][j];
                    checked += 1;
                }
            }
        }
        assert!(mixed > 0 && forced > 0 && checked > 1_000_000);
        assert!(sums.iter().flatten().any(|&v| v > 0.));
        println!("{checked} paired regret/average cells; {mixed} mixed and {forced} forced node visits; max errors {largest:?}");
    }
}
