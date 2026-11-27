"""Generate bounded-model HU references with the pinned external CPU exporter.

Build the unchanged external engine plus gtopen_export.rs as documented in
docs/PREFLOP-REFERENCE.md. This script never installs or changes a toolchain.
"""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import time

COMMIT = 'b589576b2ee19b9ca7ed188d25571c5e49e6a805'
ASSETS = {
    'leaf_net_v4.bin': '59e53db4909e8c13777f891d3c4de3d2faf0157b7158d564a1776b55ee8d9658',
    'preflop_eq169.bin': '78b4656ddace5efdb84c77811e9e7891982fb9180d9909a770e7ca4a28fd27ad',
    'realization_fit.json': '3f3040ca917930fafa0c9ab8982c44d31513321f3e63d44f39b3d2157673bf18',
}

def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

def config(depth):
    return {'positions':['SB','BB'],'posts':[0.5,1.0],'stack':depth,'ante':0.0,'bb_ante':0.0,
            'limp':True,'open_raises':[2.5],'open_raises_by_seat':[[2.5],[3.0]],
            'raise_mults':[3.0],'raise_mults_by_seat':[[3.0],[4.0]],
            'fourbet_mults':[2.2],'max_raises':5,'add_allin':True,'allin_threshold':0.67,
            'rake_pct':0.0,'rake_cap':0.0,'no_flop_no_drop':True,
            'realization':'leafnet','leaf_net':'v4','card_removal':True,'call_only_seats':[]}

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--checkout', type=Path, required=True)
    parser.add_argument('--output', type=Path, required=True)
    parser.add_argument('--iterations', type=int, default=2000)
    parser.add_argument('--repeat-depth', type=int, choices=[100,50,30,20])
    args = parser.parse_args()
    if not 2000 <= args.iterations <= 50000:
        parser.error('iterations must be between 2000 and 50000')
    checkout, output = args.checkout.resolve(), args.output.resolve()
    for filename, expected in ASSETS.items():
        if sha(checkout / 'cache' / filename) != expected:
            raise ValueError('fixed upstream asset mismatch: ' + filename)
    # A Git checkout or byte-verified API source reconstruction is acceptable.
    custody = checkout / 'riverline-source-receipt.json'
    if custody.exists():
        source = json.loads(custody.read_text(encoding='utf-8'))
        if source['commit'] != COMMIT:
            raise ValueError('wrong source commit')
        for row in source['files']:
            path = (checkout / row['path']).resolve()
            if not path.is_relative_to(checkout) or sha(path) != row['sha256']:
                raise ValueError('source bytes changed: ' + row['path'])
    else:
        head = subprocess.check_output(['git','-c',f'safe.directory={checkout.as_posix()}','-C',str(checkout),'rev-parse','HEAD'], text=True).strip()
        if head != COMMIT:
            raise ValueError('wrong source commit')
        subprocess.run(['git','-c',f'safe.directory={checkout.as_posix()}','-C',str(checkout),'diff','--quiet','HEAD','--','crates/solver','Cargo.toml','Cargo.lock','cache','tools/datagen/mixes.json'],check=True)
    exporter = Path(__file__).with_name('gtopen_export.rs')
    if sha(exporter) != sha(checkout / 'crates/solver/examples/riverline_export.rs'):
        raise ValueError('copy the canonical exporter and rebuild first')
    binary = checkout / 'target/release/examples/riverline_export.exe'
    if not binary.exists():
        binary = binary.with_suffix('')
    if not binary.is_file():
        raise ValueError('build the release exporter first')
    output.mkdir(parents=True, exist_ok=True)
    receipt = output / 'generation.json'
    if any(output.iterdir()):
        raise ValueError('preserve existing run; choose an empty output folder')
    report = {'upstreamCommit': COMMIT, 'exporterSha256': sha(exporter), 'binarySha256': sha(binary),
              'assets': ASSETS, 'iterations': args.iterations, 'threads':1, 'leafBookkeeping':{'pin':'exact','sum':'dealt','blocking':False}, 'runs': []}
    for depth in [100,50,30,20]:
        config_path = output / f'hu-{depth}bb.config.json'
        config_path.write_text(json.dumps(config(depth),indent=2),encoding='utf-8')
        raw_path = output / f'hu-{depth}bb-final-{args.iterations}.raw.json'
        start = time.monotonic()
        with (output / f'hu-{depth}bb.stderr.log').open('wb') as log:
            subprocess.run([str(binary),str(config_path),str(args.iterations),str(raw_path)],cwd=checkout,stderr=log,check=True,timeout=600)
        raw = json.loads(raw_path.read_text(encoding='utf-8'))
        if raw['upstreamCommit'] != COMMIT or raw['config']['stack'] != depth:
            raise ValueError('wrong output identity')
        row = {'stackBb':depth,'file':raw_path.name,'rawSha256':sha(raw_path),'configSha256':sha(config_path),
               'gapsBb':raw['gapsBb'],'evsBb':raw['evsBb'],'tailLeafDriftPotFraction':max(t['leafDriftPotFraction'] for t in raw['trajectory'][-3:]),
               'actionNodes':len(raw['nodes']),'elapsedSeconds':time.monotonic()-start}
        if args.repeat_depth == depth:
            repeated = output / f'hu-{depth}bb-repeat-{args.iterations}.raw.json'
            with (output / f'hu-{depth}bb-repeat.stderr.log').open('wb') as log:
                subprocess.run([str(binary),str(config_path),str(args.iterations),str(repeated)],cwd=checkout,stderr=log,check=True,timeout=600)
            row['repeatSha256'] = sha(repeated)
            if row['repeatSha256'] != row['rawSha256']:
                raise ValueError('independent single-thread runs differ')
        report['runs'].append(row)
        receipt.write_text(json.dumps(report,indent=2),encoding='utf-8')
        print(json.dumps(row),flush=True)

if __name__ == '__main__':
    main()
