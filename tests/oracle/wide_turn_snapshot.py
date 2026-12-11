"""Independent NumPy direct-deal replay of a completed two-street trial.
This does not call, trust, or import the Rust traversal.
"""
from collections import defaultdict
from functools import lru_cache
from pathlib import Path
import json
import os
import sys

os.environ["OPENBLAS_NUM_THREADS"] = "1"
import numpy as np
from exact import DECK, strength


def audit(source):
    nodes, hands, actions, deals, strategy = {}, [[], []], defaultdict(list), defaultdict(dict), {}
    board, result = [], None
    pot, rounds = None, None
    with Path(source).open(encoding="ascii") as fp:
        for line in fp:
            tag, *args = line.rstrip("\n").split("\t")
            if tag == "turn-policy":
                assert args[0] == "2" and rounds is None
                rounds = int(args[1])
            elif tag == "game":
                assert pot is None
                pot = int(args[0])
            elif tag == "board":
                board.append(int(args[0]))
            elif tag == "hand":
                seat, j, h, w = args
                seat, j = int(seat), int(j)
                assert j == len(hands[seat])
                hands[seat].append(((DECK.index(h[:2]), DECK.index(h[2:])), float(w)))
            elif tag in ("act","fold","show","chance"):
                i = int(args[0])
                assert i == len(nodes)
                nodes[i] = (tag,args[1:])
            elif tag == "action":
                i,j,label=args
                actions[int(i)].append((int(j),label))
            elif tag == "deal":
                i,c,j=map(int,args)
                assert c not in deals[i]
                deals[i][c]=j
            elif tag == "policy":
                i,j=map(int,args[:2])
                rows = strategy.setdefault(i,[])
                assert j==len(rows)
                rows.append([float(x) for x in args[2:]])
            elif tag == "values":
                assert result is None
                result=np.asarray([float(x) for x in args])
            else:
                raise ValueError(tag)
    assert rounds and pot and result is not None and len(board)==len(set(board))==4
    assert all(h and all(w>0 and not set(c)&set(board) and len(set(c))==2 for c,w in h) for h in hands)
    board_set=set(board)
    incoming={0}
    subtree_board={0:None}
    for i,(tag,args) in nodes.items():
        assert i in incoming
        public=subtree_board[i]
        if tag=="act":
            street, p = args
            assert street==("turn" if public is None else "river") and int(p) in (0,1)
            assert len({label for _,label in actions[i]})==len(actions[i])>0
            arr=np.asarray(strategy[i])
            assert arr.shape==(len(hands[int(p)]),len(actions[i]))
            assert np.all(arr>=0) and np.all(np.abs(arr.sum(axis=1)-1)<1e-9)
            strategy[i]=arr
            children=[(public,j) for j,_ in actions[i]]
        elif tag=="chance":
            assert public is None and set(deals[i])==set(range(52))-board_set
            children=list(deals[i].items())
        else:
            children=[]
            assert float(args[1])>=pot/2
            if tag=="show":assert int(args[0])==public
        for c,j in children:
            assert j>i and j not in incoming
            incoming.add(j)
            subtree_board[j]=c
    assert len(incoming)==len(nodes)
    hole=[np.asarray([h for h,_ in row]) for row in hands]
    weights=[np.asarray([w for _,w in row]) for row in hands]
    compatible=~np.any(hole[0][:,None,:,None]==hole[1][None,:,None,:],axis=(2,3))
    mass=weights[0]@(compatible@weights[1])
    assert mass>0

    @lru_cache(maxsize=None)
    def legal(c,p):
        return np.all(hole[p]!=c,axis=1)

    @lru_cache(maxsize=48)
    def outcomes(c):
        # Same physical card indices, independent five-card enumeration.
        b=tuple(DECK[x] for x in [*board,c])
        rank=[[strength(b+tuple(DECK[x] for x in pair)) if legal(c,p)[j] else ()
               for j,pair in enumerate(hole[p])] for p in (0,1)]
        order={v:i for i,v in enumerate(sorted(set(rank[0])|set(rank[1])))}
        a, b=(np.asarray([order[v] for v in row]) for row in rank)
        return np.ascontiguousarray(np.sign(a[:,None]-b[None,:])*compatible)

    def cfv(i,hero,opponents,best):
        tag, fields=nodes[i]
        if tag=="fold":
            seat,amount=int(fields[0]),float(fields[1])
            return (amount if seat!=hero else -amount)*((compatible if hero==0 else compatible.T)@opponents)
        if tag=="show":
            c,amount=int(fields[0]),float(fields[1])
            pair_wins=outcomes(c)
            return amount*((pair_wins if hero==0 else -pair_wins.T)@opponents)
        if tag=="chance":
            return sum(cfv(j,hero,opponents*legal(c,1-hero),best)*legal(c,hero) for c,j in deals[i].items())/44
        if int(fields[1])==hero:
            matrix=np.stack([cfv(j,hero,opponents,best) for j,_ in actions[i]],axis=1)
            return matrix.max(axis=1) if best else (matrix*strategy[i]).sum(axis=1)
        return sum(cfv(j,hero,opponents*strategy[i][:,a],best) for a,(j,_) in enumerate(actions[i]))

    answer=[float(weights[p]@cfv(0,p,weights[1-p],br)/mass) for br in (False,True) for p in (0,1)]
    answer.append(sum(answer[2:])/2)
    assert np.allclose(result,answer,rtol=0,atol=1e-7),(result,answer)
    return dict(rounds=rounds,nodes=len(nodes),ranges=list(map(len,hands)),policy_rows=sum(map(len,strategy.values())),
                ev=answer[:2],br=answer[2:4],half_nashconv_cbb=answer[-1],
                root=[label for _,label in actions[0]],
                facing=[label for _,label in actions[actions[0][1][0]]])


if __name__=="__main__":
    print(json.dumps(audit(sys.argv[1]),allow_nan=False))
