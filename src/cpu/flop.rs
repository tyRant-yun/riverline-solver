//! Bounded exact enumeration for flop checkdown. No betting strategy is solved.
use crate::cards::{rank, Card, Combo};
use crate::turn_policy::checked_hands;
use std::cmp::Ordering;

#[derive(Debug)]
pub struct FlopCheckdown {
    pub ordered_runouts: usize,
    pub equity_oop: f64,
    pub ev_oop_cbb: f64,
}

pub fn checkdown(
    board: [Card; 3],
    ranges: [&[(Combo, f64)]; 2],
    pot: u32,
    max_ordered_outcomes: usize,
) -> Result<FlopCheckdown, String> {
    let mut board_mask = 0;
    for card in board {
        if card >= 52 || board_mask & (1u64 << card) != 0 {
            return Err("invalid flop board".into());
        }
        board_mask |= 1u64 << card;
    }
    if pot == 0 {
        return Err("positive pot required".into());
    }
    let [a, b] = [
        checked_hands(ranges[0], board_mask)?,
        checked_hands(ranges[1], board_mask)?,
    ];
    const RUNOUTS: usize = 45 * 44;
    // Reject conservatively before enumerating any deals, without dropping range rows.
    if a.len()
        .checked_mul(b.len())
        .and_then(|n| n.checked_mul(RUNOUTS))
        .is_none_or(|n| n > max_ordered_outcomes)
    {
        return Err("flop checkdown work budget exceeded".into());
    }
    let mut mass = 0.;
    let mut weighted_twice_equity = 0.;
    let mut outcomes = 0;
    for &(ha, wa) in &a {
        for &(hb, wb) in &b {
            let am = (1u64 << ha[0]) | (1u64 << ha[1]);
            let bm = (1u64 << hb[0]) | (1u64 << hb[1]);
            if am & bm != 0 {
                continue;
            }
            let used = board_mask | am | bm;
            let mut points = 0;
            for t in 0..52 {
                if used & (1u64 << t) != 0 {
                    continue;
                }
                for r in (t + 1)..52 {
                    if used & (1u64 << r) != 0 {
                        continue;
                    }
                    let five = [board[0], board[1], board[2], t, r];
                    points += match rank(five, ha).cmp(&rank(five, hb)) {
                        Ordering::Greater => 2,
                        Ordering::Equal => 1,
                        Ordering::Less => 0,
                    }
                }
            }
            let weight = wa * wb;
            if weight <= 0. {
                return Err("compatible weight underflow".into());
            }
            mass += weight;
            weighted_twice_equity += weight * f64::from(points);
            outcomes += RUNOUTS;
        }
    }
    if mass <= 0. {
        return Err("no compatible private deal".into());
    }
    // Each unordered pair contributes two equivalently ranked ordered paths.
    let equity_oop = weighted_twice_equity / (mass * RUNOUTS as f64);
    Ok(FlopCheckdown {
        ordered_runouts: outcomes,
        equity_oop,
        ev_oop_cbb: f64::from(pot) * (equity_oop - 0.5),
    })
}
