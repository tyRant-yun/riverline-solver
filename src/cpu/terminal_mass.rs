use crate::cards::{mask, rank, Card, Combo};

const MAX_COMBOS: usize = 52 * 51 / 2;
type Entry = (u32, f64);
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TerminalMass {
    pub compatible: f64,
    pub win: f64,
    pub loss: f64,
}
impl TerminalMass {
    /// Multiply by the matched pot half at showdown, or use compatible
    /// mass with the signed fold payoff. Values remain unnormalized.
    pub fn showdown(self) -> f64 {
        self.win - self.loss
    }
}
#[derive(Default)]
struct Bucket {
    ranks: Vec<u32>,
    prefix: Vec<f64>,
    suffix: Vec<f64>,
}
impl Bucket {
    fn replace_sorted(&mut self, rows: &[Entry]) {
        self.prefix.resize(rows.len() + 1, 0.);
        self.suffix.resize(rows.len() + 1, 0.);
        self.ranks.clear();
        self.ranks.extend(rows.iter().map(|r| r.0));
        self.prefix[0] = 0.;
        self.suffix[rows.len()] = 0.;
        for i in 0..rows.len() {
            self.prefix[i + 1] = self.prefix[i] + rows[i].1;
            let j = rows.len() - 1 - i;
            self.suffix[j] = self.suffix[j + 1] + rows[j].1;
        }
    }
    fn from_sorted(rows: &[Entry]) -> Self {
        let mut b = Self::default();
        b.replace_sorted(rows);
        b
    }
    fn total(&self) -> f64 {
        self.prefix[self.ranks.len()]
    }
    fn by_rank(&self, own: u32) -> ([f64; 2], [usize; 2]) {
        let lower = self.ranks.partition_point(|&r| r < own);
        let upper = self.ranks.partition_point(|&r| r <= own);
        (
            [self.prefix[lower], self.suffix[upper]],
            [lower, self.ranks.len() - upper],
        )
    }
}
fn key(a: u8, b: u8) -> usize {
    usize::from(a.max(b)) * (usize::from(a.max(b)) - 1) / 2 + usize::from(a.min(b))
}
fn valid_combo(c: Combo) -> bool {
    c[0] < 52 && c[1] < 52 && c[0] != c[1]
}
/// On one river board, give each requested hand the reachable opponent mass
/// and strict win/loss weights. Duplicate hands within either input are
/// invalid; board-blocked hands contribute nothing. No strategy is inferred.
pub fn river_terminal_mass(
    board: [Card; 5],
    hero: &[Combo],
    other: &[(Combo, f64)],
) -> Result<Vec<TerminalMass>, String> {
    let cards: Vec<_> = other.iter().map(|h| h.0).collect();
    let weights: Vec<_> = other.iter().map(|h| h.1).collect();
    RiverTerminalPlan::new(board, hero, &cards)?.evaluate(&weights)
}

/// Reused through any number of reach vectors for one board/range pairing.
/// Hands retain their original input positions across reach updates.
pub(crate) struct TerminalScratch {
    rows: Vec<(u32, Combo, f64)>,
    all_rows: Vec<Entry>,
    card_rows: [Vec<Entry>; 52],
    all: Bucket,
    by_card: [Bucket; 52],
}
impl Default for TerminalScratch {
    fn default() -> Self {
        Self {
            rows: Vec::new(),
            all_rows: Vec::new(),
            card_rows: std::array::from_fn(|_| Vec::new()),
            all: Bucket::default(),
            by_card: std::array::from_fn(|_| Bucket::default()),
        }
    }
}

