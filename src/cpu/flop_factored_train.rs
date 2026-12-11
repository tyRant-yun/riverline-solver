//! Independent factored trainer for bounded engineering validation, not the release default.
use crate::{
    cards::{mask, Combo},
    flop_policy::{Arena, FlopSite, Node},
    frozen_flop::{
        audit_frozen_flop, walk_prepared, walk_prepared_focus, FlopPlanCache, PreparedStrategy,
    },
    frozen_river::FrozenNode,
    ir::{three_street::FlopTree, two_street::TurnTree},
    turn_policy::{checked_hands, Values},
};
use std::collections::BTreeMap;
type Hand = (Combo, f64);

/// Canonical private indices stay stable; identical public masks/actors
/// share one map even across different betting lines.
pub(crate) struct PackedDecisions {
    node_map: Vec<u32>,
    rows: Vec<Vec<u16>>,
    counts: Vec<usize>,
    compatible: Vec<Vec<f64>>,
}
impl PackedDecisions {
    fn new(nodes: &[Node], hands: [&[Hand]; 2]) -> Self {
        let mut s = Self {
            node_map: vec![u32::MAX; nodes.len()],
            rows: Vec::new(),
            counts: Vec::new(),
            compatible: Vec::new(),
        };
        s.visit(nodes, 0, 0, hands, &mut Default::default());
        s
    }
    fn visit(
        &mut self,
        nodes: &[Node],
        i: usize,
        blocked: u64,
        hands: [&[Hand]; 2],
        ids: &mut std::collections::HashMap<(usize, u64), u32>,
    ) {
        match &nodes[i] {
            Node::Decision { seat, children, .. } => {
                if children.len() > 1 {
                    self.node_map[i] = *ids.entry((*seat, blocked)).or_insert_with(|| {
                        let id = self.rows.len() as u32;
                        let mut size = 0;
                        self.rows.push(
                            hands[*seat]
                                .iter()
                                .map(|&(h, _)| {
                                    if mask(h) & blocked != 0 {
                                        u16::MAX
                                    } else {
                                        let at = size;
                                        size += 1;
                                        at as u16
                                    }
                                })
                                .collect(),
                        );
                        // These are base ranges, not the policy-dependent reach
                        // of either seat. Preserve exact opponent summation order.
                        self.compatible.push(
                            hands[*seat]
                                .iter()
                                .filter(|&&(h, _)| mask(h) & blocked == 0)
                                .map(|&(h, _)| compatible_mass(hands[1 - *seat], mask(h) | blocked))
                                .collect(),
                        );
                        self.counts.push(size);
                        id
                    });
                }
                for &c in children {
                    self.visit(nodes, c, blocked, hands, ids);
                }
            }
            Node::Chance { children, .. } => {
                for &(c, j) in children {
                    self.visit(nodes, j, blocked | 1u64 << c, hands, ids);
                }
            }
            _ => {}
        }
    }
    fn offset(&self, i: usize, j: usize, n: usize) -> Option<usize> {
        let map = self.node_map[i] as usize;
        let packed = self.rows[map][j];
        (packed != u16::MAX).then_some(packed as usize * n)
    }
    fn base_mass(&self, i: usize, j: usize) -> f64 {
        let k = self.node_map[i] as usize;
        self.compatible[k][self.rows[k][j] as usize]
    }
    fn cells(&self, i: usize, n: usize) -> usize {
        self.counts[self.node_map[i] as usize] * n
    }
}

fn compatible_mass(opponents: &[Hand], forbidden: u64) -> f64 {
    opponents
        .iter()
        .filter(|(v, _)| mask(*v) & forbidden == 0)
        .map(|x| x.1)
        .sum()
}

