"""Matched six-node river fixture across CPU implementations.

Times bound to a fresh process, not cold OS cache. Warm solver sessions and
production package performance are outside this pilot.
"""
import argparse
from hashlib import sha256
import json
from pathlib import Path
from statistics import median
import subprocess
from tempfile import mkdtemp
from time import perf_counter_ns

from legacy_river_pilot import EXPECTED_EXE, ROOT, audit, need
from new_river_pilot import compare, reopen

TARGET = 0.5
LIMIT = 100_000
TIMEOUT = 5
MEMORY = 256 * 1024**2
ORDERS = ("old new", "new old", "old new", "new old", "old new", "new old", "old new")


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def hand_name(hand):
    return "".join(sorted((hand[:2], hand[2:])))


def stamp(start):
    return (perf_counter_ns() - start) / 1e6


def write_spec(dest, fixture, target):
    none = [{"bet": "", "raise": ""}, {"bet": "", "raise": ""}]
    spec = dict(schemaVersion=8, caseId="hu-half-pot-paired-pilot", board=fixture["board"],
                pot=fixture["pot"], stack=fixture["stack"], ranges=fixture["ranges"],
                limits=dict(maxIterations=LIMIT, targetExploitability=target,
                            maxMemoryBytes=MEMORY, maxSeconds=TIMEOUT),
                locks=[], streetMenus=dict(flop=none, turn=none,
                   river=[{"bet": "50%", "raise": ""}, {"bet": "", "raise": ""}]))
    dest.write_text(json.dumps(spec), encoding="ascii")


def old(binary, fixture, cwd, target, _rule):
    ip, report, native = (cwd / name for name in ("input.json", "report.json", "report.json.native.bin"))
    write_spec(ip, fixture, target)
    input_sha = digest(ip)

    def page(path, player, indices):
        req = dict(schemaVersion=8, nativeSha256=native_sha, inputSha256=input_sha,
                   path=[{"kind":"action", "index":i} for i in path], maxMemoryBytes=MEMORY,
                   player=player, indices=indices)
        request, response = cwd / "query.json", cwd / "page.json"
        request.write_text(json.dumps(req), encoding="ascii")
        subprocess.run([binary,"query-general-postflop-page",native,request,response],
                       cwd=cwd, check=True, timeout=TIMEOUT, capture_output=True)
        return json.loads(response.read_text())

    start = perf_counter_ns()
    subprocess.run([binary, "measure-general-postflop", ip, report],
                   cwd=cwd, check=True, timeout=TIMEOUT, capture_output=True)
    solved_ms = stamp(start)
    native_sha = digest(native)
    root = page([],0,[0,1])
    need(root["node"]["actions"] == ["Check","AllIn(100)"] and
         root["node"]["board"] == fixture["board"], "old root topology differs")
    rows = {hand_name(row["combo"]): row for row in root["rows"]}
    need(set(rows)=={"AcAd","QcQd"} and all(len(row["strategy"])==2 for row in rows.values()),
         "old root positive support differs")
    ready_ms = stamp(start)

    audit_start = perf_counter_ns()
    metadata = json.loads(report.read_text())
    need(metadata["stopReason"] == "quality-target", "old did not reach target")
    check = page([0],1,[0])
    facing = page([1],1,[0])
    need(check["node"]["actions"] == ["Check"] and facing["node"]["actions"] == ["Fold","Call"],
         "old action branches differ")
    for path in ([0,0],[1,0],[1,1]):
        need(page(path,0,[0])["node"]["terminal"], "old terminal differs")
    need(len(facing["rows"])==1 and hand_name(facing["rows"][0]["combo"])=="KcKd",
         "old IP support differs")
    ev, _, _, quality = map(float,audit(dict(fixture,
        bet_probability={h:r["strategy"][1] for h,r in rows.items()},
        call_probability={"KcKd":facing["rows"][0]["strategy"][1]})))
    need(abs(ev-metadata["centeredRootEv"][0])<1e-4 and
         abs(quality-metadata["exploitability"])<1e-4 and quality<=target,
         "old independent audit failed")
    return dict(solve_artifact_ms=solved_ms, usable_root_ms=ready_ms, separate_audit_ms=stamp(audit_start),
                quality_cbb=quality, rounds=metadata.get('iterations'), bytes=native.stat().st_size, sha256=native_sha)


