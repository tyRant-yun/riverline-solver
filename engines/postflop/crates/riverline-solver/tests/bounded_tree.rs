use postflop_solver::Action;
use riverline_solver::bounded_tree::{tree, TreeMenus};
#[test]
fn capped_river_preserves_passive_actions() {
    let mut t = tree(
        200,
        2000,
        5,
        &TreeMenus {
            bets: [
                vec![0.2, 0.33, 0.5, 0.75, 1.0, 1.2],
                vec![0.2, 0.33, 0.5, 0.75, 1.0, 1.2],
            ],
            three_bets: [vec![0.5, 1.0], vec![0.5, 1.0]],
        },
    )
    .unwrap();
    let mut pending = vec![(vec![], 0usize)];
    let mut count = 0;
    while let Some((p, layer)) = pending.pop() {
        t.apply_history(&p).unwrap();
        if t.is_terminal_node() {
            continue;
        }
        count += 1;
        let actions = t.available_actions().to_vec();
        if layer > 0 {
            assert!(actions.contains(&Action::Fold));
            assert!(actions.contains(&Action::Call));
        }
        if layer >= 3 {
            assert!(actions
                .iter()
                .all(|a| matches!(a, Action::Fold | Action::Call | Action::AllIn(_))));
        }
        for a in actions {
            let mut q = p.clone();
            q.push(a);
            pending.push((
                q,
                layer
                    + usize::from(matches!(
                        a,
                        Action::Bet(_) | Action::Raise(_) | Action::AllIn(_)
                    )),
            ));
        }
    }
    assert!(count > 100);
}
#[test]
fn turn_call_continues_real_river() {
    let mut t = tree(
        200,
        2000,
        4,
        &TreeMenus {
            bets: [vec![0.5], vec![0.5]],
            three_bets: [vec![0.5], vec![0.5]],
        },
    )
    .unwrap();
    t.apply_history(&[Action::Bet(100), Action::Call]).unwrap();
    assert!(t.is_chance_node());
    assert!(t
        .available_actions()
        .iter()
        .any(|a| matches!(a, Action::Bet(_))));
}
