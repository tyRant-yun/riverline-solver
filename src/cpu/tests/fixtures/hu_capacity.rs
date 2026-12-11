// Canonical positive [0,1] synthetic HU weights shared by admission and frozen-terminal tests.
use crate::cards::Combo;

pub(crate) fn synthetic_ranges(board: [u8; 3]) -> [Vec<(Combo, f64)>; 2] {
    let mut out = [vec![], vec![]];
    for a in 0..52 {
        for b in a + 1..52 {
            if board.contains(&a) || board.contains(&b) {
                continue;
            }
            let hi = b / 4;
            let lo = a / 4;
            let pair = hi == lo;
            let suited = a % 4 == b % 4;
            let broad = lo >= 8;
            let gap = hi - lo;
            let [x, y] = [
                if pair || broad {
                    1.
                } else if (hi >= 11 && lo >= 4) || (suited && (gap <= 3 || hi >= 10)) {
                    0.65
                } else if gap <= 1 && lo >= 6 {
                    0.25
                } else {
                    0.
                },
                if pair || broad || hi == 12 {
                    1.
                } else if suited || (hi >= 10 && lo >= 4) || (gap <= 2 && lo >= 5) {
                    0.7
                } else if hi >= 9 && lo >= 5 {
                    0.3
                } else {
                    0.
                },
            ];
            if x > 0. {
                out[0].push(([a, b], x));
            }
            if y > 0. {
                out[1].push(([a, b], y));
            }
        }
    }
    out
}
