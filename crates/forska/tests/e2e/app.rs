//! Launching the release binary and finding its window, after checking that the machine can run the tests.

use super::*;

/// The app under test. Dropping it kills the app, after saving a screenshot
/// and the accessibility tree if the test is failing.
pub(super) struct App {
    pub(super) name: &'static str,
    pub(super) child: Child,
    pub(super) app: Element,
    pub(super) window: Option<Element>,
    pub(super) last_tree: String,
    pub(super) _input: std::sync::MutexGuard<'static, ()>,
}

impl App {
    /// Launches the placeholder demo, five tabs and the dock.
    pub(super) fn launch(name: &'static str) -> Self {
        Self::start(name, Some("placeholders"), &data_dir(name), |ui| {
            ui.titles() == [INITIAL_TABS] && ui.dock.is_some() && ui.dock_handle.is_some()
        })
    }

    /// Launches the default demo, as on a first launch: the 🔬 tab, an
    /// editor tab and the dock.
    pub(super) fn launch_editors(name: &'static str) -> Self {
        Self::launch_editors_in(name, &data_dir(name))
    }

    /// [`Self::launch_editors`] with its data, the database and the demo's
    /// file, in `data`, which another launch can use again.
    pub(super) fn launch_editors_in(name: &'static str, data: &Path) -> Self {
        Self::start(name, None, data, |ui| {
            ui.titles() == [EDITOR_TABS] && ui.dock.is_some() && ui.selected(0) == Some(TREE)
        })
    }

    /// Launches the default demo again on `data`, a later launch, and waits
    /// for `ready`.
    pub(super) fn relaunch_in(
        name: &'static str,
        data: &Path,
        ready: impl Fn(&Ui) -> bool,
    ) -> Self {
        Self::start(name, None, data, ready)
    }

    fn start(
        name: &'static str,
        demo: Option<&str>,
        data: &Path,
        ready: impl Fn(&Ui) -> bool,
    ) -> Self {
        let input = INPUT
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        preflight();
        let binary = release_binary();
        let mut command = Command::new(binary);
        match demo {
            Some(demo) => command.env("FORSKA_WORKSPACE_DEMO", demo),
            None => command.env_remove("FORSKA_WORKSPACE_DEMO"),
        };
        command.env("FORSKA_AGENT_BACKEND", "scripted");
        // Its own database, demo file and user folder, so no launch sees
        // another's, or the user's own projects and prompts.
        command.env("FORSKA_DATA_DIR", data);
        command.env("FORSKA_USER_DIR", data.join("user"));
        let child = command
            .spawn()
            .unwrap_or_else(|err| panic!("launch {}: {err}", binary.display()));
        let mut app = App {
            name,
            app: Element::application(child.id() as i32),
            child,
            window: None,
            last_tree: String::new(),
            _input: input,
        };

        let deadline = Instant::now() + Duration::from_secs(20);
        while app.window.is_none() {
            assert!(
                Instant::now() < deadline,
                "{} opened no window",
                binary.display()
            );
            sleep(Duration::from_millis(100));
            app.window = app.app.elements("AXWindows").into_iter().next();
        }
        app.activate();
        // AccessKit starts on the first query and fills the tree in on the
        // next frame.
        app.wait("the initial layout", ready);
        app
    }

    fn window(&self) -> &Element {
        self.window.as_ref().expect("the window is open")
    }

    /// Brings the app to the front, where the events go.
    fn activate(&self) {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            self.app.set_bool("AXFrontmost", true);
            self.window().set_bool("AXMain", true);
            self.window().perform("AXRaise");
            if self.app.number("AXFrontmost") == Some(1.) {
                break;
            }
            assert!(
                Instant::now() < deadline,
                "the app did not come to the front"
            );
            sleep(Duration::from_millis(100));
        }
        sleep(Duration::from_millis(300));
    }

    pub(super) fn ui(&mut self) -> Ui {
        let window = self.window();
        let tree = Node::read(window);
        let frame = window.frame().unwrap_or_default();
        self.last_tree.clear();
        tree.dump(0, &mut self.last_tree);
        Ui::new(frame, &tree)
    }

    /// Waits for the tree to satisfy `done`.
    pub(super) fn wait(&mut self, what: &str, done: impl Fn(&Ui) -> bool) -> Ui {
        let deadline = Instant::now() + TIMEOUT;
        loop {
            let ui = self.ui();
            if done(&ui) {
                return ui;
            }
            if Instant::now() > deadline {
                panic!(
                    "timed out waiting for {what}; the window shows {}",
                    ui.summary()
                );
            }
            sleep(Duration::from_millis(100));
        }
    }

    fn save_failure(&self) {
        let dir = target_dir().join("forska-e2e");
        let _ = std::fs::create_dir_all(&dir);
        let tree = dir.join(format!("{}.ax.txt", self.name));
        if !self.last_tree.is_empty() && std::fs::write(&tree, &self.last_tree).is_ok() {
            eprintln!("accessibility tree: {}", tree.display());
        }
        let Some(window_id) = window_id(self.child.id() as i32) else {
            eprintln!("no on-screen window to capture");
            return;
        };
        let png = dir.join(format!("{}.png", self.name));
        let captured = Command::new("screencapture")
            .args(["-x", "-o", "-l", &window_id.to_string()])
            .arg(&png)
            .status()
            .is_ok_and(|status| status.success());
        if captured {
            eprintln!("screenshot: {}", png.display());
            if !CGPreflightScreenCaptureAccess() {
                eprintln!(
                    "  without Screen Recording permission it shows only the desktop; grant it \
                     in System Settings → Privacy & Security → Screen Recording"
                );
            }
        } else {
            eprintln!("screencapture failed for window {window_id}");
        }
    }
}

