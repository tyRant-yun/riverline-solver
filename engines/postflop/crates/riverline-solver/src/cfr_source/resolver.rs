//! Source-bound reconstruction of the observed check/shove continuation family.
use super::*;
use riverline_solver::explicit::RiverAction;
use riverline_solver::turn::query_turn;
use riverline_solver::wide_postflop::{run_wide_postflop, WidePostflopInput};
use riverline_solver::Limits;
use std::{collections::BTreeMap, fs, io::Write, path::Path};

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(crate) struct Request {
    expected_sha256: String,
    path: Option<Vec<usize>>,
    offset: Option<u32>,
    zero_rake_assumed: bool,
    template_for_all_public_cards: bool,
    limits: Limits,
}

fn unique_child(source: &Source, id: usize) -> Result<usize, String> {
    let n = source.node(id);
    if n.kind != 2 || n.children != 1 {
        return Err("unsupported continuation: expected one saved deal template".into());
    }
    source
        .children(id)
        .next()
        .ok_or("missing deal template".into())
}

fn street_menu(source: &Source, start: usize, paid: usize) -> Result<([bool; 2], usize), String> {
    let mut current = start;
    let mut can_jam = [false; 2];
    for (player, flag) in can_jam.iter_mut().enumerate() {
        let n = source.node(current);
        if n.kind != player || n.paid != [paid, paid, 0] || n.street < 4 {
            return Err(
                "unsupported continuation: expected matched turn/river street entry".into(),
            );
        }
        let mut checked = None;
        for child in source.children(current) {
            let c = source.node(child);
            match edge(n, c, source.bb, source.bb, source.stack)?.0 {
                "check" => {
                    if checked.replace(child).is_some() {
                        return Err("unsupported continuation: repeated check".into());
                    }
                }
                "raise" => {
                    if *flag || c.paid[player] != source.stack || c.children != 2 {
                        return Err(
                            "unsupported continuation: expected one shove and two responses".into(),
                        );
                    }
                    let mut responses = Vec::new();
                    for reply in source.children(child) {
                        let r = source.node(reply);
                        if r.kind != 3 {
                            return Err(
                                "unsupported continuation: shove response must terminate".into()
                            );
                        }
                        responses.push(edge(c, r, source.bb, source.bb, source.stack)?.0);
                    }
                    responses.sort_unstable();
                    if responses != ["call", "fold"] {
                        return Err("unsupported continuation: expected call and fold".into());
                    }
                    *flag = true;
                }
                _ => return Err("unsupported continuation: expected check or shove".into()),
            }
        }
        current = checked.ok_or("unsupported continuation: check missing")?;
    }
    Ok((can_jam, current))
}

pub(super) fn check_payoffs(source: &Source) -> Result<(), String> {
    // Fees may be saved on a different public branch while omitted future
    // templates have no terminal extension. Inspect the whole indexed source.
    for index in 0..source.index.len() {
        let terminal = source.node(index);
        if terminal.kind == 3 && terminal.extra {
            let expected = [
                terminal.paid[1] as f32,
                terminal.paid[0] as f32,
                terminal.paid[0] as f32,
            ];
            for (i, value) in expected.iter().enumerate() {
                if float_at(&source.bytes, terminal.at + HEADER + i * 4) != *value {
                    return Err(
                        "unsupported continuation: terminal payoff has unidentified fee adjustment"
                            .into(),
                    );
                }
            }
        }
    }
    Ok(())
}

