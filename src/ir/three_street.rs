//! Exact public flop topology and deal admission. No flop strategy is inferred here.
use super::{two_street::TurnTree, Kind, Rules, Tree};
use crate::cards::{Card, Combo};
use std::collections::BTreeMap;

struct Continuation {
    turn: Rules,
    nodes: usize,
}

pub struct FlopTree {
    pub flop: Tree,
    board: [Card; 3],
    mask: u64,
    river: Rules,
    by_paid: BTreeMap<u32, Option<Continuation>>,
    pub expanded_nodes: usize,
}

#[derive(Debug)]
pub struct TurnEdge {
    pub card: Card,
    pub matched_flop: u32,
    pub all_in: bool,
}

fn mask_add(mask: &mut u64, card: Card) -> Result<(), &'static str> {
    if card >= 52 || (*mask & (1u64 << card)) != 0 {
        return Err("repeated or invalid card");
    }
    *mask |= 1u64 << card;
    Ok(())
}
fn clone_rules(r: &Rules) -> Rules {
    Rules {
        pot: r.pot,
        stacks: r.stacks,
        minimum: r.minimum,
        raise_cap: r.raise_cap,
        bets: r.bets.clone(),
        raises: r.raises.clone(),
    }
}
impl FlopTree {
    pub fn board(&self) -> [Card; 3] {
        self.board
    }
    pub fn build(
        board: [Card; 3],
        flop: &Rules,
        turn: &Rules,
        river: &Rules,
        max_nodes: usize,
    ) -> Result<Self, String> {
        let mut mask = 0;
        for c in board {
            mask_add(&mut mask, c)?;
        }
        let flop_tree = Tree::build(flop)?;
        let mut expanded_nodes = flop_tree.nodes().len();
        if expanded_nodes > max_nodes {
            return Err("three-street public node budget exceeded".into());
        }
        let first = (0..52)
            .find(|c| mask & (1u64 << c) == 0)
            .ok_or("missing turn card")?;
        let mut by_paid = BTreeMap::<u32, Option<Continuation>>::new();
        for n in flop_tree.nodes() {
            if !matches!(n.kind, Kind::Showdown) {
                continue;
            }
            let matched = n.paid[0];
            if !by_paid.contains_key(&matched) {
                let stacks = flop.stacks.map(|s| s - matched);
                let c = if stacks.contains(&0) {
                    None
                } else {
                    let pot = u32::try_from(u64::from(flop.pot) + 2 * u64::from(matched))
                        .map_err(|_| "turn pot overflow")?;
                    let rules = Rules {
                        pot,
                        stacks,
                        ..clone_rules(turn)
                    };
                    let topology = TurnTree::build(
                        [board[0], board[1], board[2], first],
                        &rules,
                        river,
                        max_nodes / 49,
                    )?;
                    Some(Continuation {
                        turn: rules,
                        nodes: topology.expanded_nodes,
                    })
                };
                by_paid.insert(matched, c);
            }
            // An all-in terminal still has a turn chance node and 48 public river leaves.
            let per_turn = by_paid[&matched].as_ref().map_or(49, |c| c.nodes);
            expanded_nodes = expanded_nodes
                .checked_add(per_turn.checked_mul(49).ok_or("expanded count overflow")?)
                .ok_or("expanded count overflow")?;
            if expanded_nodes > max_nodes {
                return Err("three-street public node budget exceeded".into());
            }
        }
        Ok(Self {
            flop: flop_tree,
            board,
            mask,
            river: clone_rules(river),
            by_paid,
            expanded_nodes,
        })
    }
    pub fn turn_edge(&self, node: usize, card: Card) -> Option<TurnEdge> {
        let n = self.flop.nodes().get(node)?;
        if card >= 52 || self.mask & (1u64 << card) != 0 || !matches!(n.kind, Kind::Showdown) {
            return None;
        }
        let matched_flop = n.paid[0];
        Some(TurnEdge {
            card,
            matched_flop,
            all_in: self.by_paid.get(&matched_flop)?.is_none(),
        })
    }
    /// Expands the real board and preserves the ordered public history at the caller.
    /// None denotes an all-in continuation: deal two public cards with no more betting.
    pub fn turn_tree(&self, node: usize, card: Card) -> Result<Option<TurnTree>, String> {
        let e = self.turn_edge(node, card).ok_or("invalid turn edge")?;
        match &self.by_paid[&e.matched_flop] {
            None => Ok(None),
            Some(c) => Ok(Some(TurnTree::build(
                [self.board[0], self.board[1], self.board[2], e.card],
                &c.turn,
                &self.river,
                c.nodes,
            )?)),
        }
    }
    pub fn turn_probability(&self, card: Card, a: Combo, b: Combo) -> Result<f64, &'static str> {
        if card >= 52 || self.mask & (1u64 << card) != 0 {
            return Err("invalid turn card");
        }
        let mut mask = self.mask;
        for card in a.into_iter().chain(b) {
            mask_add(&mut mask, card)?;
        }
        Ok(if mask & (1u64 << card) == 0 {
            1. / 45.
        } else {
            0.
        })
    }
}
