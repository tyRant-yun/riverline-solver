//! Independent deck and showdown evaluator. No external tables.
pub type Card = u8;
pub type Combo = [Card; 2];

pub fn card(s: &str) -> Result<Card, String> {
    let b = s.as_bytes();
    if b.len() != 2 {
        return Err(format!("invalid card {s}"));
    }
    let r = b"23456789TJQKA"
        .iter()
        .position(|x| *x == b[0].to_ascii_uppercase());
    let t = b"cdhs".iter().position(|x| *x == b[1].to_ascii_lowercase());
    match (r, t) {
        (Some(r), Some(t)) => Ok((4 * r + t) as u8),
        _ => Err(format!("invalid card {s}")),
    }
}
pub fn combo(s: &str) -> Result<Combo, String> {
    if s.len() != 4 || !s.is_ascii() {
        return Err(format!("invalid combo {s}"));
    }
    let mut c = [card(&s[..2])?, card(&s[2..])?];
    c.sort_unstable();
    if c[0] == c[1] {
        return Err(format!("duplicate card in {s}"));
    }
    Ok(c)
}
pub fn label(c: Combo) -> String {
    c.into_iter()
        .map(|x| {
            format!(
                "{}{}",
                b"23456789TJQKA"[(x / 4) as usize] as char,
                b"cdhs"[(x % 4) as usize] as char
            )
        })
        .collect()
}
fn straight(mut mask: u16) -> u8 {
    if (mask & (1 << 14)) != 0 {
        mask |= 1 << 1
    }
    for high in (5..=14).rev() {
        if mask & (31 << (high - 4)) == (31 << (high - 4)) {
            return high;
        }
    }
    0
}
fn score(category: u32, values: &[u8]) -> u32 {
    let mut out = category << 20;
    for (i, &v) in values.iter().enumerate() {
        out |= (v as u32) << (16 - 4 * i)
    }
    out
}
pub(crate) fn rank(board: [Card; 5], combo: Combo) -> u32 {
    let mut counts = [0u8; 15];
    let mut suit = [0u16; 4];
    let mut ranks = 0u16;
    for c in board.into_iter().chain(combo) {
        let r = 2 + c / 4;
        counts[r as usize] += 1;
        ranks |= 1 << r;
        suit[(c % 4) as usize] |= 1 << r;
    }
    let desc = || (2u8..=14).rev();
    let flush = suit.iter().copied().find(|&m| m.count_ones() >= 5);
    if let Some(m) = flush {
        let s = straight(m);
        if s != 0 {
            return score(8, &[s]);
        }
    }
    if let Some(q) = desc().find(|&r| counts[r as usize] == 4) {
        return score(
            7,
            &[
                q,
                desc().find(|&r| r != q && counts[r as usize] > 0).unwrap(),
            ],
        );
    }
    let trip = desc().find(|&r| counts[r as usize] >= 3);
    if let Some(t) = trip {
        if let Some(p) = desc().find(|&r| r != t && counts[r as usize] >= 2) {
            return score(6, &[t, p]);
        }
    }
    if let Some(m) = flush {
        return score(
            5,
            &desc()
                .filter(|&r| m & (1 << r) != 0)
                .take(5)
                .collect::<Vec<_>>(),
        );
    }
    let s = straight(ranks);
    if s != 0 {
        return score(4, &[s]);
    }
    if let Some(t) = trip {
        let mut v = vec![t];
        v.extend(desc().filter(|&r| r != t && counts[r as usize] > 0).take(2));
        return score(3, &v);
    }
    let mut pair = desc().filter(|&r| counts[r as usize] >= 2);
    if let Some(p) = pair.next() {
        if let Some(q) = pair.next() {
            return score(
                2,
                &[
                    p,
                    q,
                    desc()
                        .find(|&r| r != p && r != q && counts[r as usize] > 0)
                        .unwrap(),
                ],
            );
        }
        let mut v = vec![p];
        v.extend(desc().filter(|&r| r != p && counts[r as usize] > 0).take(3));
        return score(1, &v);
    }
    score(
        0,
        &desc()
            .filter(|&r| counts[r as usize] > 0)
            .take(5)
            .collect::<Vec<_>>(),
    )
}
pub(crate) fn bit(c: Card) -> u64 {
    1u64 << c
}
pub(crate) fn mask(c: Combo) -> u64 {
    bit(c[0]) | bit(c[1])
}

#[cfg(test)]
mod tests {
    use super::*;
    fn hand(s: &str) -> u32 {
        let c = s
            .split_whitespace()
            .map(|v| card(v).unwrap())
            .collect::<Vec<_>>();
        rank(c[..5].try_into().unwrap(), [c[5], c[6]])
    }
    #[test]
    fn categories_and_kickers() {
        let examples = [
            "As 2s 3s 4s 5s 8d Jc",
            "Ac Ad Ah As 2d 6c Kc",
            "Ac Ad Ah Ks Kd Kc 2h",
            "As Js 8s 5s 3s Ah Kd",
            "Ac 2d 3c 4s 5h 8d Kc",
            "Ac Ad Ah Ks Qh 9c 2h",
            "Ac Ad Kc Kd Qh 9c 2h",
            "Ac Ad Kh Qh 9c 5s 2h",
            "Ac Kh Qh 9c 6d 4s 2h",
        ];
        let scores = examples.map(hand);
        assert!(scores.windows(2).all(|v| v[0] > v[1]));
        assert!(
            hand("2c 3d 7h 9s Jc AcAd".replace("AcAd", "Ac Ad").as_str())
                > hand("2c 3d 7h 9s Jc Kc Kd")
        );
        assert_eq!(hand("As Ks Qs Js Ts Ad Kc"), hand("As Ks Qs Js Ts 2d 7c"));
        assert!(hand("2s 3s 4s 5s 6s Ad Kc") > scores[0]);
        assert!(combo("AcAc").is_err());
    }
}
