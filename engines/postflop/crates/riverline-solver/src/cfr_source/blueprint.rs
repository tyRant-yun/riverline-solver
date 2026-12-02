//! Portable preflop candidate policy and independent range factors; never action EV.
use super::*;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Write,
    path::Path,
};

pub(super) const CONTRACT: &str = "riverline-hu-blueprint/1";
pub(super) const SCHEMA_SHA: &str =
    "fe41b81d8b10b354956d98a32096ff63b8044b5f85899143700c573ba732ca3d";
pub(super) const MAX_BLUEPRINT: usize = 16 * 1024 * 1024;

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(crate) struct ExportRequest {
    pub expected_sha256: String,
    pub schema_sha256: String,
    pub id: String,
    pub label: String,
    pub source_kind: String,
    pub zero_rake_assumed: bool,
}

pub(super) fn sha(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn valid_sha(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}
fn rules() -> Value {
    json!({"originPlayers":2,"effectiveStack":10000,"smallBlind":50,"bigBlind":100,
    "ante":0,"rake":"zero-assumed","amountUnit":"centibb","raiseSemantics":"raise-to-current-street"})
}
fn actor(player: usize) -> &'static str {
    if player == 0 {
        "BB"
    } else {
        "SB"
    }
}
fn player(label: &Value) -> Result<usize, String> {
    match label.as_str() {
        Some("BB") => Ok(0),
        Some("SB") => Ok(1),
        _ => Err("unsupported-mapping: actor".into()),
    }
}
fn number(value: &Value) -> Result<f64, String> {
    value
        .as_f64()
        .filter(|v| v.is_finite())
        .ok_or_else(|| "nonfinite or nonnumeric field".into())
}
fn integer(value: &Value) -> Result<u64, String> {
    value
        .as_u64()
        .ok_or_else(|| "expected nonnegative integer".into())
}
fn exact_keys(value: &Value, keys: &[&str]) -> Result<(), String> {
    let map = value.as_object().ok_or("expected object")?;
    if map.len() != keys.len() || keys.iter().any(|key| !map.contains_key(*key)) {
        return Err("unexpected/missing object fields".into());
    }
    Ok(())
}
pub(super) fn combos() -> Vec<String> {
    (1..52)
        .flat_map(|hi| {
            (0..hi).map(move |lo| {
                format!(
                    "{}{}{}{}",
                    RANKS[hi / 4] as char,
                    SUITS[hi % 4] as char,
                    RANKS[lo / 4] as char,
                    SUITS[lo % 4] as char
                )
            })
        })
        .collect()
}
fn centibb(source: &Source, amount: usize) -> Result<u64, String> {
    if amount * 100 % source.bb != 0 {
        return Err("unsupported-mapping: fractional centibb".into());
    }
    Ok((amount * 100 / source.bb) as u64)
}
fn action(source: &Source, parent: Node, child: Node) -> Result<Value, String> {
    let raw_kind = edge(parent, child, 0, source.bb, source.stack)?.0;
    let kind = if raw_kind == "limp" { "call" } else { raw_kind };
    if !matches!(kind, "fold" | "check" | "call" | "raise") {
        return Err("unsupported-menu".into());
    }
    Ok(if kind == "raise" {
        json!({"kind":kind,"raiseTo":centibb(source,child.paid[parent.kind])?})
    } else {
        json!({"kind":kind})
    })
}
pub(super) fn tree_hash(value: &Value) -> Result<String, String> {
    let mut nodes = value["nodes"]
        .as_array()
        .ok_or("nodes missing")?
        .iter()
        .collect::<Vec<_>>();
    nodes.sort_by_key(|n| n["sourceOffset"].as_u64());
    let shape=nodes.iter().map(|n|json!({"sourceOffset":n["sourceOffset"],"path":n["path"],"actor":n["actor"],"actions":n["actions"]})).collect::<Vec<_>>();
    // serde_json's default Map is a BTreeMap; all object keys recursively sort.
    Ok(sha(&serde_json::to_vec(
        &json!({"contract":CONTRACT,"rules":value["rules"],"nodes":shape}),
    )
    .map_err(|e| e.to_string())?))
}

