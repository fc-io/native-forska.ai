//! The menus the title bar draws on Linux and Windows, as Zed's does,
//! drawn here on every platform.

use gpui_kit::{MenuItem, Role, base::test_support};
use workspace::{TITLE_BAR_HEIGHT, application_menu};

use super::*;

/// [`Harness::with_keymap`] with Linux's keys and the app's menus, which
/// the title bar draws.
fn harness(cx: &mut TestAppContext) -> Harness {
    let mut h = Harness::with_keymap(cx, &["A"], Keymap::Linux);
    h.cx.update(|_, cx| {
        cx.set_menus(app_menus());
        application_menu::set_shown(true, cx);
    });
    h.draw();
    h
}

/// The menus' names the title bar draws.
fn names(h: &mut Harness) -> Vec<&'static str> {
    ["forska.ai", "File", "Edit", "View", "Window"]
        .into_iter()
        .filter(|name| h.drawn(format!("title-bar-menu-{name}")))
        .collect()
}

fn name(h: &mut Harness, name: &str) -> Point<Pixels> {
    h.bounds(format!("title-bar-menu-{name}")).center()
}

fn button_drawn(h: &mut Harness) -> bool {
    h.drawn("title-bar-menu-button".into())
}

/// The open menu's items, top to bottom, each with where it is.
fn items(h: &mut Harness) -> Vec<(String, Point<Pixels>)> {
    let mut items: Vec<_> = h.cx.update(|window, _| {
        test_support::snapshots(window)
            .into_iter()
            .filter(|item| item.role() == Some(Role::MenuItem) && item.visible())
            .filter_map(|item| Some((item.label()?.to_string(), item.bounds().center())))
            .collect()
    });
    items.sort_by(|(_, a), (_, b)| a.y.partial_cmp(&b.y).unwrap());
    items
}

fn labels(h: &mut Harness) -> Vec<String> {
    items(h).into_iter().map(|(label, _)| label).collect()
}

fn click_item(h: &mut Harness, label: &str) {
    let (_, at) = items(h)
        .into_iter()
        .find(|(item, _)| item == label)
        .unwrap_or_else(|| panic!("no {label:?} in the open menu"));
    h.click(at, MouseButton::Left);
}

/// What the title bar lists for the app's menu at `ix`: its items, with a
/// submenu's in its place.
fn listed(ix: usize) -> Vec<String> {
    fn walk(items: &[MenuItem], labels: &mut Vec<String>) {
        for item in items {
            match item {
                MenuItem::Action { name, .. } => labels.push(name.to_string()),
                MenuItem::Submenu(submenu) => walk(&submenu.items, labels),
                _ => {}
            }
        }
    }
    let mut labels = Vec::new();
    walk(&app_menus()[ix].items, &mut labels);
    labels
}

#[gpui_kit::test]
fn the_title_bar_draws_the_menus_on_linux_and_windows_only(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx, &["A"]);
    h.cx.update(|_, cx| cx.set_menus(app_menus()));
    h.draw();
    let shown = h.cx.read(application_menu::shown);
    assert_eq!(shown, cfg!(not(target_os = "macos")));
    // macOS shows them in its menu bar.
    assert_eq!(button_drawn(&mut h), shown);
}

#[gpui_kit::test]
fn the_title_bar_menus_open_and_dispatch_to_the_window(cx: &mut TestAppContext) {
    let mut h = harness(cx);
    let pane = h.active_pane();
    let in_title_bar =
        |bounds: Bounds<Pixels>| bounds.top() >= px(0.) && bounds.bottom() <= TITLE_BAR_HEIGHT;

    // Zed's button, left in the title bar, and no names.
    assert!(button_drawn(&mut h));
    let button = h.bounds("title-bar-menu-button".into());
    assert!(in_title_bar(button));
    assert!(button.left() < px(16.));
    assert!(names(&mut h).is_empty());

    // It opens the app menu, with the Settings submenu's items in its
    // place, and the menus' names take its place.
    h.click(button.center(), MouseButton::Left);
    assert_eq!(
        names(&mut h),
        ["forska.ai", "File", "Edit", "View", "Window"]
    );
    assert!(!button_drawn(&mut h));
    assert_eq!(labels(&mut h), listed(0));
    assert!(listed(0).starts_with(&strings(&["Open Settings", "Open Project Settings"])));
    let forska = h.bounds("title-bar-menu-forska.ai".into());
    let file = h.bounds("title-bar-menu-File".into());
    let edit = h.bounds("title-bar-menu-Edit".into());
    let view = h.bounds("title-bar-menu-View".into());
    let window = h.bounds("title-bar-menu-Window".into());
    assert!(in_title_bar(forska) && in_title_bar(window));
    assert!(forska.left() < button.right());
    assert!(forska.right() <= file.left() && file.right() <= edit.left());
    assert!(edit.right() <= view.left() && view.right() <= window.left());
    // Below its name.
    let (_, first) = items(&mut h)[0].clone();
    assert!(first.y > forska.bottom());

    // Pointing at another name opens that one instead.
    let at = name(&mut h, "View");
    h.move_to(at, None);
    assert_eq!(labels(&mut h), listed(3));
    assert!(items(&mut h)[0].1.x > view.left());

    // Its item dispatches to the window, and the menu closes.
    assert!(!h.dock_open());
    click_item(&mut h, "Toggle Left Dock");
    assert!(h.dock_open());
    assert!(button_drawn(&mut h));
    assert!(names(&mut h).is_empty());
    assert!(labels(&mut h).is_empty());

    // A submenu's item too: Settings' Open Settings opens its page.
    let at = h.bounds("title-bar-menu-button".into()).center();
    h.click(at, MouseButton::Left);
    click_item(&mut h, "Open Settings");
    assert_eq!(h.active_label(&pane).as_deref(), Some("Settings"));
    assert!(button_drawn(&mut h));

    // What nothing handles is greyed out: Rename Project…, outside a
    // project window, does nothing and leaves the menu open.
    h.click(at, MouseButton::Left);
    let at = name(&mut h, "File");
    h.move_to(at, None);
    assert_eq!(labels(&mut h), listed(1));
    click_item(&mut h, "Rename Project…");
    assert_eq!(labels(&mut h), listed(1));
    assert_eq!(h.labels(&pane), strings(&["A", "Settings"]));

    // A click on the open menu's name closes it, and the focus goes back.
    h.click(at, MouseButton::Left);
    assert!(button_drawn(&mut h));
    assert!(labels(&mut h).is_empty());
    assert!(h.pane_focused(&pane));

    // As does a click elsewhere.
    let at = h.bounds("title-bar-menu-button".into()).center();
    h.click(at, MouseButton::Left);
    assert!(!labels(&mut h).is_empty());
    let tab = h.tab("A").center();
    h.click(tab, MouseButton::Left);
    assert!(button_drawn(&mut h));
    assert!(labels(&mut h).is_empty());
}

