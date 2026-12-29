use serde::Serialize;
use std::{
    process::Command,
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};
#[derive(Default, Serialize, Debug, Clone)]
pub struct Usage {
    pub ram_mib: f64,
    pub cpu_pct: Option<f32>,
    pub gpu_pct: Option<u32>,
    pub vram_mib: Option<u32>,
}
fn nvidia() -> Option<(u32, u32)> {
    let mut cmd = Command::new("nvidia-smi");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let out = cmd
        .args([
            "-i",
            "0",
            "--query-gpu=utilization.gpu,memory.used",
            "--format=csv,noheader,nounits",
        ])
        .output()
        .ok()?;
    let line = String::from_utf8(out.stdout).ok()?;
    let (a, b) = line.trim().split_once(',')?;
    Some((a.trim().parse().ok()?, b.trim().parse().ok()?))
}
pub fn measure<T>(server: Option<u32>, run: impl FnOnce() -> T) -> (T, Usage) {
    let mut ids = vec![Pid::from_u32(std::process::id())];
    if let Some(pid) = server {
        ids.push(Pid::from_u32(pid))
    }
    let (tx, rx) = mpsc::channel();
    let (ready, wait) = mpsc::channel();
    let handle = thread::spawn(move || {
        let mut s = System::new();
        let mut u = Usage::default();
        let start = Instant::now();
        let mut last = None;
        loop {
            s.refresh_processes_specifics(
                ProcessesToUpdate::Some(&ids),
                true,
                ProcessRefreshKind::nothing().with_memory().with_cpu(),
            );
            u.ram_mib = u.ram_mib.max(
                ids.iter()
                    .filter_map(|p| s.process(*p))
                    .map(|p| p.memory())
                    .sum::<u64>() as f64
                    / 1048576.,
            );
            if start.elapsed() >= sysinfo::MINIMUM_CPU_UPDATE_INTERVAL {
                let load = ids
                    .iter()
                    .filter_map(|p| s.process(*p))
                    .map(|p| p.cpu_usage())
                    .sum::<f32>();
                u.cpu_pct = Some(u.cpu_pct.unwrap_or_default().max(load));
            }
            if last.is_none_or(|i: Instant| i.elapsed() > Duration::from_secs(1)) {
                if let Some((gpu, vram)) = nvidia() {
                    u.gpu_pct = Some(u.gpu_pct.unwrap_or(0).max(gpu));
                    u.vram_mib = Some(u.vram_mib.unwrap_or(0).max(vram));
                }
                if last.is_none() {
                    let _ = ready.send(());
                }
                last = Some(Instant::now());
            }
            if !matches!(
                rx.recv_timeout(Duration::from_millis(250)),
                Err(mpsc::RecvTimeoutError::Timeout)
            ) {
                break;
            }
        }
        u
    });
    wait.recv().expect("monitor");
    let value = run();
    let _ = tx.send(());
    (value, handle.join().expect("monitor"))
}
