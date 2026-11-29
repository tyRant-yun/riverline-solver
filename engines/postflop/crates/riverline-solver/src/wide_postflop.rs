//! Version 7: exact current-street additions, complete ranges and bounded continuations.
//! All card evaluation, tree expansion and DCFR remain in the pinned upstream engine.
use crate::explicit::RiverAction;
use crate::*;

pub const TARGET_MODEL: &str = "hu-wide-postflop/7";
pub const VALUE_MODEL: &str = "exact-postflop-runouts-current-street-tree";
pub const MAX_ACTIONS: usize = 16;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WidePostflopInput {
    pub schema_version: u32,
    pub case_id: String,
    pub board: Vec<String>,
    pub pot: i32,
    pub stack: i32,
    pub ranges: [BTreeMap<String, f32>; 2],
    /// Topologically ordered current-street attack additions; amounts are total
    /// current-street investment in exact integer centibb, never increments.
    pub tree_lines: Vec<Vec<RiverAction>>,
    /// Only a continuation from a flop root. A turn root requires [0, 0].
    pub turn_bets: [i32; 2],
    pub river_bets: [i32; 2],
    pub limits: Limits,
    #[serde(default)]
    pub locks: Vec<StrategyLock>,
}

fn options(amount: i32, stack: i32) -> BetSizeOptions {
    BetSizeOptions {
        bet: if amount == 0 {
            vec![]
        } else if amount == stack {
            vec![BetSize::AllIn]
        } else {
            vec![BetSize::Additive(amount, 0)]
        },
        raise: vec![],
    }
}

/// Inspect the small action skeleton, never the expanded public-card tree.
/// Besides bounding current-street decisions, check every matched continuation
/// against remaining chips before upstream can silently clamp a fixed bet.
fn validate_skeleton(tree: &mut ActionTree, input: &WidePostflopInput) -> Result<(), String> {
    let mut pending = vec![vec![]];
    let mut visited = 0;
    while let Some(path) = pending.pop() {
        visited += 1;
        if visited > 4096 {
            return Err("unsupported-input: current-street skeleton >4096 nodes".into());
        }
        tree.apply_history(&path)?;
        if tree.is_terminal_node() {
            continue;
        }
        if tree.is_chance_node() {
            let invested = tree.total_bet_amount();
            let remaining = input.stack - invested[0].max(invested[1]);
            let turns = if input.board.len() == 3 {
                [0, input.turn_bets[0], input.turn_bets[1]]
            } else {
                [0, 0, 0]
            };
            for turn in turns {
                if turn > remaining
                    || (turn < remaining && input.river_bets.iter().any(|&r| r > remaining - turn))
                {
                    return Err("unsupported-input: implicit continuation size clamping".into());
                }
            }
            continue;
        }
        let actions = tree.available_actions().to_vec();
        if actions.len() > MAX_ACTIONS {
            return Err("unsupported-input: decision has more than 16 actions".into());
        }
        if path.len() > 16 {
            return Err("unsupported-input: current-street decision path too deep".into());
        }
        for action in actions {
            let mut next = path.clone();
            next.push(action);
            pending.push(next);
        }
    }
    tree.back_to_root();
    Ok(())
}

pub fn build_wide_postflop(input: &WidePostflopInput) -> Result<PostFlopGame, String> {
    if input.schema_version != 7
        || ![3, 4].contains(&input.board.len())
        || input.case_id.is_empty()
        || input.case_id.len() > 200
        || input.pot <= 0
        || input.pot > 1_000_000
        || input.stack <= 0
        || input.stack > 1_000_000
        || input.tree_lines.len() > 128
        || input.locks.len() > 128
        || input.locks.iter().any(|lock| lock.path.len() > 16)
        || input.limits.max_memory_bytes > 2 * 1024 * 1024 * 1024
        || input.limits.max_seconds > 600
        || input.ranges.iter().any(|range| {
            range.len() > 1326
                || range.values().filter(|&&w| w > 0.0).count()
                    > if input.board.len() == 3 { 1176 } else { 1128 }
        })
        || (input.board.len() == 4 && input.turn_bets != [0, 0])
        || input
            .turn_bets
            .iter()
            .chain(input.river_bets.iter())
            .any(|&amount| amount < 0 || amount > input.stack)
    {
        return Err("unsupported-input: invalid wide postflop/7 model or budget".into());
    }
    let mut tree = ActionTree::new(TreeConfig {
        initial_state: if input.board.len() == 3 {
            BoardState::Flop
        } else {
            BoardState::Turn
        },
        starting_pot: input.pot,
        effective_stack: input.stack,
        // The current street starts with only the check/fold/call skeleton.
        turn_bet_sizes: if input.board.len() == 3 {
            input.turn_bets.map(|amount| options(amount, input.stack))
        } else {
            Default::default()
        },
        river_bet_sizes: input.river_bets.map(|amount| options(amount, input.stack)),
        add_allin_threshold: 0.0,
        force_allin_threshold: 0.0,
        merging_threshold: 0.0,
        ..Default::default()
    })?;
    for line in &input.tree_lines {
        if line.is_empty()
            || line.len() > 16
            || line.iter().any(|action| match action {
                RiverAction::Bet { amount } | RiverAction::Raise { amount } => {
                    *amount <= 0 || *amount >= input.stack
                }
                RiverAction::AllIn { amount } => *amount != input.stack,
                _ => false,
            })
        {
            return Err("unsupported-input: invalid line length, amount or implicit all-in".into());
        }
        let native: Vec<Action> = line.iter().map(RiverAction::native).collect();
        tree.back_to_root();
        // ActionTree::add_line skips chance nodes. Explicitly disallow that:
        // every added attack must belong to the initial street only.
        for &action in &native[..native.len() - 1] {
            if tree.is_terminal_node() || tree.is_chance_node() {
                return Err("unsupported-input: tree line leaves the current street".into());
            }
            tree.play(action)
                .map_err(|e| format!("unsupported-input: {e}"))?;
        }
        if tree.is_terminal_node() || tree.is_chance_node() {
            return Err("unsupported-input: tree line leaves the current street".into());
        }
        tree.add_line(&native)
            .map_err(|e| format!("unsupported-input: {e}"))?;
        tree.apply_history(&native)
            .map_err(|e| format!("unsupported-input: exact action changed: {e}"))?;
    }
    validate_skeleton(&mut tree, input)?;
    build_with_tree(
        &RiverInput {
            schema_version: 1,
            case_id: input.case_id.clone(),
            board: input.board.clone(),
            pot: input.pot,
            stack: input.stack,
            ranges: input.ranges.clone(),
            sizes: Default::default(),
            limits: input.limits.clone(),
            locks: input.locks.clone(),
        },
        tree,
    )
}

pub fn run_wide_postflop(
    input: WidePostflopInput,
    cancelled: impl Fn() -> bool,
    progress: impl FnMut(u32, f32),
) -> Result<(PostFlopGame, Report<WidePostflopInput>), String> {
    let start = Instant::now();
    let game = build_wide_postflop(&input)?;
    let limits = input.limits.clone();
    let locks = input.locks.clone();
    let (game, mut report) = run_prepared(input, game, limits, &locks, start, cancelled, progress)?;
    if !locks.is_empty() {
        report.quality_scope = "fixed-constraints-half-constrained-nashconv".into();
    }
    report.value_model = Some(VALUE_MODEL.into());
    report.target_model = Some(TARGET_MODEL.into());
    Ok((game, report))
}
