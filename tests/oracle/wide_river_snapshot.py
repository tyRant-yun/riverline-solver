"""Independent CLI archive replay for a wide fixed river (NumPy only in QA)."""
from collections import defaultdict
import json
import os
from pathlib import Path
import sys

os.environ["OPENBLAS_NUM_THREADS"] = "1"
import numpy as np
from exact import DECK, strength


def audit(path):
    rows = defaultdict(list)
    for line in Path(path).read_text(encoding="ascii").splitlines():
        tag, *fields = line.split("\t")
        rows[tag].append(fields)
    [[version, rounds]] = rows["river-policy"]
    assert version == "2" and not rows["chance"] and not rows["deal"]
    board = tuple(DECK[int(c)] for [c] in rows["board"])
    assert len(board) == len(set(board)) == 5
    ranges = [[], []]
    for seat, index, hand, w in rows["hand"]:
        p = int(seat)
        assert int(index) == len(ranges[p])
        ranges[p].append(((hand[:2], hand[2:]), float(w)))
    weights = [np.asarray([w for _, w in seat]) for seat in ranges]
    cards = [[cards for cards, _ in seat] for seat in ranges]
    rank = [[strength(board + h) for h in seat] for seat in cards]
    # Scope rank ordering across both seats, including ties.
    order = {v: i for i, v in enumerate(sorted(set(rank[0]) | set(rank[1])))}
    numeric = [np.asarray([order[v] for v in r]) for r in rank]
    compat = np.asarray([[float(not any(c in b for c in a)) for b in cards[1]] for a in cards[0]])
    signs = np.sign(numeric[0][:,None]-numeric[1][None,:])*compat
    pot = float(rows["game"][0][0])
    actor = {int(node): int(seat) for node, street, seat in rows["act"] if street == "river"}
    assert len(actor) == len(rows["act"])
    actions = defaultdict(list)
    for node, child, label in rows["action"]:
        actions[int(node)].append((int(child),label))
    policy = defaultdict(list)
    for node, hand, *ps in rows["policy"]:
        i = int(node)
        assert len(policy[i]) == int(hand) and len(ps) == len(actions[i])
        policy[i].append(list(map(float,ps)))
    policy = {i: np.asarray(p) for i, p in policy.items()}
    for i,p in policy.items():
        assert len(p) == len(cards[actor[i]]) and np.all(p >= 0) and np.allclose(p.sum(axis=1),1.,atol=1e-10,rtol=0.)
    fold = {int(node):(int(p), float(amt)) for node, p, amt in rows["fold"]}
    show = {int(node):float(amt) for node, c, amt in rows["show"] if DECK[int(c)] == board[-1]}
    assert len(show) == len(rows["show"])
    mass = weights[0] @ compat @ weights[1]
    assert mass > 0

    def solve(i, p, oppos, best):
        mat = compat if p == 0 else compat.T
        if i in fold:
            loser,amount=fold[i]
            return (-amount if loser==p else amount)*(mat@oppos)
        if i in show:
            return show[i]*((signs if p==0 else -signs.T)@oppos)
        if actor[i] != p:
            return sum(solve(j,p,oppos*policy[i][:,a],best) for a,(j,_) in enumerate(actions[i]))
        values=np.stack([solve(j,p,oppos,best) for j,_ in actions[i]],axis=1)
        return np.max(values,axis=1) if best else np.sum(values*policy[i],axis=1)

    got=[float(weights[p]@solve(0,p,weights[1-p],best)/mass) for best in [False,True] for p in [0,1]]
    got.append(sum(got[2:])/2)
    expected = list(map(float,rows["values"][0]))
    assert np.allclose(expected,got,atol=1e-8,rtol=0.), (expected,got)
    return dict(rounds=int(rounds),combos=[len(s) for s in cards],policy_rows=sum(map(len,policy.values())),
                centered_ev=got[:2],best_response=got[2:4],half_nashconv_cbb=got[-1],
                root=[label for _,label in actions[0]])

if __name__=="__main__":
    print(json.dumps(audit(sys.argv[1]),allow_nan=False))
