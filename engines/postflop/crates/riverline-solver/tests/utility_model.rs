use riverline_solver::utility_model::*;

fn icm(stacks: &[u64], payouts: &[f64]) -> IcmInput {
    IcmInput {
        stacks: stacks.to_vec(),
        payouts: payouts.to_vec(),
        complete_field: true,
    }
}

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-10, "{a} != {b}");
}

#[test]
fn final_two_icm_is_an_exact_positive_affine_chip_value_conversion() {
    let mut input = HuIcmActionInput {
        field: icm(&[7500, 12500], &[1000.0, 600.0]),
        big_blind: 100,
        action_ev_bb: vec![0.0, -2.5, 1.25],
        chosen_index: 1,
        source_qualified: true,
        metric_origin: "current-node".into(),
        metric_invested: "sunk".into(),
    };
    let values = hu_icm_action_values(&input).unwrap();
    near(values.payout_units_per_bb, 2.0);
    assert_eq!(values.relative_action_values, vec![0.0, -5.0, 2.5]);
    near(values.chosen_gap_payout_units, 7.5);
    let before = exact_icm(&input.field).unwrap();
    let after = exact_icm(&icm(&[7625, 12375], &[1000.0, 600.0])).unwrap();
    near(
        after.equities[0] - before.equities[0],
        values.relative_action_values[2],
    );
    input.field = icm(&[7500, 12500, 3000], &[1000.0, 600.0, 0.0]);
    assert!(hu_icm_action_values(&input).is_err());
    input.field = icm(&[7500, 12500], &[1000.0, 600.0]);
    input.source_qualified = false;
    assert!(hu_icm_action_values(&input).is_err());
    input.source_qualified = true;
    input.metric_origin = "hand-start".into();
    assert!(hu_icm_action_values(&input).is_err());
    input.metric_origin = "current-node".into();
    input.action_ev_bb = vec![];
    assert!(hu_icm_action_values(&input).is_err());
}

#[test]
fn equal_stacks_and_winner_take_all_have_closed_form_values() {
    for n in 2..=6 {
        let payouts: Vec<f64> = (0..n).map(|i| ((n - i) * 10) as f64).collect();
        let result = exact_icm(&icm(&vec![100; n], &payouts)).unwrap();
        for (player, places) in result.finish_probabilities.iter().enumerate() {
            for p in places {
                near(*p, 1.0 / n as f64);
            }
            near(
                result.equities[player],
                payouts.iter().sum::<f64>() / n as f64,
            );
        }
        let stacks: Vec<u64> = (1..=n as u64).collect();
        let mut prizes = vec![0.0; n];
        prizes[0] = 100.0;
        let winner = exact_icm(&icm(&stacks, &prizes)).unwrap();
        for (i, chips) in stacks.iter().enumerate() {
            near(
                winner.equities[i],
                *chips as f64 / stacks.iter().sum::<u64>() as f64 * 100.0,
            );
        }
    }
    let hu = exact_icm(&icm(&[25, 75], &[100.0, 60.0])).unwrap();
    near(hu.equities[0], 70.0);
    near(hu.equities[1], 90.0);
}

#[test]
fn distribution_rows_columns_prize_pool_and_scaling_are_conserved() {
    let input = icm(
        &[1, 7, 17, 31, 93, 1000],
        &[500.0, 200.0, 100.0, 80.0, 40.0, 0.0],
    );
    let result = exact_icm(&input).unwrap();
    for row in &result.finish_probabilities {
        near(row.iter().sum(), 1.0);
    }
    for place in 0..6 {
        near(
            result.finish_probabilities.iter().map(|r| r[place]).sum(),
            1.0,
        );
    }
    near(result.equities.iter().sum(), 920.0);
    let scaled = exact_icm(&icm(
        &input.stacks.iter().map(|s| s * 17).collect::<Vec<_>>(),
        &input.payouts,
    ))
    .unwrap();
    for (a, b) in result.equities.iter().zip(scaled.equities) {
        near(*a, b);
    }
}

#[test]
fn cash_values_use_explicit_rake_and_do_not_claim_current_node_origin() {
    let result = cash_terminal_values(&ChipTerminalInput {
        starting_stacks: vec![1000; 6],
        final_stacks: vec![1700, 300, 1000, 1000, 1000, 980],
        big_blind: 100,
        rake_collected: 20,
    })
    .unwrap();
    assert_eq!(result.delta_chips, vec![700, -700, 0, 0, 0, -20]);
    near(result.delta_bb.iter().sum(), -0.2);
    assert_eq!(result.origin, "hand-start-stack-difference");
    assert!(cash_terminal_values(&ChipTerminalInput {
        starting_stacks: vec![100; 2],
        final_stacks: vec![200, 0],
        big_blind: 0,
        rake_collected: 0,
    })
    .is_err());
    assert!(cash_terminal_values(&ChipTerminalInput {
        starting_stacks: vec![100; 2],
        final_stacks: vec![199, 0],
        big_blind: 10,
        rake_collected: 0,
    })
    .is_err());
}

