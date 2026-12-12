//! Background image and metadata fetching.
//!
//! Covers: a fixed number of worker threads pull jobs from a channel, so at most `workers`
//! downloads run at once no matter how many games are queued. Each job tries the provider's cover
//! candidates in order (local files before URLs) and stores the first valid image.
//!
//! Metadata: a single worker calls store APIs one game at a time with a minimum interval, so we
//! stay well below store rate limits, then fetches a background image if the game has none.
//!
//! Icons (small square PNGs for the tray menu) are produced by the same worker, after metadata and
//! background, or on demand through [`MetadataFetcher::enqueue_icons`] for games the tray lists.

use std::io::Read;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use super::MAX_IMAGE_BYTES;
use crate::events::{CoreEvent, EventBus, WorkQueue};
use crate::providers::ImageCandidate;

mod artwork;
mod covers;
mod metadata;
#[cfg(test)]
mod tests;

pub use covers::{CoverFetcher, CoverJob};
pub use metadata::{LOGO_BACKFILL_KEY, MetadataFetcher, MetadataJob};

/// Shortest time between two progress events of one queue (the first and the last are always
/// sent).
const PROGRESS_INTERVAL: Duration = Duration::from_millis(250);

/// Counts the jobs waiting in or running on one queue and reports the count as
/// [`CoreEvent::BackgroundWork`], so the UI can show that something is going on.
struct PendingJobs {
    queue: WorkQueue,
    /// The count and when it was last published.
    state: Mutex<(usize, Option<Instant>)>,
}

impl PendingJobs {
    fn new(queue: WorkQueue) -> Self {
        Self {
            queue,
            state: Mutex::new((0, None)),
        }
    }

    fn added(&self, events: &EventBus, jobs: usize) {
        if jobs > 0 {
            self.update(events, |count| count + jobs);
        }
    }

    /// One job ended; true when the queue is empty now.
    fn finished(&self, events: &EventBus) -> bool {
        self.update(events, |count| count.saturating_sub(1)) == 0
    }

    /// Applies `change` to the count and returns the new count.
    fn update(&self, events: &EventBus, change: impl FnOnce(usize) -> usize) -> usize {
        let pending = {
            let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            let (before, last) = *state;
            let now = change(before);
            // New work shows at once, progress at most every interval, the end always.
            let due =
                now > before || now == 0 || last.is_none_or(|t| t.elapsed() >= PROGRESS_INTERVAL);
            *state = (now, if due { Some(Instant::now()) } else { last });
            (now, due.then_some(now))
        };
        let (now, pending) = pending;
        // Published outside the lock: subscribers may take a while.
        if let Some(pending) = pending {
            events.publish(CoreEvent::BackgroundWork {
                queue: self.queue,
                pending: u32::try_from(pending).unwrap_or(u32::MAX),
            });
        }
        now
    }
}

/// Icon size requested from Windows for executables; the stored icon is scaled down from it.
const EXECUTABLE_ICON_SIZE: u32 = 48;

pub(crate) use questkeep_store_api::http_agent;

/// Loads the first candidate that yields a valid image.
fn first_image(
    http: &ureq::Agent,
    candidates: &[ImageCandidate],
) -> Option<(&'static str, Vec<u8>)> {
    candidates.iter().find_map(|candidate| match candidate {
        ImageCandidate::File(path) => load_file(path),
        ImageCandidate::Url(url) => download(http, url),
    })
}

pub(crate) fn load_file(path: &std::path::Path) -> Option<(&'static str, Vec<u8>)> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX_IMAGE_BYTES {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    image_extension(&bytes).map(|ext| (ext, bytes))
}

pub(crate) fn download(http: &ureq::Agent, url: &str) -> Option<(&'static str, Vec<u8>)> {
    let response = match http.get(url).call() {
        Ok(r) => r,
        Err(err) => {
            tracing::debug!(%url, %err, "cover download failed");
            return None;
        }
    };
    let mut bytes = Vec::new();
    let read = response
        .into_body()
        .into_reader()
        .take(MAX_IMAGE_BYTES + 1)
        .read_to_end(&mut bytes);
    if read.is_err() || bytes.len() as u64 > MAX_IMAGE_BYTES {
        return None;
    }
    image_extension(&bytes).map(|ext| (ext, bytes))
}

/// Detects the image type from magic bytes; rejects anything that isn't an image (e.g. an HTML
/// error page served with status 200).
pub fn image_extension(bytes: &[u8]) -> Option<&'static str> {
    match bytes {
        [0xFF, 0xD8, 0xFF, ..] => Some("jpg"),
        [0x89, b'P', b'N', b'G', ..] => Some("png"),
        [
            b'R',
            b'I',
            b'F',
            b'F',
            _,
            _,
            _,
            _,
            b'W',
            b'E',
            b'B',
            b'P',
            ..,
        ] => Some("webp"),
        [b'G', b'I', b'F', b'8', ..] => Some("gif"),
        _ => None,
    }
}
