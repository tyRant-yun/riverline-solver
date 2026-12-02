//! Read-only adapter for the observed HU fe7954d5 save layout.
//! Index entries refer into one immutable byte buffer. No recovery by scanning.
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{fs::File, io::Read};
mod blueprint;
mod indexed;
mod resolver;
pub(super) use blueprint::{
    catalog as catalog_blueprints, export as export_blueprint, verify as verify_blueprint,
};
pub(super) use indexed::serve as serve_indexed;
pub(super) use resolver::run as resolve;

const ROOT: usize = 4096;
const HEADER: usize = 72;
const COMBOS: usize = 1326;
const FOOTER: usize = ROOT + HEADER + COMBOS * 8;
const MAX_BYTES: usize = 512 * 1024 * 1024;
const MAX_NODES: usize = 5_000_000;
const MAX_DEPTH: usize = 256;
const PAGE: usize = 32;
// Current Free UPI show_preflop_order. This order is a candidate for legacy disk rows.
const CLASSES: &str = "AA AKs AKo KK AQs AQo KQo KQs QQ AJs AJo KJo KJs QJo QJs JJ ATo ATs KTs KTo QTs QTo JTs JTo TT A9o A9s K9s K9o Q9s Q9o J9s J9o T9s T9o 99 A8s A8o K8s K8o Q8s Q8o J8s J8o T8o T8s 98o 98s 88 A7o A7s K7s K7o Q7s Q7o J7s J7o T7o T7s 97s 97o 87o 87s 77 A6o A6s K6s K6o Q6s Q6o J6s J6o T6o T6s 96o 96s 86o 86s 76o 76s 66 A5o A5s K5s K5o Q5s Q5o J5s J5o T5o T5s 95s 95o 85o 85s 75s 75o 65o 65s 55 A4o A4s K4s K4o Q4s Q4o J4s J4o T4o T4s 94s 94o 84o 84s 74s 74o 64o 64s 54o 54s 44 A3s A3o K3s K3o Q3o Q3s J3o J3s T3o T3s 93o 93s 83s 83o 73o 73s 63o 63s 53s 53o 43o 43s 33 A2s A2o K2s K2o Q2o Q2s J2o J2s T2o T2s 92o 92s 82s 82o 72o 72s 62o 62s 52o 52s 42o 42s 32o 32s 22";
const RANKS: &[u8] = b"23456789TJQKA";
const SUITS: &[u8] = b"cdhs";

fn u16_at(b: &[u8], at: usize) -> usize {
    u16::from_le_bytes(b[at..at + 2].try_into().unwrap()) as usize
}
fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(b[at..at + 4].try_into().unwrap())
}
fn float_at(b: &[u8], at: usize) -> f32 {
    f32::from_bits(u32_at(b, at))
}
fn require(ok: bool, at: usize, message: &str) -> Result<(), String> {
    if ok {
        Ok(())
    } else {
        Err(format!("{message} at byte {at}"))
    }
}

#[derive(Clone, Copy)]
struct Node {
    at: usize,
    kind: usize,
    board: [u32; 5],
    street: usize,
    paid: [usize; 3],
    children: usize,
    hands: usize,
    extra: bool,
}