pub(super) fn compile(source: &Source, request: &ExportRequest) -> Result<Value, String> {
    if request.schema_sha256 != SCHEMA_SHA || !request.zero_rake_assumed {
        return Err("schema hash / zero-rake assumption required".into());
    }
    if !valid_sha(&request.expected_sha256) || request.expected_sha256 != source.sha {
        return Err("source SHA-256 mismatch".into());
    }
    if source.stack != 100 * source.bb
        || source.node(0).paid != [source.bb, source.bb / 2, 0]
        || source.bb % 2 != 0
    {
        return Err(
            "unsupported-mapping: blueprint v1 requires exact HU100BB 50/100 blinds".into(),
        );
    }
    if source
        .index
        .iter()
        .any(|entry| Node::read(&source.bytes, entry.at as usize).paid[2] != 0)
    {
        return Err("fee-model-unsupported: nonzero third contribution".into());
    }
    resolver::check_payoffs(source).map_err(|e| format!("fee-model-unsupported: {e}"))?;
    let order = combos();
    let hands = order
        .iter()
        .map(|c| Hand::parse(c))
        .collect::<Result<Vec<_>, _>>()?;
    let classes = CLASSES.split_ascii_whitespace().collect::<Vec<_>>();
    let representatives = (0..169)
        .map(|class| {
            hands
                .iter()
                .find(|h| h.class == class)
                .ok_or("class not represented")
        })
        .collect::<Result<Vec<_>, _>>()?;
    let roots = (0..2)
        .map(|p| {
            (0..COMBOS)
                .map(|i| float_at(&source.bytes, ROOT + HEADER + 4 * (p * COMBOS + i)) as f64)
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    let mut nodes = Vec::new();
    for id in 0..source.index.len() {
        let n = source.node(id);
        if n.kind >= 2 || n.street != 0 {
            continue;
        }
        if n.children > 16 {
            return Err("unsupported-menu: more than 16 actions".into());
        }
        let route = source.route(&Query {
            path: None,
            offset: Some(n.at as u32),
            hand: None,
            range_player: None,
            range_start: None,
            child_start: 0,
        })?;
        let mut path = Vec::new();
        for pair in route.windows(2) {
            let parent = source.node(pair[0].0);
            if parent.kind == 4 {
                continue;
            }
            let mut event = action(source, parent, source.node(pair[1].0))?;
            event["actor"] = json!(actor(parent.kind));
            path.push(event);
        }
        let actions = source
            .children(id)
            .map(|c| action(source, n, source.node(c)))
            .collect::<Result<Vec<_>, _>>()?;
        let policies = representatives
            .iter()
            .map(|h| source.policy(n, h))
            .collect::<Vec<_>>();
        let policy = if policies.iter().any(Option::is_none) {
            json!({"status":"unavailable","reason":"missing-strategy"})
        } else if policies.iter().any(|p| !p.as_ref().unwrap().valid) {
            json!({"status":"unavailable","reason":"invalid-frequency"})
        } else {
            json!({"status":"candidate","rows":policies.iter().map(|p|p.as_ref().unwrap().codes.iter().map(|c|*c as f64/65535.).collect::<Vec<_>>()).collect::<Vec<_>>()})
        };
        nodes.push(json!({"sourceOffset":n.at,"path":path,"actor":actor(n.kind),"actions":actions,"policy":policy}));
    }
    let mut result = json!({"contract":CONTRACT,"id":request.id,
        "source":{"kind":request.source_kind,"label":request.label,"sha256":source.sha,
        "formatProfile":"fe7954d5-hu-micro/1","decoderRevision":"cfr-source-1bd0fcc-blueprint-v1",
        "encodingHypothesis":"u16-le-action-major-div65535-last-residual"},
        "rules":rules(),"treeHash":"","classOrder":classes,"comboOrder":order,"rootRanges":roots,"nodes":nodes});
    result["treeHash"] = json!(tree_hash(&result)?);
    validate(&result)?;
    Ok(result)
}

fn validate_action(value: &Value, with_actor: bool) -> Result<(), String> {
    let kind = value["kind"].as_str().ok_or("action kind missing")?;
    if !matches!(kind, "fold" | "check" | "call" | "raise") {
        return Err("unsupported-menu".into());
    }
    let mut keys = vec!["kind"];
    if with_actor {
        player(&value["actor"])?;
        keys.push("actor");
    }
    if kind == "raise" {
        keys.push("raiseTo");
        let amount = integer(&value["raiseTo"])?;
        if !(1..=10000).contains(&amount) {
            return Err("raiseTo out of bounds".into());
        }
    }
    exact_keys(value, &keys)
}

fn public_ledger(path: &[Value]) -> Result<([u64; 2], usize, bool), String> {
    let mut paid = [100_u64, 50];
    let mut next = 1;
    let mut increment = 100;
    let mut closed = false;
    for (i, a) in path.iter().enumerate() {
        validate_action(a, true)?;
        let p = player(&a["actor"])?;
        if closed || p != next {
            return Err("illegal public actor/closed preflop round".into());
        }
        let maximum = paid[0].max(paid[1]);
        match a["kind"].as_str() {
            Some("raise") => {
                let target = integer(&a["raiseTo"])?;
                if target <= maximum || (target < maximum + increment && target != 10000) {
                    return Err("illegal minimum raise-to".into());
                }
                let delta = target - maximum;
                if delta >= increment {
                    increment = delta;
                }
                paid[p] = target;
            }
            Some("call") => {
                if paid[p] >= maximum {
                    return Err("call with no deficit".into());
                }
                paid[p] = maximum;
                closed = i != 0;
            }
            Some("check") => {
                if paid[p] != maximum {
                    return Err("check facing wager".into());
                }
                closed = true;
            }
            Some("fold") => {
                if paid[p] == maximum {
                    return Err("fold without wager".into());
                }
                closed = true;
            }
            _ => return Err("unsupported menu".into()),
        }
        next = 1 - p;
    }
    Ok((paid, next, closed))
}

pub(super) fn validate(value: &Value) -> Result<(), String> {
    exact_keys(
        value,
        &[
            "contract",
            "id",
            "source",
            "rules",
            "treeHash",
            "classOrder",
            "comboOrder",
            "rootRanges",
            "nodes",
        ],
    )?;
    if value["contract"] != CONTRACT || value["rules"] != rules() {
        return Err("unsupported blueprint contract/rules".into());
    }
    let text = |v: &Value, max: usize| {
        v.as_str()
            .is_some_and(|s| !s.is_empty() && s.chars().count() <= max)
    };
    if !text(&value["id"], 120) {
        return Err("invalid id".into());
    }
    let src = &value["source"];
    exact_keys(
        src,
        &[
            "kind",
            "label",
            "sha256",
            "formatProfile",
            "decoderRevision",
            "encodingHypothesis",
        ],
    )?;
    if !matches!(
        src["kind"].as_str(),
        Some("cfr-candidate" | "synthetic-test")
    ) || !text(&src["label"], 200)
        || !text(&src["decoderRevision"], 100)
        || !src["sha256"].as_str().is_some_and(valid_sha)
        || src["formatProfile"] != "fe7954d5-hu-micro/1"
        || src["encodingHypothesis"] != "u16-le-action-major-div65535-last-residual"
    {
        return Err("invalid source identity".into());
    }
    let order = value["comboOrder"].as_array().ok_or("comboOrder missing")?;
    if order.len() != COMBOS {
        return Err("incomplete combo domain".into());
    }
    let mut seen = BTreeSet::new();
    let mut derived_classes = BTreeSet::new();
    for combo in order {
        let hand = Hand::parse(combo.as_str().ok_or("combo not text")?)?;
        if !seen.insert(hand.combo) {
            return Err("duplicate/reversed physical combo".into());
        }
        derived_classes.insert(hand.label);
    }
    let classes = value["classOrder"].as_array().ok_or("classOrder missing")?;
    let names = classes
        .iter()
        .map(|c| c.as_str().ok_or("class not text"))
        .collect::<Result<Vec<_>, _>>()?;
    if names.len() != 169
        || names.iter().copied().collect::<BTreeSet<_>>()
            != derived_classes.iter().map(String::as_str).collect()
    {
        return Err("invalid class domain".into());
    }
    let roots = value["rootRanges"].as_array().ok_or("rootRanges missing")?;
    if roots.len() != 2 {
        return Err("expected two independent roots".into());
    }
    for range in roots {
        let weights = range.as_array().ok_or("range missing")?;
        if weights.len() != COMBOS || weights.iter().any(|w| number(w).map_or(true, |v| v < 0.)) {
            return Err("invalid root range".into());
        }
    }
    let nodes = value["nodes"].as_array().ok_or("nodes missing")?;
    if nodes.is_empty() || nodes.len() > 5000 {
        return Err("node count out of bounds".into());
    }
    let mut offsets = BTreeSet::new();
    let mut paths = BTreeMap::new();
    for n in nodes {
        exact_keys(n, &["sourceOffset", "path", "actor", "actions", "policy"])?;
        let offset = integer(&n["sourceOffset"])?;
        if offset > 536870912 || !offsets.insert(offset) {
            return Err("duplicate/out-of-bound source offset".into());
        }
        player(&n["actor"])?;
        let path = n["path"].as_array().ok_or("path missing")?;
        if path.len() > 64 {
            return Err("path too long".into());
        }
        for a in path {
            validate_action(a, true)?;
        }
        let (_, next, closed) = public_ledger(path)?;
        if closed || player(&n["actor"])? != next {
            return Err("decision on closed round or wrong actor".into());
        }
        let key = serde_json::to_string(path).map_err(|e| e.to_string())?;
        if paths.insert(key, n).is_some() {
            return Err("duplicate public path".into());
        }
        let actions = n["actions"].as_array().ok_or("actions missing")?;
        if actions.is_empty() || actions.len() > 16 {
            return Err("unsupported menu size".into());
        }
        let mut menus = BTreeSet::new();
        for action in actions {
            validate_action(action, false)?;
            let mut candidate = path.clone();
            let mut event = action.clone();
            event["actor"] = n["actor"].clone();
            candidate.push(event);
            public_ledger(&candidate)?;
            if !menus.insert(action.to_string()) {
                return Err("duplicate action".into());
            }
        }
        let p = &n["policy"];
        match p["status"].as_str() {
            Some("candidate") => {
                exact_keys(p, &["status", "rows"])?;
                let rows = p["rows"].as_array().ok_or("rows missing")?;
                if rows.len() != 169 {
                    return Err("invalid-frequency: expected 169 rows".into());
                }
                for row in rows {
                    let values = row.as_array().ok_or("row missing")?;
                    if values.len() != actions.len() {
                        return Err("invalid-frequency: menu width".into());
                    }
                    let numbers = values.iter().map(number).collect::<Result<Vec<_>, _>>()?;
                    if numbers.iter().any(|v| *v < 0. || *v > 1.)
                        || (numbers.iter().sum::<f64>() - 1.).abs() > 1e-12
                    {
                        return Err("invalid-frequency: probability bounds/sum".into());
                    }
                }
            }
            Some("unavailable") => {
                exact_keys(p, &["status", "reason"])?;
                if !matches!(
                    p["reason"].as_str(),
                    Some(
                        "missing-strategy"
                            | "invalid-frequency"
                            | "unsupported-mapping"
                            | "unsupported-root-range"
                    )
                ) {
                    return Err("invalid unavailable reason".into());
                }
            }
            _ => return Err("unknown policy state".into()),
        }
    }
    if !paths.contains_key("[]") {
        return Err("root decision missing".into());
    }
    for n in nodes {
        let path = n["path"].as_array().unwrap();
        for end in 0..path.len() {
            let parent = paths
                .get(&serde_json::to_string(&path[..end]).unwrap())
                .ok_or("missing public ancestor")?;
            let action = &path[end];
            if action["actor"] != parent["actor"] {
                return Err("path actor mismatch".into());
            }
            let mut menu = action.clone();
            menu.as_object_mut().unwrap().remove("actor");
            if !parent["actions"].as_array().unwrap().contains(&menu) {
                return Err("off-tree public action".into());
            }
        }
    }
    if value["treeHash"] != tree_hash(value)? {
        return Err("treeHash mismatch".into());
    }
    Ok(())
}

pub(super) fn handoff(value: &Value, path: &[Value], board: &[String]) -> Result<Value, String> {
    let _ = public_ledger(path)?;
    if path.len() > 64
        || !matches!(board.len(), 0 | 3 | 4 | 5)
        || board.iter().collect::<BTreeSet<_>>().len() != board.len()
    {
        return Err("invalid-board/path".into());
    }
    for c in board {
        Hand::parse(&(c.clone() + "2c")).or_else(|_| Hand::parse(&(c.clone() + "2d")))?;
    }
    let classes = value["classOrder"].as_array().ok_or("classOrder missing")?;
    let order = value["comboOrder"].as_array().ok_or("comboOrder missing")?;
    let column = order
        .iter()
        .map(|c| {
            let h = Hand::parse(c.as_str().ok_or("combo missing")?)?;
            classes
                .iter()
                .position(|x| x == &h.label)
                .ok_or_else(|| "class mapping missing".into())
        })
        .collect::<Result<Vec<_>, String>>()?;
    let mut ranges = value["rootRanges"]
        .as_array()
        .ok_or("ranges missing")?
        .iter()
        .map(|r| {
            r.as_array()
                .unwrap()
                .iter()
                .map(number)
                .collect::<Result<Vec<_>, _>>()
        })
        .collect::<Result<Vec<_>, _>>()?;
    let mut paid = [100_u64, 50];
    let mut events = Vec::new();
    for end in 0..path.len() {
        let event = &path[end];
        validate_action(event, true)?;
        let node = value["nodes"]
            .as_array()
            .ok_or("nodes missing")?
            .iter()
            .find(|n| n["path"] == json!(&path[..end]))
            .ok_or("off-tree")?;
        if node["actor"] != event["actor"] {
            return Err("off-tree: actor".into());
        }
        let mut action = event.clone();
        action.as_object_mut().unwrap().remove("actor");
        let chosen = node["actions"]
            .as_array()
            .unwrap()
            .iter()
            .position(|a| a == &action)
            .ok_or("off-tree: exact menu")?;
        if node["policy"]["status"] != "candidate" {
            return Err(format!("unavailable: {}", node["policy"]["reason"]));
        }
        let p = player(&event["actor"])?;
        for (i, w) in ranges[p].iter_mut().enumerate() {
            let probability = number(&node["policy"]["rows"][column[i]][chosen])?;
            let next = *w * probability;
            if *w > 0. && probability > 0. && next == 0. {
                return Err("quality-insufficient: reach underflow".into());
            }
            *w = next;
        }
        let before = paid[p];
        match event["kind"].as_str() {
            Some("raise") => paid[p] = integer(&event["raiseTo"])?,
            Some("call") => paid[p] = paid[1 - p],
            Some("fold") => {
                return Err("unsupported-menu: folded terminal is not a two-player handoff".into())
            }
            _ => {}
        }
        events.push(json!({"actor":event["actor"],"kind":event["kind"],"raiseTo":event["raiseTo"],"increment":paid[p]-before,"contributions":paid,"pot":paid[0]+paid[1]}));
    }
    for (i, c) in order.iter().enumerate() {
        let name = c.as_str().unwrap();
        if board.iter().any(|b| b == &name[..2] || b == &name[2..]) {
            ranges[0][i] = 0.;
            ranges[1][i] = 0.;
        }
    }
    let mut total = 0.;
    let mut by_card = [0.; 52];
    for (i, c) in order.iter().enumerate() {
        let h = Hand::parse(c.as_str().unwrap())?;
        total += ranges[1][i];
        for code in h.raw {
            by_card[code as usize] += ranges[1][i];
        }
    }
    let mut joint = 0.;
    for (i, c) in order.iter().enumerate() {
        let h = Hand::parse(c.as_str().unwrap())?;
        joint += ranges[0][i]
            * (total - by_card[h.raw[0] as usize] - by_card[h.raw[1] as usize] + ranges[1][i])
                .max(0.);
    }
    if joint == 0. {
        return Err("zero-reach".into());
    }
    Ok(
        json!({"status":"candidate","sourceSha256":value["source"]["sha256"],"treeHash":value["treeHash"],"path":path,"board":board,
        "comboOrder":order,"rangeFactors":ranges,"jointCompatibleMass":joint,"opponentBlockerMassIncludedInFactors":false,
        "ledger":{"initialStack":[10000,10000],"contributions":paid,"remaining":[10000-paid[0],10000-paid[1]],"pot":paid[0]+paid[1],"events":events},
        "seatOrder":["BB","SB"],"amountUnit":"centibb","actionEV":"unavailable-not-exported","sourceFrequencyCertified":false}),
    )
}

pub(super) fn write_atomic(path: &Path, value: &Value) -> Result<(), String> {
    let tmp = path.with_extension("tmp");
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)
        .map_err(|e| e.to_string())?;
    file.write_all(&serde_json::to_vec(value).map_err(|e| e.to_string())?)
        .and_then(|_| file.sync_all())
        .map_err(|e| e.to_string())?;
    fs::rename(tmp, path).map_err(|e| e.to_string())
}
pub(super) fn read_json(path: &Path, limit: usize) -> Result<Value, String> {
    let file = File::open(path).map_err(|e| e.to_string())?;
    let mut bytes = Vec::new();
    file.take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > limit {
        return Err("JSON exceeds byte limit".into());
    }
    serde_json::from_slice(&bytes).map_err(|e| e.to_string())
}
fn read_bytes(path: &Path, limit: usize) -> Result<Vec<u8>, String> {
    let file = File::open(path).map_err(|e| e.to_string())?;
    if file.metadata().map_err(|e| e.to_string())?.len() > limit as u64 {
        return Err("file exceeds byte limit".into());
    }
    let mut bytes = Vec::new();
    file.take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > limit {
        return Err("file grew beyond byte limit".into());
    }
    Ok(bytes)
}
pub(crate) fn verify(output: &Path, expected: &str) -> Result<Value, String> {
    if !valid_sha(expected) {
        return Err("expected blueprint SHA required".into());
    }
    let state = read_json(&output.join("STATUS.json"), 65536)?;
    if state["status"] != "complete" || state["blueprintSha256"] != expected {
        return Err("bundle incomplete/failed".into());
    }
    let manifest = read_json(&output.join("manifest.json"), 65536)?;
    if state["manifestSha256"]
        != sha(&fs::read(output.join("manifest.json")).map_err(|e| e.to_string())?)
        || manifest["schemaSha256"] != SCHEMA_SHA
    {
        return Err("manifest integrity mismatch".into());
    }
    let data = read_bytes(&output.join("blueprint.json"), MAX_BLUEPRINT)?;
    if data.len() > MAX_BLUEPRINT
        || sha(&data) != expected
        || manifest["blueprintSha256"] != expected
        || manifest["bytes"] != data.len()
    {
        return Err("blueprint SHA/length mismatch".into());
    }
    let value: Value = serde_json::from_slice(&data).map_err(|e| e.to_string())?;
    validate(&value)?;
    if state["treeHash"] != value["treeHash"]
        || manifest["treeHash"] != value["treeHash"]
        || manifest["sourceSha256"] != value["source"]["sha256"]
    {
        return Err("manifest source/tree mismatch".into());
    }
    Ok(value)
}
pub(crate) fn export(path: &str, request: ExportRequest, output: &Path) -> Result<(), String> {
    fs::create_dir(output).map_err(|e| e.to_string())?;
    write_atomic(&output.join("STATUS.json"), &json!({"status":"incomplete"}))?;
    let work = || -> Result<Value, String> {
        let source = load(path, Some(&request.expected_sha256))?;
        let value = compile(&source, &request)?;
        let bytes = serde_json::to_vec(&value).map_err(|e| e.to_string())?;
        if bytes.len() > MAX_BLUEPRINT {
            return Err("blueprint exceeds16MiB".into());
        }
        write_atomic(&output.join("blueprint.json"), &value)?;
        let nodes = value["nodes"].as_array().unwrap();
        let available = nodes
            .iter()
            .filter(|n| n["policy"]["status"] == "candidate")
            .count();
        let manifest = json!({"contract":"riverline-cfr-blueprint-bundle/1","schemaSha256":SCHEMA_SHA,"sourceSha256":source.sha,
            "sourceBytes":source.bytes.len(),"sourceNodes":source.index.len(),"blueprintSha256":sha(&bytes),"treeHash":value["treeHash"],"bytes":bytes.len(),
            "candidateNodes":available,"unavailableNodes":nodes.len()-available,"centibbNumerator":100,"centibbDenominator":source.bb,
            "actionEVExported":false,"fullSourceFeeCheck":"passed-no-unexplained-adjustment",
            "onlyLegalActionNodeOffsets":nodes.iter().filter(|n|n["actions"].as_array().unwrap().len()==1).map(|n|n["sourceOffset"].clone()).collect::<Vec<_>>()});
        write_atomic(&output.join("manifest.json"), &manifest)?;
        if read_bytes(&output.join("blueprint.json"), MAX_BLUEPRINT)? != bytes
            || read_json(&output.join("manifest.json"), 65536)? != manifest
        {
            return Err("published bytes changed before completion".into());
        }
        Ok(
            json!({"status":"complete","manifestSha256":sha(&serde_json::to_vec(&manifest).unwrap()),"blueprintSha256":sha(&bytes),"treeHash":value["treeHash"]}),
        )
    };
    match work() {
        Ok(state) => {
            write_atomic(&output.join("STATUS.json"), &state)?;
            if let Err(error) = verify(output, state["blueprintSha256"].as_str().unwrap()) {
                write_atomic(
                    &output.join("STATUS.json"),
                    &json!({"status":"failed","error":error}),
                )?;
                return Err(error);
            }
            println!("{state}");
            Ok(())
        }
        Err(error) => {
            write_atomic(
                &output.join("STATUS.json"),
                &json!({"status":"failed","error":error}),
            )?;
            Err(error)
        }
    }
}

pub(crate) fn catalog(request: &Value) -> Result<Value, String> {
    let rows = request["sources"].as_array().ok_or("sources missing")?;
    if rows.len() > 64 {
        return Err("catalog exceeds64 sources".into());
    }
    let mut identities = BTreeSet::new();
    let mut results = Vec::new();
    for row in rows {
        let path = row["path"].as_str().ok_or("source path missing")?;
        let expected = row["sha256"].as_str().ok_or("source SHA missing")?;
        if !valid_sha(expected) || !identities.insert(expected.to_string()) {
            return Err("invalid/duplicate source identity".into());
        }
        let source = load(path, Some(expected))?;
        let request = ExportRequest {
            expected_sha256: expected.into(),
            schema_sha256: SCHEMA_SHA.into(),
            id: "catalog-probe".into(),
            label: "catalog-probe".into(),
            source_kind: "cfr-candidate".into(),
            zero_rake_assumed: true,
        };
        let eligibility = compile(&source, &request);
        let fee_check = resolver::check_payoffs(&source);
        results.push(json!({"identity":row["identity"],"path":path,"sha256":source.sha,"bytes":source.bytes.len(),"nodes":source.index.len(),
            "stackSourceChips":source.stack,"bigBlindSourceChips":source.bb,"queryCfr":true,"blueprintV1":eligibility.is_ok(),
            "unavailableReason":eligibility.err(),"wholeSourceFeeCheck":if fee_check.is_ok(){"no-unexplained-adjustment"}else{"fee-model-unsupported"},
            "feeReason":fee_check.err(),"actionEV":"unavailable"}));
    }
    Ok(
        json!({"contract":"riverline-cfr-capability-catalog/1","schemaSha256":SCHEMA_SHA,"sources":results}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> Source {
        let mut bytes = super::super::tests::fixture();
        bytes[FOOTER + 4..FOOTER + 8].copy_from_slice(&1000_u32.to_le_bytes());
        Source::open(bytes, None).unwrap()
    }
    fn request(source: &Source) -> ExportRequest {
        ExportRequest {
            expected_sha256: source.sha.clone(),
            schema_sha256: SCHEMA_SHA.into(),
            id: "synthetic-unit".into(),
            label: "synthetic explicit fixture".into(),
            source_kind: "synthetic-test".into(),
            zero_rake_assumed: true,
        }
    }
    #[test]
    fn export_preserves_all_slots_and_structurally_forced_policy() {
        let source = fixture();
        let b = compile(&source, &request(&source)).unwrap();
        assert_eq!(b["source"]["kind"], "synthetic-test");
        assert_eq!(b["comboOrder"].as_array().unwrap().len(), 1326);
        assert_eq!(b["rootRanges"][0].as_array().unwrap().len(), 1326);
        assert_eq!(b["nodes"][0]["policy"]["rows"][0][0], 100.0 / 65535.0);
        assert_eq!(b["nodes"][1]["policy"]["rows"][168], json!([1.0]));
        let h = handoff(
            &b,
            &[json!({"actor":"SB","kind":"raise","raiseTo":200})],
            &["As".into(), "Kd".into(), "Qh".into()],
        )
        .unwrap();
        assert_eq!(h["rangeFactors"][0].as_array().unwrap().len(), 1326);
        assert_eq!(h["ledger"]["contributions"], json!([100, 200]));
        let order = b["comboOrder"].as_array().unwrap();
        let index = order.iter().position(|c| c == "AsAh").unwrap();
        assert_eq!(h["rangeFactors"][0][index], 0.0);
    }
    #[test]
    fn semantic_validator_rejects_probability_domain_mapping_and_illegal_paths() {
        let source = fixture();
        let b = compile(&source, &request(&source)).unwrap();
        let mut bad = b.clone();
        bad["nodes"][0]["policy"]["rows"][0][0] = json!(-0.1);
        assert!(validate(&bad).is_err());
        let mut bad = b.clone();
        bad["comboOrder"][1] = json!("AhAs");
        bad["comboOrder"][1325] = json!("AsAh");
        assert!(validate(&bad).is_err());
        let mut bad = b.clone();
        bad["nodes"][0]["actions"][0]["raiseTo"] = json!(150);
        bad["treeHash"] = json!(tree_hash(&bad).unwrap());
        assert!(validate(&bad).is_err());
        let mut bad = b.clone();
        bad["nodes"][1]["actor"] = json!("SB");
        bad["treeHash"] = json!(tree_hash(&bad).unwrap());
        assert!(validate(&bad).is_err());
        let mut bad = b;
        bad["nodes"][0]["actionEv"] = json!([0.]);
        assert!(validate(&bad).is_err());
    }
    #[test]
    fn invalid_residual_is_unavailable_not_uniform_and_zero_reach_is_distinct() {
        let source = fixture();
        let mut bytes = source.bytes[..FOOTER + 8].to_vec();
        bytes.extend(super::super::tests::header(1, [10, 5], 3, 169));
        for _ in 0..338 {
            bytes.extend(40000_u16.to_le_bytes());
        }
        bytes.extend(super::super::tests::header(0, [10, 20], 1, 169));
        bytes.extend(super::super::tests::header(3, [10, 20], 0, 1326));
        bytes.extend(super::super::tests::header(0, [10, 10], 1, 169));
        bytes.extend(super::super::tests::header(3, [10, 10], 0, 1326));
        bytes.extend(super::super::tests::header(3, [10, 5], 0, 1326));
        let invalid = Source::open(bytes, None).unwrap();
        let b = compile(&invalid, &request(&invalid)).unwrap();
        assert_eq!(
            b["nodes"][0]["policy"],
            json!({"status":"unavailable","reason":"invalid-frequency"})
        );
        assert!(handoff(
            &b,
            &[json!({"actor":"SB","kind":"raise","raiseTo":200})],
            &[]
        )
        .unwrap_err()
        .contains("unavailable"));
        let mut b = compile(&source, &request(&source)).unwrap();
        b["rootRanges"][0] = json!(vec![0.; 1326]);
        validate(&b).unwrap();
        assert_eq!(handoff(&b, &[], &[]).unwrap_err(), "zero-reach");
    }
    #[test]
    fn v1_never_promotes_wrong_depth_missing_assumptions_or_wrong_schema() {
        let source = fixture();
        let mut r = request(&source);
        r.zero_rake_assumed = false;
        assert!(compile(&source, &r).is_err());
        let mut r = request(&source);
        r.schema_sha256 = "0".repeat(64);
        assert!(compile(&source, &r).is_err());
        let mut bytes = source.bytes.clone();
        bytes[FOOTER + 4..FOOTER + 8].copy_from_slice(&2000_u32.to_le_bytes());
        let deep = Source::open(bytes, None).unwrap();
        assert!(compile(&deep, &request(&deep))
            .unwrap_err()
            .contains("100BB"));
    }
    #[test]
    fn completed_status_must_bind_the_exact_blueprint_and_tree() {
        let temporary = std::env::temp_dir().join(format!(
            "riverline-blueprint-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&temporary).unwrap();
        let source = fixture();
        let file = temporary.join("synthetic.cfr");
        fs::write(&file, &source.bytes).unwrap();
        let output = temporary.join("bundle");
        export(file.to_str().unwrap(), request(&source), &output).unwrap();
        let status = read_json(&output.join("STATUS.json"), 65536).unwrap();
        let expected = status["blueprintSha256"].as_str().unwrap().to_owned();
        verify(&output, &expected).unwrap();
        let mut bad = status.clone();
        bad["blueprintSha256"] = json!("0".repeat(64));
        write_atomic(&output.join("STATUS.json"), &bad).unwrap();
        assert!(verify(&output, &expected).is_err());
        let mut bad = status;
        bad["treeHash"] = json!("0".repeat(64));
        write_atomic(&output.join("STATUS.json"), &bad).unwrap();
        assert!(verify(&output, &expected).is_err());
        assert_eq!(temporary.parent(), Some(std::env::temp_dir().as_path()));
        fs::remove_dir_all(temporary).unwrap();
    }
}