impl Drop for App {
    fn drop(&mut self) {
        if std::thread::panicking() {
            self.save_failure();
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The app's main window number, for `screencapture -l`.
fn window_id(pid: i32) -> Option<u32> {
    let windows = CGWindowListCopyWindowInfo(
        CGWindowListOption::OptionOnScreenOnly | CGWindowListOption::ExcludeDesktopElements,
        0,
    )?;
    // SAFETY: the window list is an array of dictionaries keyed by strings.
    let windows: CFRetained<CFArray<CFDictionary<CFString, CFType>>> =
        unsafe { CFRetained::cast_unchecked(windows) };
    windows.iter().find_map(|info| {
        let number = |key: &CFString| {
            info.get(key)?
                .downcast_ref::<CFNumber>()
                .and_then(CFNumber::as_i64)
        };
        let (owner, layer, id) = unsafe { (kCGWindowOwnerPID, kCGWindowLayer, kCGWindowNumber) };
        (number(owner) == Some(pid.into()) && number(layer) == Some(0))
            .then(|| number(id))
            .flatten()
            .map(|id| id as u32)
    })
}

/// Fails with what to do when the tests cannot drive the app.
fn preflight() {
    let mut problems = Vec::new();
    if !unsafe { AXIsProcessTrusted() } {
        problems.push(format!(
            "Accessibility permission is missing, so the test can neither read the app's \
             accessibility tree nor send it input. Grant it in System Settings → Privacy & \
             Security → Accessibility to the app that runs cargo (macOS checks the \
             responsible app, not this test binary), then rerun. Screenshots of failures \
             also need Screen Recording, under Privacy & Security → Screen Recording. This \
             test runs under:\n{}",
            process_ancestry()
        ));
    }
    if screen_locked() {
        problems.push(
            "The screen is locked or the display asleep, so the app cannot receive input. \
             Unlock the Mac and rerun."
                .into(),
        );
    }
    if !problems.is_empty() {
        panic!("cannot drive the app:\n\n{}", problems.join("\n"));
    }
}

fn screen_locked() -> bool {
    if CGDisplayIsAsleep(CGMainDisplayID()) {
        return true;
    }
    let Some(session) = CGSessionCopyCurrentDictionary() else {
        // No window server session at all, as over plain SSH.
        return true;
    };
    // SAFETY: the session dictionary is keyed by strings.
    let session: CFRetained<CFDictionary<CFString, CFType>> =
        unsafe { CFRetained::cast_unchecked(session) };
    session
        .get(&CFString::from_str("CGSSessionScreenIsLocked"))
        .and_then(|locked| locked.downcast_ref::<CFBoolean>().map(CFBoolean::as_bool))
        .unwrap_or(false)
}

/// This process and its ancestors, one per line, to find the app that needs
/// the permission.
fn process_ancestry() -> String {
    let mut lines = String::new();
    let mut pid = std::process::id();
    for _ in 0..12 {
        let Ok(output) = Command::new("ps")
            .args(["-o", "ppid=,comm=", "-p", &pid.to_string()])
            .output()
        else {
            break;
        };
        let line = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let Some((ppid, command)) = line.split_once(' ') else {
            break;
        };
        let _ = writeln!(lines, "  {pid:>6} {}", command.trim());
        match ppid.trim().parse() {
            Ok(ppid) if ppid > 1 => pid = ppid,
            _ => break,
        }
    }
    lines
}

/// A fresh data directory for the app under test, under
/// `target/forska-e2e/data/`.
pub(super) fn data_dir(name: &str) -> PathBuf {
    let dir = target_dir()
        .join("forska-e2e/data")
        .join(format!("{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("make the data directory");
    dir
}

fn workspace_root() -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    root.canonicalize().unwrap_or(root)
}

fn target_dir() -> PathBuf {
    std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| workspace_root().join("target"))
}

/// Builds the release binary once per run, unless `FORSKA_WORKSPACE_BIN`
/// names one.
fn release_binary() -> &'static Path {
    static BINARY: OnceLock<PathBuf> = OnceLock::new();
    BINARY.get_or_init(|| {
        if let Some(binary) = std::env::var_os("FORSKA_WORKSPACE_BIN") {
            return PathBuf::from(binary);
        }
        eprintln!("building the release binary");
        let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
        let status = Command::new(cargo)
            .args(["build", "--release", "--quiet", "-p", "forska", "--bin"])
            .arg("forska")
            .current_dir(workspace_root())
            .status()
            .expect("run cargo build");
        assert!(status.success(), "cargo build --release failed");
        target_dir().join("release/forska")
    })
}
