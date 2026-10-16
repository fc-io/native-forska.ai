//! Renders the demo workspace offscreen with GPUI's Metal headless renderer
//! and saves PNGs of the states worth looking at. No window opens.
//!
//! ```sh
//! cargo test -p forska-workspace --test screenshots
//! ```
//!
//! Writes to `target/forska-workspace-screenshots/`, or to
//! `FORSKA_SCREENSHOT_DIR`.

fn main() {
    #[cfg(target_os = "macos")]
    macos::run();
    #[cfg(not(target_os = "macos"))]
    println!("screenshots: skipped; GPUI has no headless renderer on this platform");
}

#[cfg(target_os = "macos")]
mod macos {
    use std::{path::PathBuf, sync::Arc};

    use forska_workspace::{
        Workspace,
        placeholder::{PlaceholderItem, PlaceholderPanel},
    };
    use gpui_kit::{
        AnyWindowHandle, AppContext, Bounds, HeadlessAppContext, InputEvent, Keystroke, Modifiers,
        MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, WindowBounds,
        WindowOptions, assets::Assets, point, px, size,
    };

    /// Tab centres in the demo layout: the dock is 240px wide and each
    /// "Untitled N" tab about 107px.
    fn tab(n: usize) -> Point<Pixels> {
        point(px(240. + 53. + 107. * (n as f32 - 1.)), px(51.))
    }

    struct Shot {
        cx: HeadlessAppContext,
        window: AnyWindowHandle,
        workspace: gpui_kit::Entity<Workspace>,
    }

    impl Shot {
        fn new() -> Self {
            let mut cx = HeadlessAppContext::with_platform(
                gpui_kit::platform::current_platform(true).text_system(),
                Arc::new(Assets),
                gpui_kit::platform::current_headless_renderer,
            );
            cx.update(|cx| {
                gpui_kit::init(cx);
                forska_workspace::init(cx);
            });
            let (window, workspace) = cx
                .update(|cx| {
                    gpui_kit::open_window(
                        WindowOptions {
                            window_bounds: Some(WindowBounds::Windowed(Bounds {
                                origin: Point::default(),
                                size: size(px(1280.), px(800.)),
                            })),
                            focus: false,
                            show: false,
                            ..Default::default()
                        },
                        cx,
                        |window, cx| {
                            cx.new(|cx| {
                                let mut workspace = Workspace::new(window, cx);
                                // New tabs continue the demo's numbering.
                                let next = std::rc::Rc::new(std::cell::Cell::new(6));
                                workspace.set_new_item(move |_, cx| {
                                    let n = next.replace(next.get() + 1);
                                    Box::new(cx.new(|cx| {
                                        PlaceholderItem::new(format!("Untitled {n}"), cx)
                                    }))
                                });
                                for n in 1..=5 {
                                    let item = cx.new(|cx| {
                                        PlaceholderItem::new(format!("Untitled {n}"), cx)
                                    });
                                    workspace.add_item_to_active_pane(
                                        Box::new(item),
                                        false,
                                        window,
                                        cx,
                                    );
                                }
                                workspace.add_panel(cx.new(PlaceholderPanel::new), window, cx);
                                workspace.set_left_dock_open(true, window, cx);
                                workspace.focus_active_pane(window, cx);
                                workspace
                            })
                        },
                    )
                })
                .expect("open the workspace window");
            cx.update_window(window, |_, window, _| window.activate_window())
                .unwrap();
            let mut shot = Self {
                cx,
                window,
                workspace,
            };
            shot.draw();
            shot
        }

        fn draw(&mut self) {
            self.cx.run_until_parked();
            self.cx
                .update_window(self.window, |_, window, cx| {
                    window.refresh();
                    window.draw(cx).clear(cx);
                })
                .unwrap();
            self.cx.run_until_parked();
        }

        fn event(&mut self, event: impl InputEvent) {
            self.cx
                .update_window(self.window, |_, window, cx| {
                    window.dispatch_event(event.to_platform_input(), cx);
                })
                .unwrap();
            self.draw();
        }

        fn move_to(&mut self, position: Point<Pixels>, pressed_button: Option<MouseButton>) {
            self.event(MouseMoveEvent {
                position,
                pressed_button,
                modifiers: Modifiers::default(),
            });
        }

