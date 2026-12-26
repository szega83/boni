//! Helpers to spread the work of an effect over all processor cores (rayon). Every function gives the same result as
//! the plain loop it replaces (each output value depends only on the input), so the effects stay exactly the same.

use image::{Pixel, Rgba, RgbaImage};
use rayon::prelude::*;

/// Pictures with fewer pixels than this are not worth the hand-over to other threads.
const MIN_PARALLEL: usize = 8_000;

/// Runs `f(x, y, pixel)` for every pixel of `out`, rows spread over the cores. `init` makes the scratch data that one
/// worker reuses for the rows it does (for example a list to sort).
pub(crate) fn pixels_init<S, I, F>(out: &mut RgbaImage, init: I, f: F)
where
    I: Fn() -> S + Sync + Send,
    F: Fn(&mut S, u32, u32, &mut Rgba<u8>) + Sync + Send,
{
    let (w, h) = (out.width() as usize, out.height() as usize);
    if w == 0 || h == 0 {
        return;
    }
    let raw: &mut [u8] = out.as_mut();
    let row = |state: &mut S, (y, line): (usize, &mut [u8])| {
        for (x, px) in line.chunks_exact_mut(4).enumerate() {
            f(state, x as u32, y as u32, Rgba::from_slice_mut(px));
        }
    };
    if w * h < MIN_PARALLEL {
        let mut state = init();
        raw.chunks_exact_mut(w * 4)
            .enumerate()
            .for_each(|r| row(&mut state, r));
    } else {
        raw.par_chunks_exact_mut(w * 4)
            .enumerate()
            .for_each_init(init, row);
    }
}

/// `pixels_init` without scratch data.
pub(crate) fn pixels<F>(out: &mut RgbaImage, f: F)
where
    F: Fn(u32, u32, &mut Rgba<u8>) + Sync + Send,
{
    pixels_init(out, || (), |_, x, y, p| f(x, y, p));
}

/// Calls `f(y, row)` for every row of a plane (`w` values per row), rows spread over the cores.
pub(crate) fn rows<T, F>(plane: &mut [T], w: usize, f: F)
where
    T: Send,
    F: Fn(usize, &mut [T]) + Sync + Send,
{
    if w == 0 {
        return;
    }
    if plane.len() < MIN_PARALLEL {
        plane
            .chunks_exact_mut(w)
            .enumerate()
            .for_each(|(y, r)| f(y, r));
    } else {
        plane
            .par_chunks_exact_mut(w)
            .enumerate()
            .for_each(|(y, r)| f(y, r));
    }
}

/// A new vector of `n` values, value i = `f(i)`.
pub(crate) fn map_index<T, F>(n: usize, f: F) -> Vec<T>
where
    T: Send,
    F: Fn(usize) -> T + Sync + Send,
{
    if n < MIN_PARALLEL {
        (0..n).map(f).collect()
    } else {
        (0..n).into_par_iter().map(f).collect()
    }
}

/// The two jobs at the same time (when there is a free core).
pub(crate) fn join<A, B, RA, RB>(a: A, b: B) -> (RA, RB)
where
    A: FnOnce() -> RA + Send,
    B: FnOnce() -> RB + Send,
    RA: Send,
    RB: Send,
{
    rayon::join(a, b)
}

/// Transposed copy of a plane (`w` values per row, `h` rows -> `h` values per row, `w` rows).
pub(crate) fn transpose<T>(src: &[T], w: usize, h: usize) -> Vec<T>
where
    T: Copy + Send + Sync + Default,
{
    let mut out = vec![T::default(); w * h];
    rows(&mut out, h, |x, col| {
        for (y, v) in col.iter_mut().enumerate() {
            *v = src[y * w + x];
        }
    });
    out
}

/// Runs `job` (an effect that was started from the window) on a pool of its own with one thread less than the machine has,
/// so that the window stays responsive while the effect uses the other cores.
pub(crate) fn in_background_pool<R: Send>(job: impl FnOnce() -> R + Send) -> R {
    static POOL: std::sync::OnceLock<rayon::ThreadPool> = std::sync::OnceLock::new();
    let pool = POOL.get_or_init(|| {
        let cores = std::thread::available_parallelism().map_or(2, |n| n.get());
        rayon::ThreadPoolBuilder::new()
            .num_threads(cores.saturating_sub(1).max(1))
            .thread_name(|i| format!("boni-effect-{i}"))
            .build()
            .expect("the effect thread pool")
    });
    pool.install(job)
}