pub(crate) struct Factored<'a> {
    pub(crate) nodes: &'a [Node],
    pub(crate) rows: [&'a [Hand]; 2],
    pub(crate) mix: &'a [Vec<f64>],
    pub(crate) values: Option<&'a [FrozenNode]>,
    pub(crate) active: Option<usize>,
    pub(crate) iteration: f64,
    pub(crate) delta: &'a mut [Vec<f64>],
    pub(crate) avg: &'a mut [Vec<f64>],
    pub(crate) accumulate: bool,
    pub(crate) packed: Option<&'a PackedDecisions>,
}
impl Factored<'_> {
    pub(crate) fn visit(&mut self, i: usize, chance: f64, blocked: u64, own: [&[f64]; 2]) {
        match &self.nodes[i] {
            Node::Decision { seat, children, .. } => {
                let p = *seat;
                let n = children.len();
                if n == 1 {
                    self.visit(children[0], chance, blocked, own);
                    return;
                }
                let set = self.rows[p];
                if self.active.is_none_or(|q| p == q) {
                    for (j, &(h, weight)) in set.iter().enumerate() {
                        let hm = mask(h);
                        if hm & blocked != 0 {
                            continue;
                        }
                        let base_compatible = self.packed.map_or_else(
                            || compatible_mass(self.rows[1 - p], hm | blocked),
                            |layout| layout.base_mass(i, j),
                        );
                        for a in 0..n {
                            let base = match self.packed {
                                Some(layout) => layout.offset(i, j, n).expect("board-legal row"),
                                None => j * n,
                            };
                            let offset = base + a;
                            if let Some(values) = self.values {
                                let cv = &values[i];
                                self.delta[i][offset] =
                                    weight * chance * (cv.actions[a][j] - cv.counterfactual[p][j]);
                            }
                            let increment = self.iteration
                                * weight
                                * chance
                                * own[p][j]
                                * base_compatible
                                * self.mix[i][offset];
                            if self.accumulate {
                                self.avg[i][offset] += increment;
                            } else {
                                self.avg[i][offset] = increment;
                            }
                        }
                    }
                }
                for (a, &child) in children.iter().enumerate() {
                    let local: Vec<_> = own[p]
                        .iter()
                        .enumerate()
                        .map(|(j, &r)| {
                            let base = match self.packed {
                                Some(layout) => layout.offset(i, j, n),
                                None => Some(j * n),
                            };
                            base.map_or(0., |base| r * self.mix[i][base + a])
                        })
                        .collect();
                    let mut next = own;
                    next[p] = &local;
                    self.visit(child, chance, blocked, next);
                }
            }
            Node::Chance {
                denominator,
                children,
            } => {
                for &(c, child) in children {
                    self.visit(child, chance / denominator, blocked | (1u64 << c), own);
                }
            }
            _ => {}
        }
    }
}

#[derive(Default)]
pub struct FactoredTrainingProfile {
    pub mix: std::time::Duration,
    pub cfv_and_regret: std::time::Duration,
    pub average: std::time::Duration,
    pub terminal: crate::frozen_flop::SampledTerminalProfile,
}

pub struct FactoredFlopTrainer<'a> {
    model: Option<&'a FlopTree>,
    arena: Arena,
    rows: [Vec<Hand>; 2],
    hands: [Vec<Combo>; 2],
    weights: [Vec<f64>; 2],
    sites: BTreeMap<FlopSite, usize>,
    combo_indices: [BTreeMap<Combo, usize>; 2],
    packed: PackedDecisions,
    regret: Vec<Vec<f64>>,
    average: Vec<Vec<f64>>,
    rounds: usize,
    poisoned: bool,
    plans: FlopPlanCache,
}