pub struct RiverTerminalPlan {
    hero: Vec<(Combo, Option<u32>)>,
    opp_sorted: Vec<(u32, Combo, usize)>,
    opp_len: usize,
}
impl RiverTerminalPlan {
    pub fn new(board: [Card; 5], hero: &[Combo], opponent: &[Combo]) -> Result<Self, String> {
        let mut board_mask = 0;
        for c in board {
            if c >= 52 || board_mask & (1_u64 << c) != 0 {
                return Err("invalid terminal board".into());
            }
            board_mask |= 1_u64 << c;
        }
        if hero.len() > MAX_COMBOS || opponent.len() > MAX_COMBOS {
            return Err("too many terminal combos".into());
        }
        let validated = |hands: &[Combo]| -> Result<Vec<(Combo, Option<u32>)>, String> {
            let mut seen = [false; MAX_COMBOS];
            hands
                .iter()
                .map(|&c @ [a, b]| {
                    if !valid_combo(c) || std::mem::replace(&mut seen[key(a, b)], true) {
                        return Err("invalid or duplicate terminal hand".into());
                    }
                    Ok((c, (mask(c) & board_mask == 0).then(|| rank(board, c))))
                })
                .collect()
        };
        let hero = validated(hero)?;
        let mut opp_sorted: Vec<_> = validated(opponent)?
            .into_iter()
            .enumerate()
            .filter_map(|(i, (h, r))| r.map(|r| (r, h, i)))
            .collect();
        opp_sorted.sort_unstable_by_key(|r| r.0);
        Ok(Self {
            hero,
            opp_sorted,
            opp_len: opponent.len(),
        })
    }
    pub fn evaluate(&self, weights: &[f64]) -> Result<Vec<TerminalMass>, String> {
        if weights.len() != self.opp_len
            || weights
                .iter()
                .any(|&w| !w.is_finite() || !(0. ..=1.).contains(&w))
        {
            return Err("invalid terminal opponent reach".into());
        }
        if self.opp_len <= 8 {
            return Ok(self.evaluate_small(weights));
        }
        Ok(self.evaluate_bucket(weights))
    }

    // Preserve the bucket path's rank-ordered arithmetic, including descending
    // suffix order and the small-residual direct replay. No heap per card.
    fn evaluate_small(&self, weights: &[f64]) -> Vec<TerminalMass> {
        let mut stack = [(0, [0, 0], 0.); 8];
        let mut used = 0;
        let mut total = 0.;
        for &(r, h, i) in &self.opp_sorted {
            let w = weights[i];
            if w > 0. {
                stack[used] = (r, h, w);
                used += 1;
                total += w;
            }
        }
        let rows = &stack[..used];
        let error = total * (32. * f64::EPSILON * (used + 1) as f64);
        self.hero
            .iter()
            .map(|&([a, b], own)| {
                let Some(own) = own else {
                    return TerminalMass::default();
                };
                let mut aa = [0.; 3];
                let mut bb = [0.; 3];
                let mut v = [total, 0., 0.];
                let mut actual = [0usize; 3];
                let mut same = 0.;
                for &(r, hand, w) in rows {
                    let has_a = hand.contains(&a);
                    let has_b = hand.contains(&b);
                    if has_a {
                        aa[0] += w;
                    }
                    if has_b {
                        bb[0] += w;
                    }
                    if has_a && has_b {
                        same = w;
                    }
                    if !has_a && !has_b {
                        actual[0] += 1;
                    }
                    if r < own {
                        v[1] += w;
                        if has_a {
                            aa[1] += w;
                        }
                        if has_b {
                            bb[1] += w;
                        }
                        if !has_a && !has_b {
                            actual[1] += 1;
                        }
                    }
                }
                for &(r, hand, w) in rows.iter().rev() {
                    if r <= own {
                        break;
                    }
                    v[2] += w;
                    let has_a = hand.contains(&a);
                    let has_b = hand.contains(&b);
                    if has_a {
                        aa[2] += w;
                    }
                    if has_b {
                        bb[2] += w;
                    }
                    if !has_a && !has_b {
                        actual[2] += 1;
                    }
                }
                let value = [
                    v[0] - aa[0] - bb[0] + same,
                    v[1] - aa[1] - bb[1],
                    v[2] - aa[2] - bb[2],
                ];
                if actual.iter().zip(value).any(|(&c, w)| c > 0 && w <= error) {
                    let mut t = TerminalMass::default();
                    for &(r, hand, w) in rows {
                        if hand.contains(&a) || hand.contains(&b) {
                            continue;
                        }
                        t.compatible += w;
                        if r < own {
                            t.win += w;
                        } else if r > own {
                            t.loss += w;
                        }
                    }
                    t
                } else {
                    let z = |i: usize| if actual[i] == 0 { 0. } else { value[i] };
                    TerminalMass {
                        compatible: z(0),
                        win: z(1),
                        loss: z(2),
                    }
                }
            })
            .collect()
    }

