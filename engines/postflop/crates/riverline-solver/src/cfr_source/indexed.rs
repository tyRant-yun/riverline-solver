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
    /// Commit a fully prepared new snapshot. All fallible preparation precedes
    /// this step, so a rejected open cannot evict entries or change their LRU.
    fn commit(&mut self, candidate: Cached) -> Result<(), String> {
        if candidate.accounted > CAPACITY {
            return Err("indexed snapshot exceeds640MiB accounting cap".into());
        }
        while !self.entries.is_empty()
            && (self.entries.len() >= 2 || self.bytes() + candidate.accounted > CAPACITY)
        {
            self.entries.pop_front();
        }
        self.entries.push_back(candidate);
        self.opens += 1;
        Ok(())
    }
    fn opened(cached: &Cached, start: Instant, reused: bool) -> Value {
        let source = &cached.source;
        json!({"sourceSha256":source.sha,"bytes":source.bytes.len(),"nodes":source.index.len(),"coldIndexMs":start.elapsed().as_secs_f64()*1000.,
            "bigBlindSourceChips":source.bb,"smallBlindSourceChips":source.node(0).paid[1],"stackSourceChips":source.stack,
            "accountedBytes":cached.accounted,"blueprintV1Available":cached.blueprint.is_ok(),"unavailableReason":cached.blueprint.as_ref().err(),
            "snapshot":"immutable-in-memory-by-source-sha","validatedPathOnOpen":true,"reusedSnapshot":reused})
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
                // Reject oversized inputs before allocation. Keep resident entries
                // intact while staging ONE candidate; 640MiB is the committed
                // cache accounting cap, not a process/staging RSS limit.
                let len = std::fs::metadata(&source_path)
                    .map_err(|e| e.to_string())?
                    .len() as usize;
                if len > MAX_BYTES {
                    return Err("source exceeds512MiB".into());
                }
                let start = Instant::now();
                let source = load(&source_path, Some(&expected_sha256))?;
                // Even a same-SHA reopen must validate the requested file and
                // structure first. Only then reuse the original immutable snapshot
                // and refresh its recency; no second blueprint or eviction.
                if self
                    .entries
                    .iter()
                    .any(|cached| cached.source.sha == source.sha)
                {
                    let sha = source.sha.clone();
                    drop(source);
                    self.opens += 1;
                    return Ok(Self::opened(self.entry(&sha)?, start, true));
                }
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
                let candidate = Cached {
                    source,
                    blueprint: compiled,
                    accounted,
                };
                let response = Self::opened(&candidate, start, false);
                self.commit(candidate)?;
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
    struct Fixtures(std::path::PathBuf);
    impl Fixtures {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "riverline-cfr-index-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            std::fs::create_dir(&path).unwrap();
            Self(path)
        }
        fn source(&self, name: &str, tag: f32) -> (String, String) {
            let mut bytes = super::super::tests::fixture();
            bytes[FOOTER..FOOTER + 4].copy_from_slice(&tag.to_le_bytes());
            let path = self.0.join(name);
            std::fs::write(&path, &bytes).unwrap();
            (path.to_str().unwrap().into(), blueprint::sha(&bytes))
        }
    }
    impl Drop for Fixtures {
        fn drop(&mut self) {
            assert_eq!(self.0.parent(), Some(std::env::temp_dir().as_path()));
            std::fs::remove_dir_all(&self.0).unwrap();
        }
    }
    fn open(cache: &mut Cache, fixture: &(String, String)) -> Value {
        cache
            .execute(Command::Open {
                source_path: fixture.0.clone(),
                expected_sha256: fixture.1.clone(),
            })
            .unwrap()
    }
    fn signature(cache: &Cache) -> (Vec<String>, usize, usize) {
        (
            cache.entries.iter().map(|e| e.source.sha.clone()).collect(),
            cache.opens,
            cache.bytes(),
        )
    }
    fn query(cache: &mut Cache, sha: &str) -> Result<Value, String> {
        cache.execute(Command::Query {
            source_sha256: sha.into(),
            queries: vec![serde_json::from_value(json!({"path":[0]})).unwrap()],
        })
    }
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
    #[test]
    fn failed_open_preserves_full_cache_and_lru_for_wrong_sha_corrupt_missing_and_oversized_files()
    {
        let files = Fixtures::new();
        let a = files.source("a.cfr", 1.0);
        let b = files.source("b.cfr", 2.0);
        let corrupt = files.0.join("corrupt.cfr");
        std::fs::write(&corrupt, b"corrupt").unwrap();
        let large = files.0.join("oversized.cfr");
        std::fs::File::create(&large)
            .unwrap()
            .set_len(MAX_BYTES as u64 + 1)
            .unwrap();
        let mut cache = Cache::default();
        open(&mut cache, &a);
        open(&mut cache, &b);
        let cases = vec![
            (a.0.clone(), "0".repeat(64)),
            (b.0.clone(), a.1.clone()),
            (corrupt.to_str().unwrap().into(), blueprint::sha(b"corrupt")),
            (
                files.0.join("missing.cfr").to_str().unwrap().into(),
                a.1.clone(),
            ),
            (large.to_str().unwrap().into(), a.1.clone()),
        ];
        for (source_path, expected_sha256) in cases {
            let before = signature(&cache);
            assert!(cache
                .execute(Command::Open {
                    source_path,
                    expected_sha256
                })
                .is_err());
            assert_eq!(signature(&cache), before);
            assert!(query(&mut cache, &a.1).unwrap()["queries"][0]["ok"]
                .as_bool()
                .unwrap());
            assert!(query(&mut cache, &b.1).unwrap()["queries"][0]["ok"]
                .as_bool()
                .unwrap());
            assert_eq!(signature(&cache), before);
        }
    }
    #[test]
    fn validated_duplicate_reuses_snapshot_and_only_successful_new_source_evicts_lru() {
        let files = Fixtures::new();
        let a = files.source("a.cfr", 1.0);
        let b = files.source("b.cfr", 2.0);
        let c = files.source("c.cfr", 3.0);
        let mut cache = Cache::default();
        open(&mut cache, &a);
        open(&mut cache, &b);
        let bytes = cache.bytes();
        let duplicate = open(&mut cache, &a);
        assert_eq!(duplicate["reusedSnapshot"], true);
        assert_eq!(duplicate["validatedPathOnOpen"], true);
        assert_eq!(cache.entries.len(), 2);
        assert_eq!(cache.bytes(), bytes);
        assert_eq!(signature(&cache).0, vec![b.1.clone(), a.1.clone()]);
        open(&mut cache, &c);
        assert_eq!(signature(&cache).0, vec![a.1.clone(), c.1.clone()]);
        assert!(cache.bytes() <= CAPACITY);
        assert!(query(&mut cache, &b.1).is_err());
        assert!(query(&mut cache, &a.1).is_ok());
        assert!(query(&mut cache, &c.1).is_ok());
    }
    #[test]
    fn accounted_capacity_rejection_is_transactional_and_successful_commit_keeps_both_limits() {
        let files = Fixtures::new();
        let a = files.source("a.cfr", 1.0);
        let b = files.source("b.cfr", 2.0);
        let c = files.source("c.cfr", 3.0);
        let mut cache = Cache::default();
        open(&mut cache, &a);
        open(&mut cache, &b);
        let before = signature(&cache);
        let candidate = || Cached {
            source: load(&c.0, Some(&c.1)).unwrap(),
            blueprint: Err("synthetic accounting test".into()),
            accounted: CAPACITY + 1,
        };
        assert!(cache.commit(candidate()).is_err());
        assert_eq!(signature(&cache), before);
        let mut value = candidate();
        value.accounted = CAPACITY;
        cache.commit(value).unwrap();
        assert_eq!(cache.entries.len(), 1);
        assert_eq!(cache.bytes(), CAPACITY);
        assert_eq!(signature(&cache).0, vec![c.1]);
    }
}
