//! Experimental finite postflop aggression tree; never changes legacy model menus.
use postflop_solver::*;
#[derive(Clone)]
pub struct TreeMenus {
    pub bets: [Vec<f64>; 2],
    pub three_bets: [Vec<f64>; 2],
}
pub fn tree(
    pot: i32,
    stack: i32,
    board_len: usize,
    menus: &TreeMenus,
) -> Result<ActionTree, String> {
    if pot <= 0
        || stack <= 0
        || !(3..=5).contains(&board_len)
        || menus.bets.iter().chain(&menus.three_bets).any(|v| {
            v.is_empty() || v.len() > 6 || v.iter().any(|x| !x.is_finite() || *x <= 0.0 || *x > 2.0)
        })
    {
        return Err("unsupported-input: bounded tree menus".into());
    }
    let mut tree = ActionTree::new(TreeConfig {
        initial_state: match board_len {
            3 => BoardState::Flop,
            4 => BoardState::Turn,
            _ => BoardState::River,
        },
        starting_pot: pot,
        effective_stack: stack,
        add_allin_threshold: 0.0,
        force_allin_threshold: 0.0,
        merging_threshold: 0.0,
        ..Default::default()
    })?;
    // actor, street, aggression layer, previous raise-to, last full raise, prior streets investment, previous check
    let mut pending = vec![(
        Vec::<Action>::new(),
        0usize,
        board_len,
        0usize,
        0i32,
        0i32,
        0i32,
        false,
    )];
    let mut count = 0;
    while let Some((path, actor, street, layer, previous, last_raise, prior, checked)) =
        pending.pop()
    {
        count += 1;
        if count > 65536 {
            return Err("budget-exceeded: bounded tree skeleton".into());
        }
        tree.apply_history(&path)?;
        if tree.is_terminal_node() {
            continue;
        }
        let cap = stack - prior;
        if previous < cap {
            let pot_after_call = pot + 2 * (prior + previous);
            let spr = (cap - previous) as f64 / pot_after_call as f64;
            let ratios: Vec<f64> = match layer {
                0 => menus.bets[actor].clone(),
                1 => {
                    if spr <= 3.0 {
                        vec![0.40, 0.67]
                    } else if spr <= 8.0 {
                        vec![0.50, 0.75]
                    } else {
                        vec![0.67, 1.0]
                    }
                }
                2 => menus.three_bets[actor].clone(),
                _ => vec![],
            };
            let mut amounts = std::collections::BTreeSet::new();
            for ratio in ratios {
                let increment = (ratio * pot_after_call as f64).round() as i32;
                let amount = if layer == 0 {
                    increment.max(1)
                } else {
                    previous + increment.max(last_raise)
                };
                if amount < cap {
                    amounts.insert(amount);
                }
            }
            for amount in amounts {
                tree.add_action(if layer == 0 {
                    Action::Bet(amount)
                } else {
                    Action::Raise(amount)
                })?;
            }
            tree.add_action(Action::AllIn(cap))?;
        }
        let actions = tree.available_actions().to_vec();
        for action in actions {
            let mut next = path.clone();
            next.push(action);
            match action {
                Action::Check if checked => {
                    if street < 5 {
                        pending.push((next, 0, street + 1, 0, 0, 0, prior, false));
                    }
                }
                Action::Call => {
                    if street < 5 && previous < cap {
                        pending.push((next, 0, street + 1, 0, 0, 0, prior + previous, false));
                    }
                }
                Action::Fold => {}
                Action::Check => pending.push((
                    next,
                    actor ^ 1,
                    street,
                    layer,
                    previous,
                    last_raise,
                    prior,
                    true,
                )),
                Action::Bet(amount) | Action::Raise(amount) | Action::AllIn(amount) => pending
                    .push((
                        next,
                        actor ^ 1,
                        street,
                        layer + 1,
                        amount,
                        amount - previous,
                        prior,
                        false,
                    )),
                _ => return Err("unsupported-input: unexpected generated action".into()),
            }
        }
    }
    tree.back_to_root();
    Ok(tree)
}

/// River-only exact pilot: no depth-limited leaves or approximate values.
pub fn solve_river(
    input: crate::RiverInput,
    menus: &TreeMenus,
) -> Result<crate::Report<crate::RiverInput>, String> {
    if input.board.len() != 5 || !input.locks.is_empty() {
        return Err("unsupported-input: bounded pilot requires unlocked river".into());
    }
    let start = std::time::Instant::now();
    let t = tree(input.pot, input.stack, 5, menus)?;
    let game = crate::build_with_tree_limit(&input, t, 256 * 1024 * 1024)?;
    let limits = input.limits.clone();
    let (_, mut report) =
        crate::run_prepared(input, game, limits, &[], start, || false, |_, _| {})?;
    report.target_model = Some("experimental-four-layer-river/1".into());
    Ok(report)
}