fn prepare(source: &Source, request: &Request) -> Result<(WidePostflopInput, Value), String> {
    if !request.zero_rake_assumed || !request.template_for_all_public_cards {
        return Err(
            "continuation requires explicit zero-rake and saved-menu-for-all-cards assumptions"
                .into(),
        );
    }
    let route = source.route(&Query {
        path: request.path.clone(),
        offset: request.offset,
        hand: None,
        range_player: None,
        range_start: None,
        child_start: 0,
    })?;
    let id = route.last().unwrap().0;
    let n = source.node(id);
    check_payoffs(source)?;
    let paid = n.paid[0];
    if n.paid != [paid, paid, 0] || paid >= source.stack {
        return Err("unsupported continuation: unmatched or exhausted root".into());
    }
    let (turn, river, turn_lines) = match (n.street, n.kind) {
        (3, 2) if n.cached() => {
            let (turn, deal) = street_menu(source, unique_child(source, id)?, paid)?;
            let (river, end) = street_menu(source, unique_child(source, deal)?, paid)?;
            if source.node(end).kind != 3 {
                return Err("river check/check must terminate".into());
            }
            (turn, river, false)
        }
        (4, 0) => {
            let (turn, deal) = street_menu(source, id, paid)?;
            let (river, end) = street_menu(source, unique_child(source, deal)?, paid)?;
            if source.node(end).kind != 3 {
                return Err("river check/check must terminate".into());
            }
            (turn, river, true)
        }
        _ => {
            return Err(
                "unsupported continuation: select a flop cutoff cache or turn OOP entry".into(),
            )
        }
    };
    let centibb = |chips: usize| -> Result<i32, String> {
        if chips * 100 % source.bb != 0 {
            return Err("fractional centibb conversion".into());
        }
        i32::try_from(chips * 100 / source.bb).map_err(|e| e.to_string())
    };
    let remaining = centibb(source.stack - paid)?;
    let mut ranges = [BTreeMap::new(), BTreeMap::new()];
    for (player, range) in ranges.iter_mut().enumerate() {
        for hi in 1..52 {
            for lo in 0..hi {
                let name = format!(
                    "{}{}{}{}",
                    RANKS[hi / 4] as char,
                    SUITS[hi % 4] as char,
                    RANKS[lo / 4] as char,
                    SUITS[lo % 4] as char
                );
                let reach = source.reach(&route, &Hand::parse(&name)?, player);
                let weight = match reach["status"].as_str() {
                    Some(
                        "candidate-player-reach"
                        | "zero-player-reach-under-hypotheses"
                        | "blocked-private-hand",
                    ) => reach["point"].as_f64().ok_or("missing range weight")?,
                    _ => {
                        return Err(format!(
                            "unavailable source range for {name}: {}",
                            reach["status"]
                        ))
                    }
                };
                let f = weight as f32;
                if !f.is_finite() || (weight > 0. && f == 0.) {
                    return Err("range conversion loses positive weight".into());
                }
                range.insert(name, f);
            }
        }
    }
    let mut tree_lines = Vec::new();
    if turn_lines {
        if turn[0] {
            tree_lines.push(vec![RiverAction::AllIn { amount: remaining }]);
        }
        if turn[1] {
            tree_lines.push(vec![
                RiverAction::Check,
                RiverAction::AllIn { amount: remaining },
            ]);
        }
    }
    let input = WidePostflopInput {
        schema_version: 7,
        case_id: format!("cfr-derived-{}-{}", &source.sha[..12], n.at),
        board: n
            .public()
            .iter()
            .map(|c| {
                let card = 51 - *c as usize;
                format!("{}{}", RANKS[card / 4] as char, SUITS[card % 4] as char)
            })
            .collect(),
        pot: centibb(2 * paid)?,
        stack: remaining,
        ranges,
        tree_lines,
        turn_bets: if turn_lines {
            [0, 0]
        } else {
            turn.map(|v| if v { remaining } else { 0 })
        },
        river_bets: river.map(|v| if v { remaining } else { 0 }),
        limits: request.limits.clone(),
        locks: Vec::new(),
    };
    let provenance = json!({
        "schema":"riverline-cfr-continuation/1","sourceSha256":source.sha,
        "sourceOffset":n.at,"sourcePath":route.iter().skip(1).map(|p|p.1).collect::<Vec<_>>(),
        "zeroRakeAssumed":true,"templateForAllPublicCards":true,"sourcePolicyRecovered":false,
        "sourceFrequencyCertified":false,"cacheValuesUsed":false,"preflopOrderCertified":false,
        "rangeInterpretation":"u16/65535, final action residual, current UPI169 mapping",
        "centibbPerSourceChipNumerator":100,"centibbPerSourceChipDenominator":source.bb,
        "globalSourceChipValueOrigin":"node winnings * sourceBB / 100 minus matched source contribution",
        "matchedSourceContribution":paid
    });
    Ok((input, provenance))
}

