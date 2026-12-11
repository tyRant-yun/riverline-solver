"""Independently rank and enumerate the frozen wide-terminal Rust wire."""
from fractions import Fraction
from itertools import combinations
from pathlib import Path
import sys

from exact import DECK, cards, strength


BOARD = ("8h", "7d", "2c", "9s", "Jc")


def registered_weights():
    ranges = [{}, {}]
    for a, b in combinations(range(52), 2):
        hand = (DECK[a], DECK[b])
        if set(hand).intersection(BOARD[:3]):
            continue
        lo, hi = a // 4, b // 4
        pair, suited, gap = lo == hi, a % 4 == b % 4, hi - lo
        oop = (100 if pair or lo >= 8 else 65 if
               (hi >= 11 and lo >= 4) or (suited and (gap <= 3 or hi >= 10))
               else 25 if gap <= 1 and lo >= 6 else 0)
        ip = (100 if pair or lo >= 8 or hi == 12 else 70 if
              suited or (hi >= 10 and lo >= 4) or (gap <= 2 and lo >= 5)
              else 30 if hi >= 9 and lo >= 5 else 0)
        for side, weight in zip(ranges, (oop, ip)):
            if weight:
                side[hand] = weight
    return ranges


def audit(path):
    wire = path.read_text(encoding="utf-8").splitlines()
    assert wire[0].split("\t") == ["wide-terminal", "1", *BOARD]
    weights, results = [{}, {}], [{}, {}]
    for line in wire[1:]:
        tag, p, raw, weight, live, *columns = line.split("\t")
        assert tag == "row" and p in ("0", "1") and len(columns) == 3
        p = int(p)
        hand = cards(raw, 2)
        assert hand not in weights[p]
        assert live == str(not set(hand).intersection(BOARD)).lower()
        weights[p][hand] = Fraction(weight) * 100
        results[p][hand] = [Fraction(c) for c in columns]
    registered = registered_weights()
    assert [len(side) for side in weights] == [498, 712]
    assert weights == registered
    ranks = [{h: strength(BOARD + h) for h in side if not set(h).intersection(BOARD)}
             for side in weights]
    expected = [{h: [0, 0, 0] for h in side} for side in weights]
    number_pairs = 0
    for a, ar in ranks[0].items():
        for b, br in ranks[1].items():
            if len(set(a + b)) != 4:
                continue
            number_pairs += 1
            x, y = registered[0][a], registered[1][b]
            left, right = expected[0][a], expected[1][b]
            left[0] += y
            right[0] += x
            if ar > br:
                left[1] += y
                right[2] += x
            elif ar < br:
                left[2] += y
                right[1] += x
    max_error = Fraction(0)
    fields = 0
    for p in range(2):
        for hand, values in results[p].items():
            for actual, exact in zip(values, expected[p][hand]):
                delta = abs(actual - Fraction(exact, 100))
                assert delta <= Fraction(1, 10**10), (p, hand, actual, exact, delta)
                assert exact or actual == 0, (p, hand, actual)
                max_error = max(max_error, delta)
                fields += 1
    print(f"board-legal {[len(r) for r in ranks]}, legal deals {number_pairs}, "
          f"{fields} exact fields, max error {float(max_error):.12e}")


if __name__ == "__main__":
    assert len(sys.argv) == 2, "usage: python -B wide_terminal.py WIRE"
    audit(Path(sys.argv[1]))