impl Node {
    // The indexer checks all 72 bytes exist before decoding a header.
    fn read(b: &[u8], at: usize) -> Self {
        Self {
            at,
            kind: b[at] as usize,
            board: std::array::from_fn(|i| u32_at(b, at + 4 + 4 * i)),
            street: u32_at(b, at + 24) as usize,
            paid: std::array::from_fn(|i| u16_at(b, at + 28 + 2 * i)),
            children: u16_at(b, at + 34),
            hands: u32_at(b, at + 36) as usize,
            extra: b[at + 56..at + 64].iter().any(|&x| x != 0),
        }
    }
    fn public(&self) -> &[u32] {
        &self.board[..self.street]
    }
    fn strategy_words(&self) -> usize {
        if self.kind < 2 && self.street <= 3 {
            (self.children - 1) * self.hands
        } else {
            0
        }
    }
    fn cached(&self) -> bool {
        self.kind == 2 && self.extra
    }
    fn end(self, b: &[u8], stack: usize) -> Result<usize, String> {
        require(
            matches!(self.street, 0 | 3 | 4 | 5),
            self.at,
            "unsupported street",
        )?;
        for (i, card) in self.public().iter().enumerate() {
            require(
                *card < 52 && !self.board[..i].contains(card),
                self.at,
                "invalid public card",
            )?;
        }
        require(
            self.paid[0] <= stack && self.paid[1] <= stack,
            self.at,
            "contribution exceeds stack",
        )?;
        require(
            (1..=COMBOS).contains(&self.hands),
            self.at,
            "unsupported hand count",
        )?;
        let start = self.at + HEADER;
        let bytes = match self.kind {
            4 => {
                require(
                    self.at == ROOT
                        && self.street == 0
                        && self.children == 1
                        && self.hands == COMBOS,
                    self.at,
                    "invalid root",
                )?;
                COMBOS * 8 + 8
            }
            0 | 1 => {
                require(
                    (1..=256).contains(&self.children),
                    self.at,
                    "invalid decision size",
                )?;
                require(
                    match self.street {
                        0 => self.hands == 169,
                        3 => self.hands == COMBOS,
                        _ => true,
                    },
                    self.at,
                    "unsupported strategy layout",
                )?;
                2 * self.strategy_words()
                    + if self.street == 3 && self.extra {
                        1332
                    } else {
                        0
                    }
            }
            2 => {
                require(
                    self.street < 5 && (1..=22100).contains(&self.children) && self.hands == COMBOS,
                    self.at,
                    "invalid chance layout",
                )?;
                if self.extra {
                    require(
                        start + 4 <= b.len() && u32_at(b, start) == 15,
                        start,
                        "unsupported or truncated cache",
                    )?;
                    21284
                } else {
                    0
                }
            }
            3 => {
                require(self.children == 0, self.at, "terminal has children")?;
                if self.extra {
                    12
                } else {
                    0
                }
            }
            _ => return Err(format!("unsupported node kind at byte {}", self.at)),
        };
        require(start + bytes <= b.len(), self.at, "truncated payload")?;
        Ok(start + bytes)
    }
}

fn edge(
    p: Node,
    n: Node,
    increment: usize,
    bb: usize,
    stack: usize,
) -> Result<(&'static str, usize), String> {
    let a = p.kind;
    require(p.paid[2] == n.paid[2], n.at, "dead chips changed")?;
    if a == 4 {
        require(
            n.kind == 1 && n.street == 0 && n.paid == p.paid,
            n.at,
            "invalid first decision",
        )?;
        return Ok(("root", bb));
    }
    if a == 2 {
        require(
            n.street == if p.street == 0 { 3 } else { p.street + 1 }
                && n.public().starts_with(p.public())
                && n.paid == p.paid,
            n.at,
            "invalid deal",
        )?;
        return Ok(("deal", bb));
    }
    require(
        a < 2
            && n.public() == p.public()
            && n.paid[1 - a] == p.paid[1 - a]
            && n.paid[a] >= p.paid[a]
            && n.kind != a,
        n.at,
        "invalid decision transition",
    )?;
    let high = p.paid[0].max(p.paid[1]);
    if n.paid[a] > high {
        let delta = n.paid[a] - high;
        require(
            n.kind == 1 - a && (delta >= increment || n.paid[a] == stack),
            n.at,
            "invalid raise",
        )?;
        Ok(("raise", increment.max(delta)))
    } else if n.paid[a] > p.paid[a] {
        let limp = p.street == 0 && high == bb && a == 1;
        require(
            n.paid[a] == p.paid[1 - a]
                && if limp {
                    n.kind == 0
                } else {
                    matches!(n.kind, 2 | 3)
                },
            n.at,
            "invalid call",
        )?;
        Ok((if limp { "limp" } else { "call" }, increment))
    } else if p.paid[a] < p.paid[1 - a] {
        require(n.kind == 3, n.at, "fold must terminate")?;
        Ok(("fold", increment))
    } else {
        require(p.paid[a] == p.paid[1 - a], n.at, "invalid check")?;
        Ok(("check", increment))
    }
}

