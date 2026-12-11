"""One open HU street. Chips are integer street totals; stacks are equal."""
def targets(own, opponent, stack, last_full_increment, proposed, raises_left):
    if not 0 <= own <= opponent <= stack or last_full_increment <= 0:
        raise ValueError("invalid open betting state")
    facing = own < opponent
    actions = {"fold": own, "call": opponent} if facing else {"check": own}
    if opponent == stack or (facing and not raises_left):
        return actions
    for target in proposed:
        if not isinstance(target, int) or target <= opponent:
            raise ValueError("aggressive target must increase the street total")
        total = min(target, stack)
        if total == stack or total - opponent >= last_full_increment:
            verb = "raise" if facing else "bet"
            actions[f"{verb}-{total}"] = total
    return actions