impl<'a> FactoredFlopTrainer<'a> {
    pub fn new(model: &'a FlopTree, ranges: [&[Hand]; 2]) -> Result<Self, String> {
        Self::new_bounded(model, ranges, 8, false)
    }
    /// Intermediate research admission only, never used by the ordinary native mode.
    pub fn new_medium_review(model: &'a FlopTree, ranges: [&[Hand]; 2]) -> Result<Self, String> {
        Self::new_bounded(model, ranges, 14, false)
    }
    /// Trial: remove arbitrary width, retain public-tree, per-hand and independent
    /// pair-audit work boundaries. Exact Omaha/multiplayer sizes are not implied.
    pub fn new_adaptive_review(model: &'a FlopTree, ranges: [&[Hand]; 2]) -> Result<Self, String> {
        Self::new_bounded(model, ranges, 1_176, false)
    }
    /// Windows job-guarded wide engineering progress only; no snapshot route.
    pub fn new_wide_progress(model: &'a FlopTree, ranges: [&[Hand]; 2]) -> Result<Self, String> {
        Self::new_bounded(model, ranges, 1_100, true)
    }
    fn new_bounded(
        model: &'a FlopTree,
        ranges: [&[Hand]; 2],
        max_width: usize,
        wide: bool,
    ) -> Result<Self, String> {
        let board = model.board().iter().fold(0u64, |a, &c| a | (1u64 << c));
        let rows = [
            checked_hands(ranges[0], board)?,
            checked_hands(ranges[1], board)?,
        ];
        let width = rows[0].len().saturating_add(rows[1].len());
        // New experimental work cap in per-hand public node visits, NOT a relaxation
        // of the normal pair-node CLI cap. No simultaneous release switch.
        if rows.iter().any(|r| r.is_empty() || r.len() > max_width)
            || (wide && (model.expanded_nodes > 130_000 || width > 1_100))
            || model.expanded_nodes.saturating_mul(width)
                > if wide { 135_000_000 } else { 1_000_000 }
            || (!wide
                && max_width > 8
                && model
                    .expanded_nodes
                    .saturating_mul(rows[0].len())
                    .saturating_mul(rows[1].len())
                    > 4_000_000)
        {
            return Err("bounded factored training shape exceeded".into());
        }
        if !rows[0]
            .iter()
            .any(|a| rows[1].iter().any(|b| mask(a.0) & mask(b.0) == 0))
        {
            return Err("no compatible positive flop deal".into());
        }
        let mut arena = Arena(Vec::with_capacity(model.expanded_nodes));
        if arena.flop(model, 0)? != 0 || arena.0.len() != model.expanded_nodes {
            return Err("factored training topology mismatch".into());
        }
        Ok(Self::from_arena(Some(model), arena, rows))
    }
    pub fn new_turn_trial(
        model: &TurnTree,
        ranges: [&[Hand]; 2],
        guard: usize,
    ) -> Result<Self, String> {
        let mask = model.board.iter().fold(0, |m, &c| m | (1u64 << c));
        let rows = [
            checked_hands(ranges[0], mask)?,
            checked_hands(ranges[1], mask)?,
        ];
        let width = rows[0].len() + rows[1].len();
        let charge = model.expanded_nodes.saturating_mul(width);
        if width > 2256 || model.expanded_nodes > 40_000 || charge > 20_000_000 {
            return Err("bounded turn trial shape exceeded".into());
        }
        if guard < 64 * 1024 * 1024usize + charge.saturating_mul(64) {
            return Err("memory-limit: turn trial estimates exceed requested cap".into());
        }
        let mut arena = Arena(Vec::with_capacity(model.expanded_nodes));
        if arena.turn_root(model) != 0 || arena.0.len() != model.expanded_nodes {
            return Err("turn trial topology mismatch".into());
        }
        Ok(Self::from_arena(None, arena, rows))
    }
    fn from_arena(model: Option<&'a FlopTree>, arena: Arena, rows: [Vec<Hand>; 2]) -> Self {
        let hands = rows.each_ref().map(|r| r.iter().map(|x| x.0).collect());
        let weights = rows.each_ref().map(|r| r.iter().map(|x| x.1).collect());
        let combo_indices = rows
            .each_ref()
            .map(|r| r.iter().enumerate().map(|(i, x)| (x.0, i)).collect());
        let mut sites = BTreeMap::new();
        let packed = PackedDecisions::new(&arena.0, [&rows[0], &rows[1]]);
        let regret: Vec<_> = arena
            .0
            .iter()
            .enumerate()
            .map(|(i, n)| {
                if let Node::Decision { site, actions, .. } = n {
                    sites.insert(*site, i);
                    if actions.len() > 1 {
                        return vec![0.; packed.cells(i, actions.len())];
                    }
                }
                vec![]
            })
            .collect();
        let average = regret.clone();
        Self {
            model,
            arena,
            rows,
            hands,
            weights,
            sites,
            combo_indices,
            packed,
            regret,
            average,
            rounds: 0,
            poisoned: false,
            plans: FlopPlanCache::new(),
        }
    }
    fn mix(&self, bank: &[Vec<f64>]) -> Vec<Vec<f64>> {
        bank.iter()
            .zip(&self.arena.0)
            .map(|(row, n)| {
                if let Node::Decision { actions, .. } = n {
                    let k = actions.len();
                    return row
                        .chunks(k)
                        .flat_map(|x| {
                            let s = x.iter().map(|v| v.max(0.)).sum::<f64>();
                            x.iter()
                                .map(move |&v| if s > 0. { v.max(0.) / s } else { 1. / k as f64 })
                        })
                        .collect();
                }
                vec![]
            })
            .collect()
    }
    fn row(&self, bank: &[Vec<f64>], site: FlopSite, p: usize, h: Combo, n: usize) -> Vec<f64> {
        if n == 1 {
            return vec![1.];
        }
        let i = self.sites[&site];
        let j = self.combo_indices[p][&h];
        self.packed
            .offset(i, j, n)
            .map_or_else(|| vec![1. / n as f64; n], |b| bank[i][b..b + n].to_vec())
    }
    pub fn rounds(&self) -> usize {
        self.rounds
    }
    fn ensure_valid(&self) -> Result<(), String> {
        if self.poisoned {
            Err("factored training interrupted; discard partial state".into())
        } else {
            Ok(())
        }
    }