struct Entry {
    at: u32,
    after: u32,
}
struct Frame {
    index: usize,
    node: Node,
    left: usize,
    increment: usize,
}
struct Source {
    bytes: Vec<u8>,
    index: Vec<Entry>,
    sha: String,
    stack: usize,
    bb: usize,
    words: usize,
    caches: usize,
}
impl Source {
    fn open(bytes: Vec<u8>, expected: Option<&str>) -> Result<Self, String> {
        require(bytes.len() >= FOOTER + 8, 0, "truncated root")?;
        require(&bytes[..8] == b"fe7954d5", 0, "unsupported CFR profile")?;
        let sha = format!("{:x}", Sha256::digest(&bytes));
        if expected.is_some_and(|s| s != sha) {
            return Err("source SHA-256 mismatch".into());
        }
        let root = Node::read(&bytes, ROOT);
        let stack = u32_at(&bytes, FOOTER + 4) as usize;
        let bb = root.paid[0];
        require(
            root.kind == 4
                && stack <= 65535
                && root.paid[1] > 0
                && root.paid[1] <= bb
                && float_at(&bytes, FOOTER).is_finite(),
            ROOT,
            "invalid HU root metadata",
        )?;
        for at in (ROOT + HEADER..FOOTER).step_by(4) {
            let v = float_at(&bytes, at);
            require(v.is_finite() && v >= 0., at, "invalid root range")?;
        }
        let mut index: Vec<Entry> = Vec::new();
        let mut frames: Vec<Frame> = Vec::new();
        let (mut cursor, mut words, mut caches) = (ROOT, 0, 0);
        while cursor < bytes.len() {
            let id = index.len();
            require(id < MAX_NODES, cursor, "node budget exceeded")?;
            while frames.last().is_some_and(|f| f.left == 0) {
                index[frames.pop().unwrap().index].after = id as u32;
            }
            require(
                id == 0 || !frames.is_empty(),
                cursor,
                "orphan or trailing data",
            )?;
            require(cursor + HEADER <= bytes.len(), cursor, "truncated header")?;
            let n = Node::read(&bytes, cursor);
            let end = n.end(&bytes, stack)?;
            let mut increment = bb;
            if let Some(parent) = frames.last_mut() {
                increment = edge(parent.node, n, parent.increment, bb, stack)?.1;
                parent.left -= 1;
            }
            index.push(Entry {
                at: cursor as u32,
                after: (id + 1) as u32,
            });
            if n.children > 0 {
                require(
                    frames.len() < MAX_DEPTH,
                    cursor,
                    "tree depth budget exceeded",
                )?;
                frames.push(Frame {
                    index: id,
                    node: n,
                    left: n.children,
                    increment,
                });
            }
            words += n.strategy_words();
            caches += usize::from(n.cached());
            cursor = end;
        }
        for frame in frames {
            require(frame.left == 0, cursor, "missing child subtree")?;
            index[frame.index].after = index.len() as u32;
        }
        Ok(Self {
            bytes,
            index,
            sha,
            stack,
            bb,
            words,
            caches,
        })
    }
    fn node(&self, id: usize) -> Node {
        Node::read(&self.bytes, self.index[id].at as usize)
    }
    fn children(&self, id: usize) -> impl Iterator<Item = usize> + '_ {
        let end = self.index[id].after as usize;
        std::iter::successors((id + 1 < end).then_some(id + 1), move |&child| {
            let next = self.index[child].after as usize;
            (next < end).then_some(next)
        })
    }
}

