//! Bounded exact-deal turn/river training. This is a numerical reference, not the production traversal.
use crate::cards::{mask, rank, Card, Combo};
use crate::ir::{two_street::TurnTree, Kind, Tree};
use crate::turn_policy::{checked_hands, evaluate, PublicNode, Values};

type Hand = (Combo, f64);
enum Node {
    Act {
        site: PublicNode,
        actor: usize,
        edges: Vec<usize>,
    },
    Chance(Vec<(Card, usize)>),
    Fold {
        seat: usize,
        amount: f64,
    },
    Show {
        card: Card,
        amount: f64,
    },
}
struct Deal {
    hands: [usize; 2],
    blocked: u64,
    mass: f64,
    score: [i8; 52],
}

pub struct TurnTrainer<'a> {
    model: &'a TurnTree,
    hands: [Vec<Hand>; 2],
    nodes: Vec<Node>,
    deals: Vec<Deal>,
    regret: Vec<Vec<f64>>,
    sum: Vec<Vec<f64>>,
    rounds: usize,
    budget: usize,
}

fn compile(model: &TurnTree, nodes: &mut Vec<Node>, tree: &Tree, site: PublicNode) -> usize {
    let (idx, river) = match site {
        PublicNode::Turn(i) => (i, None),
        PublicNode::River {
            turn_terminal,
            card,
            node,
        } => (node, Some((turn_terminal, card))),
    };
    let id = nodes.len();
    nodes.push(Node::Chance(Vec::new()));
    let n = &tree.nodes()[idx];
    let half = f64::from(tree.pot) / 2.;
    nodes[id] = match n.kind {
        Kind::Decision(actor) => {
            let edges = n
                .edges
                .iter()
                .map(|&(_, node)| {
                    let next = match river {
                        None => PublicNode::Turn(node),
                        Some((turn_terminal, card)) => PublicNode::River {
                            turn_terminal,
                            card,
                            node,
                        },
                    };
                    compile(model, nodes, tree, next)
                })
                .collect();
            Node::Act { site, actor, edges }
        }
        Kind::Folded(seat) => Node::Fold {
            seat,
            amount: half + f64::from(n.paid[seat]),
        },
        Kind::Showdown => match river {
            Some((_, card)) => Node::Show {
                card,
                amount: half + f64::from(n.paid[0]),
            },
            None => Node::Chance(
                (0..52)
                    .filter_map(|card| {
                        model.river_edge(idx, card).map(|edge| {
                            let child = if let Some(r) = edge.betting {
                                compile(
                                    model,
                                    nodes,
                                    r,
                                    PublicNode::River {
                                        turn_terminal: idx,
                                        card,
                                        node: 0,
                                    },
                                )
                            } else {
                                let child = nodes.len();
                                nodes.push(Node::Show {
                                    card,
                                    amount: half + f64::from(edge.matched_turn),
                                });
                                child
                            };
                            (card, child)
                        })
                    })
                    .collect(),
            ),
        },
    };
    id
}

fn walk(
    nodes: &[Node],
    idx: usize,
    d: &Deal,
    chance: f64,
    reach: [f64; 2],
    profile: &[Vec<f64>],
    delta: &mut [Vec<f64>],
    sum: &mut [Vec<f64>],
    t: f64,
    active: Option<usize>,
) -> f64 {
    match &nodes[idx] {
        Node::Fold { seat, amount } => {
            if *seat == 0 {
                -*amount
            } else {
                *amount
            }
        }
        Node::Show { card, amount } => *amount * f64::from(d.score[*card as usize]),
        Node::Chance(edges) => edges
            .iter()
            .filter(|(card, _)| d.blocked & (1u64 << card) == 0)
            .map(|(_, next)| {
                walk(
                    nodes,
                    *next,
                    d,
                    chance / 44.,
                    reach,
                    profile,
                    delta,
                    sum,
                    t,
                    active,
                ) / 44.
            })
            .sum(),
        Node::Act { actor, edges, .. } => {
            let p = *actor;
            let k = edges.len();
            let off = d.hands[p] * k;
            let probs = &profile[idx][off..off + k];
            let mut child = Vec::with_capacity(k);
            for (&next, &prob) in edges.iter().zip(probs) {
                let mut next_reach = reach;
                next_reach[p] *= prob;
                child.push(walk(
                    nodes, next, d, chance, next_reach, profile, delta, sum, t, active,
                ));
            }
            let mean: f64 = child.iter().zip(probs).map(|(v, p)| v * p).sum();
            let sign = if p == 0 { 1. } else { -1. };
            if active.is_none_or(|seat| seat == p) {
                for a in 0..k {
                    delta[idx][off + a] +=
                        sign * d.mass * chance * reach[1 - p] * (child[a] - mean);
                    // Private/chance multiplicity is fixed across rounds and
                    // normalizes out of the exported average policy.
                    sum[idx][off + a] += t * d.mass * chance * reach[p] * probs[a];
                }
            }
            mean
        }
    }
}

