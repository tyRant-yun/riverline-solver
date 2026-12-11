use crate::{mix, Action, Kind, Solver};

impl Solver {
    /// Versioned snapshot of a standalone river, with no invented prior street.
    pub fn write_river_reference(
        &self,
        mut out: impl std::io::Write,
        rounds: usize,
        ev: [f64; 2],
        br: [f64; 2],
        score: f64,
    ) -> Result<(), String> {
        use crate::cards::label;
        let board = self.board;
        let write = (|| -> std::io::Result<()> {
            writeln!(out, "river-policy\t2\t{rounds}")?;
            writeln!(out, "game\t{}", self.tree.pot)?;
            for c in board {
                writeln!(out, "board\t{c}")?;
            }
            for (seat, hands) in self.hands.iter().enumerate() {
                for (i, h) in hands.iter().enumerate() {
                    writeln!(out, "hand\t{seat}\t{i}\t{}\t{}", label(h.combo), h.weight)?;
                }
            }
            let half = f64::from(self.tree.pot) / 2.;
            for (i, n) in self.tree.nodes().iter().enumerate() {
                match n.kind {
                    Kind::Decision(seat) => {
                        writeln!(out, "act\t{i}\triver\t{seat}")?;
                        for (a, child) in &n.edges {
                            let action = match a {
                                Action::Check => "Check".into(),
                                Action::Fold => "Fold".into(),
                                Action::Call => "Call".into(),
                                Action::Bet(to) => format!("Bet({to})"),
                                Action::Raise(to) => format!("Raise({to})"),
                            };
                            writeln!(out, "action\t{i}\t{child}\t{action}")?;
                        }
                        for (h, row) in self.sum[i].iter().enumerate() {
                            write!(out, "policy\t{i}\t{h}")?;
                            for p in mix(row) {
                                write!(out, "\t{p}")?;
                            }
                            writeln!(out)?;
                        }
                    }
                    Kind::Folded(p) => {
                        writeln!(out, "fold\t{i}\t{p}\t{}", half + f64::from(n.paid[p]))?
                    }
                    Kind::Showdown => writeln!(
                        out,
                        "show\t{i}\t{}\t{}",
                        board[4],
                        half + f64::from(n.paid[0])
                    )?,
                }
            }
            writeln!(
                out,
                "values\t{}\t{}\t{}\t{}\t{score}",
                ev[0], ev[1], br[0], br[1]
            )?;
            out.flush()
        })();
        write.map_err(|e| e.to_string())
    }
}
