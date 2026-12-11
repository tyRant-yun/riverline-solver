//! Exact chance enumeration for a fixed HU turn; not a turn betting solver.
use crate::cards::{mask, rank, Card, Combo};
use std::collections::BTreeSet;

#[derive(Debug)]
pub struct RiverOutcome {
    pub card: Card,
    pub probability: f64,
    pub oop_equity: Option<f64>,
}

#[derive(Debug)]
pub struct TurnCheckdown {
    pub rivers: Vec<RiverOutcome>,
    pub oop_equity: f64,
}

/// Each input weight already includes that player's action reach, if conditioning
/// on a public line. No suit bucketing, sampling, or averaging of card buckets.
pub fn checkdown(
    board: [Card; 4],
    ranges: [&[(Combo, f64)]; 2],
) -> Result<TurnCheckdown, &'static str> {
    let mut board_mask = 0u64;
    for c in board {
        if c >= 52 || board_mask & (1u64 << c) != 0 {
            return Err("invalid turn board");
        }
        board_mask |= 1u64 << c;
    }

    let mut hands: [Vec<_>; 2] = Default::default();
    for (range, out) in ranges.into_iter().zip(&mut hands) {
        let mut seen = BTreeSet::new();
        let scale = range.iter().map(|(_, w)| *w).fold(0., f64::max);
        for &(mut hand, weight) in range {
            hand.sort_unstable();
            if hand[1] >= 52
                || hand[0] == hand[1]
                || !weight.is_finite()
                || weight < 0.
                || mask(hand) & board_mask != 0
                || !seen.insert(hand)
            {
                return Err("invalid combo or weight");
            }
            if weight > 0. {
                out.push((hand, mask(hand), weight / scale));
            }
        }
    }

    let mut mass = [0.; 52];
    let mut wins = [0.; 52];
    let mut joint_total = 0.;
    for &(a, a_mask, a_weight) in &hands[0] {
        for &(b, b_mask, b_weight) in &hands[1] {
            if a_mask & b_mask != 0 {
                continue;
            }
            let weight = a_weight * b_weight;
            if weight == 0. {
                return Err("positive compatible weight underflow");
            }
            joint_total += weight;
            let mut available = ((1u64 << 52) - 1) & !(board_mask | a_mask | b_mask);
            debug_assert_eq!(available.count_ones(), 44);
            while available != 0 {
                let c = available.trailing_zeros() as Card;
                available &= available - 1;
                let five = [board[0], board[1], board[2], board[3], c];
                let value = match rank(five, a).cmp(&rank(five, b)) {
                    std::cmp::Ordering::Greater => 1.,
                    std::cmp::Ordering::Equal => 0.5,
                    std::cmp::Ordering::Less => 0.,
                };
                mass[c as usize] += weight;
                wins[c as usize] += weight * value;
            }
        }
    }
    if joint_total == 0. {
        return Err("no compatible positive deal mass");
    }
    let norm = 44. * joint_total;
    Ok(TurnCheckdown {
        oop_equity: wins.iter().sum::<f64>() / norm,
        rivers: (0..52u8)
            .filter(|&c| board_mask & (1u64 << c) == 0)
            .map(|c| {
                let (m, w) = (mass[c as usize], wins[c as usize]);
                RiverOutcome {
                    card: c,
                    probability: m / norm,
                    oop_equity: if m > 0. { Some(w / m) } else { None },
                }
            })
            .collect(),
    })
}
