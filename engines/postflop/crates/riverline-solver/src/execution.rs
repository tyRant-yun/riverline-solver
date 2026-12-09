//! Execution policy only: game/profile/serialization identities stay unchanged.
use serde::Serialize;
use std::sync::OnceLock;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Execution {
    pub backend_id: &'static str,
    pub threads: usize,
    pub parallel_compiled: bool,
}
static EXECUTION: OnceLock<Execution> = OnceLock::new();

pub fn initialize() -> Result<(), String> {
    let threads = match std::env::var("RIVERLINE_SOLVER_THREADS") {
        Ok(text) => text
            .parse::<usize>()
            .map_err(|_| "invalid RIVERLINE_SOLVER_THREADS")?,
        Err(std::env::VarError::NotPresent) => 1,
        Err(_) => return Err("invalid RIVERLINE_SOLVER_THREADS encoding".into()),
    };
    let available = std::thread::available_parallelism()
        .map_err(|e| e.to_string())?
        .get();
    if threads == 0 || threads > available {
        return Err(format!("RIVERLINE_SOLVER_THREADS must be 1..={available}"));
    }
    #[cfg(feature = "parallel")]
    rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .build_global()
        .map_err(|e| e.to_string())?;
    #[cfg(not(feature = "parallel"))]
    if threads != 1 {
        return Err("parallel execution requires the parallel Cargo feature".into());
    }
    EXECUTION
        .set(Execution {
            backend_id: if threads > 1 {
                "upstream-dcfr-cpu-rayon/1"
            } else {
                "upstream-dcfr-cpu-single/1"
            },
            threads,
            parallel_compiled: cfg!(feature = "parallel"),
        })
        .map_err(|_| "execution already configured".into())
}
pub fn current() -> Result<&'static Execution, String> {
    EXECUTION
        .get()
        .ok_or_else(|| "execution not initialized".into())
}
