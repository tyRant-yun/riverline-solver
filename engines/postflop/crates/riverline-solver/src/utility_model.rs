//! Offline terminal-value primitives. These do not implement a poker strategy solver.
//!
//! ICM is the Malmuth-Harville finishing-order model, not a future-game simulation.
//! Full-field prize equities may change for players outside the current hand.
//! No result from this module is an old-profile chipEV/exploitability result.
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub const MAX_ICM_PLAYERS: usize = 20;
pub const MAX_JSON_CHIPS: u64 = (1_u64 << 53) - 1;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IcmInput {
    /// All surviving players, including players at other tables. No zero stacks.
    pub stacks: Vec<u64>,
    /// All remaining finishing places, best first; explicitly include unpaid zeros.
    pub payouts: Vec<f64>,
    /// Required assertion by the caller. A table-only sample must be rejected.
    pub complete_field: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IcmValues {
    pub model: String,
    pub unit: String,
    pub equities: Vec<f64>,
    /// [player][place], with place zero meaning first.
    pub finish_probabilities: Vec<Vec<f64>>,
    pub subset_states: usize,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChipTerminalInput {
    /// Complete table, after settlement and any uncalled-bet returns.
    pub starting_stacks: Vec<u64>,
    pub final_stacks: Vec<u64>,
    pub big_blind: u64,
    /// Actual already-settled rake/drop, not a rake schedule inferred here.
    pub rake_collected: u64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChipTerminalValues {
    pub unit: String,
    pub origin: String,
    pub delta_chips: Vec<i64>,
    pub delta_bb: Vec<f64>,
    pub rake_collected: u64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TournamentTerminalInput {
    pub starting_field: IcmInput,
    /// Full field after a single hand; off-table stacks must remain unchanged.
    pub final_stacks: Vec<u64>,
    /// 2..=6 distinct indices into the full field, not local seat numbers.
    pub table_players: Vec<usize>,
    /// Caller-adjudicated finish groups, worst first. Players within a group tie.
    /// Must list exactly all newly eliminated players; never inferred from zeros.
    pub eliminated_groups_worst_first: Vec<Vec<usize>>,
    pub big_blind: u64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TournamentTerminalValues {
    pub model: String,
    pub unit: String,
    pub origin: String,
    pub starting_equities: Vec<f64>,
    pub final_equities: Vec<f64>,
    pub delta_payout_units: Vec<f64>,
    pub delta_chips: Vec<i64>,
    pub delta_bb: Vec<f64>,
    pub eliminated_groups_worst_first: Vec<Vec<usize>>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HuIcmActionInput {
    pub field: IcmInput,
    pub big_blind: u64,
    /// Already-qualified values at the same current-node/sunk-investment origin.
    /// Omission/null is a protocol error, never an implicit zero.
    pub action_ev_bb: Vec<f64>,
    pub chosen_index: usize,
    pub source_qualified: bool,
    pub metric_origin: String,
    pub metric_invested: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HuIcmActionValues {
    pub model: String,
    pub unit: String,
    pub origin: String,
    pub payout_units_per_bb: f64,
    pub relative_action_values: Vec<f64>,
    pub chosen_gap_payout_units: f64,
    pub source_strategy_reusable: bool,
}

/// Exactly TWO players left in the entire non-bounty tournament:
/// ICM_i = second_prize + (first_prize-second_prize) * chips_i / total_chips.
/// Converts differences at one fixed node; this does not infer absolute ICM EVs.
pub fn hu_icm_action_values(input: &HuIcmActionInput) -> Result<HuIcmActionValues, String> {
    let chips = validate_icm(&input.field)?;
    if input.field.stacks.len() != 2 {
        return Err(
            "HU ICM conversion requires exactly two players left in the ENTIRE field".into(),
        );
    }
    if !input.source_qualified
        || input.metric_origin != "current-node"
        || input.metric_invested != "sunk"
    {
        return Err("qualified chipEV and explicit current-node/sunk metric required".into());
    }
    if input.big_blind == 0
        || input.big_blind > MAX_JSON_CHIPS
        || input.action_ev_bb.is_empty()
        || input.action_ev_bb.len() > 16
        || input.chosen_index >= input.action_ev_bb.len()
        || input.action_ev_bb.iter().any(|x| !x.is_finite())
    {
        return Err("invalid big blind, action EV vector or chosen index".into());
    }
    let scale =
        (input.field.payouts[0] - input.field.payouts[1]) / chips as f64 * input.big_blind as f64;
    let values: Vec<f64> = input.action_ev_bb.iter().map(|x| x * scale).collect();
    let best = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let gap = (best - values[input.chosen_index]).max(0.0);
    if !scale.is_finite() || values.iter().any(|x| !x.is_finite()) || !gap.is_finite() {
        return Err("ICM conversion exceeds finite numeric capacity".into());
    }
    Ok(HuIcmActionValues {
        model: "two-survivor-icm-affine-chipEV".into(),
        unit: "payout-unit".into(),
        origin: "relative-current-node-sunk".into(),
        payout_units_per_bb: scale,
        relative_action_values: values,
        chosen_gap_payout_units: gap,
        source_strategy_reusable: true,
    })
}

fn total(stacks: &[u64]) -> Result<u64, String> {
    let sum = stacks.iter().try_fold(0_u64, |sum, value| {
        sum.checked_add(*value).ok_or("chip total overflows u64")
    })?;
    if sum > MAX_JSON_CHIPS {
        return Err("chip total exceeds exact JSON integer capacity".into());
    }
    Ok(sum)
}

fn validate_icm(input: &IcmInput) -> Result<u64, String> {
    let n = input.stacks.len();
    if !input.complete_field {
        return Err("ICM requires the complete surviving field, not only this table".into());
    }
    if !(1..=MAX_ICM_PLAYERS).contains(&n) {
        return Err("exact ICM supports 1..=20 surviving players; never truncate the field".into());
    }
    if input.stacks.contains(&0) {
        return Err(
            "ICM inputs require positive surviving stacks; adjudicate eliminations first".into(),
        );
    }
    if input.payouts.len() != n
        || input.payouts.iter().any(|x| !x.is_finite() || *x < 0.0)
        || input.payouts.windows(2).any(|w| w[0] < w[1])
        || input.payouts[0] == 0.0
        || !input.payouts.iter().sum::<f64>().is_finite()
    {
        return Err("payouts must cover every remaining place, be finite, nonnegative, descending and nonzero".into());
    }
    total(&input.stacks)
}

/// Exact subset DP for the ICM model (floating-point arithmetic, no Monte Carlo).
/// O(n * 2^n) time, two 8-byte arrays per subset, with a fixed 20-player cap.
pub fn exact_icm(input: &IcmInput) -> Result<IcmValues, String> {
    let chips = validate_icm(input)?;
    let n = input.stacks.len();
    let states = 1_usize << n;
    let mut removed_chips = vec![0_u64; states];
    for mask in 1..states {
        let player = mask.trailing_zeros() as usize;
        removed_chips[mask] = removed_chips[mask & (mask - 1)] + input.stacks[player];
    }
    // Each mask is the unordered set of players already placed, best first.
    let mut reach = vec![0_f64; states];
    reach[0] = 1.0;
    let mut finish = vec![vec![0_f64; n]; n];
    for mask in 0..states - 1 {
        let place = mask.count_ones() as usize;
        let remaining = chips - removed_chips[mask];
        for (player, probabilities) in finish.iter_mut().enumerate() {
            let bit = 1 << player;
            if mask & bit == 0 {
                let probability = reach[mask] * (input.stacks[player] as f64 / remaining as f64);
                probabilities[place] += probability;
                reach[mask | bit] += probability;
            }
        }
    }
    let equities = finish
        .iter()
        .map(|places| {
            places
                .iter()
                .zip(&input.payouts)
                .map(|(p, prize)| p * prize)
                .sum()
        })
        .collect();
    Ok(IcmValues {
        model: "malmuth-harville-icm-exact-subset-dp".into(),
        unit: "payout-unit".into(),
        equities,
        finish_probabilities: finish,
        subset_states: states,
    })
}

fn chip_deltas(start: &[u64], end: &[u64], bb: u64) -> Result<(Vec<i64>, Vec<f64>), String> {
    if start.len() != end.len() || bb == 0 || bb > MAX_JSON_CHIPS {
        return Err("stack dimensions must match and big blind must be positive/exact".into());
    }
    total(start)?;
    total(end)?;
    let chips: Vec<i64> = start
        .iter()
        .zip(end)
        .map(|(a, b)| *b as i64 - *a as i64)
        .collect();
    let bbs = chips
        .iter()
        .map(|delta| *delta as f64 / bb as f64)
        .collect();
    Ok((chips, bbs))
}

/// Values for an already settled 2..=6-player cash hand, including actual rake.
/// This validates conservation; it does not invent pot, rake or odd-chip rules.
pub fn cash_terminal_values(input: &ChipTerminalInput) -> Result<ChipTerminalValues, String> {
    if !(2..=6).contains(&input.starting_stacks.len()) || input.starting_stacks.contains(&0) {
        return Err("cash utility requires 2..=6 initially funded table players".into());
    }
    let (delta_chips, delta_bb) =
        chip_deltas(&input.starting_stacks, &input.final_stacks, input.big_blind)?;
    if total(&input.final_stacks)?.checked_add(input.rake_collected)
        != Some(total(&input.starting_stacks)?)
    {
        return Err("settled cash stacks plus explicit rake must conserve starting chips".into());
    }
    Ok(ChipTerminalValues {
        unit: "chips-and-bb".into(),
        origin: "hand-start-stack-difference".into(),
        delta_chips,
        delta_bb,
        rake_collected: input.rake_collected,
    })
}

/// Chip values and prize-equity changes of an adjudicated non-bounty MTT hand.
/// Evaluate EACH terminal before taking expectations; ICM is nonlinear.
pub fn tournament_terminal_values(
    input: &TournamentTerminalInput,
) -> Result<TournamentTerminalValues, String> {
    let starting_chips = validate_icm(&input.starting_field)?;
    let n = input.starting_field.stacks.len();
    if n < 2 || input.final_stacks.len() != n || total(&input.final_stacks)? != starting_chips {
        return Err(
            "tournament hand must conserve the entire field and have matching dimensions".into(),
        );
    }
    let table: HashSet<usize> = input.table_players.iter().copied().collect();
    if !(2..=6).contains(&table.len())
        || table.len() != input.table_players.len()
        || table.iter().any(|i| *i >= n)
    {
        return Err("table must contain 2..=6 unique valid full-field player indices".into());
    }
    for i in 0..n {
        if !table.contains(&i) && input.starting_field.stacks[i] != input.final_stacks[i] {
            return Err("off-table chips changed in a single-hand terminal".into());
        }
    }
    let zeros: HashSet<usize> = input
        .final_stacks
        .iter()
        .enumerate()
        .filter_map(|(i, x)| (*x == 0).then_some(i))
        .collect();
    let mut adjudicated = HashSet::new();
    for group in &input.eliminated_groups_worst_first {
        if group.is_empty() {
            return Err("elimination groups must not be empty".into());
        }
        for player in group {
            if !zeros.contains(player) || !table.contains(player) || !adjudicated.insert(*player) {
                return Err(
                    "elimination groups must uniquely name only newly eliminated table players"
                        .into(),
                );
            }
        }
    }
    if zeros != adjudicated {
        return Err(
            "zero-stack finish order is unknown; supply every eliminated player explicitly".into(),
        );
    }
    let survivors: Vec<usize> = input
        .final_stacks
        .iter()
        .enumerate()
        .filter_map(|(i, x)| (*x > 0).then_some(i))
        .collect();
    if survivors.is_empty() {
        return Err("tournament has no surviving player".into());
    }
    let starting = exact_icm(&input.starting_field)?;
    let remaining = exact_icm(&IcmInput {
        stacks: survivors.iter().map(|i| input.final_stacks[*i]).collect(),
        payouts: input.starting_field.payouts[..survivors.len()].to_vec(),
        complete_field: true,
    })?;
    let mut final_equities = vec![0.0; n];
    for (i, player) in survivors.iter().enumerate() {
        final_equities[*player] = remaining.equities[i];
    }
    let mut next_bottom = n;
    for group in &input.eliminated_groups_worst_first {
        let first_place_index = next_bottom - group.len();
        // Divide each prize before summation to avoid overflowing a finite mean.
        let prize: f64 = input.starting_field.payouts[first_place_index..next_bottom]
            .iter()
            .map(|x| x / group.len() as f64)
            .sum();
        for player in group {
            final_equities[*player] = prize;
        }
        next_bottom = first_place_index;
    }
    let delta_payout_units = final_equities
        .iter()
        .zip(&starting.equities)
        .map(|(b, a)| b - a)
        .collect();
    let (delta_chips, delta_bb) = chip_deltas(
        &input.starting_field.stacks,
        &input.final_stacks,
        input.big_blind,
    )?;
    Ok(TournamentTerminalValues {
        model: starting.model,
        unit: "payout-unit".into(),
        origin: "hand-start-prize-equity-difference".into(),
        starting_equities: starting.equities,
        final_equities,
        delta_payout_units,
        delta_chips,
        delta_bb,
        eliminated_groups_worst_first: input.eliminated_groups_worst_first.clone(),
    })
}