fn terminal(post: Vec<u64>, groups: Vec<Vec<usize>>) -> TournamentTerminalInput {
    TournamentTerminalInput {
        starting_field: icm(&[100; 3], &[50.0, 30.0, 20.0]),
        final_stacks: post,
        table_players: vec![0, 1],
        eliminated_groups_worst_first: groups,
        big_blind: 10,
    }
}

#[test]
fn a_heads_up_pot_changes_nonparticipants_icm_and_is_not_a_two_player_zero_sum_game() {
    let a = tournament_terminal_values(&terminal(vec![200, 0, 100], vec![vec![1]])).unwrap();
    let b = tournament_terminal_values(&terminal(vec![0, 200, 100], vec![vec![0]])).unwrap();
    assert_eq!(a.delta_chips[2], 0);
    assert!(a.delta_payout_units[2] > 0.0);
    assert!(a.delta_payout_units[0] + a.delta_payout_units[1] < 0.0);
    near(a.delta_payout_units.iter().sum(), 0.0);
    // E[ICM(terminal)] differs from ICM(E[terminal chips]) == initial ICM here.
    assert!((a.delta_payout_units[0] + b.delta_payout_units[0]) * 0.5 < 0.0);
    near(a.final_equities[1], 20.0);
}

#[test]
fn simultaneous_eliminations_require_explicit_order_and_ties_split_occupied_prizes() {
    let mut input = TournamentTerminalInput {
        starting_field: icm(&[100; 6], &[60.0, 40.0, 30.0, 20.0, 10.0, 0.0]),
        final_stacks: vec![300, 0, 0, 100, 100, 100],
        table_players: vec![0, 1, 2],
        eliminated_groups_worst_first: vec![vec![1, 2]],
        big_blind: 10,
    };
    let tied = tournament_terminal_values(&input).unwrap();
    near(tied.final_equities[1], 5.0);
    near(tied.final_equities[2], 5.0);
    near(tied.final_equities.iter().sum(), 160.0);
    input.eliminated_groups_worst_first = vec![vec![1], vec![2]];
    let ordered = tournament_terminal_values(&input).unwrap();
    near(ordered.final_equities[1], 0.0);
    near(ordered.final_equities[2], 10.0);
    input.eliminated_groups_worst_first.clear();
    assert!(tournament_terminal_values(&input).is_err());
    input.eliminated_groups_worst_first = vec![vec![1, 1, 2]];
    assert!(tournament_terminal_values(&input).is_err());
    input.eliminated_groups_worst_first = vec![vec![0, 1, 2]];
    assert!(tournament_terminal_values(&input).is_err());
}

#[test]
fn field_and_table_identity_fail_closed() {
    let mut input = terminal(vec![110, 90, 100], vec![]);
    input.starting_field.complete_field = false;
    assert!(tournament_terminal_values(&input).is_err());
    input.starting_field.complete_field = true;
    input.table_players = vec![0, 0];
    assert!(tournament_terminal_values(&input).is_err());
    input.table_players = vec![0, 3];
    assert!(tournament_terminal_values(&input).is_err());
    input.table_players = vec![0, 1];
    input.final_stacks = vec![100, 90, 110];
    assert!(tournament_terminal_values(&input).is_err());
    input.final_stacks = vec![110, 80, 100];
    assert!(tournament_terminal_values(&input).is_err());
}

#[test]
fn malformed_values_and_unbounded_field_requests_are_rejected() {
    for input in [
        icm(&[], &[]),
        icm(&[0, 100], &[100.0, 0.0]),
        icm(&[100, 100], &[100.0]),
        icm(&[100, 100], &[10.0, 20.0]),
        icm(&[100, 100], &[f64::NAN, 0.0]),
        icm(&[100, 100], &[f64::INFINITY, 0.0]),
        icm(&[100, 100], &[0.0, 0.0]),
        icm(&[u64::MAX, 1], &[100.0, 0.0]),
        icm(&[MAX_JSON_CHIPS, 1], &[100.0, 0.0]),
        icm(&[100; 21], &[1.0; 21]),
    ] {
        assert!(exact_icm(&input).is_err());
    }
}

#[test]
fn sole_survivor_and_extreme_valid_chips_are_well_defined() {
    let single = exact_icm(&icm(&[100], &[80.0])).unwrap();
    near(single.equities[0], 80.0);
    let result = exact_icm(&icm(&[MAX_JSON_CHIPS - 1, 1], &[100.0, 20.0])).unwrap();
    near(result.equities.iter().sum(), 120.0);
    let mut input = terminal(vec![300, 0, 0], vec![vec![2], vec![1]]);
    input.table_players = vec![0, 1, 2];
    let result = tournament_terminal_values(&input).unwrap();
    assert_eq!(result.final_equities, vec![50.0, 30.0, 20.0]);
}
