//! Bounded per-request phase diagnostics for instrumented builds only.
//!
//! Enabled by `DIAG_EVENTS_PATH`: every event is one JSON object per line appended
//! to that file. Events carry durations, counts, sequence numbers, fixed labels and
//! SQLSTATE codes only — never identifiers, keys, payloads or SQL text. When the
//! variable is unset every entry point is a no-op.

use std::io::Write;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

static SINK: OnceLock<Option<Mutex<std::io::BufWriter<std::fs::File>>>> = OnceLock::new();
static SEQ: AtomicU64 = AtomicU64::new(0);

fn unix_ms() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64() * 1e3)
        .unwrap_or(0.0)
}

fn sink() -> Option<&'static Mutex<std::io::BufWriter<std::fs::File>>> {
    SINK
        .get_or_init(|| {
            let path = std::env::var_os("DIAG_EVENTS_PATH")?;
            let file = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(path)
                .ok()?;
            let mut w = std::io::BufWriter::new(file);
            let argv0 = std::env::args()
                .next()
                .and_then(|a| {
                    std::path::Path::new(&a)
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                })
                .unwrap_or_default();
            let _ = writeln!(
                w,
                "{{\"ev\":\"proc\",\"pid\":{},\"ts\":{:.3},\"bin\":\"{}\"}}",
                std::process::id(),
                unix_ms(),
                argv0
            );
            let _ = w.flush();
            Some(Mutex::new(w))
        })
        .as_ref()
}

/// Whether diagnostics are on. First call opens the sink.
pub fn enabled() -> bool {
    sink().is_some()
}

/// Emit one JSON line: `{"ev":ev,"pid":..,"ts":..,<fields>}` where `fields` is a
/// comma-separated `"k":v` fragment built by the caller.
pub fn emit_ev(ev: &str, fields: String) {
    let Some(s) = sink() else { return };
    let line = format!(
        "{{\"ev\":\"{ev}\",\"pid\":{},\"ts\":{:.3},{fields}}}",
        std::process::id(),
        unix_ms()
    );
    if let Ok(mut w) = s.lock() {
        let _ = w.write_all(line.as_bytes());
        let _ = w.write_all(b"\n");
        let _ = w.flush();
    }
}

/// Milliseconds elapsed since `t`, 3-decimal precision.
pub fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1e3
}

/// Next per-process mutation sequence number.
pub fn next_seq() -> u64 {
    SEQ.fetch_add(1, Ordering::Relaxed) + 1
}

/// Accumulated owned-mutation phase timings for the active mutation.
#[derive(Default)]
pub struct MutationAcc {
    pub prep_ms: f64,
    pub pread_ms: f64,
    pub pread_n: u32,
    pub stage_ms: f64,
    pub seal_ms: f64,
    pub hist_n: u32,
    pub hist_read_ms: f64,
    pub begin_ms: f64,
    pub persist_ms: f64,
    pub install_ms: f64,
    pub publish_ms: f64,
    pub kind: Option<String>,
    pub outcome: &'static str,
}

struct Scope {
    seq: u64,
    acc: MutationAcc,
    emitted: bool,
}

/// At most one owned mutation runs at a time (the service mutex serializes them),
/// so a single global slot is exact. Read-side events only borrow `seq`.
static SCOPE: Mutex<Option<Scope>> = Mutex::new(None);

/// Open the mutation scope inside the freshly spawned mutation task.
pub fn begin_scope(seq: u64) {
    if let Ok(mut g) = SCOPE.lock() {
        *g = Some(Scope {
            seq,
            acc: MutationAcc::default(),
            emitted: false,
        });
    }
}

/// Seq of the in-flight owned mutation, for correlating rd/txn events.
pub fn scope_seq() -> Option<u64> {
    SCOPE.lock().ok()?.as_ref().map(|s| s.seq)
}

/// Mutate the active accumulator; no-op outside a mutation scope.
pub fn acc(f: impl FnOnce(&mut MutationAcc)) {
    if let Ok(mut g) = SCOPE.lock() {
        if let Some(s) = g.as_mut() {
            f(&mut s.acc);
        }
    }
}

fn emit_mut(seq: i64, rwc_ms: f64, acc: &MutationAcc, detached: bool) {
    let mut fields = format!(
        "\"seq\":{seq},\"kind\":\"{}\",\"oc\":\"{}\",\"rwc_ms\":{rwc_ms:.3},\
         \"prep_ms\":{:.3},\"pread_ms\":{:.3},\"pread_n\":{},\"stage_ms\":{:.3},\
         \"seal_ms\":{:.3},\"hist_n\":{},\"hist_ms\":{:.3},\"begin_ms\":{:.3},\
         \"persist_ms\":{:.3},\"install_ms\":{:.3},\"publish_ms\":{:.3}",
        acc.kind.as_deref().unwrap_or("?"),
        acc.outcome,
        acc.prep_ms,
        acc.pread_ms,
        acc.pread_n,
        acc.stage_ms,
        acc.seal_ms,
        acc.hist_n,
        acc.hist_read_ms,
        acc.begin_ms,
        acc.persist_ms,
        acc.install_ms,
        acc.publish_ms,
    );
    if detached {
        fields.push_str(",\"detached\":1");
    }
    emit_ev("mut", fields);
}

/// Emits the `mut` row when dropped at the end of `run_with_capacity`. Arms a
/// detached negative-seq scope when no owned scope is active (e.g. a replay whose
/// mutation task was cancelled).
pub struct MutationGuard {
    seq: i64,
    start: Instant,
}

impl MutationGuard {
    pub fn armed() -> Self {
        let seq = scope_seq()
            .map(|s| s as i64)
            .unwrap_or_else(|| -(next_seq() as i64));
        Self {
            seq,
            start: Instant::now(),
        }
    }
}

impl Drop for MutationGuard {
    fn drop(&mut self) {
        if !enabled() {
            return;
        }
        let rwc_ms = ms(self.start);
        if let Ok(mut g) = SCOPE.lock() {
            match g.as_mut() {
                Some(s) if s.seq as i64 == self.seq && !s.emitted => {
                    s.emitted = true;
                    emit_mut(s.seq as i64, rwc_ms, &s.acc, false);
                    return;
                }
                _ => {}
            }
        }
        emit_mut(
            self.seq,
            rwc_ms,
            &MutationAcc {
                outcome: "?",
                ..MutationAcc::default()
            },
            true,
        );
    }
}

/// SQLSTATE of a database error, if present (`sqlx`-free signature: caller extracts).
pub fn qstr(code: Option<String>) -> String {
    code.map(|c| format!(",\"st\":\"{c}\"")).unwrap_or_default()
}
