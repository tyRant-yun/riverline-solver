"""Independent fixed-river tree evaluator for small neutral snapshot fixtures."""
from fractions import Fraction as F

from exact import deals, strength


def evaluate(doc):
    board, ranges, pot, root = (doc[k] for k in ("board", "ranges", "pot", "tree"))
    if doc["format"] != "oracle-river-1" or len(board) != 5 or pot <= 0:
        raise ValueError("unsupported format, street or pot")
    pairs = list(deals(board, ranges))
    mass = sum(w for _, _, w in pairs)
    if not mass:
        raise ValueError("empty joint distribution")
    names = [{tuple(sorted((k[:2], k[2:]))): k for k in r} for r in ranges]
    rows = []
    for a, b, w in pairs:
        x, y = strength(tuple(board) + a), strength(tuple(board) + b)
        rows.append((names[0][a], names[1][b], (x > y) - (x < y), w / mass))

    queries = {}

    def visit(node, path, paid, actor, previous, reach):
        # reach contains joint root probability times path probabilities.
        if "terminal" in node:
            kind = node["terminal"]
            if kind != previous or kind not in ("fold", "showdown"):
                raise ValueError("terminal inconsistent with action history")
            values = []
            for (_, _, score, _), weight in zip(rows, reach):
                winner = 0 if score > 0 else 1
                if kind == "fold":
                    winner = actor  # next to act is the player who did not fold
                value = (F(pot, 2) + paid[1]) if winner == 0 else -(F(pot, 2) + paid[0])
                if kind == "showdown" and score == 0:
                    value = F(paid[1] - paid[0], 2)
                values.append(value * weight)
            return values
        if previous in ("fold", "showdown") or node["actor"] != actor:
            raise ValueError("invalid decision")
        actions, policy = node["children"], node["policy"]
        if not actions:
            raise ValueError("empty menu")
        probs = {}
        for hand in ranges[actor]:
            p = {k: F(str(v)) for k, v in policy[hand].items()}
            if p.keys() != actions.keys() or min(p.values()) < 0 or abs(sum(p.values())-1) > F(1, 10**12):
                raise ValueError("invalid strategy simplex")
            probs[hand] = p
        branch = {}
        for action, child in actions.items():
            next_paid = list(paid)
            end = action
            facing = paid[actor] < paid[1-actor]
            if action == "call" and facing:
                next_paid[actor] = paid[1-actor]
                end = "showdown"
            elif action == "check" and not facing:
                end = "showdown" if previous == "check" else "check"
            elif action == "fold" and facing:
                pass
            else:
                label, sep, target = action.partition("-")
                if not sep or label != ("raise" if facing else "bet") or int(target) <= max(paid):
                    raise ValueError("invalid action")
                next_paid[actor] = int(target)
            # Evaluate the forced action with its prefix reach. Own probability
            # enters only when backing up, so zero-frequency actions retain EV.
            child_path = path + "/" + action
            branch[action] = visit(child, child_path, next_paid, 1-actor, end, reach)
        result = [F(0)] * len(rows)
        for hand, p in probs.items():
            indices = [i for i, row in enumerate(rows) if row[actor] == hand]
            for i in indices:
                result[i] = sum(p[a]*branch[a][i] for a in actions)
        return result

    # With hidden hands, descendants' BR choices depend on opponent reach.
    # Evaluate each responding hand against weighted opposing histories.
    def best(node, hero, hand, paid, actor, prev, reach):
        if "terminal" in node:
            return sum(visit(node, "", paid, actor, prev, reach)) * (1 if hero == 0 else -1)
        vals = []
        for a, child in node["children"].items():
            new_paid, end = advance(paid, actor, prev, a)
            weights = reach if hero == actor else [
                w * F(str(node["policy"][r[actor]][a])) for r, w in zip(rows, reach)]
            vals.append(best(child, hero, hand, new_paid, 1-actor, end, weights))
        return max(vals) if actor == hero else sum(vals)

    def advance(paid, actor, previous, action):
        new = list(paid)
        end = action
        if action == "call":
            new[actor] = paid[1-actor]
            end = "showdown"
        elif "-" in action:
            new[actor] = int(action.split("-")[1])
        elif action == previous == "check":
            end = "showdown"
        return new, end

    def query(node, path, paid, actor, previous, reach):
        if "terminal" in node:
            return
        actions = node["children"]
        node_mass = sum(reach)
        records = {}
        forced = {}
        for a, child in actions.items():
            new, end = advance(paid, actor, previous, a)
            forced[a] = visit(child, path, new, 1-actor, end, reach)
            weights = [w * F(str(node["policy"][r[actor]][a])) for r, w in zip(rows, reach)]
            query(child, path + "/" + a, new, 1-actor, end, weights)
        for hand in ranges[actor]:
            ids = [i for i, r in enumerate(rows) if r[actor] == hand]
            m = sum(reach[i] for i in ids)
            direction = 1 if actor == 0 else -1
            records[hand] = dict(combo_path_mass=m,
                equity=sum(reach[i]*(1+direction*rows[i][2])/2 for i in ids)/m if m else None,
                action_ev={a: direction*sum(v[i] for i in ids)/m for a, v in forced.items()} if m else None)
        queries[path] = dict(node_path_mass=node_mass, combos=records)

    reach = [r[3] for r in rows]
    ev = sum(visit(root, "", [0, 0], 0, "", reach))
    query(root, "root", [0, 0], 0, "", reach)
    br = [sum(best(root, seat, h, [0, 0], 0, "",
                   [w if r[seat] == h else 0 for r, w in zip(rows, reach)])
              for h in ranges[seat]) for seat in (0, 1)]
    return dict(ev=[ev, -ev], br=br, half_nashconv=sum(br)/2, queries=queries)
