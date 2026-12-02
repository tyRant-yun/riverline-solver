//! Single-process immutable snapshots. At most two entries / 640MiB accounted.
use super::*;
use std::{
    collections::VecDeque,
    io::{self, BufRead, Write},
    path::Path,
    time::Instant,
};
const CAPACITY: usize = 640 * 1024 * 1024;
const MAX_LINE: usize = 1024 * 1024;

#[derive(Deserialize)]
#[serde(
    tag = "operation",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
enum Command {
    Open {
        source_path: String,
        expected_sha256: String,
    },
    Query {
        source_sha256: String,
        queries: Vec<Query>,
    },
    Handoff {
        source_sha256: String,
        path: Vec<Value>,
        board: Vec<String>,
    },
    Stats {},
    Close {
        source_sha256: String,
    },
}
struct Cached {
    source: Source,
    blueprint: Result<Value, String>,
    accounted: usize,
}
#[derive(Default)]
struct Cache {
    entries: VecDeque<Cached>,
    opens: usize,
}
impl Cache {
    fn bytes(&self) -> usize {
        self.entries.iter().map(|c| c.accounted).sum()
    }
    fn entry(&mut self, sha: &str) -> Result<&Cached, String> {
        let position = self
            .entries
            .iter()
            .position(|c| c.source.sha == sha)
            .ok_or("source-not-open-or-evicted")?;
        let value = self.entries.remove(position).unwrap();
        self.entries.push_back(value);
        Ok(self.entries.back().unwrap())
    }
    fn execute(&mut self, command: Command) -> Result<Value, String> {
        match command {
            Command::Open {
                source_path,
                expected_sha256,
            } => {
                if source_path.len() > 32768 {
                    return Err("source path too long".into());
                }
                // Reserve a worst-case index before reading; no unbounded cache growth.
                let len = std::fs::metadata(&source_path)
                    .map_err(|e| e.to_string())?
                    .len() as usize;
                if len > MAX_BYTES {
                    return Err("source exceeds512MiB".into());
                }
                while !self.entries.is_empty()
                    && (self.entries.len() >= 2 || self.bytes() + len + 64 * 1024 * 1024 > CAPACITY)
                {
                    self.entries.pop_front();
                }
                let start = Instant::now();
                let source = load(&source_path, Some(&expected_sha256))?;
                let request = blueprint::ExportRequest {
                    expected_sha256: source.sha.clone(),
                    schema_sha256: blueprint::SCHEMA_SHA.into(),
                    id: "indexed-snapshot".into(),
                    label: Path::new(&source_path)
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned(),
                    source_kind: "cfr-candidate".into(),
                    zero_rake_assumed: true,
                };
                let compiled = blueprint::compile(&source, &request);
                let accounted = source.bytes.capacity()
                    + source.index.capacity() * std::mem::size_of::<Entry>()
                    + compiled
                        .as_ref()
                        .map_or(0, |b| serde_json::to_vec(b).unwrap().len() * 8);
                if accounted > CAPACITY {
                    return Err("indexed snapshot exceeds640MiB accounting cap".into());
                }
                self.entries.retain(|c| c.source.sha != source.sha);
                while self.bytes() + accounted > CAPACITY {
                    self.entries.pop_front();
                }
                let response = json!({"sourceSha256":source.sha,"bytes":source.bytes.len(),"nodes":source.index.len(),"coldIndexMs":start.elapsed().as_secs_f64()*1000.,
                    "bigBlindSourceChips":source.bb,"smallBlindSourceChips":source.node(0).paid[1],"stackSourceChips":source.stack,
                    "accountedBytes":accounted,"blueprintV1Available":compiled.is_ok(),"unavailableReason":compiled.as_ref().err(),"snapshot":"immutable-in-memory-by-source-sha"});
                self.entries.push_back(Cached {
                    source,
                    blueprint: compiled,
                    accounted,
                });
                self.opens += 1;
                Ok(response)
            }
            Command::Query {
                source_sha256,
                queries,
            } => {
                if queries.len() > 64 {
                    return Err("batch exceeds64 queries".into());
                }
                let source = &self.entry(&source_sha256)?.source;
                Ok(
                    json!({"sourceSha256":source.sha,"queries":queries.iter().map(|q|match source.query(q){Ok(node)=>json!({"ok":true,"node":node}),Err(error)=>json!({"ok":false,"error":error})}).collect::<Vec<_>>()}),
                )
            }
            Command::Handoff {
                source_sha256,
                path,
                board,
            } => {
                let entry = self.entry(&source_sha256)?;
                let value = entry.blueprint.as_ref().map_err(Clone::clone)?;
                blueprint::handoff(value, &path, &board)
            }
            Command::Stats {} => Ok(
                json!({"entries":self.entries.len(),"accountedBytes":self.bytes(),"capacityBytes":CAPACITY,"maxEntries":2,"opens":self.opens}),
            ),
            Command::Close { source_sha256 } => {
                self.entries.retain(|c| c.source.sha != source_sha256);
                Ok(json!({"entries":self.entries.len(),"accountedBytes":self.bytes()}))
            }
        }
    }
}
pub(crate) fn serve() -> Result<(), String> {
    let input = io::stdin();
    let mut input = input.lock();
    let mut output = io::BufWriter::new(io::stdout().lock());
    let mut cache = Cache::default();
    loop {
        let mut bytes = Vec::new();
        let n = input
            .by_ref()
            .take(MAX_LINE as u64 + 1)
            .read_until(b'\n', &mut bytes)
            .map_err(|e| e.to_string())?;
        if n == 0 {
            return Ok(());
        }
        if n > MAX_LINE {
            writeln!(
                output,
                "{}",
                json!({"ok":false,"error":"request exceeds1MiB"})
            )
            .map_err(|e| e.to_string())?;
            return Ok(());
        }
        let result = serde_json::from_slice(&bytes)
            .map_err(|e| e.to_string())
            .and_then(|command| cache.execute(command));
        let response = match result {
            Ok(data) => json!({"ok":true,"data":data}),
            Err(error) => json!({"ok":false,"error":error}),
        };
        writeln!(output, "{response}")
            .and_then(|_| output.flush())
            .map_err(|e| e.to_string())?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_cache_errors_do_not_invent_sources_or_empty_ranges() {
        let mut c = Cache::default();
        assert!(c
            .execute(Command::Handoff {
                source_sha256: "absent".into(),
                path: vec![],
                board: vec![]
            })
            .unwrap_err()
            .contains("not-open"));
        let stats = c.execute(Command::Stats {}).unwrap();
        assert_eq!(stats["entries"], 0);
        assert_eq!(stats["maxEntries"], 2);
        assert!(
            serde_json::from_value::<Command>(json!({"operation":"stats","unexpected":0})).is_err()
        );
    }
}
