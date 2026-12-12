//! An image whose header claims more pixels than the budget is refused without allocating its
//! pixels. Its own test binary, because it counts allocations through the global allocator.
#![allow(unsafe_code)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

use questkeep_imaging::{SquareFrom, cover_tile_jpeg, icon_png_from_bytes, load_image_filled};

/// The system allocator, remembering the largest single allocation.
struct Counting;

static LARGEST: AtomicUsize = AtomicUsize::new(0);

// SAFETY: every call is forwarded unchanged to the system allocator; the counter has no effect
// on the memory handed out.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        LARGEST.fetch_max(layout.size(), Ordering::Relaxed);
        // SAFETY: the caller upholds `GlobalAlloc::alloc`'s contract for `layout`.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: `ptr` was allocated by `System` (through `alloc` above) with `layout`.
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// A black 8192 x 8192 1-bit PNG: a few KB on disk, 256 MiB as RGBA.
#[expect(clippy::unwrap_used, reason = "test fixture")]
fn bomb() -> Vec<u8> {
    let (width, height) = (8192u32, 8192u32);
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, width, height);
    encoder.set_color(png::ColorType::Grayscale);
    encoder.set_depth(png::BitDepth::One);
    let mut writer = encoder.write_header().unwrap();
    let mut stream = writer.stream_writer().unwrap();
    let row = vec![0u8; (width / 8) as usize];
    for _ in 0..height {
        std::io::Write::write_all(&mut stream, &row).unwrap();
    }
    stream.finish().unwrap();
    drop(writer);
    out
}

#[test]
fn decompression_bombs_are_refused_without_allocating_their_pixels() {
    let bytes = bomb();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("bomb.png");
    std::fs::write(&path, &bytes).unwrap();

    LARGEST.store(0, Ordering::Relaxed);
    assert!(icon_png_from_bytes(&bytes, SquareFrom::Icon).is_none());
    assert!(icon_png_from_bytes(&bytes, SquareFrom::CoverTop).is_none());
    assert!(load_image_filled(&path, 60, 90, false).is_none());
    assert!(cover_tile_jpeg(&path, 60, 90).is_none());
    let largest = LARGEST.load(Ordering::Relaxed);
    // Reading the file and the decoder's own buffers stay far below one row band of pixels.
    assert!(
        largest < 1024 * 1024,
        "largest allocation was {largest} bytes"
    );
}