    pub fn advance(&mut self, rounds: usize, alternating: bool) -> Result<(), String> {
        self.advance_impl::<false, false>(rounds, alternating, false, false)
            .map(|_| ())
    }

    pub fn advance_profiled(
        &mut self,
        rounds: usize,
        alternating: bool,
    ) -> Result<FactoredTrainingProfile, String> {
        self.advance_impl::<true, false>(rounds, alternating, false, false)
    }

    pub fn advance_turn_trial(&mut self, rounds: usize) -> Result<FactoredTrainingProfile, String> {
        if self.model.is_some() {
            return Err("turn trial requires a turn root".into());
        }
        self.advance_impl::<true, true>(rounds, true, false, false)
    }
    /// Experimental alternating discounted regrets, alpha=1.5 beta=0
    /// gamma=3, without the archived implementation's strategy restarts.
    pub fn advance_turn_dcfr_trial(
        &mut self,
        rounds: usize,
    ) -> Result<FactoredTrainingProfile, String> {
        if self.model.is_some() {
            return Err("turn trial requires a turn root".into());
        }
        self.advance_impl::<true, true>(rounds, true, true, false)
    }
    pub fn advance_turn_dcfr_focus_trial(
        &mut self,
        rounds: usize,
    ) -> Result<FactoredTrainingProfile, String> {
        if self.model.is_some() {
            return Err("turn trial requires a turn root".into());
        }
        self.advance_impl::<true, true>(rounds, true, true, true)
    }
    pub fn advance_wide_progress(
        &mut self,
        rounds: usize,
    ) -> Result<FactoredTrainingProfile, String> {
        if self.rounds.saturating_add(rounds) > 12 {
            return Err("wide progress round ceiling exceeded".into());
        }
        self.advance_impl::<true, true>(rounds, true, false, false)
    }