def new(binary, fixture, cwd, target, rule):
    output = cwd / "solution.tsv"
    start = perf_counter_ns()
    args = [] if rule == "vanilla" else ["--"+rule]
    with output.open("wb") as out:
        subprocess.run([binary,*args,"half-pot",str(LIMIT),str(target)], cwd=cwd, stdout=out,
                       stderr=subprocess.PIPE, check=True, timeout=TIMEOUT)
    solved_ms = stamp(start)
    snapshot, _ = reopen(output)
    ready_ms = stamp(start)

    audit_start = perf_counter_ns()
    case, nodes, comparisons, discrepancy, summary = compare(snapshot)
    rows = [line.split("\t") for line in snapshot.splitlines()]
    edges = {(r[1],r[2]) for r in rows if r[0]=="edge"}
    board = next(r[1:] for r in rows if r[0]=="board")
    pot, stacks = next((int(r[1]),[int(r[2]), int(r[3])]) for r in rows if r[0]=="game")
    support = [{hand_name(r[2]):float(r[3]) for r in rows if r[0]=="hand" and r[1]==p} for p in ("0","1")]
    need(case=="half-pot" and nodes==6 and len(edges)==5 and board==fixture["board"] and
         pot==fixture["pot"] and stacks==[fixture["stack"]]*2 and support==[{hand_name(h):w for h,w in side.items()} for side in fixture["ranges"]] and
         summary[-1]<=target and comparisons>=32, "new independent audit or fixture failed")
    need({r[2] for r in rows if r[0]=="edge" and r[1]=="0"}=={"check","bet-100"},
         "new root topology differs")
    return dict(solve_artifact_ms=solved_ms, usable_root_ms=ready_ms, separate_audit_ms=stamp(audit_start),
                quality_cbb=summary[-1], rounds=int(rows[0][-1]), bytes=output.stat().st_size, sha256=digest(output))


def main():
    cli = argparse.ArgumentParser()
    cli.add_argument("old_exe",type=Path)
    cli.add_argument("new_exe",type=Path)
    cli.add_argument("--target",type=float,choices=(0.5,0.2),default=TARGET)
    cli.add_argument('--new-rule',choices=('vanilla','alternating-vanilla','cfr-plus'),default='vanilla')
    opts = cli.parse_args()
    runners = {"old":(old,opts.old_exe.resolve(strict=True)), "new":(new,opts.new_exe.resolve(strict=True))}
    hashes = {name:digest(binary) for name,(_,binary) in runners.items()}
    need(hashes["old"]==EXPECTED_EXE, "unexpected legacy binary")
    fixture = json.loads((ROOT / "benchmarks" / "cases.json").read_text())["river"]
    dest = Path(mkdtemp(prefix="riverline-matched-river-"))
    trials = []
    for i, order in enumerate(ORDERS):
        for name in order.split():
            cwd = dest / f"{i+1:02}-{name}"
            cwd.mkdir()
            runner, binary = runners[name]
            trials.append(dict(pair=i+1, implementation=name, **runner(binary,fixture,cwd,opts.target,opts.new_rule)))
    fields = ["solve_artifact_ms","usable_root_ms","separate_audit_ms"]
    medians = {name:{k:median(t[k] for t in trials if t["implementation"]==name) for k in fields}
               for name in runners}
    report = dict(profile="six-node-half-pot/fresh-process",new_rule=opts.new_rule,target_cbb=opts.target, fixture=fixture,
                  binary_sha256=hashes, order=ORDERS, trials=trials, median_ms=medians)
    receipt = dest / "receipt.json"
    receipt.write_text(json.dumps(report,indent=2),encoding="utf-8")
    print(json.dumps(dict(receipt=str(receipt),medians=medians,
                          quality={name:sorted({t["quality_cbb"] for t in trials if t["implementation"]==name})
                                   for name in runners}),indent=2))


if __name__ == "__main__":
    main()