    pub(crate) fn evaluate_reusing(
        &self,
        weights: &[f64],
        scratch: &mut TerminalScratch,
    ) -> Result<Vec<TerminalMass>, String> {
        if weights.len() != self.opp_len
            || weights
                .iter()
                .any(|&w| !w.is_finite() || !(0. ..=1.).contains(&w))
        {
            return Err("invalid terminal opponent reach".into());
        }
        if self.opp_len <= 8 {
            return Ok(self.evaluate_small(weights));
        }
        let TerminalScratch {
            rows,
            all_rows,
            card_rows,
            all,
            by_card,
        } = scratch;
        rows.clear();
        all_rows.clear();
        for card in &mut *card_rows {
            card.clear();
        }
        let mut lookup = [0.; MAX_COMBOS];
        for &(r, c @ [a, b], i) in &self.opp_sorted {
            let w = weights[i];
            lookup[key(a, b)] = w;
            if w > 0. {
                rows.push((r, c, w));
                all_rows.push((r, w));
                card_rows[usize::from(a)].push((r, w));
                card_rows[usize::from(b)].push((r, w));
            }
        }
        all.replace_sorted(all_rows);
        for (bucket, entries) in by_card.iter_mut().zip(card_rows) {
            bucket.replace_sorted(entries);
        }
        Ok(self.combine_buckets(rows, all, by_card, &lookup))
    }

    fn combine_buckets(
        &self,
        rows: &[(u32, Combo, f64)],
        all: &Bucket,
        by_card: &[Bucket; 52],
        lookup: &[f64; MAX_COMBOS],
    ) -> Vec<TerminalMass> {
        let mut out = Vec::with_capacity(self.hero.len());
        let error = all.total() * (32. * f64::EPSILON * (rows.len() + 1) as f64);
        for &([a, b], own) in &self.hero {
            let Some(own) = own else {
                out.push(TerminalMass::default());
                continue;
            };
            let same = lookup[key(a, b)];
            let aa = &by_card[usize::from(a)];
            let bb = &by_card[usize::from(b)];
            let (v, n) = all.by_rank(own);
            let (av, an) = aa.by_rank(own);
            let (bv, bn) = bb.by_rank(own);
            let counts = [
                all.ranks.len() + usize::from(same > 0.) - aa.ranks.len() - bb.ranks.len(),
                n[0] - an[0] - bn[0],
                n[1] - an[1] - bn[1],
            ];
            let val = [
                all.total() - aa.total() - bb.total() + same,
                v[0] - av[0] - bv[0],
                v[1] - av[1] - bv[1],
            ];
            if counts
                .iter()
                .zip(val)
                .any(|(&count, w)| count > 0 && w <= error)
            {
                let mut t = TerminalMass::default();
                for &(r, hand, w) in rows {
                    if hand.contains(&a) || hand.contains(&b) {
                        continue;
                    }
                    t.compatible += w;
                    if r < own {
                        t.win += w;
                    } else if r > own {
                        t.loss += w;
                    }
                }
                out.push(t);
            } else {
                let z = |i: usize| if counts[i] == 0 { 0. } else { val[i] };
                out.push(TerminalMass {
                    compatible: z(0),
                    win: z(1),
                    loss: z(2),
                });
            }
        }
        out
    }

    fn evaluate_bucket(&self, weights: &[f64]) -> Vec<TerminalMass> {
        let mut lookup = [0.; MAX_COMBOS];
        let rows: Vec<_> = self
            .opp_sorted
            .iter()
            .filter_map(|&(r, c, i)| {
                let w = weights[i];
                lookup[key(c[0], c[1])] = w;
                (w > 0.).then_some((r, c, w))
            })
            .collect();
        let all = Bucket::from_sorted(&rows.iter().map(|&(r, _, w)| (r, w)).collect::<Vec<_>>());
        let mut card_rows: [Vec<Entry>; 52] = std::array::from_fn(|_| Vec::new());
        for &(r, [a, b], w) in &rows {
            card_rows[usize::from(a)].push((r, w));
            card_rows[usize::from(b)].push((r, w));
        }
        let by_card = card_rows.map(|x| Bucket::from_sorted(&x));
        self.combine_buckets(&rows, &all, &by_card, &lookup)
    }
}

