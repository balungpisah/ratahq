//! Read-path timing instrumentation for diagnostic builds. `rd_fetch!` replaces a
//! direct `.fetch_*(&pool)` call with an explicit pool acquire + timed fetch and
//! emits an `rd` event (acquire vs query split, pool-busy gauges, SQLSTATE).

use crate::PostgresStore;

pub(crate) fn emit_rd(
    store: &PostgresStore,
    op: &'static str,
    pool: &str,
    acq_ms: f64,
    qry_ms: f64,
    st: Option<String>,
) {
    if !ratahq_store::diagnostics::enabled() {
        return;
    }
    let seq = ratahq_store::diagnostics::scope_seq()
        .map(|s| s as i64)
        .unwrap_or(-1);
    let bs = store.pool.size().saturating_sub(store.pool.num_idle() as u32);
    let bw = store
        .writer
        .size()
        .saturating_sub(store.writer.num_idle() as u32);
    ratahq_store::diagnostics::emit_ev(
        "rd",
        format!(
            "\"seq\":{seq},\"op\":\"{op}\",\"pool\":\"{pool}\",\"acq_ms\":{acq_ms:.3},\
             \"qry_ms\":{qry_ms:.3},\"bs\":{bs},\"bw\":{bw}{}",
            ratahq_store::diagnostics::qstr(st)
        ),
    );
}

pub(crate) fn sqlstate(error: &sqlx::Error) -> Option<String> {
    error
        .as_database_error()
        .and_then(|d| d.code())
        .map(|c| c.into_owned())
}

/// `$q` is a prepared `sqlx::query*` expression; `$fetch` is `fetch_optional`,
/// `fetch_all` or `fetch_one`. Yields the same `Result<T, sqlx::Error>` the direct
/// call would have produced.
macro_rules! rd_fetch {
    ($store:expr, $pool:literal, $op:literal, $q:expr, $fetch:ident) => {{
        let pool = if $pool == "srv" {
            &$store.pool
        } else {
            &$store.writer
        };
        let t_acq = std::time::Instant::now();
        let conn_res = pool.acquire().await;
        let acq_ms = ratahq_store::diagnostics::ms(t_acq);
        match conn_res {
            Ok(mut conn) => {
                let t_q = std::time::Instant::now();
                let res = $q.$fetch(&mut *conn).await;
                let qry_ms = ratahq_store::diagnostics::ms(t_q);
                let st = res.as_ref().err().and_then(|e| crate::diag::sqlstate(e));
                crate::diag::emit_rd($store, $op, $pool, acq_ms, qry_ms, st);
                res
            }
            Err(e) => {
                let st = crate::diag::sqlstate(&e);
                crate::diag::emit_rd($store, $op, $pool, acq_ms, -1.0, st);
                Err(e)
            }
        }
    }};
}

pub(crate) use rd_fetch;
