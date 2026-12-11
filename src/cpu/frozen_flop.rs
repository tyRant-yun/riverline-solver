//! Bounded, factored frozen flop evaluation. No trainer/admission changes.
use crate::{
    cards::{mask, Card, Combo},
    flop_policy::{Arena, FlopSite, Node},
    frozen_river::{FrozenNode, SeatRows},
    ir::{three_street::FlopTree, Action},
    terminal_mass::{RiverTerminalPlan, TerminalScratch},
    turn_policy::Values,
};
use std::collections::{BTreeSet, HashMap};

pub(crate) type Strategy<'a> = dyn Fn(FlopSite, usize, Combo, &[Action]) -> Vec<f64> + 'a;

type IndexedStrategy<'a> = dyn Fn(usize, usize, &mut [f64]) + 'a;
pub(crate) enum PreparedStrategy<'a> {
    ByCombo(&'a Strategy<'a>),
    ByIndex(&'a IndexedStrategy<'a>),
    Uniform,
}

pub(crate) type DecisionObserver<'a> =
    dyn FnMut(usize, f64, u64, usize, &SeatRows, &[Vec<f64>]) + 'a;

#[derive(Default)]
pub struct SampledTerminalProfile {
    pub fold_count: u64,
    pub show_count: u64,
    pub fold_ns: u128,
    pub show_ns: u128,
}

impl SampledTerminalProfile {
    pub fn merge(&mut self, other: Self) {
        self.fold_count += other.fold_count;
        self.show_count += other.show_count;
        self.fold_ns += other.fold_ns;
        self.show_ns += other.show_ns;
    }
}

pub(crate) type FlopPlanCache = HashMap<[Card; 2], [RiverTerminalPlan; 2]>;

pub fn evaluate_frozen_flop(
    model: &FlopTree,
    hands: [&[Combo]; 2],
    reach: [&[f64]; 2],
    strategy: &Strategy<'_>,
) -> Result<Vec<FrozenNode>, String> {
    Ok(evaluate_pass(model, hands, reach, strategy, None, true)?.1)
}

/// Bounded audit of the same fixed profile. The max is taken per hero hand
/// only after obtaining each action's value over all compatible opponents.
pub fn audit_frozen_flop(
    model: &FlopTree,
    hands: [&[Combo]; 2],
    reach: [&[f64]; 2],
    strategy: &Strategy<'_>,
) -> Result<Values, String> {
    let ev_rows = evaluate_pass(model, hands, reach, strategy, None, false)?.0;
    let mass: f64 = hands[0]
        .iter()
        .zip(reach[0])
        .flat_map(|(&h, &w)| {
            hands[1]
                .iter()
                .zip(reach[1])
                .filter(move |(v, _)| mask(h) & mask(**v) == 0)
                .map(move |(_, &v)| w * v)
        })
        .sum();
    if !mass.is_finite() || mass <= 0. {
        return Err("no compatible weighted flop deals".into());
    }

    let marginal =
        |p: usize, row: &[f64]| row.iter().zip(reach[p]).map(|(&v, &w)| v * w / mass).sum();
    let ev = [marginal(0, &ev_rows[0]), marginal(1, &ev_rows[1])];
    let mut best_response = [0.; 2];
    for p in 0..2 {
        let rows = evaluate_pass(model, hands, reach, strategy, Some(p), false)?.0;
        best_response[p] = marginal(p, &rows[p]);
    }
    Ok(Values {
        ev,
        best_response,
        half_nashconv: (best_response[0] + best_response[1]) / 2.,
    })
}

