// Small scoped-worker row filler shared by the field's wobble field and the develop pass.

use std::num::NonZeroUsize;
use std::sync::OnceLock;

pub fn threads() -> usize {
    static COUNT: OnceLock<usize> = OnceLock::new();
    *COUNT.get_or_init(|| std::thread::available_parallelism().map(NonZeroUsize::get).unwrap_or(1).clamp(1, 16))
}

/// Fills `out` row by row (each row `row_len` elements) across scoped worker threads.
pub fn fill_rows<T: Send>(out: &mut [T], row_len: usize, fill: impl Fn(usize, &mut [T]) + Sync) {
    if row_len == 0 {
        return;
    }
    let total_rows = out.len() / row_len;
    let workers = threads();
    if workers <= 1 || out.len() < 4096 || total_rows <= 1 {
        for (row_index, row) in out.chunks_mut(row_len).enumerate() {
            fill(row_index, row);
        }
        return;
    }
    let rows_per_worker = total_rows.div_ceil(workers).max(1);
    std::thread::scope(|scope| {
        let mut start = 0usize;
        for chunk in out.chunks_mut(rows_per_worker * row_len) {
            let rows_here = chunk.len() / row_len;
            let row_start = start;
            let fill = &fill;
            let _ = scope.spawn(move || {
                for local in 0..rows_here {
                    let begin = local * row_len;
                    fill(row_start + local, &mut chunk[begin..begin + row_len]);
                }
            });
            start += rows_here;
        }
    });
}
