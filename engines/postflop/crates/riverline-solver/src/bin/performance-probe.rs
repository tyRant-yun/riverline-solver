//! Isolated timing backend: never used by the product worker or default release.
use postflop_solver::*;
use riverline_solver::{flop, general_postflop, turn};
use serde_json::{json, Value};
use std::{env, fs, time::Instant};
#[path = "performance_probe/page.rs"]
mod page;
#[path = "performance_probe/seed.rs"]
mod seed;

#[cfg(feature = "experimental-allocator")]
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

#[cfg(windows)]
fn peak_working_set() -> Option<usize> {
    #[repr(C)]
    struct Counters {
        size: u32,
        faults: u32,
        sizes: [usize; 9],
    }
    #[link(name = "psapi")]
    extern "system" {
        fn GetProcessMemoryInfo(process: isize, counters: *mut Counters, size: u32) -> i32;
    }
    let mut counters = Counters {
        size: std::mem::size_of::<Counters>() as u32,
        faults: 0,
        sizes: [0; 9],
    };
    // Windows pseudo handle -1 denotes the current process; the API initializes
    // exactly the repr(C) PROCESS_MEMORY_COUNTERS_EX buffer of the provided size.
    let ok =
        unsafe { GetProcessMemoryInfo(-1, &mut counters, std::mem::size_of::<Counters>() as u32) };
    (ok != 0).then_some(counters.sizes[0])
}
#[cfg(not(windows))]
fn peak_working_set() -> Option<usize> {
    None
}

