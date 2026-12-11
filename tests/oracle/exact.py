"""Tiny exact HU oracle. All payoffs are centered centibb."""
from collections import Counter
from fractions import Fraction as F
from itertools import combinations, permutations, product

RANKS = "23456789TJQKA"
DECK = tuple(r + s for r in RANKS for s in "cdhs")


def cards(value, count):
    result = tuple(value[i:i + 2] for i in range(0, len(value), 2))
    if len(set(result)) != count or len(result) != count or set(result) - set(DECK):
        raise ValueError(f"invalid cards: {value}")
    return result


def deals(board, ranges):
    """Yield compatible ordered private hands and unnormalized joint mass."""
    if len(ranges) != 2 or len(set(board)) != len(board) or set(board) - set(DECK):
        raise ValueError("invalid board or ranges")
    seats = []
    for entries in ranges:
        hands = {}
        for name, value in entries.items():
            hand = tuple(sorted(cards(name, 2)))
            weight = F(str(value))
            if weight < 0 or hand in hands:
                raise ValueError("negative weight or duplicate physical combo")
            hands[hand] = weight
        seats.append(hands)
    for (a, wa), (b, wb) in product(seats[0].items(), seats[1].items()):
        if wa and wb and len(set((*board, *a, *b))) == len(board) + 4:
            yield a, b, wa * wb


def runouts(board, a, b):
    remaining = sorted(set(DECK) - set((*board, *a, *b)))
    return permutations(remaining, 5 - len(board))


def five(hand):
    ranks = Counter(RANKS.index(c[0]) + 2 for c in hand)
    groups = sorted(((n, r) for r, n in ranks.items()), reverse=True)
    order = tuple(r for _, r in groups)
    distinct = sorted(ranks)
    straight = 0
    if len(distinct) == 5:
        if distinct[-1] - distinct[0] == 4:
            straight = distinct[-1]
        elif distinct == [2, 3, 4, 5, 14]:
            straight = 5
    flush = len({c[1] for c in hand}) == 1
    if flush and straight:
        return (8, straight)
    pattern = tuple(n for n, _ in groups)
    if pattern == (4, 1):
        return (7, *order)
    if pattern == (3, 2):
        return (6, *order)
    if flush:
        return (5, *order)
    if straight:
        return (4, straight)
    category = {(3, 1, 1): 3, (2, 2, 1): 2, (2, 1, 1, 1): 1}
    return (category.get(pattern, 0), *order)


def strength(seven):
    return max(five(candidate) for candidate in combinations(seven, 5))


def audit(case):
    """Check/showdown or bet/fold/call. Enumerate policies by physical infoset."""
    board = tuple(case["board"])
    deals_list = list(deals(board, case["ranges"]))
    if len(board) != 5 or not deals_list:
        raise ValueError("river board and positive compatible mass required")
    total = sum(w for _, _, w in deals_list)
    half = F(case["pot"], 2)
    bet = case["bet"]
    if not 0 < bet <= case["stack"]:
        raise ValueError("bet outside effective stack")
    rows = []
    for a, b, w in deals_list:
        left, right = strength(board + a), strength(board + b)
        rows.append((a, b, w / total, (left > right) - (left < right)))

    def profile(key):
        values = {tuple(sorted(cards(k, 2))): F(str(v)) for k, v in case[key].items()}
        if any(not 0 <= p <= 1 for p in values.values()):
            raise ValueError("strategy probability outside [0,1]")
        return values

    bets, calls = profile("bet_probability"), profile("call_probability")

    def ev(policy_a, policy_b):
        value = F(0)
        for a, b, weight, sign in rows:
            p, q = policy_a[a], policy_b[b]
            value += weight * ((1-p)*sign*half + p*((1-q)*half + q*sign*(half+bet)))
        return value

    def policies(seat):
        hands = sorted({row[seat] for row in rows})
        for choices in product((0, 1), repeat=len(hands)):
            yield dict(zip(hands, choices))

    br_a = max(ev(policy, calls) for policy in policies(0))
    br_b = max(-ev(bets, policy) for policy in policies(1))
    return ev(bets, calls), br_a, br_b, (br_a + br_b) / 2

def checkdown(board, ranges, pot):
    """Exact centered OOP EV when no betting remains."""
    value = F(0)
    mass = F(0)
    for a, b, weight in deals(board, ranges):
        count = score = 0
        for future in runouts(board, a, b):
            public = tuple(board) + future
            left, right = strength(public + a), strength(public + b)
            score += (left > right) - (left < right)
            count += 1
        value += weight * F(score, count) * F(pot, 2)
        mass += weight
    if not mass:
        raise ValueError("no compatible mass")
    return value / mass
