"""Verify the shape reporter independently against the same accepted public tree."""
from collections import defaultdict
from pathlib import Path
import subprocess
import sys

CASE = (
    "2c,3d,7h", "200", "300", "10",
    "AcAd:1,QcQd:0.5,9c9d:0.4,8h8s:0.9",
    "KcKd:1,AcKs:0.25,JcJd:0.5,6h6s:0.6",
    "0/5000/-/-/-", "0/2500/-/-/-", "0/2500/-/-/-",
)
EXTRA = ["AhKh:0.6,ThJh:0.4,5c5d:0.8,4h4s:0.8", "AsQs:0.7,TcTd:0.2,8c8d:0.4,5h5s:0.3"]


def card(c):
    return "23456789TJQKA".index(c[0])*4+"cdhs".index(c[1])


def private_hands(x):
    return [frozenset((card(pair[:2]), card(pair[2:4]))) for pair in x.split(",")]


def count(snapshot, hands):
    children = defaultdict(list)
    nodes = set()
    decisions = set()
    for row in snapshot.read_text(encoding="utf-8").splitlines():
        kind, *v = row.split("\t")
        if kind in ("act", "chance", "fold", "show"):
            nodes.add(int(v[0]))
            if kind == "act":
                decisions.add(int(v[0]))
        elif kind == "deal":
            i,c,j = map(int,v)
            children[i].append((c,j))
        elif kind == "action":
            children[int(v[0])].append((None,int(v[1])))
    pairs = [a|b for a in hands[0] for b in hands[1] if a.isdisjoint(b)]
    visits = 0
    for dead in pairs:
        stack = [0]
        while stack:
            node = stack.pop()
            visits += 1
            stack.extend(j for c,j in children[node] if c not in dead)
    return len(nodes), len(pairs), visits, sum(len(children[i]) == 1 for i in decisions)


def main(executable, snapshot):
    for n in (2,4,8):
        args = list(CASE)
        if n == 2:
            args[4:6] = [",".join(a.split(",")[:2]) for a in args[4:6]]
        elif n == 8:
            args[4:6] = [a+","+b for a,b in zip(args[4:6],EXTRA)]
        log = subprocess.check_output([executable,"--diagnose-shape",*args,"100","0.20"],
                                      text=True,encoding="utf-8",timeout=10)
        schema, *kv = log.strip().split("\t")
        assert schema == "flop-shape/1"
        result = dict((key,int(v)) for key,v in (x.split("=") for x in kv))
        nodes, pairs, visits, forced = count(snapshot,[private_hands(a) for a in args[4:6]])
        assert result["nodes"] == nodes and result["pairs"] == pairs
        assert result["exact_pair_node_visits"] == visits
        assert result["pair_node_upper_bound"] == n*n*nodes
        assert result["showdown_bytes"] == pairs*52*52
        if "forced_decisions" in result:
            assert result["forced_decisions"] == forced
        print(f"{n}x{n}", result, flush=True)


if __name__ == "__main__":
    main(sys.argv[1], Path(sys.argv[2]))