fn run() -> Result<(), String> {
    let args: Vec<String> = env::args().collect();
    if args.len() == 5 && args[1] == "page" {
        return page::run(&args[2], &args[3], &args[4]);
    }
    if args.len() == 4 && args[1] == "query" {
        if std::path::Path::new(&args[3]).exists() {
            return Err("refusing to overwrite query output".into());
        }
        let start = Instant::now();
        let (mut game, memo): (PostFlopGame, String) =
            load_data_from_file(&args[2], Some(4 * 1024 * 1024 * 1024))?;
        if memo != "riverline-performance-experiment/1" {
            return Err("not a performance experiment artifact".into());
        }
        let load_ms = start.elapsed().as_secs_f64() * 1000.;
        let phase = Instant::now();
        let root = turn::query_turn(&mut game, &[])?;
        let result = json!({"memo":memo,"root":root,"loadMs":load_ms,"queryMs":phase.elapsed().as_secs_f64()*1000.,"peakWorkingSetBytes":peak_working_set()});
        return fs::write(
            &args[3],
            serde_json::to_vec(&result).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string());
    }
    if args.len() != 4 && args.len() != 5 {
        return Err(
            "performance-probe INPUT OUTPUT CHECK_INTERVAL [SEED] | query NATIVE OUTPUT".into(),
        );
    }
    if std::path::Path::new(&args[2]).exists()
        || std::path::Path::new(&format!("{}.native", args[2])).exists()
    {
        return Err("refusing to overwrite experiment output".into());
    }
    let interval: u32 = args[3].parse().map_err(|_| "invalid interval")?;
    if interval == 0 {
        return Err("interval must be positive".into());
    }
    let all = Instant::now();
    let bytes = fs::read(&args[1]).map_err(|e| e.to_string())?;
    let value: Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    if value
        .get("locks")
        .and_then(Value::as_array)
        .is_some_and(|locks| !locks.is_empty())
    {
        return Err("strategy locks are not supported by the performance experiment".into());
    }
    let mut game = match value["schemaVersion"].as_u64() {
        Some(5 | 6) => {
            flop::build_flop(&serde_json::from_value(value.clone()).map_err(|e| e.to_string())?)?
        }
        Some(3 | 4) => {
            turn::build_turn(&serde_json::from_value(value.clone()).map_err(|e| e.to_string())?)?
        }
        Some(8 | 9) => {
            let input = serde_json::from_value(value.clone()).map_err(|e| e.to_string())?;
            if value["schemaVersion"] == 9 {
                general_postflop::build_compressed_postflop(&input)?
            } else {
                general_postflop::build_general_postflop(&input)?
            }
        }
        Some(1) => riverline_solver::build(
            &serde_json::from_value(value.clone()).map_err(|e| e.to_string())?,
        )?,
        _ => return Err("unsupported benchmark schema".into()),
    };
    let build_ms = all.elapsed().as_secs_f64() * 1000.;
    let compressed = value["schemaVersion"] == 9;
    let memory = if compressed {
        game.memory_usage().1
    } else {
        game.memory_usage().0
    };
    let limits: riverline_solver::Limits =
        serde_json::from_value(value["limits"].clone()).map_err(|e| e.to_string())?;
    if memory > limits.max_memory_bytes {
        return Err("allocation exceeds input budget".into());
    }
    let phase = Instant::now();
    game.allocate_memory(compressed);
    let allocate_ms = phase.elapsed().as_secs_f64() * 1000.;
    let phase = Instant::now();
    let seed_model = if args.len() == 5 {
        Some(seed::apply(&game, &bytes, &args[4])?)
    } else {
        None
    };
    let seed_import_ms = phase.elapsed().as_secs_f64() * 1000.;
    let phase = Instant::now();
    let mut exploitability = compute_exploitability(&game);
    let mut quality_ms = phase.elapsed().as_secs_f64() * 1000.;
    let mut cfr_ms = 0.;
    let mut iterations = 0;
    while iterations < limits.max_iterations && exploitability > limits.target_exploitability {
        if all.elapsed().as_secs() >= limits.max_seconds {
            break;
        }
        let phase = Instant::now();
        solve_step(&game, iterations);
        cfr_ms += phase.elapsed().as_secs_f64() * 1000.;
        iterations += 1;
        if iterations % interval == 0 || iterations == limits.max_iterations {
            let phase = Instant::now();
            exploitability = compute_exploitability(&game);
            quality_ms += phase.elapsed().as_secs_f64() * 1000.;
            eprintln!(
                "{}",
                json!({"iterations":iterations,"exploitability":exploitability,"elapsedMs":all.elapsed().as_millis()})
            );
        }
    }
    // A time stop between scheduled checks still receives a current final check.
    if iterations % interval != 0 && iterations != limits.max_iterations {
        let phase = Instant::now();
        exploitability = compute_exploitability(&game);
        quality_ms += phase.elapsed().as_secs_f64() * 1000.;
    }
    let phase = Instant::now();
    let ev = compute_current_ev(&game);
    finalize(&mut game);
    let finalize_ms = phase.elapsed().as_secs_f64() * 1000.;
    let phase = Instant::now();
    let root = turn::query_turn(&mut game, &[])?;
    let mut samples = vec![];
    for index in 0..root.actions.len() {
        samples.push(turn::query_turn(
            &mut game,
            &[turn::Step::Action { index }],
        )?);
    }
    let query_ms = phase.elapsed().as_secs_f64() * 1000.;
    let phase = Instant::now();
    let native = format!("{}.native", args[2]);
    if std::path::Path::new(&native).exists() {
        return Err("refusing to overwrite native result".into());
    }
    save_data_to_file(&game, "riverline-performance-experiment/1", &native, None)?;
    let save_ms = phase.elapsed().as_secs_f64() * 1000.;
    let output = json!({"backend":if cfg!(feature="experimental-parallel") {"dcfr-rayon-experiment/1"} else {"dcfr-baseline-probe/1"},
        "input":value,"iterations":iterations,"exploitability":exploitability,"qualityReached":exploitability <= limits.target_exploitability,"seedModelSha256":seed_model,
        "stopReason":if exploitability <= limits.target_exploitability {"quality-target"} else if iterations == limits.max_iterations {"iteration-limit"} else {"time-limit"},"peakWorkingSetBytes":peak_working_set(),
        "centeredRootEv":ev,"memoryBytes":memory,"phasesMs":{"buildPrecompute":build_ms,"allocate":allocate_ms,"seedImport":seed_import_ms,"cfr":cfr_ms,"quality":quality_ms,"evFinalize":finalize_ms,"query":query_ms,"save":save_ms},
        "elapsedMs":all.elapsed().as_secs_f64()*1000.,"privateCards":root.private_cards,"sampleNodes":std::iter::once(&root).chain(samples.iter()).collect::<Vec<_>>(),"root":root,"native":native,
        "allocator":if cfg!(feature="experimental-allocator") {"mimalloc-0.1.48"} else {"system"},"threads":env::var("RAYON_NUM_THREADS").ok()});
    fs::write(
        &args[2],
        serde_json::to_vec(&output).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())
}
fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