#[gpui_kit::test]
fn the_title_bar_menus_follow_the_keys(cx: &mut TestAppContext) {
    let mut h = harness(cx);
    let pane = h.active_pane();

    // Zed's F10 opens the first; the arrows step through them, round the
    // ends.
    h.keys("f10");
    assert_eq!(
        names(&mut h),
        ["forska.ai", "File", "Edit", "View", "Window"]
    );
    assert_eq!(labels(&mut h), listed(0));
    h.keys("right");
    assert_eq!(labels(&mut h), listed(1));
    h.keys("right right right");
    assert_eq!(labels(&mut h), listed(4));
    h.keys("right");
    assert_eq!(labels(&mut h), listed(0));
    h.keys("left");
    assert_eq!(labels(&mut h), listed(4));
    h.keys("left");
    assert_eq!(labels(&mut h), listed(3));

    // Down to Toggle Left Dock, past the separator, and Enter.
    h.keys("down down down down down enter");
    assert!(h.dock_open());
    assert!(button_drawn(&mut h));

    // F10 again closes it, as Escape does, and the focus goes back.
    let pane_focus = h.cx.update(|_, cx| pane.focus_handle(cx));
    h.cx.update(|window, cx| pane_focus.focus(window, cx));
    h.draw();
    h.keys("f10");
    assert!(!labels(&mut h).is_empty());
    h.keys("f10");
    assert!(labels(&mut h).is_empty());
    assert!(h.pane_focused(&pane));
    h.keys("f10");
    h.keys("escape");
    assert!(labels(&mut h).is_empty());
    assert!(button_drawn(&mut h));
    assert!(h.pane_focused(&pane));
}

/// Opens the menu named `menu` from the title bar's button.
fn open(h: &mut Harness, menu: &str) {
    let at = h.bounds("title-bar-menu-button".into()).center();
    h.click(at, MouseButton::Left);
    let at = name(h, menu);
    h.move_to(at, None);
}

#[gpui_kit::test]
fn the_title_bar_edit_menu_edits_where_the_focus_was(cx: &mut TestAppContext) {
    let mut h = Harness::build(cx, &["A"], Keymap::Linux, true);
    h.cx.update(|_, cx| {
        cx.set_menus(app_menus());
        application_menu::set_shown(true, cx);
    });
    h.draw();
    let pane = h.active_pane();
    // A placeholder tab has the focus, and no text field: Edit's items
    // are greyed out, and a click on one does nothing and leaves the menu
    // open, but for Copy, which gpui-component's root takes for text
    // selected on a page.
    for item in ["Undo", "Redo", "Cut", "Paste", "Select All", "Find"] {
        open(&mut h, "Edit");
        assert_eq!(labels(&mut h), listed(2));
        click_item(&mut h, item);
        assert_eq!(labels(&mut h), listed(2), "{item}");
        h.keys("escape");
        assert!(h.pane_focused(&pane));
    }
    h.cx.write_to_clipboard(ClipboardItem::new_string("before".into()));
    open(&mut h, "Edit");
    click_item(&mut h, "Copy");
    assert!(labels(&mut h).is_empty());
    let copied = |h: &mut Harness| h.cx.read_from_clipboard().and_then(|item| item.text());
    assert_eq!(copied(&mut h).as_deref(), Some("before"));
    assert!(h.pane_focused(&pane));
    // Window lists Minimize and Zoom, without the separator macOS lists the
    // windows after.
    open(&mut h, "Window");
    assert_eq!(labels(&mut h), strings(&["Minimize", "Zoom"]));
    h.keys("escape");

    // In the 🔬 page's TOML view, they apply to it, and it keeps the focus.
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    h.toggle_toml();
    let view = h.toml_views()[0].clone();
    let focused = |h: &mut Harness| {
        h.cx.update(|window, cx| view.focus_handle(cx).is_focused(window))
    };
    assert!(focused(&mut h));
    let toml = h.toml_text(&view);
    h.cx.simulate_input("# ");
    h.draw();
    assert_eq!(h.toml_text(&view), format!("# {toml}"));
    open(&mut h, "Edit");
    click_item(&mut h, "Undo");
    assert!(labels(&mut h).is_empty());
    assert_eq!(h.toml_text(&view), toml);
    assert!(focused(&mut h));

    // Select All, then Copy, puts the whole text on the clipboard.
    open(&mut h, "Edit");
    click_item(&mut h, "Select All");
    open(&mut h, "Edit");
    click_item(&mut h, "Copy");
    assert_eq!(copied(&mut h), Some(toml));
    assert!(focused(&mut h));
}