    fn advance_impl<const PROFILE: bool, const FAST_FOLD: bool>(
        &mut self,
        rounds: usize,
        alternating: bool,
        discounted: bool,
        focused: bool,
    ) -> Result<FactoredTrainingProfile, String> {
        self.ensure_valid()?;
        let mut profile = FactoredTrainingProfile::default();
        if rounds == 0 || rounds > 20 || self.rounds.saturating_add(rounds) > 400 {
            return Err("bounded factored training rounds exceeded".into());
        }
        let seats = if alternating {
            &[Some(0), Some(1)][..]
        } else {
            &[None][..]
        };
        let initial = self.hands.each_ref().map(|h| vec![1.; h.len()]);
        // The pass reads only the frozen mix and visits each decision exactly once.
        // If the walk fails after any mutation, this instance must never be reused.
        self.poisoned = true;
        for _ in 0..rounds {
            let iteration = self.rounds + 1;
            let previous = (iteration - 1) as f64;
            let pos = previous.powf(1.5) / (1. + previous.powf(1.5));
            if discounted {
                let discount = (previous / (iteration as f64)).powi(3);
                for cell in self.average.iter_mut().flatten() {
                    *cell *= discount;
                }
            }
            for (pass_index, &active) in seats.iter().enumerate() {
                let at = PROFILE.then(std::time::Instant::now);
                let mix = self.mix(&self.regret);
                if let Some(at) = at {
                    profile.mix += at.elapsed();
                }
                let rows = &self.rows;
                let regret = &mut self.regret;
                let packed = &self.packed;
                let mut collect_delta =
                    |i: usize,
                     chance: f64,
                     blocked: u64,
                     p: usize,
                     values: &crate::frozen_river::SeatRows,
                     actions: &[Vec<f64>]| {
                        if !active.is_none_or(|q| p == q) {
                            return;
                        }
                        let n = actions.len();
                        for (j, &(h, w)) in rows[p].iter().enumerate() {
                            if mask(h) & blocked != 0 {
                                continue;
                            }
                            for (a, action) in actions.iter().enumerate() {
                                let offset = packed.offset(i, j, n).expect("board-legal row") + a;
                                let delta = w * chance * (action[j] - values[p][j]);
                                let old = regret[i][offset];
                                regret[i][offset] = if discounted {
                                    old * (if old >= 0. { pos } else { 0.5 }) + delta
                                } else {
                                    (old + delta).max(0.)
                                };
                            }
                        }
                    };
                let at = PROFILE.then(std::time::Instant::now);
                walk_prepared_focus::<PROFILE, FAST_FOLD>(
                    &self.arena,
                    [&self.hands[0], &self.hands[1]],
                    [&self.weights[0], &self.weights[1]],
                    PreparedStrategy::ByIndex(&|i, j, row| {
                        let n = row.len();
                        if n > 1 {
                            if let Some(b) = packed.offset(i, j, n) {
                                row.copy_from_slice(&mix[i][b..b + n]);
                            }
                        }
                    }),
                    None,
                    false,
                    &mut self.plans,
                    Some(&mut collect_delta),
                    iteration * 2 + pass_index,
                    &mut profile.terminal,
                    if focused { active } else { None },
                )?;
                if let Some(at) = at {
                    profile.cfv_and_regret += at.elapsed();
                }

                let at = PROFILE.then(std::time::Instant::now);
                Factored {
                    nodes: &self.arena.0,
                    rows: [&self.rows[0], &self.rows[1]],
                    mix: &mix,
                    values: None,
                    active,
                    iteration: if discounted { 1. } else { iteration as f64 },
                    delta: &mut [], // value updates were streamed during the walk
                    avg: &mut self.average,
                    accumulate: true,
                    packed: Some(&self.packed),
                }
                .visit(0, 1., 0, [&initial[0], &initial[1]]);
                if let Some(at) = at {
                    profile.average += at.elapsed();
                }
            }
            self.rounds = iteration;
        }
        self.poisoned = false;
        Ok(profile)
    }
    pub fn audit(&self) -> Result<Values, String> {
        self.ensure_valid()?;
        let mix = self.mix(&self.average);
        audit_frozen_flop(
            self.model.ok_or("flop audit requires a flop root")?,
            [&self.hands[0], &self.hands[1]],
            [&self.weights[0], &self.weights[1]],
            &|site, p, h, a| self.row(&mix, site, p, h, a.len()),
        )
    }
    /// Diagnostic evaluation of the trained policy with the factored pass.
    /// No independent verifier yet at this scale, so it cannot publish a solution.
    pub fn audit_wide_progress(&mut self) -> Result<Values, String> {
        self.ensure_valid()?;
        let weights = [&self.weights[0][..], &self.weights[1][..]];
        let ranges = [&self.hands[0][..], &self.hands[1][..]];
        let total: f64 = weights[0]
            .iter()
            .zip(ranges[0])
            .flat_map(|(&w, &h)| {
                weights[1]
                    .iter()
                    .zip(ranges[1])
                    .filter(move |(_, v)| mask(h) & mask(**v) == 0)
                    .map(move |(&w2, _)| w * w2)
            })
            .sum();
        if !total.is_finite() || total <= 0. {
            return Err("invalid audit mass".into());
        }
        let mix = self.mix(&self.average);
        let packed = &self.packed;
        let mut replay = |best| {
            walk_prepared::<false, true>(
                &self.arena,
                ranges,
                weights,
                PreparedStrategy::ByIndex(&|i, j, row| {
                    let n = row.len();
                    if n > 1 {
                        if let Some(b) = packed.offset(i, j, n) {
                            row.copy_from_slice(&mix[i][b..b + n]);
                        }
                    }
                }),
                best,
                false,
                &mut self.plans,
                None,
                0,
                &mut Default::default(),
            )
            .map(|v| v.0)
        };
        let marginal = |p: usize, v: &[f64]| -> f64 {
            v.iter().zip(weights[p]).map(|(x, w)| x * w / total).sum()
        };
        let value = replay(None)?;
        let ev = [marginal(0, &value[0]), marginal(1, &value[1])];
        let b0 = replay(Some(0))?;
        let b1 = replay(Some(1))?;
        let best_response = [marginal(0, &b0[0]), marginal(1, &b1[1])];
        let gap: f64 = best_response.iter().sum::<f64>() / 2.;
        if !gap.is_finite()
            || gap < -1e-7
            || !ev.iter().chain(&best_response).all(|x| x.is_finite())
            || ev.iter().sum::<f64>().abs() > 1e-7
        {
            return Err("wide progress audit failed accounting".into());
        }
        Ok(Values {
            ev,
            best_response,
            half_nashconv: gap.max(0.),
        })
    }
    /// Independent pair evaluator for a frozen strategy; not used during training.
    pub fn pair_audit(&self, budget: usize) -> Result<Values, String> {
        self.ensure_valid()?;
        let mix = self.mix(&self.average);
        crate::flop_policy::evaluate_flop(
            self.model.ok_or("flop audit requires a flop root")?,
            [&self.rows[0], &self.rows[1]],
            &|site, p, h, a| self.row(&mix, site, p, h, a.len()),
            budget,
        )
    }
    /// Write only after two independent implementations accept the target.
    pub fn write_attained(&self, target: f64, out: &mut impl std::io::Write) -> Result<(), String> {
        if self.rounds == 0 || !target.is_finite() || target < 0. {
            return Err("invalid factored snapshot target or untrained strategy".into());
        }
        let fact = self.audit()?;
        let pair = self.pair_audit(4_000_000)?;
        let close = |a: f64, b: f64| a.is_finite() && b.is_finite() && (a - b).abs() < 1e-8;
        if !(0. ..=target).contains(&fact.half_nashconv)
            || !(0. ..=target).contains(&pair.half_nashconv)
            || !close(fact.half_nashconv, pair.half_nashconv)
            || !close(pair.ev[0], -pair.ev[1])
            || !(0..2).all(|p| {
                close(fact.ev[p], pair.ev[p]) && close(fact.best_response[p], pair.best_response[p])
            })
        {
            return Err("factored snapshot failed independent accuracy audit".into());
        }
        crate::flop_train::write_flop_snapshot(
            self.model.ok_or("flop export requires a flop root")?,
            &self.arena,
            [&self.rows[0], &self.rows[1]],
            |i, j, n| {
                self.packed
                    .offset(i, j, n)
                    .map(|b| &self.average[i][b..b + n])
            },
            self.rounds,
            pair,
            out,
        )
    }
}

