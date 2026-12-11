"""Compare Rust's TSV snapshots with the independent fraction evaluator."""
from collections import defaultdict
from fractions import Fraction as F
import subprocess
import sys

from river_export import evaluate


def check(condition, context):
    if not condition:
        raise ValueError(context)


def compare(source):
    widths = {"river-policy": 3, "board": 5, "game": 5, "hand": 3,
              "node": 5, "edge": 3, "policy": 7, "observed": 5}
    records = defaultdict(list)
    for line in source.splitlines():
        kind, *fields = line.split("\t")
        check(kind in widths and len(fields) == widths[kind], f"invalid record: {line}")
        records[kind].append(fields)

    def single(name):
        rows = records[name]
        check(len(rows) == 1, f"{name}: expected one row")
        return rows[0]

    version, case, iterations = single("river-policy")
    check(version == "1" and int(iterations) > 0, "unexpected header")
    pot, oop_stack, ip_stack, minimum, cap = map(int, single("game"))
    check(min(pot, oop_stack, ip_stack, minimum) > 0 and cap >= 0, "invalid game")
    ranges = [{}, {}]
    for seat, hand, weight in records["hand"]:
        check(seat in ("0", "1") and hand not in ranges[int(seat)], "invalid hand row")
        ranges[int(seat)][hand] = weight
    nodes, edges, policy, observations = {}, defaultdict(dict), defaultdict(dict), {}
    for node, kind, actor, oop, ip in records["node"]:
        check(node not in nodes, "duplicate node")
        nodes[node] = (kind, actor, int(oop), int(ip))
    for node, action, child in records["edge"]:
        check(node in nodes and child in nodes and action not in edges[node], "invalid edge")
        edges[node][action] = child
    for node, hand, action, prob, ev, combo_mass, node_mass in records["policy"]:
        key = (node, hand, action)
        check(node in nodes and key not in observations, "invalid or duplicate policy row")
        policy[node].setdefault(hand, {})[action] = prob
        observations[key] = (ev, combo_mass, node_mass)

    paths, visited = {}, set()

    def build(node, path, actor, paid, end=None):
        check(node not in visited, "cycle or shared node")
        visited.add(node)
        kind, seat, *contributions = nodes[node]
        check(contributions == paid, f"{path}: contribution mismatch")
        if end:
            expected_seat = "-" if end == "showdown" else str(1 - actor)
            check((kind, seat) == (end, expected_seat) and not edges[node] and not policy[node],
                  f"{path}: invalid terminal")
            return {"terminal": kind}
        check((kind, seat) == ("decision", str(actor)) and bool(edges[node])
              and policy[node].keys() == ranges[actor].keys(), f"{path}: invalid decision")
        paths[node] = path
        children = {}
        for action, child in edges[node].items():
            new = paid.copy()
            facing = paid[actor] < paid[1 - actor]
            terminal = None
            if action == "call" and facing:
                new[actor] = paid[1 - actor]
                terminal = "showdown"
            elif action == "fold" and facing:
                terminal = "fold"
            elif action == "check" and not facing:
                terminal = "showdown" if path.endswith("/check") else None
            else:
                label, _, amount = action.partition("-")
                check(label == ("raise" if facing else "bet") and amount.isdecimal(),
                      f"{path}: invalid action {action}")
                new[actor] = int(amount)
                check(max(paid) < new[actor] <= min(oop_stack, ip_stack),
                      f"{path}: invalid contribution")
            children[action] = build(child, f"{path}/{action}", 1 - actor, new, terminal)
        return {"actor": actor, "children": children, "policy": policy[node]}

    tree = build("0", "root", 0, [0, 0])
    check(visited == set(nodes), "unreachable node")
    report = evaluate(dict(format="oracle-river-1", board=single("board"),
                           ranges=ranges, pot=pot, tree=tree))
    summaries = report["ev"] + report["br"] + [report["half_nashconv"]]
    count, max_error = 0, F(0)

    def close(observed, expected):
        nonlocal count, max_error
        if expected is None:
            check(observed == "NA", f"expected NA, observed {observed}")
        else:
            err = abs(F(observed) - expected)
            check(err <= F(1, 10**9), f"observed {observed}, expected {float(expected)}")
            max_error = max(max_error, err)
        count += 1

    for measured, expected in zip(single("observed"), summaries):
        close(measured, expected)
    for (node, hand, action), (ev, combo_mass, node_mass) in observations.items():
        result = report["queries"][paths[node]]
        row = result["combos"][hand]
        close(node_mass, result["node_path_mass"])
        close(combo_mass, row["combo_path_mass"])
        close(ev, row["action_ev"][action] if row["action_ev"] is not None else None)
    return case, len(nodes), count, float(max_error), [float(v) for v in summaries]


def main(binary):
    for case, iterations in (("half-pot", "20000"), ("asymmetric", "20000"), ("asymmetric", "100000")):
        raw = subprocess.check_output([binary, case, iterations], encoding="utf-8", timeout=15)
        result = compare(raw)
        check(result[0] == case, "wrong fixture")
        if case == "half-pot" or iterations == "100000":
            check(result[-1][-1] <= 0.50, "fixture exceeded 0.50 centibb")
        print(iterations, result)
        policy_rows = raw.splitlines()
        first = next(i for i, row in enumerate(policy_rows) if row.startswith("policy\t"))
        bad = policy_rows[first].split("\t")
        bad[4] = "2"
        policy_rows[first] = "\t".join(bad)
        for corrupt in (
            "\n".join(policy_rows),
            raw.replace("observed\t", "unknown\t", 1),
            raw.replace("observed\t", "observed\t99\t", 1),
            raw[:raw.rindex("observed\t")] + "observed\t0\t0\t0\t0\t0\n",
        ):
            try:
                compare(corrupt)
            except ValueError:
                continue
            raise ValueError("accepted corrupt snapshot")


if __name__ == "__main__":
    main(sys.argv[1])