#[cfg(test)]
#[path = "tests/fixtures/hu_capacity.rs"]
mod wide_fixture;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::{card, combo};
    fn direct(board: [Card; 5], hero: Combo, inputs: &[(Combo, f64)]) -> TerminalMass {
        let mut t = TerminalMass::default();
        if hero.iter().any(|c| board.contains(c)) {
            return t;
        }
        let r = rank(board, hero);
        for &(hand, w) in inputs {
            if hand.iter().any(|c| board.contains(c) || hero.contains(c)) {
                continue;
            }
            t.compatible += w;
            match r.cmp(&rank(board, hand)) {
                std::cmp::Ordering::Greater => t.win += w,
                std::cmp::Ordering::Less => t.loss += w,
                _ => (),
            }
        }
        t
    }
    fn b(cards: [&str; 5]) -> [Card; 5] {
        cards.map(|c| card(c).unwrap())
    }
    fn c(cards: &str) -> Combo {
        combo(cards).unwrap()
    }

    #[test]
    fn both_asymmetric_ranges_match_pair_oracle_on_three_boards() {
        let boards = [
            b(["2c", "3d", "7h", "9s", "Jc"]),
            b(["As", "Ks", "Qs", "Js", "Ts"]),
            b(["2c", "2h", "2s", "Ad", "Ac"]),
        ];
        let hands: Vec<Combo> = (0..52)
            .flat_map(|a| (a + 1..52).map(move |b| [a, b]))
            .collect();
        let weights = |salt: usize| {
            hands
                .iter()
                .enumerate()
                .filter(|(i, _)| (i * (salt + 1) + salt) % 11 != 0)
                .map(|(i, &h)| (h, ((i * salt + 1) % 17) as f64 / 16.))
                .collect::<Vec<_>>()
        };
        let a = weights(3);
        let bb = weights(5);
        let mut checks = 0;
        for board in boards {
            for (hero, opp) in [(&a, &bb), (&bb, &a)] {
                let hero: Vec<_> = hero.iter().map(|r| r.0).collect();
                let fast = river_terminal_mass(board, &hero, opp).unwrap();
                for (&h, f) in hero.iter().zip(fast) {
                    assert_eq!(direct(board, h, opp), f, "{board:?} {h:?}");
                    checks += 1;
                }
            }
        }
        assert!(checks > 7000);
        println!("validated {checks} dense weighted river terminal rows");
    }
    #[test]
    fn double_blocked_mass_and_tiny_positive_unblocked_weight() {
        let b = b(["2c", "3d", "7h", "9s", "Jc"]);
        let hero = c("AhAd");
        let a = river_terminal_mass(
            b,
            &[hero],
            &[
                (hero, 1.),
                (c("Ah5s"), 0.5),
                (c("Ad5s"), 0.25),
                (c("KcQc"), 1e-25),
            ],
        )
        .unwrap()[0];
        assert_eq!(a.compatible, 1e-25);
        assert_eq!(a.win, 1e-25);
        assert_eq!(a.loss, 0.);
    }
    #[test]
    fn reused_scratch_matches_fresh_buckets_and_independent_pairs() {
        let board = [
            card("Ac").unwrap(),
            card("2h").unwrap(),
            card("7s").unwrap(),
            card("3d").unwrap(),
            card("Jh").unwrap(),
        ];
        let combos: Vec<Combo> = (0..52)
            .flat_map(|a| ((a + 1)..52).map(move |b| [a, b]))
            .collect();
        let hero: Vec<_> = combos.iter().copied().step_by(7).take(100).collect();
        let mut scratch = TerminalScratch::default();
        for width in [236, 9, 49, 195, 14, 318] {
            let opponents: Vec<_> = combos.iter().copied().step_by(3).take(width).collect();
            let plan = RiverTerminalPlan::new(board, &hero, &opponents).unwrap();
            for mode in 0..4 {
                let weights: Vec<_> = (0..width)
                    .map(|i| match mode {
                        0 => 0.,
                        1 => (i % 17) as f64 / 17.,
                        2 if i % 11 == 1 => 1e-18,
                        2 if i % 11 == 0 => 1.,
                        2 => 0.,
                        _ if i % 2 == 0 => 0.75,
                        _ => 0.25,
                    })
                    .collect();
                let original = plan.evaluate_bucket(&weights);
                let reused = plan.evaluate_reusing(&weights, &mut scratch).unwrap();
                let input: Vec<_> = opponents.iter().copied().zip(weights).collect();
                for ((got, want), &h) in reused.iter().zip(&original).zip(&hero) {
                    for (new, old) in [got.compatible, got.win, got.loss].into_iter().zip([
                        want.compatible,
                        want.win,
                        want.loss,
                    ]) {
                        assert_eq!(new.to_bits(), old.to_bits());
                    }
                    let exact = direct(board, h, &input);
                    for (new, oracle) in [got.compatible, got.win, got.loss].into_iter().zip([
                        exact.compatible,
                        exact.win,
                        exact.loss,
                    ]) {
                        assert!((new - oracle).abs() < 1e-10);
                    }
                }
            }
        }
    }
    #[test]
    fn ties_and_empty_or_malformed_inputs() {
        let roy = b(["As", "Ks", "Qs", "Js", "Ts"]);
        let h = c("2d3c");
        let a = river_terminal_mass(roy, &[h], &[(h, 1.), (c("4d5h"), 0.25), (c("AsAd"), 0.75)])
            .unwrap()[0];
        assert_eq!(
            a,
            TerminalMass {
                compatible: 0.25,
                win: 0.,
                loss: 0.
            }
        );
        assert_eq!(
            river_terminal_mass(roy, &[h], &[]).unwrap(),
            [TerminalMass::default()]
        );
        assert!(river_terminal_mass([0; 5], &[h], &[]).is_err());
        assert!(river_terminal_mass(roy, &[h, h], &[]).is_err());
        assert!(river_terminal_mass(roy, &[h], &[(h, 1.), ([h[1], h[0]], 0.)]).is_err());
        assert!(river_terminal_mass(roy, &[h], &[([0, 52], 1.)]).is_err());
        assert!(river_terminal_mass(roy, &[h], &[(h, f64::NAN)]).is_err());
    }
    #[test]
    #[ignore = "opt-in terminal-only timing, not a full-tree comparison"]
    fn compare_to_preranked_pair_scan() {
        use std::hint::black_box;
        use std::time::Instant;
        let board = b(["2c", "3d", "7h", "9s", "Jc"]);
        let hero: Vec<_> = (0..52)
            .flat_map(|a| (a + 1..52).map(move |b| [a, b]))
            .filter(|h| !h.iter().any(|c| board.contains(c)))
            .collect();
        let other: Vec<_> = hero
            .iter()
            .enumerate()
            .map(|(i, &h)| (h, ((i * 37 + 11) % 129) as f64 / 128.))
            .collect();
        let ranked_pair = || {
            let ranked: Vec<_> = other
                .iter()
                .map(|&(h, w)| (mask(h), rank(board, h), w))
                .collect();
            hero.iter()
                .map(|&h| {
                    let mr = mask(h);
                    let rr = rank(board, h);
                    let mut v = TerminalMass::default();
                    for &(mo, ro, w) in &ranked {
                        if mr & mo == 0 {
                            v.compatible += w;
                            if rr > ro {
                                v.win += w;
                            } else if rr < ro {
                                v.loss += w;
                            }
                        }
                    }
                    v
                })
                .collect::<Vec<_>>()
        };
        let fast = || river_terminal_mass(board, &hero, &other).unwrap();
        assert_eq!(ranked_pair(), fast());
        let mut times = [vec![], vec![]];
        for n in 0..7 {
            for mode in [n % 2, 1 - n % 2] {
                let t = Instant::now();
                for _ in 0..12 {
                    black_box(if mode == 0 { ranked_pair() } else { fast() });
                }
                times[mode].push(t.elapsed().as_micros());
            }
        }
        for i in 0..2 {
            times[i].sort_unstable();
        }
        println!(
            "one full river terminal batch: 1081 x 1081, paired medians per 12 jobs: {:?} us",
            [times[0][3], times[1][3]]
        );
    }

    #[test]
    #[ignore = "opt-in matched wide frozen-terminal correctness and microtiming"]
    fn benchmark_frozen_498x712_terminal() {
        use std::hint::black_box;
        use std::io::{BufWriter, Write};
        use std::time::Instant;

        let board = b(["8h", "7d", "2c", "9s", "Jc"]);
        let ranges = super::wide_fixture::synthetic_ranges([board[0], board[1], board[2]]);
        assert_eq!(ranges.each_ref().map(Vec::len), [498, 712]);
        let hands = ranges
            .each_ref()
            .map(|side| side.iter().map(|x| x.0).collect::<Vec<_>>());
        let weights = ranges
            .each_ref()
            .map(|side| side.iter().map(|x| x.1).collect::<Vec<_>>());
        let plans: [_; 2] = std::array::from_fn(|p| {
            RiverTerminalPlan::new(board, &hands[p], &hands[1 - p]).unwrap()
        });
        let board_mask = board.into_iter().fold(0u64, |m, c| m | (1u64 << c));
        let ranked = hands.each_ref().map(|side| {
            side.iter()
                .map(|&h| {
                    let m = mask(h);
                    (m, (m & board_mask == 0).then(|| rank(board, h)))
                })
                .collect::<Vec<_>>()
        });
        let counts = ranked
            .each_ref()
            .map(|row| row.iter().filter(|r| r.1.is_some()).count());
        let compatible_pairs = ranked[0]
            .iter()
            .filter(|l| l.1.is_some())
            .flat_map(|l| {
                ranked[1]
                    .iter()
                    .filter(move |r| r.1.is_some() && l.0 & r.0 == 0)
            })
            .count();
        let as_bits = |m: TerminalMass| [m.compatible.to_bits(), m.win.to_bits(), m.loss.to_bits()];
        let mut scratch = TerminalScratch::default();
        let mut dense = [Vec::new(), Vec::new()];
        let mut max_error = 0.0f64;
        for mode in [0, 1, 2, 0] {
            for p in 0..2 {
                let this_reach: Vec<_> = weights[1 - p]
                    .iter()
                    .enumerate()
                    .map(|(i, &w)| {
                        if mode == 2 || (mode == 1 && i % 4 == 0) {
                            0.
                        } else {
                            w
                        }
                    })
                    .collect();
                let fresh = plans[p].evaluate(&this_reach).unwrap();
                let reused = plans[p]
                    .evaluate_reusing(&this_reach, &mut scratch)
                    .unwrap();
                assert_eq!(fresh.len(), hands[p].len());
                for ((&a, &b), &(hero_mask, hero_rank)) in fresh.iter().zip(&reused).zip(&ranked[p])
                {
                    assert_eq!(as_bits(a), as_bits(b));
                    let mut exact = [0u32; 3];
                    if let Some(hero_rank) = hero_rank {
                        for (&(opp_mask, opp_rank), &w) in ranked[1 - p].iter().zip(&this_reach) {
                            let Some(opp_rank) = opp_rank else { continue };
                            if hero_mask & opp_mask != 0 {
                                continue;
                            }
                            let units = (w * 100.).round() as u32;
                            exact[0] += units;
                            if hero_rank > opp_rank {
                                exact[1] += units
                            }
                            if hero_rank < opp_rank {
                                exact[2] += units
                            }
                        }
                    }
                    for (x, y) in [b.compatible, b.win, b.loss].into_iter().zip(exact) {
                        let error = (x - f64::from(y) / 100.).abs();
                        assert!(error <= 1e-10 && (y != 0 || x == 0.), "{mode} {p} {x} {y}");
                        max_error = max_error.max(error);
                    }
                }
                if mode == 0 {
                    dense[p] = reused;
                }
            }
        }
        // Optional dump of measured dense outputs for a separate five-of-seven oracle.
        if let Some(path) = std::env::var_os("RIVERLINE_WIDE_TERMINAL_WIRE") {
            let mut out = BufWriter::new(
                std::fs::OpenOptions::new()
                    .create_new(true)
                    .write(true)
                    .open(path)
                    .unwrap(),
            );
            writeln!(out, "wide-terminal\t1\t8h\t7d\t2c\t9s\tJc").unwrap();
            for p in 0..2 {
                for (((&hand, &w), &m), &(_, rank)) in hands[p]
                    .iter()
                    .zip(&weights[p])
                    .zip(&dense[p])
                    .zip(&ranked[p])
                {
                    let label = crate::cards::label(hand);
                    writeln!(
                        out,
                        "row\t{p}\t{label}\t{w}\t{}\t{}\t{}\t{}",
                        rank.is_some(),
                        m.compatible,
                        m.win,
                        m.loss
                    )
                    .unwrap();
                }
            }
            out.flush().unwrap();
        }
        const BATCH: u32 = 96;
        let mut measurements = [Vec::new(), Vec::new()];
        for pair in 0..9 {
            for mode in [pair % 2, 1 - pair % 2] {
                let t = Instant::now();
                for _ in 0..BATCH {
                    for p in 0..2 {
                        let w = black_box(weights[1 - p].as_slice());
                        black_box(if mode == 0 {
                            plans[p].evaluate(w).unwrap()
                        } else {
                            plans[p].evaluate_reusing(w, &mut scratch).unwrap()
                        });
                    }
                }
                measurements[mode].push(t.elapsed().as_secs_f64() * 1e6 / f64::from(BATCH));
            }
        }
        let median = measurements.each_ref().map(|r| {
            let mut vals = r.clone();
            vals.sort_by(f64::total_cmp);
            vals[4]
        });
        println!("board 8h7d2c9sJc: fresh/reused microseconds per both-seat evaluation; 9 alternating pairs, {BATCH} jobs each");
        println!("live {counts:?}; compatible pairs {compatible_pairs}; max exact-sum error {max_error:.12e}; samples {measurements:?}; medians {median:?}");
    }

    #[test]
    fn small_kernel_matches_rank_buckets_bit_for_bit() {
        let hero = [
            "AcAd", "AhTh", "7c8c", "2c8s", "QdTs", "6h6s", "JhJs", "AsKs",
        ]
        .map(|x| combo(x).unwrap());
        let other = [
            "KcKd", "Kc9c", "8cQs", "QdTs", "AhKh", "6h6s", "AcAd", "KcAc",
        ]
        .map(|x| combo(x).unwrap());
        for b in [
            ["2c", "3d", "7h", "9s", "Jc"],
            ["As", "Ks", "Qs", "Js", "Ts"],
            ["2h", "3d", "7h", "9s", "Jc"],
        ] {
            let board = b.map(|s| card(s).unwrap());
            for width in 0..=8 {
                let plan = RiverTerminalPlan::new(board, &hero, &other[..width]).unwrap();
                for salt in 0..97 {
                    let mut w = vec![0.; width];
                    for (i, x) in w.iter_mut().enumerate() {
                        *x = match (salt + i * 13) % 11 {
                            0 => 0.,
                            1 => 1.,
                            2 => 1e-100,
                            3 => 0.22,
                            4 => 0.333_333_333_333_333_3,
                            5 => f64::EPSILON,
                            6 => 0.7,
                            7 => 0.999_999_999_999_999_9,
                            8 => -0.,
                            9 => 0.875,
                            _ => 1e-18,
                        };
                    }
                    let [fast, slow] =
                        [plan.evaluate(&w).unwrap(), plan.evaluate_bucket(&w)].map(|v| {
                            v.into_iter()
                                .map(|x| {
                                    [x.compatible.to_bits(), x.win.to_bits(), x.loss.to_bits()]
                                })
                                .collect::<Vec<_>>()
                        });
                    assert_eq!(fast, slow, "board {board:?} width {width} profile {salt}");
                }
            }
        }
    }
}