struct Hand {
    combo: usize,
    class: usize,
    raw: [u32; 2],
    label: String,
}
impl Hand {
    fn parse(s: &str) -> Result<Self, String> {
        let b = s.as_bytes();
        if b.len() != 4 {
            return Err("expected two cards, e.g. AsAd".into());
        }
        let card = |r, s| -> Option<usize> {
            Some(4 * RANKS.iter().position(|&c| c == r)? + SUITS.iter().position(|&c| c == s)?)
        };
        let x = card(b[0], b[1]).ok_or("invalid first card")?;
        let y = card(b[2], b[3]).ok_or("invalid second card")?;
        if x == y {
            return Err("repeated private card".into());
        }
        let (hi, lo) = (x.max(y), x.min(y));
        let mut label = format!("{}{}", RANKS[hi / 4] as char, RANKS[lo / 4] as char);
        if hi / 4 != lo / 4 {
            label.push(if hi % 4 == lo % 4 { 's' } else { 'o' });
        }
        let class = CLASSES
            .split_ascii_whitespace()
            .position(|c| c == label)
            .ok_or("unknown hand class")?;
        Ok(Self {
            combo: hi * (hi - 1) / 2 + lo,
            class,
            raw: [(51 - hi) as u32, (51 - lo) as u32],
            label,
        })
    }
    fn column(&self, n: Node) -> usize {
        if n.street == 0 {
            self.class
        } else {
            self.combo
        }
    }
    fn blocked(&self, n: Node) -> bool {
        self.raw.iter().any(|c| n.public().contains(c))
    }
}

