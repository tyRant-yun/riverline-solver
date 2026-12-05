//! Schema 8: upstream discrete menus on every remaining street, with no implicit checkdown.
//! This is a declared HU game, not a safe-subgame or full-poker equilibrium claim.
use crate::*;

pub const TARGET_MODEL: &str = "hu-general-postflop/8";
pub const VALUE_MODEL: &str = "exact-postflop-runouts-all-street-menus/8";
pub const COMPRESSED_TARGET_MODEL: &str = "hu-compressed-postflop/9";
pub const COMPRESSED_VALUE_MODEL: &str = "exact-postflop-runouts-all-street-menus-u16/9";
pub const MAX_ACTIONS: usize = 16;
const MAX_SKELETON: u64 = 65_536;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StreetMenu {
    pub bet: String,
    pub raise: String,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StreetMenus {
    pub flop: [StreetMenu; 2],
    pub turn: [StreetMenu; 2],
    pub river: [StreetMenu; 2],
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GeneralPostflopInput {
    pub schema_version: u32,
    pub case_id: String,
    pub board: Vec<String>,
    pub pot: i32,
    pub stack: i32,
    pub ranges: [BTreeMap<String, f32>; 2],
    pub street_menus: StreetMenus,
    pub limits: Limits,
    #[serde(default)]
    pub locks: Vec<StrategyLock>,
}

fn menu(m: &StreetMenu) -> Result<BetSizeOptions, String> {
    for text in [&m.bet, &m.raise] {
        if text.len() > 160
            || !text.is_ascii()
            || (!text.trim().is_empty() && text.split(',').count() > 6)
        {
            return Err("unsupported-input: menu length or more than 6 sizes".into());
        }
    }
    let options = BetSizeOptions::try_from((m.bet.as_str(), m.raise.as_str()))?;
    for size in options.bet.iter().chain(&options.raise) {
        let valid = match *size {
            BetSize::PotRelative(r) => r.is_finite() && r > 0.0 && r <= 100.0,
            BetSize::PrevBetRelative(r) => r.is_finite() && r > 1.0 && r <= 1000.0,
            BetSize::Additive(a, cap) => (1..=1_000_000).contains(&a) && (0..=100).contains(&cap),
            BetSize::Geometric(n, r) => {
                (0..=100).contains(&n) && r > 0.0 && (r.is_infinite() || r <= 100.0)
            }
            BetSize::AllIn => true,
        };
        if !valid {
            return Err("unsupported-input: nonpositive or unbounded menu size".into());
        }
    }
    Ok(options)
}

/// Bound the action skeleton BEFORE calling upstream's eager recursive constructor.
/// This deliberately conservative resource gate may reject expensive but valid menus.
/// It never alters a menu or drops private combinations to make it fit.
fn construction_bound(
    input: &GeneralPostflopInput,
    menus: &[[BetSizeOptions; 2]; 3],
) -> Result<(), String> {
    let mut bound = 1u64;
    let mut max_depth = 0u64;
    for street in menus.iter().skip(input.board.len() - 3) {
        let bets: Vec<_> = street.iter().flat_map(|m| &m.bet).collect();
        let raises: Vec<_> = street.iter().flat_map(|m| &m.raise).collect();
        if bets.is_empty() {
            max_depth += 2;
            bound = bound.saturating_mul(3);
            continue;
        }
        let first = bets
            .iter()
            .map(|s| match s {
                BetSize::PotRelative(r) => (input.pot as f64 * r).round().max(1.0),
                BetSize::Additive(a, _) => *a as f64,
                BetSize::AllIn => input.stack as f64,
                _ => 1.0,
            })
            .fold(input.stack as f64, f64::min)
            .min(input.stack as f64);
        let mut raises_bound = 0u64;
        if !bets.iter().all(|s| matches!(s, BetSize::AllIn)) {
            for s in raises {
                let n = match s {
                    BetSize::AllIn => 1,
                    BetSize::Additive(_, cap) if *cap > 0 => *cap as u64,
                    BetSize::Additive(a, _) => {
                        (input.stack as f64 / first.max(*a as f64)).ceil() as u64
                    }
                    BetSize::Geometric(n, r) if r.is_infinite() => (*n).max(3) as u64 + 1,
                    BetSize::PrevBetRelative(r) | BetSize::PotRelative(r) => {
                        let factor = if matches!(s, BetSize::PrevBetRelative(_)) {
                            (r + 1.0) / 2.0
                        } else {
                            1.0 + r
                        };
                        // Round-to-nearest can slow growth below this threshold; full raises
                        // still increase by at least the initial non-all-in bet.
                        let threshold = if matches!(s, BetSize::PrevBetRelative(_)) {
                            1.0 / (r - 1.0)
                        } else {
                            0.5 / r
                        };
                        (threshold / first).ceil() as u64
                            + ((input.stack as f64 / first).max(1.0).ln() / factor.ln()).ceil()
                                as u64
                            + 1
                    }
                    _ => (input.stack as f64 / first).ceil() as u64,
                };
                raises_bound = raises_bound.max(n);
            }
        }
        max_depth += raises_bound + 3;
        // The transport admits 16 typed steps including future public deals.
        if max_depth > 16 - (5 - input.board.len()) as u64 {
            return Err("budget-exceeded: conservative action-depth bound".into());
        }
        let branches = street
            .iter()
            .map(|m| m.raise.len() as u64)
            .max()
            .unwrap_or(0);
        let mut facing = 3u64;
        for _ in 0..raises_bound {
            facing = 3 + branches.saturating_mul(facing);
        }
        bound = bound.saturating_mul(3 + (bets.len() as u64).saturating_mul(facing));
        if bound > MAX_SKELETON {
            return Err("budget-exceeded: conservative action skeleton".into());
        }
    }
    Ok(())
}

fn skeleton(tree: &mut ActionTree, input: &GeneralPostflopInput) -> Result<(), String> {
    let mut pending = vec![vec![]];
    let mut count = 0;
    while let Some(path) = pending.pop() {
        count += 1;
        if count > MAX_SKELETON {
            return Err("budget-exceeded: action skeleton".into());
        }
        tree.apply_history(&path)?;
        if tree.is_terminal_node() {
            continue;
        }
        let actions = tree.available_actions().to_vec(); // upstream skips the single abstract chance edge
        if actions.len() > MAX_ACTIONS || path.len() > 16 - (5 - input.board.len()) {
            return Err("unsupported-input: more than 16 actions or excessive path depth".into());
        }
        for action in actions {
            let mut next = path.clone();
            next.push(action);
            pending.push(next);
        }
    }
    tree.back_to_root();
    // Bound upstream public-node metadata before constructing the card-expanded game.
    // CFR storage is checked separately using the engine's real memory estimate.
    // ActionTree exposes no public node-count API. Each visited abstract path
    // can expand over at most 52^(remaining streets) public runouts. Counting
    // all paths at that maximum is conservative and does not inspect or patch
    // the upstream private tree representation.
    let expanded = count.saturating_mul(52u64.pow((5 - input.board.len()) as u32));
    if expanded.saturating_mul(256) > input.limits.max_memory_bytes {
        return Err("budget-exceeded: conservative public skeleton bytes".into());
    }
    Ok(())
}

pub fn build_general_postflop(input: &GeneralPostflopInput) -> Result<PostFlopGame, String> {
    build_general_storage(input, false)
}

pub fn build_compressed_postflop(input: &GeneralPostflopInput) -> Result<PostFlopGame, String> {
    build_general_storage(input, true)
}

fn build_general_storage(
    input: &GeneralPostflopInput,
    compressed: bool,
) -> Result<PostFlopGame, String> {
    let version = if compressed { 9 } else { 8 };
    let maximum_bytes = if compressed {
        4 * 1024 * 1024 * 1024
    } else {
        2 * 1024 * 1024 * 1024
    };
    if input.schema_version != version
        || !(3..=5).contains(&input.board.len())
        || input.case_id.is_empty()
        || input.case_id.len() > 200
        || !input.locks.is_empty()
        || input.pot <= 0
        || input.pot > 1_000_000
        || input.stack <= 0
        || input.stack > 1_000_000
        || input.limits.max_memory_bytes == 0
        || input.limits.max_memory_bytes > maximum_bytes
        || input.limits.max_seconds == 0
        || input.limits.max_seconds > 600
    {
        return Err(format!(
            "unsupported-input: general postflop/{version} model or budget"
        ));
    }
    let parse = |m: &[StreetMenu; 2]| -> Result<[BetSizeOptions; 2], String> {
        Ok([menu(&m[0])?, menu(&m[1])?])
    };
    let menus = [
        parse(&input.street_menus.flop)?,
        parse(&input.street_menus.turn)?,
        parse(&input.street_menus.river)?,
    ];
    construction_bound(input, &menus)?;
    let mut tree = ActionTree::new(TreeConfig {
        initial_state: match input.board.len() {
            3 => BoardState::Flop,
            4 => BoardState::Turn,
            _ => BoardState::River,
        },
        starting_pot: input.pot,
        effective_stack: input.stack,
        flop_bet_sizes: menus[0].clone(),
        turn_bet_sizes: menus[1].clone(),
        river_bet_sizes: menus[2].clone(),
        add_allin_threshold: 0.0,
        force_allin_threshold: 0.0,
        merging_threshold: 0.0,
        ..Default::default()
    })?;
    skeleton(&mut tree, input)?;
    let game = build_with_tree_limit(
        &RiverInput {
            schema_version: 1,
            case_id: input.case_id.clone(),
            board: input.board.clone(),
            pot: input.pot,
            stack: input.stack,
            ranges: input.ranges.clone(),
            sizes: Default::default(),
            limits: input.limits.clone(),
            locks: vec![],
        },
        tree,
        maximum_bytes,
    )?;
    let (uncompressed, compressed_bytes) = game.memory_usage();
    let selected = if compressed {
        compressed_bytes
    } else {
        uncompressed
    };
    if selected > input.limits.max_memory_bytes {
        return Err(format!(
            "budget-exceeded: actual engine allocation: uncompressed={uncompressed} bytes, compressed-estimate={compressed_bytes} bytes, compression-enabled={compressed}, budget={} bytes",
            input.limits.max_memory_bytes
        ));
    }
    Ok(game)
}

pub fn run_general_postflop(
    input: GeneralPostflopInput,
    cancelled: impl Fn() -> bool,
    progress: impl FnMut(u32, f32),
) -> Result<(PostFlopGame, Report<GeneralPostflopInput>), String> {
    run_general_storage(input, false, cancelled, progress)
}

pub fn run_compressed_postflop(
    input: GeneralPostflopInput,
    cancelled: impl Fn() -> bool,
    progress: impl FnMut(u32, f32),
) -> Result<(PostFlopGame, Report<GeneralPostflopInput>), String> {
    run_general_storage(input, true, cancelled, progress)
}

fn run_general_storage(
    input: GeneralPostflopInput,
    compressed: bool,
    cancelled: impl Fn() -> bool,
    progress: impl FnMut(u32, f32),
) -> Result<(PostFlopGame, Report<GeneralPostflopInput>), String> {
    let start = Instant::now();
    let game = build_general_storage(&input, compressed)?;
    let limits = input.limits.clone();
    let (game, mut report) = run_prepared_storage(
        input,
        game,
        limits,
        &[],
        (start, compressed),
        cancelled,
        progress,
    )?;
    report.value_model = Some(
        if compressed {
            COMPRESSED_VALUE_MODEL
        } else {
            VALUE_MODEL
        }
        .into(),
    );
    report.target_model = Some(
        if compressed {
            COMPRESSED_TARGET_MODEL
        } else {
            TARGET_MODEL
        }
        .into(),
    );
    Ok((game, report))
}
