//! What Myvibes itself costs: CPU and memory of the app process and its descendants
//! (the WebView2 processes). No GPU figure: nothing reliable is available to read.

use crate::{CmdResult, err};
use serde::Serialize;
use std::sync::{Mutex, OnceLock};
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PerfSample {
    /// Share of the whole machine (100 % = every logical core busy).
    cpu_percent: f32,
    memory_mb: f64,
    processes: usize,
}

/// Sums memory (bytes) and CPU (%) over `root` and every process descending from it.
/// `procs`: (pid, parent pid, memory bytes, cpu %).
fn tree_totals(procs: &[(u32, Option<u32>, u64, f32)], root: u32) -> (u64, f32, usize) {
    let mut members = vec![root];
    // Parents may be listed after their children: grow the set until it stops changing.
    loop {
        let before = members.len();
        for (pid, parent, ..) in procs {
            if parent.is_some_and(|p| members.contains(&p)) && !members.contains(pid) {
                members.push(*pid);
            }
        }
        if members.len() == before {
            break;
        }
    }
    procs
        .iter()
        .filter(|(pid, ..)| members.contains(pid))
        .fold((0, 0.0, 0), |(m, c, n), (_, _, mem, cpu)| (m + mem, c + cpu, n + 1))
}

/// Kept between calls: CPU usage is the difference between two refreshes (the first sample reads 0 %).
static SYSTEM: OnceLock<Option<Mutex<System>>> = OnceLock::new();

fn sample() -> Result<PerfSample, String> {
    let sys = SYSTEM.get_or_init(|| System::new().ok().map(Mutex::new)).as_ref().ok_or("Mesures système indisponibles")?;
    let mut sys = sys.lock().unwrap_or_else(|e| e.into_inner());
    sys.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing().with_cpu().with_memory());
    let procs: Vec<(u32, Option<u32>, u64, f32)> = sys
        .processes()
        .iter()
        .map(|(pid, p)| (pid.as_u32(), p.parent().map(|q| q.as_u32()), p.memory(), p.cpu_usage()))
        .collect();
    let (mem, cpu, n) = tree_totals(&procs, std::process::id());
    let cores = std::thread::available_parallelism().map(|c| c.get()).unwrap_or(1) as f32;
    Ok(PerfSample { cpu_percent: cpu / cores, memory_mb: mem as f64 / (1024.0 * 1024.0), processes: n })
}

#[tauri::command]
pub async fn perf_sample() -> CmdResult<PerfSample> {
    tauri::async_runtime::spawn_blocking(sample).await.map_err(err)?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tree_totals_counts_descendants_only() {
        let procs = [(1, None, 100, 5.0), (2, Some(1), 50, 1.0), (3, Some(2), 25, 0.5), (9, None, 999, 50.0)];
        assert_eq!(tree_totals(&procs, 1), (175, 6.5, 3));
    }

    #[test]
    fn samples_this_process() {
        let s = sample().unwrap();
        assert!(s.memory_mb > 1.0 && s.processes >= 1, "{} Mo, {} processus", s.memory_mb, s.processes);
    }
}
