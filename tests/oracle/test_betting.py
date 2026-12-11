import unittest
from betting import targets


class BettingTests(unittest.TestCase):
    def test_two_sided_raises(self):
        self.assertEqual(targets(0, 0, 350, 100, [50, 100], 2), {"check": 0, "bet-100": 100})
        self.assertEqual(targets(0, 100, 350, 100, [150, 200], 2),
                         {"fold": 0, "call": 100, "raise-200": 200})
        self.assertEqual(targets(100, 200, 350, 100, [300, 400], 1),
                         {"fold": 100, "call": 200, "raise-300": 300, "raise-350": 350})

    def test_short_all_in_and_cap(self):
        self.assertEqual(targets(0, 100, 150, 100, [200], 1)["raise-150"], 150)
        self.assertEqual(targets(100, 150, 150, 100, [250], 1), {"fold": 100, "call": 150})
        self.assertEqual(targets(0, 100, 300, 100, [200], 0), {"fold": 0, "call": 100})
