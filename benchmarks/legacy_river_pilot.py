"""Legacy half-pot pilot: solve, reopen, and independently audit actual strategy."""
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tests" / "oracle"))
from exact import audit

EXPECTED_EXE = "e1d30beaf10751d91196649c26c05372f0ea565c5826e58578e98d599e875a37"


def digest(p):
    return sha256(p.read_bytes()).hexdigest()


def need(ok, msg):
    if not ok:
        raise ValueError(msg)


def run(binary):
    need(digest(binary) == EXPECTED_EXE, "legacy baseline binary mismatch")
    fixture = json.loads((ROOT / "benchmarks" / "cases.json").read_text())["river"]
    none = [{"bet": "", "raise": ""}, {"bet": "", "raise": ""}]
    budget = 256 * 1024**2
    spec = dict(schemaVersion=8, caseId="hu-half-pot-pilot", board=fixture["board"],
                pot=fixture["pot"], stack=fixture["stack"], ranges=fixture["ranges"],
                limits=dict(maxIterations=100000, targetExploitability=.5,
                            maxMemoryBytes=budget, maxSeconds=5),
                locks=[], streetMenus=dict(flop=none, turn=none,
                   river=[{"bet": "50%", "raise": ""}, {"bet": "", "raise": ""}]))
    target = ROOT / "target"
    target.mkdir(exist_ok=True)
    cwd = Path(tempfile.mkdtemp(prefix="legacy-pilot-", dir=target))
    ip, report, native = (cwd/name for name in ("input.json","report.json","report.json.native.bin"))
    ip.write_text(json.dumps(spec), encoding="ascii")
    subprocess.run([binary,"measure-general-postflop",ip,report],
                   cwd=cwd, check=True, timeout=12, capture_output=True)
    data = json.loads(report.read_text())
    need(data["stopReason"] == "quality-target", "legacy quality target not reached")
    need(data["root"]["actions"] == ["Check","AllIn(100)"], "legacy root topology mismatch")

    def page(path):
        req = dict(schemaVersion=8, nativeSha256=digest(native), inputSha256=digest(ip),
                   path=[{"kind":"action","index":i} for i in path], maxMemoryBytes=budget,
                   player=1, indices=[0])
        request, response = cwd / "query.json", cwd / "page.json"
        request.write_text(json.dumps(req), encoding="ascii")
        subprocess.run([binary,"query-general-postflop-page",native,request,response],
                       cwd=cwd, check=True, timeout=12, capture_output=True)
        return json.loads(response.read_text())

    need(page([0])["node"]["actions"] == ["Check"], "checked branch mismatch")
    facing = page([1])
    need(facing["node"]["actions"] == ["Fold","Call"], "facing all-in branch mismatch")
    for terminal in ([0,0],[1,0],[1,1]):
        need(page(terminal)["node"]["terminal"], "expected terminal")
    need(len(facing["rows"]) == 1, "unexpected IP range")
    row = facing["rows"][0]
    need(set((row["combo"][:2],row["combo"][2:])) == {"Kc","Kd"}, "wrong IP hand")
    root = data["root"]
    names = ["".join(sorted((s[:2],s[2:]))) for s in root["privateCards"][0]]
    need(set(names)=={"AcAd","QcQd"}, "unexpected positive OOP range")
    audited = audit(dict(fixture, bet_probability=dict(zip(names,root["strategy"][len(names):])),
                         call_probability={"KcKd":row["strategy"][1]}))
    ev_oop, _, _, exploitability = map(float,audited)
    need(abs(ev_oop-data["centeredRootEv"][0]) < .0001, "legacy root EV audit mismatch")
    need(abs(exploitability-data["exploitability"]) < .0001, "legacy exploitability audit mismatch")
    need(exploitability <= .50, "independent audit exceeded target")
    print(f"Legacy solve and reopen verified: EV={ev_oop:.8f}, half NashConv={exploitability:.8f} centibb")
    print("Shape normalized as six public nodes. Legacy omits zero-weight rows. No timing ratio.")
    print(f"Receipts: {cwd}")


if __name__ == "__main__":
    run(Path(sys.argv[1]).resolve(strict=True))
