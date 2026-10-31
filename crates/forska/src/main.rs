//! Sets the app up and opens its windows (see [`forska::window`]): those
//! open when the app last quit, each on its project's latest state, with
//! the agent panel, the 🔬 tab and the tabs it had open: the project
//! windows, and the untitled window if it was open, or if none was, as on
//! the first launch (see `forska::projects`). The database, the project
//! files and the AI Classifier prompts are in the app data directory
//! (`FORSKA_DATA_DIR` overrides it; see `project::app_folders`), the files
//! moved there from `~/Documents/forska.ai`, where builds before kept them.
//! `FORSKA_WORKSPACE_DEMO=placeholders` opens the end-to-end tests' layout
//! instead, in the untitled window alone, with no session and its project
//! kept in memory only. The agent panel asks the Claude Code CLI;
//! `FORSKA_AGENT_BACKEND=scripted` makes it answer from a script instead.
//! A panic is written to the panic log ([`forska::panic_log`]); a
//! production build then quits.

// Release builds on Windows are GUI apps without a console window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(feature = "screenshot")]
mod screenshot;

use agent::{ScriptedBackend, backend::demo_reply, set_backend};
use db::Db;
use workspace::app_actions::Quit;

fn main() {
    // First, so a panic anywhere after is written down.
    if let Some(path) = forska::panic_log::path() {
        forska::panic_log::install(path);
    }
    gpui_kit::application().run(|cx| {
        gpui_kit::init(cx);
        open_database(cx);
        // After the database, whose records of the projects follow their
        // files, and before the files load.
        forska::adopt_documents_folder(cx);
        // After the database, whose outbox the first launch's prompts
        // take in.
        project::app_folders::AppFolders::open_global(cx);
        // The app folders are the app's: an untitled editor's Save starts
        // in Documents.
        if let Some(documents) = dirs::document_dir() {
            editor::set_save_directory(documents, cx);
        }
        forska::init(cx);
        cx.on_action(|_: &Quit, cx| workspace::quit(cx));
        // A quit the app didn't start, as from the Dock, still commits
        // what the database has queued, within GPUI's shutdown time. The
        // project and prompt files write themselves then too.
        cx.on_app_quit(|cx| {
            let db = Db::global(cx);
            async move {
                if let Some(db) = db {
                    db.flush(std::time::Duration::from_millis(150));
                }
            }
        })
        .detach();
        cx.set_menus(forska::app_menus());
        if std::env::var("FORSKA_AGENT_BACKEND").as_deref() == Ok("scripted") {
            set_backend(ScriptedBackend::new(demo_reply), cx);
        }
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();

        let placeholders = std::env::var("FORSKA_WORKSPACE_DEMO").as_deref() == Ok("placeholders");
        let _window = if placeholders {
            forska::window::open_launch_window(true, false, cx)
        } else {
            forska::reopen_windows(cx)
        };
        #[cfg(feature = "screenshot")]
        screenshot::run_script(_window, cx);
        cx.activate(true);
    });
}

/// Opens the app's database and makes it the global one. Without it the
/// app still runs, writing files but keeping no journal or session.
fn open_database(cx: &mut gpui_kit::App) {
    let Some(dir) = db::data_dir() else {
        eprintln!("forska: no app data directory, so no journal");
        return;
    };
    db::adopt_roaming_database(&dir);
    match Db::open(&dir.join(db::FILE_NAME)) {
        Ok(db) => db.set_global(cx),
        Err(err) => eprintln!(
            "forska: couldn't open the database in {}: {err}",
            dir.display()
        ),
    }
}