impl FactoredFlopTrainer<'_> {
    /// Candidate policy only, for external replay. It must not be exposed as a
    /// production solution before a distinct audit reads the completed bytes.
    pub fn write_turn_trial(
        &mut self,
        model: &TurnTree,
        target: f64,
        out: &mut impl std::io::Write,
    ) -> Result<bool, String> {
        if self.model.is_some() || self.rounds == 0 || !target.is_finite() || target < 0. {
            return Err("invalid experimental turn result request".into());
        }
        let v = self.audit_wide_progress()?;
        if v.half_nashconv > target {
            return Ok(false);
        }
        let result = (|| -> std::io::Result<()> {
            writeln!(out, "turn-policy\t2\t{}", self.rounds)?;
            writeln!(out, "game\t{}", model.turn.pot)?;
            for c in model.board {
                writeln!(out, "board\t{c}")?;
            }
            for (p, row) in self.rows.iter().enumerate() {
                for (j, &(h, w)) in row.iter().enumerate() {
                    writeln!(out, "hand\t{p}\t{j}\t{}\t{w}", crate::cards::label(h))?;
                }
            }
            let avg = self.mix(&self.average);
            for (i, node) in self.arena.0.iter().enumerate() {
                match node {
                    Node::Decision {
                        site,
                        seat,
                        actions,
                        children,
                    } => {
                        use crate::{ir::Action, turn_policy::PublicNode};
                        let street = if matches!(
                            site,
                            FlopSite::AfterTurnCard {
                                site: PublicNode::Turn(_),
                                ..
                            }
                        ) {
                            "turn"
                        } else {
                            "river"
                        };
                        writeln!(out, "act\t{i}\t{street}\t{seat}")?;
                        for (&a, &child) in actions.iter().zip(children) {
                            let name = match a {
                                Action::Check => "Check".into(),
                                Action::Fold => "Fold".into(),
                                Action::Call => "Call".into(),
                                Action::Bet(to) => format!("Bet({to})"),
                                Action::Raise(to) => format!("Raise({to})"),
                            };
                            writeln!(out, "action\t{i}\t{child}\t{name}")?;
                        }
                        let n = actions.len();
                        for j in 0..self.rows[*seat].len() {
                            write!(out, "policy\t{i}\t{j}")?;
                            if n == 1 {
                                write!(out, "\t1")?;
                            } else if let Some(offset) = self.packed.offset(i, j, n) {
                                for q in &avg[i][offset..offset + n] {
                                    write!(out, "\t{q}")?;
                                }
                            } else {
                                for _ in 0..n {
                                    write!(out, "\t{}", 1. / n as f64)?;
                                }
                            }
                            writeln!(out)?;
                        }
                    }
                    Node::Chance { children, .. } => {
                        writeln!(out, "chance\t{i}")?;
                        for (card, child) in children {
                            writeln!(out, "deal\t{i}\t{card}\t{child}")?;
                        }
                    }
                    Node::Fold { seat, amount } => writeln!(out, "fold\t{i}\t{seat}\t{amount}")?,
                    Node::Show { board, amount } => {
                        writeln!(out, "show\t{i}\t{}\t{amount}", board[4])?
                    }
                }
            }
            writeln!(
                out,
                "values\t{}\t{}\t{}\t{}\t{}",
                v.ev[0], v.ev[1], v.best_response[0], v.best_response[1], v.half_nashconv
            )?;
            out.flush()
        })();
        result.map_err(|e| e.to_string())?;
        Ok(true)
    }
}