        fn press(&mut self, position: Point<Pixels>, button: MouseButton) {
            self.event(MouseDownEvent {
                button,
                position,
                modifiers: Modifiers::default(),
                click_count: 1,
                first_mouse: false,
            });
        }

        fn release(&mut self, position: Point<Pixels>, button: MouseButton) {
            self.event(MouseUpEvent {
                button,
                position,
                modifiers: Modifiers::default(),
                click_count: 1,
            });
        }

        /// Presses at `from` and moves to `to`, leaving the button down.
        fn drag_to(&mut self, from: Point<Pixels>, to: Point<Pixels>) {
            self.move_to(from, None);
            self.press(from, MouseButton::Left);
            for step in 1..=8 {
                let t = step as f32 / 8.;
                let at = point(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t);
                self.move_to(at, Some(MouseButton::Left));
            }
        }

        fn drag(&mut self, from: Point<Pixels>, to: Point<Pixels>) {
            self.drag_to(from, to);
            self.release(to, MouseButton::Left);
        }

        /// Lets wall-clock animations, such as a popover opening, finish.
        fn settle(&mut self) {
            for _ in 0..10 {
                std::thread::sleep(std::time::Duration::from_millis(50));
                self.cx.advance_clock(std::time::Duration::from_millis(50));
                self.draw();
            }
        }

        fn click(&mut self, position: Point<Pixels>) {
            self.move_to(position, None);
            self.press(position, MouseButton::Left);
            self.release(position, MouseButton::Left);
        }

        fn key(&mut self, keystroke: &str) {
            let keystroke = Keystroke::parse(keystroke).unwrap();
            self.cx
                .update_window(self.window, |_, window, cx| {
                    window.dispatch_keystroke(keystroke, cx);
                })
                .unwrap();
            self.draw();
        }

        fn save(mut self, name: &str) -> PathBuf {
            self.draw();
            let dir = std::env::var_os("FORSKA_SCREENSHOT_DIR")
                .map(PathBuf::from)
                .unwrap_or_else(|| {
                    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                        .join("../../target/forska-workspace-screenshots")
                });
            std::fs::create_dir_all(&dir).unwrap();
            let path = dir.canonicalize().unwrap().join(name);
            let image = self
                .cx
                .capture_screenshot(self.window)
                .expect("Metal rendering is available");
            image.save(&path).unwrap();
            println!("{}", path.display());
            path
        }
    }

    pub fn run() {
        Shot::new().save("01-default.png");

        let mut shot = Shot::new();
        shot.key("cmd-b");
        shot.save("02-panel-hidden.png");

        let mut shot = Shot::new();
        shot.move_to(tab(2), None);
        shot.save("03-tab-hover.png");

        // Untitled 5 to the right edge, then Untitled 4 to the bottom of
        // the left pane: a three-way split.
        let mut shot = Shot::new();
        shot.drag(tab(5), point(px(1270.), px(430.)));
        shot.drag(tab(4), point(px(500.), px(790.)));
        shot.move_to(point(px(900.), px(600.)), None);
        shot.save("04-split.png");

        let mut shot = Shot::new();
        shot.move_to(tab(3), None);
        shot.press(tab(3), MouseButton::Right);
        shot.release(tab(3), MouseButton::Right);
        shot.save("05-context-menu.png");

        // Holding Untitled 2 near the content's right edge.
        let mut shot = Shot::new();
        shot.drag_to(tab(2), point(px(1220.), px(420.)));
        shot.save("06-drag-split-overlay.png");

        // More tabs than fit: the bar scrolls and keeps the active tab in view.
        let mut shot = Shot::new();
        for _ in 0..8 {
            shot.key("cmd-n");
        }
        shot.save("08-tab-overflow.png");

        // The split button's menu in the right pane of a split.
        let mut shot = Shot::new();
        shot.drag(tab(5), point(px(1270.), px(430.)));
        shot.click(point(px(1266.), px(51.)));
        shot.settle();
        shot.save("09-split-menu.png");

        // Holding Untitled 1 over Untitled 4's tab: the drop indicator.
        let mut shot = Shot::new();
        shot.drag_to(tab(1), tab(4));
        shot.save("07-drag-reorder.png");
    }
}
