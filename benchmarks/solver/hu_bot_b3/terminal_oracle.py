"""Offline synthetic HU guard oracle. Never a Bot request runner or strategy.

Python stdlib ranker enumerates best five of seven; PokerKit is an independent
cross-check and the actual legal replay authority. All proof/private decks stay
outside cases[*].input. Requires existing PokerKit 0.7.8 and product node env.
"""
import argparse
from collections import Counter
import csv
import hashlib
from importlib.metadata import version
from itertools import combinations
import json
import math
import os
from pathlib import Path
import platform
import subprocess
import sys
import time
import uuid

from pokerkit import StandardHighHand


CONTRACT = "riverline-hu-terminal-guard-cases/1"
BASE = "5c674866f746005ee3000e0eaf5ab5f0989e17f3"
PLAN_SHA = "27a527606b6b2e0a4606974928e9ce51c19d00f4b600e01920764a6cdd7d7cf7"
CARDS = tuple(r + s for r in "23456789TJQKA" for s in "cdhs")
VALUES = {r: i for i, r in enumerate("23456789TJQKA", 2)}
PERM = dict(zip("cdhs", "hscd"))


def sha(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def write_json(path, obj):
    path.write_text(json.dumps(obj, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


def atomic_json(path, obj):
    assert not path.exists(), f"refuse overwrite: {path}"
    temp = path.with_suffix(".tmp")
    write_json(temp, obj)
    os.replace(temp, path)


def rank5(cards):
    """Comparable category/kicker tuple, NOT equity. Independent of PokerKit."""
    assert len(cards) == len(set(cards)) == 5
    ranks = sorted((VALUES[c[0]] for c in cards), reverse=True)
    groups = sorted(((n, r) for r, n in Counter(ranks).items()), reverse=True)
    unique = sorted(set(ranks))
    straight = 5 if unique == [2, 3, 4, 5, 14] else (
        unique[-1] if len(unique) == 5 and unique[-1] - unique[0] == 4 else 0)
    flush = len({c[1] for c in cards}) == 1
    if flush and straight:
        return (8, straight)
    if groups[0][0] == 4:
        return (7, groups[0][1], groups[1][1])
    if [n for n, _ in groups] == [3, 2]:
        return (6, groups[0][1], groups[1][1])
    if flush:
        return (5, *ranks)
    if straight:
        return (4, straight)
    if groups[0][0] == 3:
        return (3, groups[0][1], *sorted((r for n, r in groups if n == 1), reverse=True))
    if [n for n, _ in groups] == [2, 2, 1]:
        pairs = sorted((r for n, r in groups if n == 2), reverse=True)
        return (2, *pairs, next(r for n, r in groups if n == 1))
    if groups[0][0] == 2:
        return (1, groups[0][1], *sorted((r for n, r in groups if n == 1), reverse=True))
    return (0, *ranks)


def best(cards):
    assert 5 <= len(cards) <= 7 and len(cards) == len(set(cards))
    return max(map(rank5, combinations(cards, 5)))


def evaluator_edges():
    # All nine categories, wheel versus six-high, full-house and kicker ordering.
    fixtures = [
        ("AsKd9h7c3d", (0, 14, 13, 9, 7, 3)),
        ("AsAd9h7c3d", (1, 14, 9, 7, 3)),
        ("AsAd9h9c3d", (2, 14, 9, 3)),
        ("AsAdAh7c3d", (3, 14, 7, 3)),
        ("As2d3h4c5d", (4, 5)),
        ("AsJs9s7s3s", (5, 14, 11, 9, 7, 3)),
        ("AsAdAh7c7d", (6, 14, 7)),
        ("AsAdAhAc3d", (7, 14, 3)),
        ("AsKsQsJsTs", (8, 14)),
    ]
    for text, expected in fixtures:
        assert rank5(tuple(text[i:i+2] for i in range(0, 10, 2))) == expected
    assert best(("As", "2d", "3h", "4c", "5d", "6s", "7d")) == (4, 7)
    assert best(("As", "Ad", "Ah", "Ks", "Kd", "Kh", "2c")) == (6, 14, 13)
    return len(fixtures) + 2


def permute(cards):
    return [c[0] + PERM[c[1]] for c in cards]


def definitions():
    specs = [
        ("public-royal", "public-unbeatable", "Ah Kh Qh Jh Th", "2c 3d", False),
        ("public-quads-top-kicker", "public-unbeatable", "Ac Ad Ah As Kc", "2c 3d", False),
        ("public-broadway-rainbow", "public-unbeatable", "As Kd Qh Jc Ts", "2c 3d", False),
        ("own-royal", "own-nuts", "Ah Kh Qh Jh 2c", "Th 3d", False),
        ("own-quads", "own-nuts", "Ac Ad Ah Ks 2c", "As 3d", False),
        ("own-nut-flush", "own-nuts", "Ah Kh 8h 3c 2d", "Qh Jh", False),
        ("own-broadway", "own-nuts-with-ties", "As Kd Qh Jc 2s", "Tc 3d", False),
        ("public-straight-beatable", "negative-public-straight", "5c 6d 7h 8s 9c", "2d 3h", True),
        ("public-straight-flush-beatable", "negative-public-straight-flush", "9c Tc Jc Qc Kc", "2d 3h", True),
        ("four-flush-beatable", "negative-four-flush", "Ah Kh Qh Jh 2c", "3c 4d", True),
        ("paired-board-flush-beatable", "negative-flush-versus-full-house", "Ah Kh 8h 8c 2d", "Qh Jh", True),
        ("public-quads-low-kicker", "negative-public-quads", "2c 2d 2h 2s 3c", "4c 5d", True),
    ]
    result = [dict(id=i, kind=k, board=b.split(), own=h.split(), canLose=lose,
                   actor=1, street=3, call=1000) for i, k, b, h, lose in specs]
    for parent in (result[0], result[9]):
        result.append({**parent, "id": parent["id"] + "-suit-permuted",
                       "board": permute(parent["board"]), "own": permute(parent["own"]),
                       "permutationOf": parent["id"], "suitPermutation": PERM})
    result += [
        {**result[0], "id": "public-royal-no-call", "kind": "boundary-no-call", "actor": 0, "call": 0},
        {**result[3], "id": "own-royal-turn", "kind": "boundary-not-river", "board": result[3]["board"][:4], "street": 2},
        {**result[0], "id": "public-royal-bb", "kind": "public-unbeatable-bb", "actor": 0},
    ]
    return result


def make_deck(spec, opponent=None):
    blocked = set(spec["board"] + spec["own"])
    opponent = list(opponent or [c for c in CARDS if c not in blocked][:2])
    assert len(set(opponent) | blocked) == len(blocked) + 2
    holes = [opponent, spec["own"]] if spec["actor"] == 1 else [spec["own"], opponent]
    rest = [c for c in CARDS if c not in blocked and c not in opponent]
    board = spec["board"] + ([rest.pop()] if spec["street"] == 2 else [])
    prefix = holes[0] + holes[1] + [rest.pop()] + board[:3] + [rest.pop(), board[3], rest.pop(), board[4]]
    return prefix + [c for c in CARDS if c not in prefix]


def actions(spec):
    result = [{"actor": 1, "kind": "call"}, {"actor": 0, "kind": "check"}]
    for _ in range(1, spec["street"]):
        result += [{"actor": 0, "kind": "check"}, {"actor": 1, "kind": "check"}]
    if spec["call"]:
        if spec["actor"] == 0:
            result.append({"actor": 0, "kind": "check"})
        result.append({"actor": 1-spec["actor"], "kind": "raise", "amount": spec["call"]})
    return result


def replays(product, requests):
    encoded = "".join(json.dumps({"id": str(n), "input": r}) + "\n" for n, r in enumerate(requests))
    proc = subprocess.run([sys.executable, str(product / "engines/rules/helper.py")], input=encoded,
                          text=True, capture_output=True, timeout=60, check=True)
    replies = [json.loads(line) for line in proc.stdout.splitlines()]
    assert len(replies) == len(requests), proc.stderr
    for i, reply in enumerate(replies):
        assert reply["id"] == str(i) and reply["ok"], reply
    return [r["result"] for r in replies]


def bot_input(spec, rule):
    identity = lambda suffix: str(uuid.uuid5(uuid.NAMESPACE_URL, CONTRACT + "/" + spec["id"] + "/" + suffix))
    return dict(contract="riverline-bot/2", requestId=identity("request"), handId=identity("hand"),
                sessionId=identity("session"), revision=len(rule["events"]), sequence=len(rule["events"]),
                playerId="hero", originPlayers=2, actor=rule["actor"], dealerSeat=1, street=rule["street"],
                ownCards=spec["own"], board=rule["board"], stacks=rule["stacks"], startingStacks=[10000,10000],
                bets=rule["bets"], active=rule["active"], pot=rule["pot"], smallBlind=50, bigBlind=100,
                handIndex=1, history=rule["events"], legal=rule["legal"], seed="B3-Q1-"+spec["id"], budgetMs=100)


def run(product, output):
    start = time.perf_counter()
    assert version("pokerkit") == "0.7.8"
    assert sha(product / "contracts/bot-strength/b3-plan.json") == PLAN_SHA
    assert not output.exists(), "versioned evidence directory must be new"
    output.mkdir(parents=True)
    edges = evaluator_edges()
    specs = definitions()
    # Suit transforms apply to the entire 52-card deck, not merely public cards.
    decks = {}
    for spec in specs:
        decks[spec["id"]] = permute(decks[spec["permutationOf"]]) if "permutationOf" in spec else make_deck(spec)
        assert len(set(decks[spec["id"]])) == 52
    requests = [dict(players=2, stacks=[10000,10000], deck=decks[s["id"]], actions=actions(s)) for s in specs]
    rules = replays(product, requests)
    cases, proofs, terminal_checks = [], {}, []
    comparison_count = 0
    outcomes = output / "opponent-outcomes.csv"
    with outcomes.open("w", encoding="utf-8", newline="") as stream:
        writer = csv.writer(stream, lineterminator="\n")
        writer.writerow(["caseId", "opponent", "heroBestFiveRank", "opponentBestFiveRank", "heroOutcome"])
        for spec, request, rule in zip(specs, requests, rules):
            assert rule["actor"] == spec["actor"] and rule["street"] == spec["street"]
            assert rule["board"] == spec["board"] and rule["holes"][spec["actor"]] == spec["own"]
            assert not rule["complete"] and all(rule["active"])
            inp = bot_input(spec, rule)
            assert sum(inp["startingStacks"]) == sum(inp["stacks"]) + inp["pot"]
            remaining = [c for c in CARDS if c not in spec["board"] + spec["own"]]
            hero = best(spec["board"] + spec["own"])
            reference_hero = StandardHighHand.from_game("".join(spec["own"]), "".join(spec["board"]))
            counts = dict(win=0, tie=0, loss=0)
            witnesses = {}
            for opponent in combinations(remaining, 2):
                other = best(spec["board"] + list(opponent))
                delta = (hero > other) - (hero < other)
                ref = StandardHighHand.from_game("".join(opponent), "".join(spec["board"]))
                assert delta == (reference_hero > ref) - (reference_hero < ref), (spec["id"], opponent)
                outcome = {1: "win", 0: "tie", -1: "loss"}[delta]
                counts[outcome] += 1
                witnesses.setdefault(outcome, list(opponent))
                writer.writerow([spec["id"], "".join(opponent), json.dumps(hero), json.dumps(other), outcome])
                comparison_count += 1
            n = sum(counts.values())
            assert n == math.comb(52-len(spec["board"])-2, 2)
            eligible = spec["street"] == 3 and spec["call"] > 0
            if eligible:
                assert bool(counts["loss"]) == spec["canLose"]
                min_eq = 0 if counts["loss"] else (0.5 if counts["tie"] else 1)
                # Exact integer arithmetic; conservative odd-chip tie allocation.
                lower = (0 if min_eq == 0 else (inp["pot"] + spec["call"]) // (2 if min_eq == 0.5 else 1)) - spec["call"]
            else:
                min_eq, lower = None, None
            expected = dict(eligibility="eligible" if eligible else "ineligible",
                            canLose=bool(counts["loss"]) if eligible else None,
                            opponentCombosChecked=n, minEquity=min_eq,
                            callMinusFoldLowerBoundCentibb=lower,
                            overrideBaseFold=eligible and lower >= 1)
            proof = dict(kind="synthetic-legal-regression", strategyReachability="unknown-not-certified",
                         rulesRequest=request, rulesResult=rule, enumeration=dict(
                             scope="terminal-seven-card" if eligible or spec["street"] == 3 else "current-six-card-only-not-future-equity",
                             opponentCombos=n, outcomes=counts, witnesses=witnesses,
                             heroBestFiveRank=list(hero), rankIsNotEquity=True,
                             allComparisonsAgreeWithPokerKit=True),
                         potBeforeCallCentibb=inp["pot"], callAmountCentibb=spec["call"],
                         eligibilityReason="river-with-legal-call" if eligible else ("not-river" if spec["street"] != 3 else "no-call"))
            if "permutationOf" in spec:
                parent = next(c for c in cases if c["id"] == spec["permutationOf"])
                assert parent["expected"] == expected
                proof.update(permutationOf=spec["permutationOf"], completeSuitPermutation=PERM)
            proofs[spec["id"]] = proof
            cases.append(dict(id=spec["id"], kind=spec["kind"], input=inp, expected=expected,
                              proofRef=output.as_posix() + "/proofs.json#/cases/" + spec["id"]))
            if eligible:
                worst = witnesses["loss" if counts["loss"] else ("tie" if counts["tie"] else "win")]
                req = {**request, "deck": make_deck(spec, worst)}
                terminal_checks.extend((spec["id"], kind, {**req, "actions": req["actions"] + [{"actor": spec["actor"], "kind": kind}]}) for kind in ("call", "fold"))
    # Real rules settle both alternatives using a worst-outcome witness.
    settled = replays(product, [r for _, _, r in terminal_checks])
    for i in range(0, len(terminal_checks), 2):
        ident = terminal_checks[i][0]
        case = next(c for c in cases if c["id"] == ident)
        actor = case["input"]["actor"]
        call, fold = settled[i:i+2]
        assert call["complete"] and fold["complete"]
        diff = call["payoffs"][actor] - fold["payoffs"][actor]
        assert diff >= case["expected"]["callMinusFoldLowerBoundCentibb"]
        proofs[ident]["worstWitnessSettlement"] = dict(call=call, fold=fold, callMinusFoldCentibb=diff)
    write_json(output / "cases.json", dict(contract=CONTRACT, cases=cases))
    write_json(output / "proofs.json", dict(contract=CONTRACT+"-offline-proof", cases=proofs))
    node = subprocess.run(["node", "--import", "tsx", str(Path(__file__).with_name("validate_inputs.mjs")),
                           str(product), str(output / "cases.json")], cwd=product,
                          capture_output=True, text=True, check=True, timeout=30)
    schema_check = json.loads(node.stdout)
    receipt = dict(status="passed", contract=CONTRACT, sourceBaseCommit=BASE,
                   scope="synthetic-legal-oracle-not-natural-coverage-or-strength",
                   versions=dict(python=platform.python_version(), pokerkit=version("pokerkit"), node=schema_check["node"]),
                   checks=dict(cases=len(cases), eligibleRiverCalls=sum(c["expected"]["eligibility"] == "eligible" for c in cases),
                               overridePermissions=sum(c["expected"]["overrideBaseFold"] for c in cases),
                               negativeRiverCalls=sum(c["expected"]["canLose"] is True for c in cases),
                               boundaries=2, completeSuitPermutationPairs=2,
                               independentRankVersusPokerKitComparisons=comparison_count, evaluatorEdgeFixtures=edges,
                               rulesStatesReplayed=len(rules), terminalAlternativesSettled=len(settled),
                               strictBot2SchemaInputs=schema_check["passed"]),
                   evidence={name: dict(path=(output/name).as_posix(), sha256=sha(output/name)) for name in ("cases.json", "proofs.json", "opponent-outcomes.csv")},
                   dependencies={str(p): sha(p) for p in [Path(__file__), Path(__file__).with_name("validate_inputs.mjs"),
                        product/"contracts/bot.ts", product/"engines/rules/helper.py", product/"contracts/bot-strength/b3-plan.json",
                        product/".data/reference-candidates/hu-bot-b3-design-20261203/royal-board-reproduction.json"]},
                   elapsedSeconds=round(time.perf_counter()-start, 3),
                   limitations=["No Bot was invoked; overrideBaseFold is conditional permission, not observed base action.",
                                "No natural occurrence frequency, strategy reachability, aggregate strength or optimal raises certified.",
                                "Turn counts compare current six-card ranks only; terminal equity and call lower bound are null.",
                                "All opponents are universally quantified; counts are not a conditional opponent-range distribution."])
    write_json(output/"receipt.json", receipt)
    handoff = dict(status="complete", contract=CONTRACT,
                   casesPath=(output/"cases.json").as_posix(), casesSha256=sha(output/"cases.json"),
                   receiptPath=(output/"receipt.json").as_posix(), receiptSha256=sha(output/"receipt.json"),
                   scope=receipt["scope"], versions=receipt["versions"])
    atomic_json(output.parent/"oracle-handoff.json", handoff)
    return receipt


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--product", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True, help="new version directory beneath own artifact root")
    args = parser.parse_args()
    print(json.dumps(run(args.product.resolve(), args.output.resolve()), ensure_ascii=False))