fn write_json(path: &Path, value: &Value) -> Result<(), String> {
    let mut file = File::create(path).map_err(|e| e.to_string())?;
    serde_json::to_writer(&mut file, value).map_err(|e| e.to_string())?;
    file.write_all(b"\n")
        .and_then(|_| file.sync_all())
        .map_err(|e| e.to_string())
}

fn compute(source: Source, request: Request, output: &Path) -> Result<Value, String> {
    let (input, mut provenance) = prepare(&source, &request)?;
    drop(source);
    let bytes = serde_json::to_vec(&input).map_err(|e| e.to_string())?;
    let input_hash = format!("{:x}", Sha256::digest(&bytes));
    provenance["inputSha256"] = json!(input_hash);
    // The directory is newly reserved by run(), so input and provenance cannot
    // replace an existing solution. STATUS.json remains incomplete until all
    // files have been synced and the native snapshot is published.
    let mut model = File::create(output.join("input.json")).map_err(|e| e.to_string())?;
    model
        .write_all(&bytes)
        .and_then(|_| model.sync_all())
        .map_err(|e| e.to_string())?;
    write_json(&output.join("source.json"), &provenance)?;
    let (mut game, report) = run_wide_postflop(
        input,
        || false,
        |i, ev| {
            eprintln!("{}", json!({"iterations":i,"exploitabilityCentibb":ev}));
        },
    )?;
    let root = query_turn(&mut game, &[])?;
    let qualified = report.stop_reason == "quality-target";
    let mut value = serde_json::to_value(report).map_err(|e| e.to_string())?;
    value["root"] = serde_json::to_value(root).map_err(|e| e.to_string())?;
    value["source"] = provenance;
    write_json(&output.join("report.json"), &value)?;
    if !qualified {
        return Err("quality-insufficient: iteration limit reached".into());
    }
    let native = output.join("solution.bin");
    postflop_solver::save_data_to_file(
        &game,
        &format!("riverline-wide-postflop/7:{input_hash}"),
        &native,
        None,
    )?;
    File::options()
        .write(true)
        .open(&native)
        .and_then(|f| f.sync_all())
        .map_err(|e| e.to_string())?;
    let mut file = File::open(&native).map_err(|e| e.to_string())?;
    let mut hash = Sha256::new();
    let mut buffer = [0u8; 65536];
    loop {
        let len = file.read(&mut buffer).map_err(|e| e.to_string())?;
        if len == 0 {
            break;
        }
        hash.update(&buffer[..len]);
    }
    Ok(
        json!({"status":"complete","inputSha256":input_hash,"nativeSha256":format!("{:x}",hash.finalize()),
              "source":value["source"],"halfNashConvCentibb":value["exploitability"]}),
    )
}

pub(crate) fn run(path: &str, request: Request, output: &Path) -> Result<(), String> {
    let source = load(path, Some(&request.expected_sha256))?;
    fs::create_dir(output).map_err(|e| e.to_string())?;
    write_json(&output.join("STATUS.json"), &json!({"status":"incomplete"}))?;
    match compute(source, request, output) {
        Ok(status) => {
            write_json(&output.join("STATUS.json"), &status)?;
            println!("{status}");
            Ok(())
        }
        Err(error) => {
            write_json(
                &output.join("STATUS.json"),
                &json!({"status":"failed","error":error}),
            )?;
            Err(error)
        }
    }
}
