//! The open dialog Open Project… asks in, which starts in the user
//! folder's `projects/`. GPUI's `prompt_for_paths` takes no directory, and
//! macOS's open panel would start where it was last left, so on macOS the
//! app shows the panel itself, as GPUI does, with its directory set and
//! only `.toml` and `.json` files to pick, once `main` has called
//! [`use_native_open_panel`]. Elsewhere, and in tests, which answer GPUI's
//! dialogs, it is GPUI's, which starts where the system's does.

use std::path::PathBuf;

use futures::{FutureExt as _, future::LocalBoxFuture};
use gpui_kit::*;

/// Present while the app shows its own open panel.
struct NativeOpenPanel;

impl Global for NativeOpenPanel {}

/// Makes Open Project… show the app's own open panel, on macOS.
pub fn use_native_open_panel(cx: &mut App) {
    cx.set_global(NativeOpenPanel);
}

/// Asks for one file in the open dialog, starting in `directory`. Resolves
/// to the file, or to none when the dialog is cancelled.
pub fn prompt_for_file_in(
    directory: PathBuf,
    cx: &mut App,
) -> LocalBoxFuture<'static, Option<PathBuf>> {
    #[cfg(target_os = "macos")]
    if cx.has_global::<NativeOpenPanel>() {
        let (done, picked) = futures::channel::oneshot::channel();
        cx.foreground_executor()
            .spawn(async move { macos::show(&directory, done) })
            .detach();
        return picked.map(Result::ok).map(Option::flatten).boxed_local();
    }
    let _ = directory;
    let picked = cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: false,
        multiple: false,
        prompt: None,
    });
    async move {
        let picked = picked.await.ok().and_then(Result::ok).flatten()?;
        picked.into_iter().next()
    }
    .boxed_local()
}

#[cfg(target_os = "macos")]
mod macos {
    use std::{
        cell::Cell,
        path::{Path, PathBuf},
    };

    use block2::RcBlock;
    use futures::channel::oneshot;
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSModalResponse, NSModalResponseOK, NSOpenPanel};
    use objc2_foundation::{NSArray, NSString, NSURL};

    /// Shows an open panel for one file, in `directory`, and sends what
    /// it picks to `done`.
    pub(super) fn show(directory: &Path, done: oneshot::Sender<Option<PathBuf>>) {
        let Some(main_thread) = MainThreadMarker::new() else {
            return;
        };
        let panel = NSOpenPanel::openPanel(main_thread);
        panel.setCanChooseFiles(true);
        panel.setCanChooseDirectories(false);
        panel.setAllowsMultipleSelection(false);
        panel.setCanCreateDirectories(true);
        panel.setResolvesAliases(false);
        // Project files, and JSON ones from before they were TOML. The
        // extensions, as `allowedContentTypes` would need the
        // UniformTypeIdentifiers framework.
        let types = [NSString::from_str("toml"), NSString::from_str("json")];
        #[allow(deprecated)]
        panel.setAllowedFileTypes(Some(&NSArray::from_retained_slice(&types)));
        let url = NSURL::from_directory_path(directory);
        panel.setDirectoryURL(url.as_deref());
        let done = Cell::new(Some(done));
        let handler = RcBlock::new({
            let panel = panel.clone();
            move |response: NSModalResponse| {
                let Some(done) = done.take() else {
                    return;
                };
                let picked = (response == NSModalResponseOK)
                    .then(|| {
                        panel
                            .URLs()
                            .iter()
                            .filter(|url| url.isFileURL())
                            .find_map(|url| url.to_file_path())
                    })
                    .flatten();
                done.send(picked).ok();
            }
        });
        panel.beginWithCompletionHandler(&handler);
    }
}
