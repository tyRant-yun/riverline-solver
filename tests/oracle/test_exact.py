import json
import unittest
from fractions import Fraction as F
from pathlib import Path

from exact import audit, deals, five, runouts, strength

CASES = json.loads((Path(__file__).resolve().parents[2] / "benchmarks/cases.json").read_text())


class ExactTests(unittest.TestCase):
    def test_polar_profile(self):
        self.assertEqual(audit(CASES["river"]), (F(75, 2), 50, 25, F(75, 2)))

    def test_equilibrium(self):
        case = dict(CASES["river"], bet_probability={"AcAd": 1, "QcQd": "1/3"},
                    call_probability={"KcKd": "2/3"})
        self.assertEqual(audit(case), (F(100, 3), F(100, 3), F(-100, 3), 0))

    def test_tie(self):
        board = ("Tc", "Jc", "Qc", "Kc", "Ac")
        self.assertEqual(strength(board + ("2s", "2h")), strength(board + ("As", "Ah")))

    def test_rank_categories(self):
        samples = ["Ac Kd 9s 5s 2d", "Ac Ad 9s 5s 2d", "Ac Ad 9s 9d 2d",
                   "Ac Ad As 5s 2d", "Ac 2d 3h 4s 5s", "Ac Kc 9c 5c 2c",
                   "Ac Ad As 5s 5d", "Ac Ad As Ah 2d", "Ac 2c 3c 4c 5c"]
        for index, hand in enumerate(samples):
            self.assertEqual(five(hand.split())[0], index)
        self.assertLess(five(samples[4].split()), five("2c 3d 4s 5h 6s".split()))

    def test_turn_marginals_and_chance(self):
        case = CASES["turn"]
        board = tuple(case["board"])
        rows = list(deals(board, case["ranges"]))
        self.assertEqual(sum(w for _, _, w in rows), F(5, 4))
        for i, expected in enumerate(([F(3, 4), F(1, 2)], [F(1, 8), F(9, 8)])):
            self.assertEqual([sum(r[2] for r in rows if r[i] == hand)
                              for hand in sorted({r[i] for r in rows})], expected)
        for a, b, _ in rows:
            for street, count in ((board, 44), (board[:3], 45 * 44)):
                outcomes = list(runouts(street, a, b))
                self.assertEqual(len(set(outcomes)), count)
                self.assertTrue(all(not set(out) & set((*street, *a, *b)) for out in outcomes))

    def test_relabeling_and_scale(self):
        case = CASES["river"]
        rename = str.maketrans("cdhs", "dhsc")
        def mapping(entries, scale=1):
            return {k.translate(rename): str(F(str(v))*scale) for k, v in reversed(entries.items())}
        other = dict(case, board=[c.translate(rename) for c in case["board"]],
                     ranges=[mapping(r, 7) for r in case["ranges"]],
                     bet_probability=mapping(case["bet_probability"]),
                     call_probability=mapping(case["call_probability"]))
        self.assertEqual(audit(case), audit(other))

    def test_two_out_turn_checkdown(self):
        from exact import checkdown
        board = ("2c", "3d", "7h", "9s")
        self.assertEqual(checkdown(board, [{"AcAd": 1}, {"KcKd": 1}], 200),
                         F(100 * (42 - 2), 44))
