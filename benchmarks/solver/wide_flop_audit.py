"""Independent width gates over the existing raw CLI before product promotion.
The full 1176-combo range is retained. Numerical, sampling and resource gates
are distinct; this does not certify arbitrary wider betting trees.
"""
import argparse
import hashlib
import itertools
import json
from pathlib import Path
import random
import subprocess
from pokerkit import StandardHighHand

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary',type=Path,required=True)
    parser.add_argument('--output',type=Path,required=True)
    args=parser.parse_args()
    manifest_path=Path(__file__).with_name('wide-flop-gates.json')
    manifest=json.loads(manifest_path.read_text(encoding='utf-8'))
    args.output.mkdir(parents=True,exist_ok=True)
    if any(args.output.iterdir()):
        raise ValueError('preserve previous results; choose empty output')
    board=manifest['board']
    deck=[r+s for r in '23456789TJQKA' for s in 'cdhs']
    available=[c for c in deck if c not in board]
    full={a+b:1 for a,b in itertools.combinations(available,2)}
    assert len(full)==1176
    rng=random.Random(manifest['seed'])
    results=[]
    for case in manifest['cases']:
        ranges=[full if r=='full' else {r:1} for r in case['ranges']]
        data={'schemaVersion':5,'caseId':case['caseId'],'board':board,'pot':manifest['potCentibb'],'stack':manifest['stackCentibb'],
              'ranges':ranges,'flopBets':[0,0],'turnBets':[0,0],'riverBets':[0,0],'limits':manifest['limits']}
        input_file=args.output/(case['caseId']+'.input.json')
        output_file=args.output/(case['caseId']+'.result.json')
        input_file.write_text(json.dumps(data),encoding='utf-8')
        subprocess.run([str(args.binary.resolve()),'measure-flop',str(input_file.resolve()),str(output_file.resolve())],check=True,timeout=75)
        report=json.loads(output_file.read_text(encoding='utf-8'))
        assert report['input']==data
        counts=[len(r) for r in report['privateCards']]
        assert counts==[len(r) for r in ranges]
        root=report['sampleNodes'][0]
        assert report['stopReason']=='quality-target'
        if case['ranges'][0]=='full':
            masses=root['compatibleWeights']
            means=[sum(w*e for w,e in zip(masses[p],root['equity'][p]))/sum(masses[p]) for p in [0,1]]
            assert max(abs(e-0.5) for e in means)<manifest['thresholds']['symmetricEquity']
            values=[sum(w*v for w,v in zip(masses[p],root['ev'][p]))/sum(masses[p]) for p in [0,1]]
            assert abs(sum(values)-data['pot'])<manifest['thresholds']['potConservationCentibb']
            evidence={'meanEquities':means,'meanValuesCentibb':values}
        else:
            hero=case['ranges'][0]
            hero_cards={hero[:2],hero[2:]}
            opponents=[c for c in full if not hero_cards.intersection({c[:2],c[2:]})]
            total=0.0
            for _ in range(manifest['sampleCount']):
                opponent=rng.choice(opponents)
                blocked=hero_cards|{opponent[:2],opponent[2:]}|set(board)
                runout=rng.sample([c for c in deck if c not in blocked],2)
                public=''.join(board+runout)
                left=StandardHighHand.from_game(hero,public)
                right=StandardHighHand.from_game(opponent,public)
                total+=1 if left>right else 0.5 if left==right else 0
            observed=total/manifest['sampleCount']
            actual=root['equity'][0][0]
            delta=abs(observed-actual)
            assert delta<manifest['thresholds']['sampleEquity'],(case['caseId'],actual,observed)
            assert abs(root['ev'][0][0]-actual*data['pot'])<manifest['thresholds']['potConservationCentibb']
            evidence={'sampleEquity':observed,'nativeEquity':actual,'absoluteDifference':delta,'samples':manifest['sampleCount']}
        row={'caseId':case['caseId'],'counts':counts,'estimatedBytes':report['memoryBytes'],'elapsedMs':report['elapsedMs'],
             'inputSha256':hashlib.sha256(input_file.read_bytes()).hexdigest(),'evidence':evidence}
        results.append(row)
        print(json.dumps(row),flush=True)
    receipt={'manifestSha256':hashlib.sha256(manifest_path.read_bytes()).hexdigest(),'binarySha256':hashlib.sha256(args.binary.read_bytes()).hexdigest(),
             'status':'raw-width-gates-passed','limitations':['checkdown numeric gates; actual full betting-tree convergence separate','sampling checks do not replace exact global CFR gap'], 'results':results}
    (args.output/'evidence.json').write_text(json.dumps(receipt,indent=2),encoding='utf-8')

if __name__=='__main__':
    main()