/// Read-only estimate of policy bank shapes; does not admit or train this tree.
#[derive(Debug)]
pub struct FactoredCapacity {
    pub public_nodes: usize,
    pub forced_decisions: usize,
    pub all_node_hand_slots: usize,
    pub dense_action_slots: usize,
    pub live_action_slots: usize,
}

pub fn diagnose_factored_capacity(
    model: &FlopTree,
    ranges: [&[Hand]; 2],
) -> Result<FactoredCapacity, String> {
    if model.expanded_nodes > 250_000 {
        return Err("capacity diagnostic topology budget exceeded".into());
    }
    let board = model.board().iter().fold(0u64, |a, &c| a | (1u64 << c));
    let rows = [
        checked_hands(ranges[0], board)?,
        checked_hands(ranges[1], board)?,
    ];
    if rows.iter().any(Vec::is_empty) {
        return Err("capacity diagnostic requires nonempty ranges".into());
    }
    let mut arena = Arena(Vec::with_capacity(model.expanded_nodes));
    if arena.flop(model, 0)? != 0 || arena.0.len() != model.expanded_nodes {
        return Err("capacity diagnostic topology mismatch".into());
    }
    let mut out = FactoredCapacity {
        public_nodes: arena.0.len(),
        forced_decisions: 0,
        all_node_hand_slots: arena.0.len() * (rows[0].len() + rows[1].len()),
        dense_action_slots: 0,
        live_action_slots: 0,
    };
    fn walk(
        nodes: &[Node],
        i: usize,
        blocked: u64,
        rows: [&[Hand]; 2],
        cache: &mut std::collections::HashMap<(usize, u64), usize>,
        out: &mut FactoredCapacity,
    ) {
        match &nodes[i] {
            Node::Decision {
                seat,
                actions,
                children,
                ..
            } => {
                let p = *seat;
                if actions.len() == 1 {
                    out.forced_decisions += 1;
                } else {
                    let live = *cache.entry((p, blocked)).or_insert_with(|| {
                        rows[p]
                            .iter()
                            .filter(|(hand, _)| mask(*hand) & blocked == 0)
                            .count()
                    });
                    out.dense_action_slots += rows[p].len() * actions.len();
                    out.live_action_slots += live * actions.len();
                }
                for &child in children {
                    walk(nodes, child, blocked, rows, cache, out);
                }
            }
            Node::Chance { children, .. } => {
                for &(c, child) in children {
                    walk(nodes, child, blocked | (1u64 << c), rows, cache, out);
                }
            }
            _ => {}
        }
    }
    walk(
        &arena.0,
        0,
        0,
        [&rows[0], &rows[1]],
        &mut Default::default(),
        &mut out,
    );
    Ok(out)
}

pub struct CompactCapacity {
    pub totals: FactoredCapacity,
    pub flop_live_actions: usize,
    pub peak_turn_local_live_actions: usize,
    pub peak_turn_subtree_live_actions: usize,
    pub peak_river_tile_live_actions: usize,
}

