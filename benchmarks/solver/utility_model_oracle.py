"""Independent rational finishing-order oracle for the offline utility binary.

No third-party Python package, network, poker solver, or production data needed.
"""
import argparse
from fractions import Fraction
from itertools import permutations
import hashlib
import json
from pathlib import Path
import random
import subprocess
import time


def exact_orders(stacks, payouts):
    n = len(stacks)
    equities = [Fraction(0) for _ in stacks]
    places = [[Fraction(0) for _ in stacks] for _ in stacks]
    for order in permutations(range(n)):
        mass = Fraction(1)
        remaining = sum(stacks)
        for seat in order:
            mass *= Fraction(stacks[seat], remaining)
            remaining -= stacks[seat]
        for place, seat in enumerate(order):
            places[seat][place] += mass
            equities[seat] += mass * payouts[place]
    assert sum(equities) == sum(payouts)
    return equities, places


def tournament_reference(before, after, payouts, groups):
    initial, _ = exact_orders(before, payouts)
    live = [i for i, amount in enumerate(after) if amount]
    surviving, _ = exact_orders([after[i] for i in live], payouts[:len(live)])
    final = [Fraction(0) for _ in before]
    for seat, value in zip(live, surviving):
        final[seat] = value
    bottom = len(before)
    for group in groups:
        award = Fraction(sum(payouts[bottom-len(group):bottom]), len(group))
        for seat in group:
            final[seat] = award
        bottom -= len(group)
    assert sum(final) == sum(payouts)
    return initial, final, [b-a for a,b in zip(initial, final)]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary', type=Path, required=True)
    parser.add_argument('--output', type=Path, required=True)
    args = parser.parse_args()
    rng = random.Random(20261201)
    requests, expected = [], []
    def add(operation, inputs, reference):
        requests.append({'schema': 'riverline-utility/1', 'requestId': f'case-{len(requests)}',
                         'command': {'operation':operation, 'input':inputs}})
        expected.append(reference)
    for n in range(2,7):
        for _ in range(12):
            stacks = [rng.randint(1,10000) for _ in range(n)]
            payouts = sorted([rng.randint(0,1000) for _ in range(n)], reverse=True)
            values, places = exact_orders(stacks,payouts)
            add('icm',{'stacks':stacks,'payouts':payouts,'completeField':True},
                {'equities':values,'finishProbabilities':places})
    for before, after, payouts, groups, table in [
        ([100]*3,[200,0,100],[50,30,20],[[1]],[0,1]),
        ([100]*3,[0,200,100],[50,30,20],[[0]],[0,1]),
        ([100]*6,[300,0,0,100,100,100],[60,40,30,20,10,0],[[1,2]],[0,1,2]),
        ([100]*6,[300,0,0,100,100,100],[60,40,30,20,10,0],[[1],[2]],[0,1,2]),
        ([100]*3,[300,0,0],[50,30,20],[[2],[1]],[0,1,2]),
        ([140,10,10,50],[156,2,2,50],[1,1,1,0],[],[0,1,2]),
        ([140,10,10,50],[124,18,18,50],[1,1,1,0],[],[0,1,2]),
    ]:
        initial,final,delta=tournament_reference(before,after,payouts,groups)
        add('tournament-terminal',{'startingField':{'stacks':before,'payouts':payouts,'completeField':True},
              'finalStacks':after,'tablePlayers':table,'eliminatedGroupsWorstFirst':groups,'bigBlind':10},
            {'startingEquities':initial,'finalEquities':final,'deltaPayoutUnits':delta})
    for n in [2,6]:
        before=[1000]*n; after=before.copy();after[0]+=170;after[1]-=175
        add('cash-terminal',{'startingStacks':before,'finalStacks':after,'bigBlind':50,'rakeCollected':5},
            {'deltaChips':[170,-175]+[0]*(n-2),'deltaBb':[Fraction(17,5),Fraction(-7,2)]+[0]*(n-2)})
    hu = {'field':{'stacks':[7500,12500],'payouts':[1000,600],'completeField':True},
          'bigBlind':100,'actionEvBb':[0,-2.5,1.25],'chosenIndex':1,'sourceQualified':True,
          'metricOrigin':'current-node','metricInvested':'sunk'}
    add('hu-icm-actions',hu,{'payoutUnitsPerBb':Fraction(2),'relativeActionValues':[0,-5,Fraction(5,2)],
                           'chosenGapPayoutUnits':Fraction(15,2)})
    # Explicitly reject incomplete/unknown models rather than projecting or truncating.
    bad = [
        ('icm',{'stacks':[100,100],'payouts':[50,30],'completeField':False}),
        ('icm',{'stacks':[0,100],'payouts':[50,30],'completeField':True}),
        ('icm',{'stacks':[100]*21,'payouts':[1]*21,'completeField':True}),
        ('icm',{'stacks':[100,100],'payouts':[50],'completeField':True}),
        ('icm',{'stacks':[100,100],'payouts':[50,30],'completeField':True,'bounty':10}),
        ('cash-terminal',{'startingStacks':[100,100],'finalStacks':[200,1],'bigBlind':10,'rakeCollected':0}),
        ('tournament-terminal',{'startingField':{'stacks':[100]*3,'payouts':[50,30,20],'completeField':True},
          'finalStacks':[200,0,100],'tablePlayers':[0,1],'eliminatedGroupsWorstFirst':[],'bigBlind':10}),
        ('hu-icm-actions',dict(hu,sourceQualified=False)),
        ('hu-icm-actions',dict(hu,field={'stacks':[7500,12500,3000],'payouts':[1000,600,0],'completeField':True})),
        ('hu-icm-actions',dict(hu,actionEvBb=None)),
        ('hu-icm-actions',dict(hu,metricOrigin='unknown')),
    ]
    for operation, inputs in bad: add(operation,inputs,None)
    # Bound resource support separately: 20 players is not an arbitrary-size MTT claim.
    add('icm',{'stacks':[100]*20,'payouts':[20-i for i in range(20)],'completeField':True},
        {'equities':[Fraction(21,2)]*20,'finishProbabilities':[[Fraction(1,20)]*20 for _ in range(20)]})
    started=time.monotonic()
    result=subprocess.run([str(args.binary.resolve())],input=''.join(json.dumps(r)+'\n' for r in requests),
        capture_output=True,text=True,encoding='utf-8',timeout=30,
        creationflags=getattr(subprocess,'CREATE_NO_WINDOW',0))
    elapsed=time.monotonic()-started
    assert result.returncode==0,result.stderr
    replies=[json.loads(line) for line in result.stdout.splitlines()]
    assert len(replies)==len(requests),(len(replies),len(requests))
    checked=0;max_error=0.0
    for request,reply,reference in zip(requests,replies,expected):
        if reference is None:
            assert reply['ok'] is False,request
            continue
        assert reply['ok'] and reply['requestId']==request['requestId'] and reply['strategySolved'] is False,reply
        def compare(actual,wanted):
            nonlocal checked,max_error
            if isinstance(wanted,list):
                assert len(actual)==len(wanted)
                for a,b in zip(actual,wanted):compare(a,b)
            else:
                error=abs(actual-float(wanted));max_error=max(max_error,error);checked+=1
                assert error<1e-9,(request,actual,str(wanted),error)
        for key,wanted in reference.items():compare(reply['values'][key],wanted)
    # Protocol bound: reject overlong input before allowing a subsequent command.
    oversized=subprocess.run([str(args.binary.resolve())],input=' '*65537+'\n',capture_output=True,
        text=True,encoding='utf-8',timeout=5,creationflags=getattr(subprocess,'CREATE_NO_WINDOW',0))
    assert oversized.returncode==0 and json.loads(oversized.stdout)['ok'] is False
    summary={'date':'2026-12-01','oracle':'independent-Fraction-full-permutation-enumeration',
        'binarySha256':hashlib.sha256(args.binary.read_bytes()).hexdigest(),
        'scriptSha256':hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
        'requests':len(requests),'valid':len(requests)-len(bad),'explicitRejections':len(bad),
        'comparedValues':checked,'maxAbsoluteError':max_error,'wallSeconds':elapsed,
        'largestExactField':20,'largestSubsetStates':1<<20,'lineBoundRejected':True,
        'strategySolverCertified':False}
    args.output.parent.mkdir(parents=True,exist_ok=True)
    args.output.write_text(json.dumps(summary,indent=2)+'\n',encoding='utf-8')
    print(json.dumps(summary))


if __name__=='__main__':main()
