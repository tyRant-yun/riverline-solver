"""Independent replay of an exact bounded flop snapshot. No Rust evaluator reuse."""
from collections import Counter, defaultdict
from functools import lru_cache
from itertools import combinations
from math import isclose, isfinite
from pathlib import Path
import re
import sys

from exact import DECK, cards, strength


def audit(source, paths=None):
    sections = defaultdict(list)
    for line in source.read_text(encoding="utf-8").splitlines():
        kind, *fields = line.split("\t")
        assert kind in {"flop-policy", "game", "board", "hand", "act", "action",
                        "policy", "chance", "deal", "fold", "show", "values"}
        sections[kind].append(fields)

    def card(s):
        i = int(s)
        assert 0 <= i < len(DECK)
        return DECK[i]

    [[version, rounds]], [[pot]] = sections["flop-policy"], sections["game"]
    assert version == "1" and int(rounds) > 0 and int(pot) > 0
    half = int(pot) / 2
    root_board = tuple(card(c) for [c] in sections["board"])
    assert len(root_board) == len(set(root_board)) == 3
    assert len(sections["values"]) == 1 and len(sections["values"][0]) == 5
    receipt = [float(s) for s in sections["values"][0]]
    assert all(isfinite(x) for x in receipt)
    ranges = [[], []]
    for p, q, hand, w in sections["hand"]:
        p, q, w = int(p), int(q), float(w)
        h = cards(hand, 2)
        assert p in (0, 1) and q == len(ranges[p]) and isfinite(w) and w > 0 and not set(h) & set(root_board)
        assert all(set(h) != set(op) for op, _ in ranges[p])
        ranges[p].append((h, w))
    kinds = {}
    for kind in ("act", "chance", "fold", "show"):
        for i, *params in sections[kind]:
            i = int(i)
            assert i not in kinds
            kinds[i] = (kind, params)
    assert set(kinds) == set(range(len(kinds)))
    actions, outcomes, p_rows = defaultdict(list), defaultdict(list), {}
    for i, j, label in sections["action"]:
        i, j = int(i), int(j)
        assert kinds[i][0] == "act" and i < j and j in kinds
        assert label not in [x for x, _ in actions[i]]
        actions[i].append((label, j))
    for i, c, j in sections["deal"]:
        i, j = int(i), int(j)
        assert kinds[i][0] == "chance" and i < j and j in kinds
        outcomes[i].append((card(c), j))
    for i, j, *xs in sections["policy"]:
        key, x = (int(i), int(j)), tuple(map(float, xs))
        assert kinds[key[0]][0] == "act" and key not in p_rows
        assert len(x) == len(actions[key[0]]) and all(isfinite(v) and 0 <= v <= 1 for v in x)
        assert isclose(sum(x), 1, abs_tol=1e-10)
        p_rows[key] = x

    incoming, terminal_boards = Counter(), {}
    def topology(i, board, paid, sunk):
        incoming[i] += 1
        assert incoming[i] == 1
        k, raw = kinds[i]
        if k == "chance":
            assert len(board) in (3, 4) and int(raw[0]) == 48-len(board) and paid[0] == paid[1]
            assert len(outcomes[i]) == 52-len(board) and {c for c, _ in outcomes[i]} == set(DECK)-set(board)
            for c, j in outcomes[i]:
                topology(j, (*board, c), (0, 0), sunk+paid[0])
        elif k == "act":
            p = int(raw[0])
            assert p in (0, 1) and actions[i]
            assert indices_by_node[i] == set(range(len(ranges[p])))
            for label, j in actions[i]:
                todo, due = list(paid), paid[1-p] - paid[p]
                if label == "Call":
                    assert due > 0
                    todo[p] = paid[1-p]
                elif label in ("Check", "Fold"):
                    assert (due > 0) == (label=="Fold")
                else:
                    action, amount = re.fullmatch(r"(Bet|Raise)\((\d+)\)",label).groups()
                    assert (due > 0) == (action=="Raise")
                    todo[p] = int(amount)
                    assert todo[p] > max(paid)
                topology(j, board, tuple(todo), sunk)
        elif k == "fold":
            p, amount = int(raw[0]), float(raw[1])
            assert p in (0, 1) and amount == half+sunk+paid[p]
        else:
            amount, actual = float(raw[0]), tuple(card(c) for c in raw[1:])
            assert len(board) == 5 and actual == board and paid[0] == paid[1] and amount == half+sunk+paid[0]
            terminal_boards[i] = (board, amount)
    # Index all indices once for larger bounded snapshots.
    indices_by_node = defaultdict(set)
    for i, j in p_rows:
        indices_by_node[i].add(j)
    topology(0, root_board, (0, 0), 0)
    assert len(incoming) == len(kinds)

    @lru_cache(None)
    def showdown(board, hand):
        return strength(tuple(sorted(board)) + hand)

    def walk(i, own, opponents, hero, hand_idx, best):
        if not opponents:
            return 0.
        k, raw = kinds[i]
        if k == "fold":
            return (-1 if int(raw[0])==hero else 1)*float(raw[1])*sum(w for _, _, w in opponents)
        if k == "show":
            board, amount = terminal_boards[i]
            a = showdown(tuple(sorted(board)), own)
            return amount*sum(w*((a>b)-(a<b)) for _, h, w in opponents
                              for b in [showdown(tuple(sorted(board)), h)])
        if k == "chance":
            return sum(walk(j, own, [(z,h,w) for z,h,w in opponents if c not in h], hero, hand_idx, best)
                       for c,j in outcomes[i] if c not in own)/int(raw[0])
        actor = int(raw[0])
        if actor == hero:
            if best:
                return max(walk(j,own,opponents,hero,hand_idx,best) for _,j in actions[i])
            return sum(p*walk(j,own,opponents,hero,hand_idx,best)
                       for (_,j),p in zip(actions[i],p_rows[i,hand_idx]) if p)
        return sum(walk(j,own,[(z,h,w*p_rows[i,z][m]) for z,h,w in opponents if p_rows[i,z][m]],
                        hero,hand_idx,best) for m,(_,j) in enumerate(actions[i]))

    mass = sum(w*x for h,w in ranges[0] for o,x in ranges[1] if not set(h)&set(o))
    assert mass > 0
    values = [0.]*4
    for hero in range(2):
        for u,(own,w) in enumerate(ranges[hero]):
            other = [(j,h,x) for j,(h,x) in enumerate(ranges[1-hero]) if not set(own)&set(h)]
            for best in range(2):
                values[2*best+hero] += w*walk(0,own,other,hero,u,best)/mass
    values.append((values[2]+values[3])/2)
    assert all(isclose(a,b,abs_tol=2e-8,rel_tol=1e-10) for a,b in zip(values,receipt)), (values,receipt)
    summary = {"rounds":int(rounds),"nodes":len(kinds),"policy_rows":len(p_rows),"half_nashconv_cbb":values[-1]}
    if paths is None:
        return summary

    def choose(path):
        i, b, paid, sunk = 0, root_board, [0,0], 0
        reach = [[w for _,w in row] for row in ranges]
        for step in path:
            if not isinstance(step,dict):
                raise ValueError("invalid path step")
            kind, raw = kinds[i]
            if set(step)=={"kind","index"} and step["kind"]=="action" and kind=="act":
                ix=step["index"]
                if type(ix) is not int or not 0<=ix<len(actions[i]):
                    raise ValueError("invalid action index")
                label,j=actions[i][ix]
                p=int(raw[0])
                reach[p]=[w*p_rows[i,n][ix] for n,w in enumerate(reach[p])]
                if label=="Call":
                    paid[p]=paid[1-p]
                elif label not in ("Check","Fold"):
                    paid[p]=int(re.fullmatch(r"(Bet|Raise)\((\d+)\)",label).group(2))
                i=j
            elif set(step)=={"kind","card"} and step["kind"]=="deal" and kind=="chance":
                c=step["card"]
                branches=dict(outcomes[i])
                if c not in branches:
                    raise ValueError("card not in public node")
                reach=[[0. if c in h else w for (h,_),w in zip(row,rr)] for row,rr in zip(ranges,reach)]
                b=(*b,c)
                sunk+=paid[0]
                paid=[0,0]
                i=branches[c]
            else:
                raise ValueError("path does not follow snapshot")
        return i,b,paid,sunk,reach

    @lru_cache(None)
    def equity(b,h,o):
        available=sorted(set(DECK)-set(b+h+o))
        wins=total=0
        for runout in combinations(available,5-len(b)):
            board=tuple(sorted(b+runout))
            a,c=showdown(board,h),showdown(board,o)
            wins += 2 if a>c else 1 if a==c else 0
            total+=2
        return wins/total

    def page(path):
        i,b,paid,sunk,reach=choose(path)
        k,raw=kinds[i]
        actor=int(raw[0]) if k=="act" else None
        compatible=[(j,l,reach[0][j]*reach[1][l]) for j,(h,_) in enumerate(ranges[0])
                    for l,(o,_) in enumerate(ranges[1]) if len(set(b+h+o))==len(b)+4]
        denominator=sum(x[2] for x in compatible)
        chance_prob=[]
        for c,_ in outcomes[i]:
            allowed=sum(w for j,l,w in compatible if c not in ranges[0][j][0] and c not in ranges[1][l][0])
            chance_prob.append({"card":c,"probability":allowed/(int(raw[0])*denominator) if denominator else None})
        if chance_prob and denominator:
            assert isclose(sum(c["probability"] for c in chance_prob),1.,abs_tol=1e-12)
        n=dict(path=path,kind={"act":"decision","chance":"chance","fold":"terminal","show":"terminal"}[k],
               board=list(b),terminal=k in ("fold","show"),player=actor,
               actions=[a for a,_ in actions[i]],invested=[sunk+w for w in paid],
               chanceCards=chance_prob,privateCards=hand_names,weights=reach,
               compatibleWeights=[[],[]],equity=[[],[]],ev=[[],[]],actionEv=[],strategy=[])
        per_action=[[] for _ in actions[i]]
        for p in (0,1):
            opp=1-p
            for j,(hand,_) in enumerate(ranges[p]):
                profiles=[(o,h,w) for o,((h,_),w) in enumerate(zip(ranges[opp],reach[opp]))
                          if w and len(set(b+hand+h))==len(b)+4]
                mass=sum(w for _,_,w in profiles)
                reachable=reach[p][j]>0 and mass>0
                n["compatibleWeights"][p].append(reach[p][j]*mass)
                bias=half+sunk+(min(paid) if k=="fold" else paid[p])
                n["equity"][p].append(sum(w*equity(b,hand,h) for _,h,w in profiles)/mass if reachable else 0.)
                n["ev"][p].append(walk(i,hand,profiles,p,j,False)/mass+bias if reachable else 0.)
                if actor==p:
                    for a,(_,child) in enumerate(actions[i]):
                        per_action[a].append((p_rows[i,j][a],
                            walk(child,hand,profiles,p,j,False)/mass+bias if reachable else 0.))
            assert isclose(sum(n["compatibleWeights"][p]),denominator,abs_tol=1e-10)
        for pr, ev in (row for action in per_action for row in action):
            n["strategy"].append(pr)
            n["actionEv"].append(ev)
        return n

    hand_names=[["".join(h) for h,_ in row] for row in ranges]
    return dict(case="independent-flop-projection-probe",board=list(root_board),pot=int(pot),
                ranges=[dict(zip(hs,(w for _,w in row))) for hs,row in zip(hand_names,ranges)],
                nodes=[page(path) for path in paths],audit=summary)


if __name__ == "__main__":
    import json
    if len(sys.argv)==2:
        print(json.dumps(audit(Path(sys.argv[1])),allow_nan=False))
    elif len(sys.argv)==4:
        paths=json.loads(Path(sys.argv[2]).read_text(encoding="utf-8"))
        assert isinstance(paths,list) and 0<len(paths)<=32
        result=audit(Path(sys.argv[1]),paths)
        with Path(sys.argv[3]).open("x",encoding="utf-8") as out:
            json.dump(result,out,allow_nan=False)
    else:
        raise SystemExit("usage: flop_snapshot.py SNAPSHOT [PATHS_JSON OUTPUT_JSON]")