fn normalize(row: &[f64]) -> Vec<f64> {
    let total: f64 = row.iter().sum();
    if total > 0. {
        row.iter().map(|x| x / total).collect()
    } else {
        vec![1. / row.len() as f64; row.len()]
    }
}
impl<'a> TurnTrainer<'a> {
    pub fn new(model: &'a TurnTree, input: [&[Hand]; 2], budget: usize) -> Result<Self, String> {
        let mask_board = model.board.iter().fold(0u64, |m, c| m | (1u64 << c));
        let hands = [
            checked_hands(input[0], mask_board)?,
            checked_hands(input[1], mask_board)?,
        ];
        let cost = hands[0]
            .len()
            .checked_mul(hands[1].len())
            .and_then(|n| n.checked_mul(model.expanded_nodes))
            .ok_or("pair-node count overflow")?;
        if cost > budget {
            return Err("turn trainer pair-node budget exceeded".into());
        }
        let mut deals = Vec::new();
        for (i, &(a, wa)) in hands[0].iter().enumerate() {
            for (j, &(b, wb)) in hands[1].iter().enumerate() {
                if mask(a) & mask(b) != 0 {
                    continue;
                }
                let blocked = mask_board | mask(a) | mask(b);
                let mass = wa * wb;
                if mass == 0. {
                    return Err("positive joint reach underflow".into());
                }
                let mut score = [0; 52];
                for c in 0..52 {
                    if blocked & (1u64 << c) == 0 {
                        let [w, x, y, z] = model.board;
                        let board = [w, x, y, z, c];
                        score[c as usize] = rank(board, a).cmp(&rank(board, b)) as i8;
                    }
                }
                deals.push(Deal {
                    hands: [i, j],
                    blocked,
                    mass,
                    score,
                });
            }
        }
        if deals.is_empty() {
            return Err("no compatible positive deal mass".into());
        }
        let mut nodes = Vec::new();
        compile(model, &mut nodes, &model.turn, PublicNode::Turn(0));
        let regret: Vec<_> = nodes
            .iter()
            .map(|n| match n {
                Node::Act { actor, edges, .. } => vec![0.; hands[*actor].len() * edges.len()],
                _ => Vec::new(),
            })
            .collect();
        Ok(Self {
            model,
            hands,
            nodes,
            deals,
            sum: regret.clone(),
            regret,
            rounds: 0,
            budget,
        })
    }

    /// Simultaneous regret matching+ with linearly weighted averaging.
    /// Clamp only after reducing all legal private deals.
    pub fn train(&mut self, rounds: usize) {
        for _ in 0..rounds {
            self.rounds += 1;
            self.advance_seat(None);
        }
    }

    /// Research-only schedule. Rebuild the policy after one seat updates and
    /// charge both exact-deal traversals to the same native work envelope.
    pub fn train_alternating_reference(&mut self, rounds: usize) {
        for _ in 0..rounds {
            self.rounds += 1;
            self.advance_seat(Some(0));
            self.advance_seat(Some(1));
        }
    }

    fn advance_seat(&mut self, active: Option<usize>) {
        let profile: Vec<Vec<f64>> = self
            .nodes
            .iter()
            .enumerate()
            .map(|(i, n)| match n {
                Node::Act { edges, .. } => self.regret[i]
                    .chunks(edges.len())
                    .flat_map(normalize)
                    .collect(),
                _ => Vec::new(),
            })
            .collect();
        let mut delta: Vec<_> = self.regret.iter().map(|r| vec![0.; r.len()]).collect();
        for d in &self.deals {
            walk(
                &self.nodes,
                0,
                d,
                1.,
                [1.; 2],
                &profile,
                &mut delta,
                &mut self.sum,
                self.rounds as f64,
                active,
            );
        }
        for (r, d) in self.regret.iter_mut().zip(delta) {
            for (x, y) in r.iter_mut().zip(d) {
                *x = (*x + y).max(0.);
            }
        }
    }

