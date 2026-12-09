//! CPU card preprocessing for the separate GPU backend; no strategy computation.
use postflop_solver::card_from_str;
use serde::{Deserialize, Serialize};
use std::io::{self, Read};
mod gpu_support;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    boards: Vec<Vec<String>>,
    hands: [Vec<String>; 2],
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Output {
    ranks: [Vec<Vec<u32>>; 2],
    peak_working_set_bytes: Option<usize>,
}
fn straight(mask: u16) -> Option<u32> {
    for high in (4..13).rev() {
        if mask & (31 << (high - 4)) == 31 << (high - 4) {
            return Some(high + 2);
        }
    }
    if mask & 0x100f == 0x100f {
        Some(5)
    } else {
        None
    }
}
fn encode(category: u32, values: &[u32]) -> u32 {
    let mut score = category;
    for i in 0..5 {
        score = score * 15 + values.get(i).copied().unwrap_or(0);
    }
    score
}
fn top(mask: u16, count: usize) -> Vec<u32> {
    (0..13)
        .rev()
        .filter(|r| mask & (1 << r) != 0)
        .take(count)
        .map(|r| r + 2)
        .collect()
}
fn rank7(cards: &[u8]) -> u32 {
    let mut counts = [0; 13];
    let mut suits = [0u16; 4];
    let mut mask = 0u16;
    for &card in cards {
        let r = (card / 4) as usize;
        counts[r] += 1;
        suits[(card % 4) as usize] |= 1 << r;
        mask |= 1 << r;
    }
    let flush = suits.iter().find(|m| m.count_ones() >= 5).copied();
    if let Some(m) = flush {
        if let Some(s) = straight(m) {
            return encode(8, &[s]);
        }
    }
    if let Some(q) = (0..13).rev().find(|&r| counts[r] == 4) {
        let mut v = vec![q as u32 + 2];
        v.extend(top(mask & !(1 << q), 1));
        return encode(7, &v);
    }
    let trips: Vec<_> = (0..13).rev().filter(|&r| counts[r] >= 3).collect();
    if let Some(&t) = trips.first() {
        if let Some(pair) = (0..13).rev().find(|&r| r != t && counts[r] >= 2) {
            return encode(6, &[t as u32 + 2, pair as u32 + 2]);
        }
    }
    if let Some(m) = flush {
        return encode(5, &top(m, 5));
    }
    if let Some(s) = straight(mask) {
        return encode(4, &[s]);
    }
    if let Some(&t) = trips.first() {
        let mut v = vec![t as u32 + 2];
        v.extend(top(mask & !(1 << t), 2));
        return encode(3, &v);
    }
    let pairs: Vec<_> = (0..13).rev().filter(|&r| counts[r] >= 2).collect();
    if pairs.len() >= 2 {
        let mut v = vec![pairs[0] as u32 + 2, pairs[1] as u32 + 2];
        v.extend(top(mask & !(1 << pairs[0]) & !(1 << pairs[1]), 1));
        return encode(2, &v);
    }
    if let Some(&pair) = pairs.first() {
        let mut v = vec![pair as u32 + 2];
        v.extend(top(mask & !(1 << pair), 3));
        return encode(1, &v);
    }
    encode(0, &top(mask, 5))
}
fn run() -> Result<(), String> {
    let mut bytes = vec![];
    io::stdin()
        .take(1024 * 1024 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > 1024 * 1024 {
        return Err("rank input too large".into());
    }
    let input: Input = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    if input.boards.is_empty()
        || input.boards.len() > 48
        || input.hands.iter().any(|h| h.is_empty() || h.len() > 1128)
    {
        return Err("rank input bounds".into());
    }
    let boards: Vec<Vec<u8>> = input
        .boards
        .iter()
        .map(|b| b.iter().map(|c| card_from_str(c)).collect())
        .collect::<Result<_, _>>()?;
    let mut ranks: [Vec<Vec<u32>>; 2] = [vec![], vec![]];
    for board in boards {
        let board_mask = board.iter().fold(0u64, |m, &c| m | (1 << c));
        if board.len() != 5 || board_mask.count_ones() != 5 {
            return Err("invalid rank board".into());
        }
        for (player, source) in input.hands.iter().enumerate() {
            let mut row = vec![];
            for hand in source {
                if !hand.is_ascii() || hand.len() != 4 {
                    return Err("invalid rank hand".into());
                }
                let a = card_from_str(&hand[..2])?;
                let b = card_from_str(&hand[2..])?;
                if a == b {
                    return Err("repeated private card".into());
                }
                if board_mask & ((1 << a) | (1 << b)) != 0 {
                    row.push(0);
                    continue;
                }
                let mut seven = board.clone();
                seven.extend([a, b]);
                row.push(rank7(&seven));
            }
            ranks[player].push(row);
        }
    }
    serde_json::to_writer(
        io::stdout(),
        &Output {
            ranks,
            peak_working_set_bytes: gpu_support::peak_working_set(),
        },
    )
    .map_err(|e| e.to_string())
}
fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
