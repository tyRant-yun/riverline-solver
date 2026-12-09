"""Shared stdlib physical-card oracle, extracted unchanged from verify_river.

No upstream evaluator, numpy, scipy or solver state is imported here.
"""
def rank5(hand):
    ranks = sorted(("23456789TJQKA".index(c[0]) + 2 for c in hand), reverse=True)
    counts = sorted(((ranks.count(r), r) for r in set(ranks)), reverse=True)
    flush = len({c[1] for c in hand}) == 1
    distinct = sorted(set(ranks), reverse=True)
    straight = distinct[0] if len(distinct) == 5 and distinct[0] - distinct[4] == 4 else 0
    if distinct == [14, 5, 4, 3, 2]:
        straight = 5
    if flush and straight:
        return (8, straight)
    if counts[0][0] == 4:
        return (7, counts[0][1], counts[1][1])
    if [n for n, _ in counts] == [3, 2]:
        return (6, counts[0][1], counts[1][1])
    if flush:
        return (5, *ranks)
    if straight:
        return (4, straight)
    if counts[0][0] == 3:
        return (3, counts[0][1], *(r for _, r in counts[1:]))
    if [n for n, _ in counts[:2]] == [2, 2]:
        return (2, counts[0][1], counts[1][1], counts[2][1])
    if counts[0][0] == 2:
        return (1, counts[0][1], *(r for _, r in counts[1:]))
    return (0, *ranks)