    pub fn rounds(&self) -> usize {
        self.rounds
    }
    pub fn policy_rows(&self) -> impl Iterator<Item = (PublicNode, usize, Combo, Vec<f64>)> + '_ {
        self.nodes.iter().enumerate().flat_map(|(i, n)| {
            let (site, actor, width) = match n {
                Node::Act { site, actor, edges } => (*site, *actor, edges.len()),
                _ => (PublicNode::Turn(0), 0, 1),
            };
            self.sum[i]
                .chunks(width)
                .zip(&self.hands[actor])
                .map(move |(row, &(hand, _))| (site, actor, hand, normalize(row)))
        })
    }
    pub fn audit(&self) -> Result<Values, String> {
        let rows: std::collections::BTreeMap<_, _> = self
            .policy_rows()
            .map(|(n, p, c, row)| ((n, p, c), row))
            .collect();
        evaluate(
            self.model,
            [&self.hands[0], &self.hands[1]],
            &|n, p, c, _| rows.get(&(n, p, c)).cloned().unwrap_or_default(),
            self.budget,
        )
    }
}
impl TurnTrainer<'_> {
    /// Neutral diagnostic snapshot. This is not a product archive or resumable solver state.
    pub fn write_reference(&self, mut out: impl std::io::Write) -> Result<(), String> {
        use crate::cards::label;
        let values = self.audit()?;
        let result = (|| -> std::io::Result<()> {
            writeln!(out, "turn-policy\t2\t{}", self.rounds)?;
            writeln!(out, "game\t{}", self.model.turn.pot)?;
            for card in self.model.board {
                writeln!(out, "board\t{card}")?;
            }
            for (seat, hands) in self.hands.iter().enumerate() {
                for (i, &(h, w)) in hands.iter().enumerate() {
                    writeln!(out, "hand\t{seat}\t{i}\t{}\t{w}", label(h))?;
                }
            }
            for (idx, node) in self.nodes.iter().enumerate() {
                match node {
                    Node::Act { site, actor, edges } => {
                        let street = if matches!(site, PublicNode::Turn(_)) {
                            "turn"
                        } else {
                            "river"
                        };
                        writeln!(out, "act\t{idx}\t{street}\t{actor}")?;
                        let shape = match *site {
                            PublicNode::Turn(i) => &self.model.turn.nodes()[i],
                            PublicNode::River {
                                turn_terminal,
                                card,
                                node,
                            } => {
                                let edge = self
                                    .model
                                    .river_edge(turn_terminal, card)
                                    .expect("compiled river edge");
                                &edge.betting.expect("compiled betting tree").nodes()[node]
                            }
                        };
                        for (&child, &(action, _)) in edges.iter().zip(&shape.edges) {
                            use crate::ir::Action;
                            let label = match action {
                                Action::Check => "Check".into(),
                                Action::Fold => "Fold".into(),
                                Action::Call => "Call".into(),
                                Action::Bet(to) => format!("Bet({to})"),
                                Action::Raise(to) => format!("Raise({to})"),
                            };
                            writeln!(out, "action\t{idx}\t{child}\t{label}")?;
                        }
                        for (h, p) in self.sum[idx].chunks(edges.len()).enumerate() {
                            write!(out, "policy\t{idx}\t{h}")?;
                            for prob in normalize(p) {
                                write!(out, "\t{prob}")?;
                            }
                            writeln!(out)?;
                        }
                    }
                    Node::Chance(edges) => {
                        writeln!(out, "chance\t{idx}")?;
                        for (c, j) in edges {
                            writeln!(out, "deal\t{idx}\t{c}\t{j}")?;
                        }
                    }
                    Node::Fold { seat, amount } => writeln!(out, "fold\t{idx}\t{seat}\t{amount}")?,
                    Node::Show { card, amount } => writeln!(out, "show\t{idx}\t{card}\t{amount}")?,
                }
            }
            writeln!(
                out,
                "values\t{}\t{}\t{}\t{}\t{}",
                values.ev[0],
                values.ev[1],
                values.best_response[0],
                values.best_response[1],
                values.half_nashconv
            )?;
            out.flush()
        })();
        result.map_err(|e| e.to_string())
    }
}
