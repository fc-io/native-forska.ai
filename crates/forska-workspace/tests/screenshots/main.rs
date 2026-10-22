//! Snapshot tests. Renders the demo workspace offscreen with GPUI's Metal
//! headless renderer and compares each state with its baseline PNG in
//! `tests/snapshots/`. No window opens.
//!
//! ```sh
//! cargo test -p forska-workspace --test screenshots
//! UPDATE_SNAPSHOTS=1 cargo test -p forska-workspace --test screenshots
//! ```
//!
//! The second form rewrites the baselines. On a mismatch, the render and a
//! diff (differing pixels in red over a dimmed baseline) are written to
//! `target/forska-workspace-snapshots/`.
//!
//! Renders are deterministic: the window is 1280×800 at the test window's
//! fixed 2× scale, text uses the bundled IBM Plex Sans, and nothing in the
//! shell animates or blinks once settled. GPUI's headless app must stay on
//! the main thread, so this target has its own harness, run one test at a
//! time. On other platforms there is no headless renderer and the tests are
//! skipped.

use libtest_mimic::Arguments;

fn main() {
    let mut args = Arguments::from_args();
    args.test_threads = Some(1);
    #[cfg(target_os = "macos")]
    let trials = macos::trials();
    #[cfg(not(target_os = "macos"))]
    let trials = {
        println!("screenshots: skipped; GPUI has no headless renderer on this platform");
        Vec::<libtest_mimic::Trial>::new()
    };
    libtest_mimic::run(&args, trials).exit();
}

#[cfg(target_os = "macos")]
mod snapshot;

#[cfg(target_os = "macos")]
mod macos;
