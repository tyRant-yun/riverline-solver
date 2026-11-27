"""Independent PokerKit 0.7.8 spot checks of the fixed sampled equity table.

This is a limited sample audit, never certification of all 169x169 entries.
Run with the product's existing .venv-rules Python; no GTOpen evaluator is used.
"""
import argparse
import hashlib
import itertools
import json
from pathlib import Path
import random
import struct
from pokerkit import StandardHighHand

RANKS, SUITS = '23456789TJQKA', 'cdhs'

def combos(label):
    a,b = label[:2]
    return [frozenset((a+x,b+y)) for x in SUITS for y in SUITS
            if (a!=b or x<y) and (len(label)==2 or (x==y if label[2]=='s' else x!=y))]

def index(label):
    a,b = sorted((RANKS.index(label[0]),RANKS.index(label[1])),reverse=True)
    return a*13+b if a==b or label[2]=='s' else b*13+a

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('cache',type=Path)
    parser.add_argument('output',type=Path)
    args=parser.parse_args()
    data=args.cache.read_bytes()
    digest=hashlib.sha256(data).hexdigest()
    assert digest=='78b4656ddace5efdb84c77811e9e7891982fb9180d9909a770e7ca4a28fd27ad'
    assert len(data)==4+169*169*4
    samples=struct.unpack('<I',data[:4])[0]
    values=struct.unpack('<'+str(169*169)+'f',data[4:])
    assert all(0<=v<=1 for v in values)
    symmetric=max(abs(values[h*169+j]+values[j*169+h]-1) for h in range(169) for j in range(169) if h!=j)
    assert symmetric<1e-6
    deck=[r+s for r in RANKS for s in SUITS]
    rng=random.Random(20261127)
    rows=[]
    for hero,villain in [('AA','KK'),('AKs','QQ'),('76s','AKo')]:
        pairs=[(a,b) for a in combos(hero) for b in combos(villain) if a.isdisjoint(b)]
        total=0.0
        n=10000
        for _ in range(n):
            a,b=rng.choice(pairs)
            board=''.join(rng.sample([c for c in deck if c not in a|b],5))
            left=StandardHighHand.from_game(''.join(sorted(a)),board)
            right=StandardHighHand.from_game(''.join(sorted(b)),board)
            total+=1.0 if left>right else 0.5 if left==right else 0.0
        expected=values[index(hero)*169+index(villain)]
        observed=total/n
        delta=abs(expected-observed)
        assert delta<0.025,(hero,villain,expected,observed,delta)
        rows.append({'hero':hero,'villain':villain,'samples':n,'cachedEquity':expected,'independentEquity':observed,'absoluteDifference':delta,'threshold':0.025})
    report={'cacheSha256':digest,'sourceSamplesPerClassPair':samples,'maxOffDiagonalSymmetryError':symmetric,
            'evaluator':'PokerKit 0.7.8 StandardHighHand; independent RNG/physical compatible deals',
            'limitation':'3 sampled pairs only, not independent certification of the full sampled equity table',
            'diagonal':'upstream normalizes same-class equity to exactly 0.5 by player symmetry',
            'checks':rows}
    with args.output.open('x',encoding='utf-8') as output:
        json.dump(report,output,indent=2)
    print(json.dumps(report),flush=True)

if __name__=='__main__':
    main()
