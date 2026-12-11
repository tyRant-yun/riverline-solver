"""Small exact turn snapshot bridge for product contract acceptance, not a runtime importer."""
import json
import math
import sys
from collections import defaultdict
from functools import lru_cache
from pathlib import Path
import re

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tests" / "oracle"))
from exact import DECK, strength


def project(path):
    t = defaultdict(list)
    for line in path.read_text(encoding="utf-8").splitlines():
        kind, *fields = line.split("\t")
        t[kind].append(fields)

    def card(c):
        i = int(c)
        if not 0 <= i < 52:
            raise ValueError("bad card")
        return "23456789TJQKA"[i // 4] + "cdhs"[i % 4]

    [[ver, rounds]] = t["turn-policy"]
    [[pot]] = t["game"]
    assert ver == "2" and int(rounds) > 0
    pot = int(pot)
    board = tuple(card(c[0]) for c in t["board"])
    assert len(board) == len(set(board)) == 4
    hands = [{}, {}]
    for p, i, h, w in t["hand"]:
        assert int(i) == len(hands[int(p)]) and float(w) > 0
        hands[int(p)][h] = float(w)

    def physical(h):
        return (h[:2], h[2:])

    pairs = [(a, b) for a in hands[0] for b in hands[1]
             if len(set(board + physical(a) + physical(b))) == 8]
    available = {(a, b): set(DECK) - set(board + physical(a) + physical(b)) for a, b in pairs}
    assert all(len(s) == 44 for s in available.values())
    act = {int(i): (street, int(p)) for i, street, p in t["act"]}
    deal = defaultdict(list)
    edges = defaultdict(list)
    for i, c, j in t["deal"]:
        deal[int(i)].append((card(c), int(j)))
    for i, j, label in t["action"]:
        edges[int(i)].append((label, int(j)))
    for ds in deal.values():
        assert len(ds) == 48 and {c for c, _ in ds} == set(DECK) - set(board)
    fold = {int(i): (int(p), float(x)) for i, p, x in t["fold"]}
    show = {int(i): (card(c), float(x)) for i, c, x in t["show"]}
    hs = [list(x) for x in hands]
    pi = {}
    for i, k, *ps in t["policy"]:
        i, k = int(i), int(k)
        p = act[i][1]
        probs = list(map(float, ps))
        assert len(probs) == len(edges[i]) and min(probs) >= 0 and math.isclose(sum(probs), 1, abs_tol=1e-12)
        pi[i, hs[p][k]] = probs

    @lru_cache(None)
    def outcome(a, b, c):
        x = strength(board + (c,) + physical(a))
        y = strength(board + (c,) + physical(b))
        return (x > y) - (x < y)

    @lru_cache(None)
    def value(i, a, b):
        if i in fold:
            p, x = fold[i]
            return x if p == 1 else -x
        if i in show:
            c, x = show[i]
            return x * outcome(a, b, c)
        if i in deal:
            return sum(value(j, a, b) for c, j in deal[i] if c in available[a, b]) / 44
        p = act[i][1]
        return sum(prob * value(j, a, b) for prob, (_, j) in zip(pi[i, (a, b)[p]], edges[i]))

    nodes = []
    states = set()

    def visit(i, path, river, paid, base, reach):
        assert i not in states
        states.add(i)
        k = "decision" if i in act else ("chance" if i in deal else "terminal")
        p = act[i][1] if i in act else None
        if p is not None:
            assert act[i][0] == ("river" if river else "turn")
        if i in fold:
            loser, amount = fold[i]
            assert amount == pot / 2 + paid[loser]
        if i in show:
            c, amount = show[i]
            assert river == c and paid[0] == paid[1] and amount == pot / 2 + paid[0]
        legal = [(a,b) for a,b in pairs if river is None or river in available[a,b]]
        joint = {(a,b):reach[0][a]*reach[1][b] for a,b in legal}
        denom = sum(joint.values())
        chance = [{"card":c, "probability": (sum(m for pair,m in joint.items() if c in available[pair])/44/denom if denom else None)}
                  for c,_ in deal.get(i, ())]
        if chance and denom:
            assert math.isclose(sum(x["probability"] for x in chance), 1, abs_tol=1e-12)
        n = dict(path=path,kind=k,board=list(board)+([river] if river else []),terminal=k=="terminal",
                 player=p,actions=[label for label,_ in edges[i]],invested=paid,chanceCards=chance,
                 privateCards=hs,weights=[list(r.values()) for r in reach],compatibleWeights=[[],[]],
                 equity=[[],[]],ev=[[],[]],actionEv=[],strategy=[])
        local = [{}, {}]
        for seat in (0,1):
            sign = 1 if seat==0 else -1
            for h in hs[seat]:
                rows=[(a,b,m) for (a,b),m in joint.items() if (a,b)[seat]==h and m]
                mass=sum(m for _,_,m in rows)
                bias=pot/2+(min(paid) if i in fold else paid[seat])
                n["compatibleWeights"][seat].append(mass)
                local[seat][h]=(mass, rows, sign, bias)
                eq=0.
                ev=0.
                if mass:
                    for a,b,m in rows:
                        edge=outcome(a,b,river) if river else sum(outcome(a,b,c) for c in sorted(available[a,b]))/44
                        eq+=m*(1+sign*edge)/2
                        ev+=m*sign*value(i,a,b)
                    eq/=mass
                    ev=ev/mass+bias
                n["equity"][seat].append(eq)
                n["ev"][seat].append(ev)
            assert math.isclose(sum(n["compatibleWeights"][seat]),denom,abs_tol=1e-12)
        if p is not None:
            for ix,(label,child) in enumerate(edges[i]):
                for h in hs[p]:
                    mass, rows, sign, bias = local[p][h]
                    n["actionEv"].append(sum(m*sign*value(child,a,b) for a,b,m in rows)/mass+bias if mass else 0.)
                    n["strategy"].append(pi[i,h][ix])
        nodes.append(n)
        for ix,(label,child) in enumerate(edges[i]):
            nxt=list(paid)
            if label=="Call":
                assert paid[1-p]>paid[p]
                nxt[p]=paid[1-p]
            elif label in ("Fold","Check"):
                assert (paid[1-p]>paid[p]) == (label=="Fold")
            else:
                code, amt = re.fullmatch(r"(Bet|Raise)\(([0-9]+)\)",label).groups()
                assert (paid[1-p]>paid[p]) == (code=="Raise")
                nxt[p]=base+int(amt)
                assert nxt[p]>max(paid)
            rr=[dict(r) for r in reach]
            rr[p]={h:v*pi[i,h][ix] for h,v in rr[p].items()}
            visit(child,path+[dict(kind="action",index=ix)],river,nxt,base,rr)
        for c,child in deal.get(i, ()):
            assert river is None and paid[0]==paid[1]
            rr=[{h:v if c not in physical(h) else 0. for h,v in r.items()} for r in reach]
            visit(child,path+[dict(kind="deal",card=c)],c,paid,paid[0],rr)

    visit(0,[],None,[0,0],0,hands)
    assert len(states)==len(act)+len(deal)+len(fold)+len(show)
    total=sum(hands[0][a]*hands[1][b] for a,b in pairs)
    ev=sum(hands[0][a]*hands[1][b]*value(0,a,b) for a,b in pairs)/total
    assert math.isclose(ev,float(t["values"][0][0]),abs_tol=1e-9)
    return dict(case="weighted-turn-river",board=list(board),ranges=hands,pot=pot,nodes=nodes)


if __name__ == "__main__":
    result = project(Path(sys.argv[1]))
    with Path(sys.argv[2]).open("x", encoding="utf-8") as out:
        json.dump([result], out, allow_nan=False)