/// Exact strategy-bank census without allocating an expanded arena.
/// A fixed legal private hand is live on 47 turn cards (49 minus two)
/// and 47*46 ordered turn/river histories, regardless of betting history.
pub fn diagnose_compact_capacity(
    model: &FlopTree,
    ranges: [&[Hand]; 2],
) -> Result<CompactCapacity, String> {
    let board = model.board().iter().fold(0u64, |m, c| m | (1 << c));
    let rows = [
        checked_hands(ranges[0], board)?,
        checked_hands(ranges[1], board)?,
    ];
    let width = rows.each_ref().map(Vec::len);
    let hand_slots = model
        .expanded_nodes
        .checked_mul(width.iter().sum::<usize>())
        .ok_or("compact hand-slot count overflow")?;
    hand_slots
        .checked_mul(10)
        .ok_or("compact action-slot count overflow")?;
    let mut out = FactoredCapacity {
        public_nodes: model.expanded_nodes,
        all_node_hand_slots: hand_slots,
        forced_decisions: 0,
        dense_action_slots: 0,
        live_action_slots: 0,
    };
    let mut stride = [[0usize; 2]; 3];
    let mut count =
        |tree: &crate::ir::Tree, street: usize, public_cards: usize, unblocked_cards: usize| {
            use crate::ir::Kind;
            for n in tree.nodes() {
                if let Kind::Decision(p) = n.kind {
                    if n.edges.len() == 1 {
                        out.forced_decisions += public_cards;
                    } else {
                        out.dense_action_slots += public_cards * width[p] * n.edges.len();
                        out.live_action_slots += unblocked_cards * width[p] * n.edges.len();
                        stride[street][p] += n.edges.len();
                    }
                }
            }
        };
    count(&model.flop, 0, 1, 1);
    let turn_card = (0..52).find(|c| board & (1u64 << c) == 0).unwrap();
    let river_card = (0..52)
        .find(|&c| c != turn_card && board & (1u64 << c) == 0)
        .unwrap();
    for (i, node) in model.flop.nodes().iter().enumerate() {
        if !matches!(node.kind, crate::ir::Kind::Showdown) {
            continue;
        }
        if let Some(turn) = model.turn_tree(i, turn_card)? {
            count(&turn.turn, 1, 49, 47);
            for (j, n) in turn.turn.nodes().iter().enumerate() {
                if matches!(n.kind, crate::ir::Kind::Showdown) {
                    if let Some(river) = turn.river_edge(j, river_card).and_then(|e| e.betting) {
                        count(river, 2, 49 * 48, 47 * 46);
                    }
                }
            }
        }
    }
    let mut per_card = [[0usize; 52]; 2];
    let mut per_pair = [[[0usize; 52]; 52]; 2];
    for (p, row) in rows.iter().enumerate() {
        for &([a, b], _) in row {
            let (a, b) = (usize::from(a), usize::from(b));
            per_card[p][a] += 1;
            per_card[p][b] += 1;
            per_pair[p][a][b] = 1;
            per_pair[p][b][a] = 1;
        }
    }
    let valid: Vec<usize> = (0..52).filter(|&c| board & (1u64 << c) == 0).collect();
    let flop_actions = (0..2).map(|p| width[p] * stride[0][p]).sum();
    let mut sum = flop_actions;
    let mut peak_turn_local = 0;
    let mut peak_turn_subtree = 0;
    let mut peak_river = 0;
    for &t in &valid {
        let mut turn: usize = (0..2)
            .map(|p| (width[p] - per_card[p][t]) * stride[1][p])
            .sum();
        peak_turn_local = peak_turn_local.max(turn);
        for &r in &valid {
            if r == t {
                continue;
            }
            let tile = (0..2)
                .map(|p| {
                    (width[p] + per_pair[p][t][r] - per_card[p][t] - per_card[p][r]) * stride[2][p]
                })
                .sum();
            peak_river = peak_river.max(tile);
            turn += tile;
        }
        sum += turn;
        peak_turn_subtree = peak_turn_subtree.max(turn);
    }
    if sum != out.live_action_slots {
        return Err("inconsistent compact tile counts".into());
    }
    Ok(CompactCapacity {
        totals: out,
        flop_live_actions: flop_actions,
        peak_turn_local_live_actions: peak_turn_local,
        peak_turn_subtree_live_actions: peak_turn_subtree,
        peak_river_tile_live_actions: peak_river,
    })
}

#[cfg(test)]
mod compact_capacity_tests {
    use super::*;
    #[test]
    fn compact_exact_counts_match_expanded_board_masks() {
        use crate::{
            cards::{card, combo},
            ir::Rules,
        };
        let board = ["8h", "7d", "2c"].map(|s| card(s).unwrap());
        let a = [(combo("AcAd").unwrap(), 0.8), (combo("KdAs").unwrap(), 0.2)];
        let b = [
            (combo("QcQd").unwrap(), 1.0),
            (combo("AcKh").unwrap(), 0.9),
            (combo("4s5c").unwrap(), 0.5),
        ];
        let wager = Rules {
            pot: 200,
            stacks: [150; 2],
            minimum: 10,
            raise_cap: 0,
            bets: [vec![3300, 10000], vec![5000]],
            raises: [vec![], vec![]],
        };
        let passive = Rules {
            pot: 200,
            stacks: [150; 2],
            minimum: 10,
            raise_cap: 0,
            bets: [vec![], vec![]],
            raises: [vec![], vec![]],
        };
        for terms in [&passive, &wager] {
            let model = FlopTree::build(board, &wager, terms, &passive, 250_000).unwrap();
            let full = diagnose_factored_capacity(&model, [&a, &b]).unwrap();
            let c = diagnose_compact_capacity(&model, [&a, &b]).unwrap().totals;
            assert_eq!(c.public_nodes, full.public_nodes);
            assert_eq!(c.all_node_hand_slots, full.all_node_hand_slots);
            assert_eq!(c.forced_decisions, full.forced_decisions);
            assert_eq!(c.live_action_slots, full.live_action_slots);
            assert_eq!(c.dense_action_slots, full.dense_action_slots);
        }
    }
}