struct Policy {
    codes: Vec<i32>,
    valid: bool,
}
impl Source {
    fn policy(&self, n: Node, h: &Hand) -> Option<Policy> {
        if n.kind >= 2 {
            return None;
        }
        if n.children == 1 {
            return Some(Policy {
                codes: vec![65535],
                valid: true,
            });
        }
        if n.street > 3 {
            return None;
        }
        let mut codes: Vec<i32> = (0..n.children - 1)
            .map(|i| u16_at(&self.bytes, n.at + HEADER + 2 * (i * n.hands + h.column(n))) as i32)
            .collect();
        let residual = 65535 - codes.iter().sum::<i32>();
        codes.push(residual);
        Some(Policy {
            codes,
            valid: residual >= 0,
        })
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct Batch {
    expected_sha256: Option<String>,
    queries: Vec<Query>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Query {
    path: Option<Vec<usize>>,
    offset: Option<u32>,
    hand: Option<String>,
    range_player: Option<usize>,
    range_start: Option<usize>,
    #[serde(default)]
    child_start: usize,
}
impl Source {
    // Each route includes the root and records the child ordinal on each edge.
    fn route(&self, q: &Query) -> Result<Vec<(usize, usize)>, String> {
        let mut route = vec![(0, 0)];
        match (&q.path, q.offset) {
            (Some(path), None) => {
                if path.len() > MAX_DEPTH {
                    return Err("query path too long".into());
                }
                for choice in path {
                    let id = route.last().unwrap().0;
                    let next = self
                        .children(id)
                        .nth(*choice)
                        .ok_or("off-tree child ordinal")?;
                    route.push((next, *choice));
                }
            }
            (None, Some(offset)) => {
                let target = self
                    .index
                    .binary_search_by_key(&offset, |e| e.at)
                    .map_err(|_| "offset is not a node boundary")?;
                let mut id = 0;
                while id != target {
                    let (ordinal, child) = self
                        .children(id)
                        .enumerate()
                        .find(|(_, child)| self.index[*child].after as usize > target)
                        .ok_or("invalid subtree index")?;
                    route.push((child, ordinal));
                    id = child;
                }
            }
            _ => return Err("specify exactly one of path or offset".into()),
        }
        Ok(route)
    }

    fn reach(&self, route: &[(usize, usize)], h: &Hand, player: usize) -> Value {
        if h.blocked(self.node(route.last().unwrap().0)) {
            return json!({"status":"blocked-private-hand","player":player,"point":0.0});
        }
        let initial = float_at(&self.bytes, ROOT + HEADER + 4 * (player * COMBOS + h.combo));
        let mut point = initial as f64;
        let mut factors = Vec::new();
        for pair in route.windows(2) {
            let n = self.node(pair[0].0);
            if n.kind != player {
                continue;
            }
            let status = match self.policy(n, h) {
                None => "unavailable-omitted-ancestor",
                Some(p) if p.valid => {
                    let code = p.codes[pair[1].1];
                    factors.push(json!({"offset":n.at,"child":pair[1].1,"numerator":code,
                        "origin":if n.children==1 {"only-legal-action"} else {"candidate-u16-policy"}}));
                    point *= code as f64 / 65535.;
                    continue;
                }
                Some(_) => "unavailable-invalid-ancestor-column",
            };
            return json!({"status":status,"ancestorOffset":n.at,"player":player});
        }
        let zero = initial == 0. || factors.iter().any(|f| f["numerator"] == 0);
        if point == 0. && !zero {
            return json!({"status":"unavailable-point-underflow","player":player,"factors":factors});
        }
        json!({"status":if zero {"zero-player-reach-under-hypotheses"} else {"candidate-player-reach"},
               "player":player,"rootComboWeight":initial,"factors":factors,"denominatorPerFactor":65535,
               "point":point,"opponentBlockerMassIncluded":false})
    }

    fn range_page(
        &self,
        route: &[(usize, usize)],
        player: usize,
        start: usize,
    ) -> Result<Value, String> {
        let end = (start + 64).min(COMBOS);
        let mut rows = Vec::with_capacity(end - start);
        for hi in 1..52 {
            let base = hi * (hi - 1) / 2;
            for column in start.max(base)..end.min(base + hi) {
                let lo = column - base;
                let name = format!(
                    "{}{}{}{}",
                    RANKS[hi / 4] as char,
                    SUITS[hi % 4] as char,
                    RANKS[lo / 4] as char,
                    SUITS[lo % 4] as char
                );
                let value = self.reach(route, &Hand::parse(&name)?, player);
                rows.push(json!({"comboColumn":column,"hand":name,"status":value["status"],"point":value["point"],
                    "unavailableAncestorOffset":value["ancestorOffset"]}));
            }
        }
        Ok(
            json!({"player":player,"start":start,"total":COMBOS,"nextStart":(end<COMBOS).then_some(end),
            "rows":rows,"basis":"candidate player reach, public card removal, without opponent matchup weighting"}),
        )
    }

    fn query(&self, q: &Query) -> Result<Value, String> {
        let route = self.route(q)?;
        let id = route.last().unwrap().0;
        let n = self.node(id);
        if q.child_start > n.children {
            return Err("page start beyond child count".into());
        }
        if q.range_player
            .is_some_and(|p| p > 1 || (q.hand.is_some() == q.range_start.is_some()))
            || q.range_start
                .is_some_and(|s| s >= COMBOS || q.range_player.is_none())
        {
            return Err(
                "rangePlayer (0 or 1) requires exactly one of hand or rangeStart (0..1325)".into(),
            );
        }
        let hand = q.hand.as_deref().map(Hand::parse).transpose()?;
        let policy = hand.as_ref().and_then(|h| self.policy(n, h));
        let blocked = hand.as_ref().is_some_and(|h| h.blocked(n));
        let mut children = Vec::new();
        for (i, child) in self.children(id).enumerate().skip(q.child_start).take(PAGE) {
            let c = self.node(child);
            // Edges and minimum raises were validated with the full ancestry at open.
            let action = edge(n, c, 0, self.bb, self.stack)?.0;
            let mut item = json!({"child":i,"offset":c.at,"action":action,"contributions":c.paid,"boardRaw":c.public()});
            if let (Some(p), Some(h)) = (&policy, &hand) {
                let offset =
                    (i + 1 < n.children).then(|| n.at + HEADER + 2 * (i * n.hands + h.column(n)));
                item["strategy"] = json!({"rawU16":offset.map(|pos|u16_at(&self.bytes,pos)),
                    "byteOffset":offset,"candidateNumerator":p.codes[i],"residual":offset.is_none(),
                    "origin":if n.children==1 {"only-legal-action"} else {"candidate-u16-policy"},
                    "candidateProbability":(p.valid && !blocked).then(||p.codes[i] as f64/65535.)});
            }
            children.push(item);
        }
        let next = q.child_start + children.len();
        let mut result = json!({"path":route.iter().skip(1).map(|p|p.1).collect::<Vec<_>>(),
            "offset":n.at,"kind":(["BB/OOP","SB/IP","chance","terminal","root"][n.kind]),
            "contributions":n.paid,"boardRaw":n.public(),"childCount":n.children,"childStart":q.child_start,
            "nextChildStart":(next<n.children).then_some(next),"children":children,"hasCache":n.cached(),
            "strategyStorage":if n.kind>=2 {"not-a-decision"} else if n.children==1 {"single-action-no-array"}
                              else if n.street>3 {"omitted-in-save"} else {"action-major-u16"},
            "policySemanticsCertified":false});
        if let Some(h) = hand {
            result["hand"] = json!({"name":q.hand,"rawCodes":h.raw,"comboColumn":h.combo,"class":h.label,
                "candidateClassColumn":h.class,"blocked":blocked,
                "comboOrder":"blocker-and-suit-tested-on-17-sources","preflopOrderCertified":false});
            if let Some(p) = policy {
                result["candidateColumnValid"] = json!(p.valid);
            }
            if n.cached() {
                let mut planes = Vec::new();
                for plane in 0..4 {
                    let pos = n.at + HEADER + 4 + 4 * (plane * COMBOS + h.column(n));
                    let v = float_at(&self.bytes, pos);
                    require(v.is_finite(), pos, "nonfinite cache field")?;
                    planes.push(json!({"plane":plane,"byteOffset":pos,"rawFloat32":v}));
                }
                result["cache"] =
                    json!({"planes":planes,"unit":"unidentified","actionEVCertified":false});
            }
            if let Some(p) = q.range_player {
                result["reach"] = self.reach(&route, &h, p);
            }
        }
        if let (Some(player), Some(start)) = (q.range_player, q.range_start) {
            result["rangePage"] = self.range_page(&route, player, start)?;
        }
        Ok(result)
    }
}

fn load(path: &str, expected: Option<&str>) -> Result<Source, String> {
    let mut file = File::open(path).map_err(|e| e.to_string())?;
    let len = file.metadata().map_err(|e| e.to_string())?.len();
    if len > MAX_BYTES as u64 {
        return Err("source exceeds 512 MiB".into());
    }
    let mut bytes = vec![0; len as usize];
    file.read_exact(&mut bytes).map_err(|e| e.to_string())?;
    if file.read(&mut [0]).map_err(|e| e.to_string())? != 0 {
        return Err("source length changed during open".into());
    }
    Source::open(bytes, expected)
}

pub(super) fn run(path: &str, batch: Batch) -> Result<(), String> {
    if batch.queries.len() > 64 {
        return Err("batch exceeds 64 queries".into());
    }
    let source = load(path, batch.expected_sha256.as_deref())?;
    let len = source.bytes.len();
    let rows: Vec<_> = batch
        .queries
        .iter()
        .map(|q| match source.query(q) {
            Ok(v) => json!({"ok":true,"node":v}),
            Err(e) => json!({"ok":false,"error":e}),
        })
        .collect();
    println!(
        "{}",
        json!({"schema":"riverline-cfr-source/1","profile":"fe7954d5-hu-micro/1",
        "sha256":source.sha,"bytes":len,"nodes":source.index.len(),"rawU16Values":source.words,
        "cacheBlocks":source.caches,"stackSourceChips":source.stack,"bigBlindSourceChips":source.bb,
        "rake":"unidentified","queries":rows})
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    pub(super) fn header(kind: u8, paid: [u16; 2], children: u16, hands: u32) -> [u8; HEADER] {
        let mut b = [0; HEADER];
        b[0] = kind;
        for (i, p) in paid.iter().enumerate() {
            b[28 + i * 2..30 + i * 2].copy_from_slice(&p.to_le_bytes());
        }
        b[34..36].copy_from_slice(&children.to_le_bytes());
        b[36..40].copy_from_slice(&hands.to_le_bytes());
        b
    }
    pub(super) fn fixture() -> Vec<u8> {
        let mut b = vec![0; ROOT];
        b[..8].copy_from_slice(b"fe7954d5");
        b.extend(header(4, [10, 5], 1, 1326));
        for _ in 0..2 * COMBOS {
            b.extend(1f32.to_le_bytes());
        }
        b.extend(1f32.to_le_bytes());
        b.extend(100u32.to_le_bytes());
        b.extend(header(1, [10, 5], 2, 169));
        for _ in 0..169 {
            b.extend(100u16.to_le_bytes());
        }
        b.extend(header(0, [10, 20], 1, 169));
        b.extend(header(3, [10, 20], 0, 1326));
        b.extend(header(3, [10, 5], 0, 1326));
        b
    }
    #[test]
    fn routes_skip_closed_subtrees_and_condition_only_the_requested_player() {
        let src = Source::open(fixture(), None).unwrap();
        let query = |v| src.query(&serde_json::from_value(v).unwrap()).unwrap();
        let first = query(json!({"path":[0],"hand":"AsAh"}));
        assert_eq!(first["hand"]["comboColumn"], 1325);
        assert_eq!(
            first["children"][1]["strategy"]["candidateNumerator"],
            65435
        );
        let offset = first["children"][1]["offset"].as_u64().unwrap();
        let terminal = query(json!({"offset":offset,"hand":"AhAs","rangePlayer":1}));
        assert_eq!(terminal["path"], json!([0, 1]));
        assert_eq!(terminal["reach"]["factors"][0]["numerator"], 65435);
        let other = query(json!({"path":[0,1],"hand":"AhAs","rangePlayer":0}));
        assert_eq!(other["reach"]["point"], 1.);
        assert!(src
            .query(&serde_json::from_value(json!({"offset":offset+1})).unwrap())
            .is_err());
    }
    #[test]
    fn corrupt_or_changed_sources_never_return_a_partial_index() {
        let data = fixture();
        assert!(Source::open(data.clone(), Some("wrong-hash")).is_err());
        for stop in [ROOT, FOOTER + 7, data.len() - HEADER, data.len() - 1] {
            assert!(Source::open(data[..stop].to_vec(), None).is_err());
        }
        let mut orphan = data.clone();
        orphan.extend([0; HEADER]);
        assert!(Source::open(orphan, None).is_err());
        let mut invalid = data;
        invalid[FOOTER + 8 + 28] = 30;
        assert!(Source::open(invalid, None).is_err());
    }
    #[test]
    fn rejects_malformed_private_cards_and_enumerates_all_classes() {
        assert!(Hand::parse("AsAs").is_err());
        assert!(Hand::parse("10cA").is_err());
        let mut seen = std::collections::BTreeSet::new();
        for hi in 1..52 {
            for lo in 0..hi {
                let s = format!(
                    "{}{}{}{}",
                    RANKS[hi / 4] as char,
                    SUITS[hi % 4] as char,
                    RANKS[lo / 4] as char,
                    SUITS[lo % 4] as char
                );
                let h = Hand::parse(&s).unwrap();
                assert_eq!(h.combo, hi * (hi - 1) / 2 + lo);
                seen.insert(h.class);
            }
        }
        assert_eq!(seen.len(), 169);
    }

    #[test]
    fn fee_evidence_on_another_branch_refuses_zero_rake_reconstruction() {
        let mut data = fixture();
        let terminal = data.len() - HEADER;
        data[terminal + 56] = 1;
        for value in [5f32, 10., 10.] {
            data.extend(value.to_le_bytes());
        }
        let valid = Source::open(data.clone(), None).unwrap();
        resolver::check_payoffs(&valid).unwrap();
        data[terminal + HEADER..terminal + HEADER + 4].copy_from_slice(&4.9f32.to_le_bytes());
        let fee = Source::open(data, None).unwrap();
        assert!(resolver::check_payoffs(&fee)
            .unwrap_err()
            .contains("fee adjustment"));
    }

    #[test]
    fn single_action_on_an_omitted_street_does_not_need_strategy_bytes() {
        let src = Source::open(fixture(), None).unwrap();
        let mut node = src.node(2);
        node.street = 4;
        node.hands = COMBOS;
        let hand = Hand::parse("AsAh").unwrap();
        assert_eq!(src.policy(node, &hand).unwrap().codes, [65535]);
        node.children = 2;
        assert!(src.policy(node, &hand).is_none());
    }
}
