#[path = "../core/compositor/mod.rs"]
mod compositor;

use compositor::{DirtyRects, Rect, MAX_DIRTY_RECTS};
use std::time::Instant;

const WIDTH: u32 = 1920;
const HEIGHT: u32 = 1080;
const ITERATIONS: usize = 25_000;

fn measure(name: &str, workload: &[Rect]) {
    let started = Instant::now();
    let mut total_pixels = 0u64;
    let mut total_regions = 0u64;
    let mut full_redraws = 0u64;

    for _ in 0..ITERATIONS {
        let mut damage = DirtyRects::new();
        for rect in workload {
            damage.add(*rect, WIDTH, HEIGHT);
        }
        if damage.needs_full_redraw() {
            full_redraws += 1;
            total_pixels += WIDTH as u64 * HEIGHT as u64;
            total_regions += 1;
        } else {
            total_regions += damage.len() as u64;
            for index in 0..damage.len() {
                let region = damage.get(index).expect("queued damage region");
                total_pixels += region.width as u64 * region.height as u64;
            }
        }
    }

    let elapsed = started.elapsed();
    let average_pixels = total_pixels / ITERATIONS as u64;
    let average_regions = total_regions / ITERATIONS as u64;
    let nanos_per_frame = elapsed.as_nanos() / ITERATIONS as u128;
    assert!(average_pixels > 0, "{name}: workload produced no damage");
    assert!(average_regions <= MAX_DIRTY_RECTS as u64, "{name}: region bound exceeded");
    assert_eq!(full_redraws, 0, "{name}: representative workload unexpectedly overflowed");
    println!(
        "{name}: iterations={ITERATIONS} ns/frame={nanos_per_frame} avg_regions={average_regions} avg_repaint_pixels={average_pixels} full_redraws={full_redraws}"
    );
}

fn main() {
    let movement = [Rect::new(120, 140, 520, 360), Rect::new(180, 180, 520, 360)];
    let resize = [Rect::new(220, 160, 460, 300), Rect::new(220, 160, 760, 520)];
    let focus = [Rect::new(100, 100, 500, 340), Rect::new(720, 120, 520, 380)];
    let dock = [Rect::new(0, 1034, WIDTH, 46), Rect::new(0, 0, 1, 1)];
    let overlay = [Rect::new(1460, 24, 420, 560), Rect::new(0, 1034, WIDTH, 46)];

    println!("ZDM dirty-region geometry microbenchmark: {WIDTH}x{HEIGHT}, {ITERATIONS} iterations per scenario");
    measure("window-movement", &movement);
    measure("window-resize", &resize);
    measure("focus-transition", &focus);
    measure("dock-update", &dock);
    measure("overlay-transition", &overlay);
}