/// Guarded caller only: evaluate one uniform fixed policy on a moderate whole tree.
/// No regret/average banks and no trace output. This is not a solve.
pub fn audit_uniform_flop_review(
    model: &FlopTree,
    ranges: [&[(Combo, f64)]; 2],
) -> Result<Values, String> {
    let width = ranges[0].len().saturating_add(ranges[1].len());
    if model.expanded_nodes > 200_000 || model.expanded_nodes.saturating_mul(width) > 140_000_000 {
        return Err("uniform review shape/work budget exceeded".into());
    }
    let board = model.board().iter().fold(0u64, |m, c| m | (1 << c));
    let rows = [
        crate::turn_policy::checked_hands(ranges[0], board)?,
        crate::turn_policy::checked_hands(ranges[1], board)?,
    ];
    let combos: [Vec<Combo>; 2] = rows.each_ref().map(|r| r.iter().map(|h| h.0).collect());
    let weights: [Vec<f64>; 2] = rows.each_ref().map(|r| r.iter().map(|h| h.1).collect());
    let mass: f64 = rows[0]
        .iter()
        .flat_map(|&(a, w)| {
            rows[1]
                .iter()
                .filter(move |(b, _)| mask(a) & mask(*b) == 0)
                .map(move |&(_, v)| w * v)
        })
        .sum();
    if !mass.is_finite() || mass <= 0. {
        return Err("invalid uniform review mass".into());
    }
    let mut arena = Arena(Vec::with_capacity(model.expanded_nodes));
    if arena.flop(model, 0)? != 0 || arena.0.len() != model.expanded_nodes {
        return Err("invalid uniform review topology".into());
    }
    let mut plans = FlopPlanCache::new();
    let mut pass = |best| {
        walk_prepared::<false, true>(
            &arena,
            [&combos[0], &combos[1]],
            [&weights[0], &weights[1]],
            PreparedStrategy::Uniform,
            best,
            false,
            &mut plans,
            None,
            0,
            &mut SampledTerminalProfile::default(),
        )
        .map(|u| u.0)
    };
    let marginal = |p: usize, cfv: &[f64]| -> f64 {
        cfv.iter()
            .zip(&weights[p])
            .map(|(&x, &w)| x * w / mass)
            .sum()
    };
    let evrows = pass(None)?;
    let ev = [marginal(0, &evrows[0]), marginal(1, &evrows[1])];
    let b0 = pass(Some(0))?;
    let b1 = pass(Some(1))?;
    let best_response = [marginal(0, &b0[0]), marginal(1, &b1[1])];
    let gap = best_response.iter().sum::<f64>() / 2.;
    if !ev.iter().chain(&best_response).all(|x| x.is_finite())
        || ev.iter().sum::<f64>().abs() > 1e-7
        || gap < -1e-7
    {
        return Err("uniform review accounting failed".into());
    }
    Ok(Values {
        ev,
        best_response,
        half_nashconv: gap.max(0.),
    })
}

fn evaluate_pass(
    model: &FlopTree,
    hands: [&[Combo]; 2],
    reach: [&[f64]; 2],
    strategy: &Strategy<'_>,
    best: Option<usize>,
    trace: bool,
) -> Result<(SeatRows, Vec<FrozenNode>), String> {
    let width = hands[0].len().saturating_add(hands[1].len());
    if model.expanded_nodes > 250_000 || model.expanded_nodes.saturating_mul(width) > 1_000_000 {
        return Err("frozen flop evaluation shape/budget exceeded".into());
    }
    let board_mask = mask([model.board()[0], model.board()[1]]) | (1u64 << model.board()[2]);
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
                    || mask([a, b]) & board_mask != 0
                    || !seen.insert([a.min(b), a.max(b)])
            })
        {
            return Err("invalid frozen flop hand or reach".into());
        }
    }
    let mut arena = Arena(Vec::with_capacity(model.expanded_nodes));
    if arena.flop(model, 0)? != 0 || arena.0.len() != model.expanded_nodes {
        return Err("inconsistent flop node count".into());
    }
    walk_prepared::<false, false>(
        &arena,
        hands,
        reach,
        PreparedStrategy::ByCombo(strategy),
        best,
        trace,
        &mut FlopPlanCache::new(),
        None,
        0,
        &mut SampledTerminalProfile::default(),
    )
}

