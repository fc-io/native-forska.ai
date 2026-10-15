//! Scripted screenshots for development, behind the `screenshot` feature.
//!
//! `FORSKA_SCREENSHOT_STEPS` is a comma-separated script run against the
//! main window:
//!
//! - `wait:<ms>` pauses,
//! - `key:<keystroke>` dispatches a keystroke such as `j` or `cmd-f`,
//! - `shot:<path.png>` renders the current frame offscreen and saves it,
//! - `quit` exits.
//!
//! For example:
//! `FORSKA_DEMO=50000 FORSKA_SCREENSHOT_STEPS="wait:2000,shot:/tmp/a.png,key:t,wait:800,shot:/tmp/b.png,quit"`.
//! Rendering offscreen needs no screen-recording permission.

use std::{env, time::Duration};

use gpui_kit::*;

pub fn run_script(window: AnyWindowHandle, cx: &mut App) {
    let Ok(script) = env::var("FORSKA_SCREENSHOT_STEPS") else {
        return;
    };
    let steps: Vec<String> = script
        .split(',')
        .map(|step| step.trim().to_string())
        .filter(|step| !step.is_empty())
        .collect();
    cx.spawn(async move |cx| {
        for step in steps {
            let (kind, arg) = step.split_once(':').unwrap_or((step.as_str(), ""));
            match kind {
                "wait" => {
                    let ms = arg.parse().unwrap_or(500);
                    cx.background_executor()
                        .timer(Duration::from_millis(ms))
                        .await;
                }
                "key" => {
                    let Ok(keystroke) = Keystroke::parse(arg) else {
                        eprintln!("screenshot: invalid keystroke {arg:?}");
                        continue;
                    };
                    cx.update_window(window, |_, window, cx| {
                        window.dispatch_keystroke(keystroke, cx);
                    })
                    .ok();
                }
                "shot" => {
                    let path = arg.to_string();
                    let result = cx.update_window(window, |_, window, _| window.render_to_image());
                    match result {
                        Ok(Ok(image)) => match image.save(&path) {
                            Ok(()) => eprintln!("screenshot: saved {path}"),
                            Err(error) => eprintln!("screenshot: could not save {path}: {error}"),
                        },
                        Ok(Err(error)) | Err(error) => {
                            eprintln!("screenshot: could not render: {error}")
                        }
                    }
                }
                "quit" => {
                    cx.update(|cx| cx.quit());
                }
                other => eprintln!("screenshot: unknown step {other:?}"),
            }
        }
    })
    .detach();
}
