use std::{
    io::Write,
    sync::{OnceLock, mpsc},
    time::{SystemTime, UNIX_EPOCH},
};
static LOG: OnceLock<mpsc::SyncSender<(&'static str, u128)>> = OnceLock::new();
pub fn start() {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let path = exe.with_file_name("flight-performance.log");
    let (tx, rx) = mpsc::sync_channel(64);
    let _ = LOG.set(tx);
    std::thread::spawn(move || {
        let mut last = std::collections::HashMap::new();
        for (kind, ms) in rx {
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs();
            if last.insert(kind, now) == Some(now) {
                continue;
            }
            if path.metadata().is_ok_and(|m| m.len() > 1024 * 1024) {
                let _ = std::fs::rename(&path, path.with_extension("previous"));
            }
            if let Ok(mut file) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&path)
            {
                let _ = writeln!(file, "{now} pid={} {kind} ms={ms}", std::process::id());
            }
        }
    });
}
pub fn record(kind: &'static str, ms: u128) {
    if let Some(tx) = LOG.get() {
        let _ = tx.try_send((kind, ms));
    }
}