/// All cards remain indexed in the original physical deck. Inclusion-exclusion
/// checks structural support; small nonzero residuals replay the direct sum.
fn fold_blocker_mass(hero: &[Combo], villain: &[Combo], weights: &[f64], banned: u64) -> Vec<f64> {
    const PAIRS: usize = 1326;
    let key = |[a, b]: Combo| {
        let big = usize::from(a.max(b));
        big * (big - 1) / 2 + usize::from(a.min(b))
    };
    let mut by_card = [0.0; 52];
    let mut counts = [0usize; 52];
    let mut same = [0.0; PAIRS];
    let mut total = 0.0;
    let mut count = 0;
    for (&hand @ [a, b], &w) in villain.iter().zip(weights) {
        if w <= 0. {
            continue;
        }
        total += w;
        count += 1;
        same[key(hand)] = w;
        for c in [a, b] {
            by_card[usize::from(c)] += w;
            counts[usize::from(c)] += 1;
        }
    }
    let cancellation = total * (32. * f64::EPSILON * (count + 1) as f64);
    hero.iter()
        .map(|&h @ [a, b]| {
            if mask(h) & banned != 0 {
                return 0.;
            }
            let a = usize::from(a);
            let b = usize::from(b);
            let overlap = same[key(h)];
            if count + usize::from(overlap > 0.) == counts[a] + counts[b] {
                return 0.;
            }
            let mass = total - by_card[a] - by_card[b] + overlap;
            if mass > cancellation {
                mass
            } else {
                villain
                    .iter()
                    .zip(weights)
                    .filter(|(v, _)| mask(h) & mask(**v) == 0)
                    .map(|(_, &w)| w)
                    .sum()
            }
        })
        .collect()
}

#[cfg(test)]
mod fold_blocker_tests {
    use super::*;
    #[test]
    fn preserves_structural_zeros_and_tiny_legal_masses() {
        let h = [[1, 2], [0, 1], [5, 7], [8, 9]];
        let v = [[0, 2], [1, 3], [1, 2], [4, 6], [2, 3], [7, 9]];
        let w = [1., 1., 1., 1e-18, 1., 0.];
        let banned = 1u64 << 8;
        let fast = fold_blocker_mass(&h, &v, &w, banned);
        for (&hero, &actual) in h.iter().zip(&fast) {
            let want = if mask(hero) & banned != 0 {
                0.
            } else {
                v.iter()
                    .zip(&w)
                    .filter(|(vill, _)| mask(hero) & mask(**vill) == 0)
                    .map(|(_, &w)| w)
                    .sum()
            };
            assert!((actual - want).abs() < 1e-12);
        }
        assert_eq!(fast[0], 1e-18);
        assert_eq!(fast[3], 0.);
    }
}

pub(crate) fn walk_prepared<const SAMPLE: bool, const FAST_FOLD: bool>(
    arena: &Arena,
    hands: [&[Combo]; 2],
    reach: [&[f64]; 2],
    strategy: PreparedStrategy<'_>,
    best: Option<usize>,
    trace: bool,
    plans: &mut FlopPlanCache,
    observer: Option<&mut DecisionObserver<'_>>,
    sample_salt: usize,
    sampled: &mut SampledTerminalProfile,
) -> Result<(SeatRows, Vec<FrozenNode>), String> {
    walk_prepared_focus::<SAMPLE, FAST_FOLD>(
        arena,
        hands,
        reach,
        strategy,
        best,
        trace,
        plans,
        observer,
        sample_salt,
        sampled,
        None,
    )
}

pub(crate) fn walk_prepared_focus<const SAMPLE: bool, const FAST_FOLD: bool>(
    arena: &Arena,
    hands: [&[Combo]; 2],
    reach: [&[f64]; 2],
    strategy: PreparedStrategy<'_>,
    best: Option<usize>,
    trace: bool,
    plans: &mut FlopPlanCache,
    observer: Option<&mut DecisionObserver<'_>>,
    sample_salt: usize,
    sampled: &mut SampledTerminalProfile,
    focus: Option<usize>,
) -> Result<(SeatRows, Vec<FrozenNode>), String> {
    struct Pass<'a, 'b, 'c, const SAMPLE: bool, const FAST_FOLD: bool> {
        nodes: &'a [Node],
        hands: [&'a [Combo]; 2],
        strategy: PreparedStrategy<'a>,
        plans: &'a mut FlopPlanCache,
        observer: Option<&'b mut DecisionObserver<'c>>,
        trace: Vec<FrozenNode>,
        best: Option<usize>,
        focus: Option<usize>,
        sample_salt: usize,
        sampled: &'b mut SampledTerminalProfile,
        terminal_scratch: TerminalScratch,
    }
    impl<const SAMPLE: bool, const FAST_FOLD: bool> Pass<'_, '_, '_, SAMPLE, FAST_FOLD> {
        fn visit(
            &mut self,
            i: usize,
            reach: [&[f64]; 2],
            banned: u64,
            chance: f64,
        ) -> Result<SeatRows, String> {
            let focus = self.focus;
            let lengths = self.hands.map(|r| r.len());
            let skip = |p: usize| focus.is_some_and(|q| p != q);
            let zero = || {
                std::array::from_fn(|p| {
                    if skip(p) {
                        vec![]
                    } else {
                        vec![0.; lengths[p]]
                    }
                })
            };
            // Sample one hash bin out of 64. Mix pass ordinal with node ID so
            // measurements span different histories and stages of convergence.
            let kind = if SAMPLE
                && (i as u64)
                    .wrapping_add((self.sample_salt as u64).wrapping_mul(0x9e3779b97f4a7c15))
                    .wrapping_mul(0xbf58476d1ce4e5b9)
                    >> 58
                    == 0
            {
                match self.nodes[i] {
                    Node::Fold { .. } => 1,
                    Node::Show { .. } => 2,
                    _ => 0,
                }
            } else {
                0
            };
            let timer = (kind != 0).then(std::time::Instant::now);
            let v = match &self.nodes[i] {
                Node::Decision {
                    site,
                    seat,
                    actions,
                    children,
                } => {
                    let p = *seat;
                    let width = actions.len();
                    if width == 0 {
                        return Err("empty frozen decision".into());
                    }
                    if self.focus.is_some() && width == 1 && self.trace.is_empty() {
                        return self.visit(children[0], reach, banned, chance);
                    }
                    let mut rows = vec![1. / width as f64; self.hands[p].len() * width];
                    match &self.strategy {
                        PreparedStrategy::Uniform => {}
                        PreparedStrategy::ByIndex(select) => {
                            for (j, row) in rows.chunks_exact_mut(width).enumerate() {
                                select(i, j, row);
                            }
                        }
                        PreparedStrategy::ByCombo(select) => {
                            for (&h, row) in self.hands[p].iter().zip(rows.chunks_exact_mut(width))
                            {
                                let r = select(*site, p, h, actions);
                                if r.len() != width {
                                    return Err("invalid frozen flop strategy row".into());
                                }
                                row.copy_from_slice(&r);
                            }
                        }
                    }
                    if !matches!(self.strategy, PreparedStrategy::Uniform)
                        && rows.chunks_exact(width).any(|r| {
                            r.iter()
                                .any(|&x| !x.is_finite() || !(0. ..=1.).contains(&x))
                                || (r.iter().sum::<f64>() - 1.).abs() > 1e-12
                        })
                    {
                        return Err("invalid frozen flop strategy row".into());
                    }
                    let mut value = zero();
                    let observe = self.observer.is_some() && children.len() > 1 && !skip(p);
                    let collect = observe || !self.trace.is_empty();
                    let mut action_values =
                        Vec::with_capacity(if collect { children.len() } else { 0 });
                    for (a, &child) in children.iter().enumerate() {
                        let mut next = reach;
                        let w;
                        if self.focus != Some(p) {
                            w = reach[p]
                                .iter()
                                .zip(rows.chunks_exact(width))
                                .map(|(&w, r)| w * r[a])
                                .collect::<Vec<_>>();
                            next[p] = &w;
                        }
                        let mut cv = self.visit(child, next, banned, chance)?;
                        for (j, &x) in cv[p].iter().enumerate() {
                            if self.best == Some(p) {
                                value[p][j] = if a == 0 { x } else { value[p][j].max(x) };
                            } else {
                                value[p][j] += rows[j * width + a] * x;
                            }
                        }
                        for (dst, &x) in value[1 - p].iter_mut().zip(&cv[1 - p]) {
                            *dst += x;
                        }
                        if collect {
                            action_values.push(std::mem::take(&mut cv[p]));
                        }
                    }
                    if observe {
                        self.observer.as_deref_mut().unwrap()(
                            i,
                            chance,
                            banned,
                            p,
                            &value,
                            &action_values,
                        );
                    }
                    if !self.trace.is_empty() {
                        self.trace[i].actions = action_values;
                    }
                    value
                }
                Node::Chance {
                    denominator,
                    children,
                } => {
                    let mut value = zero();
                    for &(c, child) in children {
                        let card = 1u64 << c;
                        let w: SeatRows = std::array::from_fn(|p| {
                            if self.focus == Some(p) {
                                vec![]
                            } else {
                                self.hands[p]
                                    .iter()
                                    .zip(reach[p])
                                    .map(|(&h, &r)| if mask(h) & card == 0 { r } else { 0. })
                                    .collect()
                            }
                        });
                        let next = self.visit(
                            child,
                            std::array::from_fn(|p| {
                                if self.focus == Some(p) {
                                    reach[p]
                                } else {
                                    &w[p]
                                }
                            }),
                            banned | card,
                            chance / denominator,
                        )?;
                        for (o, s) in value.iter_mut().zip(&next) {
                            for (dst, &x) in o.iter_mut().zip(s) {
                                *dst += x / denominator;
                            }
                        }
                    }
                    value
                }
                Node::Fold { seat, amount } => std::array::from_fn(|p| {
                    if skip(p) {
                        return vec![];
                    }
                    let signed = if *seat == p { -*amount } else { *amount };
                    if FAST_FOLD {
                        return fold_blocker_mass(
                            self.hands[p],
                            self.hands[1 - p],
                            reach[1 - p],
                            banned,
                        )
                        .into_iter()
                        .map(|v| if v == 0. { 0. } else { signed * v })
                        .collect();
                    }
                    self.hands[p]
                        .iter()
                        .map(|&h| {
                            if mask(h) & banned != 0 {
                                0.
                            } else {
                                signed
                                    * self.hands[1 - p]
                                        .iter()
                                        .zip(reach[1 - p])
                                        .filter(|(v, _)| mask(h) & mask(**v) == 0)
                                        .map(|(_, &w)| w)
                                        .sum::<f64>()
                            }
                        })
                        .collect()
                }),
                Node::Show { board, amount } => {
                    let mut key = [board[3], board[4]];
                    key.sort_unstable();
                    let plans = match self.plans.entry(key) {
                        std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
                        std::collections::hash_map::Entry::Vacant(e) => e.insert([
                            RiverTerminalPlan::new(*board, self.hands[0], self.hands[1])?,
                            RiverTerminalPlan::new(*board, self.hands[1], self.hands[0])?,
                        ]),
                    };
                    let mut values = |p: usize| -> Result<Vec<f64>, String> {
                        if skip(p) {
                            return Ok(vec![]);
                        }
                        Ok(plans[p]
                            .evaluate_reusing(reach[1 - p], &mut self.terminal_scratch)?
                            .into_iter()
                            .map(|r| amount * r.showdown())
                            .collect())
                    };
                    [values(0)?, values(1)?]
                }
            };
            if let Some(timer) = timer {
                let elapsed = timer.elapsed().as_nanos();
                if kind == 1 {
                    self.sampled.fold_count += 1;
                    self.sampled.fold_ns += elapsed;
                } else {
                    self.sampled.show_count += 1;
                    self.sampled.show_ns += elapsed;
                }
            }
            if !self.trace.is_empty() {
                self.trace[i].counterfactual = v.clone();
            }
            Ok(v)
        }
    }
    let mut pass = Pass::<SAMPLE, FAST_FOLD> {
        nodes: &arena.0,
        hands,
        strategy,
        plans,
        observer,
        trace: if trace {
            (0..arena.0.len()).map(|_| FrozenNode::default()).collect()
        } else {
            vec![]
        },
        best,
        focus,
        sample_salt,
        sampled,
        terminal_scratch: TerminalScratch::default(),
    };
    let values = pass.visit(0, reach, 0, 1.)?;
    Ok((values, pass.trace))
}
