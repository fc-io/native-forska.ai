//! Every snapshot, in order: its name and the steps to its state.

use super::*;

pub fn trials() -> Vec<Trial> {
    vec![
        snapshot("01-default", |_| {}),
        snapshot("02-panel-hidden", |shot| shot.key("cmd-b")),
        snapshot("03-tab-hover", |shot| shot.move_to(tab(2), None)),
        // Untitled 5 to the right edge, then Untitled 4 to the bottom of
        // the left pane: a three-way split.
        snapshot("04-split", |shot| {
            shot.drag(tab(5), point(px(1270.), px(430.)));
            shot.drag(tab(4), point(px(500.), px(790.)));
            shot.move_to(point(px(900.), px(600.)), None);
        }),
        snapshot("05-context-menu", |shot| {
            shot.move_to(tab(3), None);
            shot.press(tab(3), MouseButton::Right);
            shot.release(tab(3), MouseButton::Right);
            shot.settle();
        }),
        // Holding Untitled 2 near the content's right edge.
        snapshot("06-drag-split-overlay", |shot| {
            shot.drag_to(tab(2), point(px(1220.), px(420.)));
        }),
        // Holding Untitled 1 over Untitled 4's tab: the drop indicator.
        snapshot("07-drag-reorder", |shot| shot.drag_to(tab(1), tab(4))),
        // More tabs than fit: the bar scrolls and keeps the active tab
        // in view.
        snapshot("08-tab-overflow", |shot| {
            for _ in 0..8 {
                shot.dispatch(Box::new(NewFile));
            }
        }),
        // The split button's menu in the right pane of a split.
        snapshot("09-split-menu", |shot| {
            shot.drag(tab(5), point(px(1270.), px(430.)));
            shot.click(point(px(1266.), px(51.)));
            shot.settle();
        }),
        // A Markdown file in an editor: highlighting, line numbers and
        // the cursor's line, after an untitled tab.
        editor_snapshot("10-editor", |shot| {
            for _ in 0..5 {
                shot.key("down");
            }
        }),
        // A line typed, which the file holds a second later: no dot, as
        // nothing is ever unsaved. The scrollbar that going to the end
        // showed fades first, on the wall clock, so that it isn't caught
        // half way, and the clock passes the write's second meanwhile.
        writable_editor_snapshot("11-editor-edited", |shot| {
            shot.key("cmd-down");
            shot.type_text("unsaved line");
            shot.hide_scrollbars();
        }),
        // The same in a file that can't be written, its directory not
        // there: the tab's dot in Zed's error red, while the write is
        // tried again.
        editor_snapshot("12-editor-write-failed", |shot| {
            shot.key("cmd-down");
            shot.type_text("unsaved line");
            shot.hide_scrollbars();
        }),
        // The permanent 🔬 tab, active: the dot grid, and on the first
        // level, with no data sources, the box to add one.
        tree_snapshot("13-tree-tab", false, |_| {}),
        // Welcome.md pinned next to it: the pin in place of the close
        // button.
        tree_snapshot("14-pinned-tabs", true, |shot| {
            shot.key("ctrl-3");
            shot.key("cmd-k");
            shot.key("shift-enter");
        }),
        // The menu of the tab after it, with "Pin Tab". The 🔬 tab is
        // about 60px wide, so Untitled 1 spans about 300 to 407.
        tree_snapshot("15-pin-tab-menu", false, |shot| {
            let tab = point(px(353.), px(51.));
            shot.move_to(tab, None);
            shot.press(tab, MouseButton::Right);
            shot.release(tab, MouseButton::Right);
            shot.settle();
        }),
        // Welcome.md, the 🔬 tab's neighbour, active and held near the
        // right edge of its own editor: the overlay covers the editor's
        // right half, text and all.
        demo_snapshot("16-editor-drag-split-overlay", |shot| {
            shot.key("ctrl-2");
            shot.drag_to(point(px(355.), px(51.)), point(px(1230.), px(420.)));
        }),
        // Welcome.md split right and then down: three editors on one
        // buffer, the last one focused.
        demo_snapshot("17-editor-three-way-split", |shot| {
            shot.key("ctrl-2");
            shot.key("cmd-k");
            shot.key("right");
            shot.key("cmd-k");
            shot.key("down");
            shot.move_to(point(px(700.), px(600.)), None);
        }),
        // The add box hovered. Box and description are centred together
        // in the 1040px-wide pane right of the dock, so the box spans 539
        // to 707 across and 139 to 247 down.
        tree_snapshot("18-tree-add-data-source-hover", false, |shot| {
            shot.move_to(point(px(623.), px(169.)), None);
        }),
        // A click on it opens the Data Source page after the 🔬 tab:
        // the data sources by group, all off, under a header with the
        // "Add Data Source" button top right.
        tree_snapshot("19-data-source-page", false, |shot| {
            shot.click(point(px(623.), px(169.)));
            shot.move_to(point(px(640.), px(86.)), None);
        }),
        // Two sources switched on: Europe PMC preprints and the first
        // Covidence import.
        tree_snapshot("20-data-sources-on", false, |shot| {
            shot.click(point(px(623.), px(169.)));
            shot.click(point(px(700.), px(170.)));
            shot.click(point(px(700.), px(382.)));
            shot.move_to(point(px(640.), px(86.)), None);
        }),
        // The same two and a source with a long name, back on the 🔬
        // tab: a box each in place of the add box and its description,
        // left of a small plus button. The long name stops at three lines
        // with an ellipsis. The first box is hovered, which shows its
        // remove button: boxes and plus are centred together, so the
        // first box spans 440.5 to 608.5 across.
        tree_snapshot("21-tree-data-sources", false, |shot| {
            shot.click(point(px(623.), px(169.)));
            shot.click(point(px(700.), px(170.)));
            shot.click(point(px(700.), px(382.)));
            shot.key("cmd-w");
            shot.add_source_on(
                "cov | GPT 5.5 xhigh | long-term outcomes after paediatric cardiac \
                 surgery, second screening round",
            );
            shot.move_to(point(px(532.), px(169.)), None);
        }),
        // The two sources of 20, back on the 🔬 tab: their boxes and the
        // plus span what the add box and description below do, so the
        // first box lines up with the add boxes.
        tree_snapshot("22-tree-two-data-sources", false, |shot| {
            shot.click(point(px(623.), px(169.)));
            shot.click(point(px(700.), px(170.)));
            shot.click(point(px(700.), px(382.)));
            shot.key("cmd-w");
            shot.move_to(point(px(640.), px(600.)), None);
        }),
        // The AI Classifier page, opened from its add box: a new prompt to
        // write under "New prompt", with "Add Prompt" on its right, then
        // the saved prompts' groups, "Prompts" open.
        tree_snapshot("23-ai-classifier-page", false, |shot| {
            shot.click(point(px(623.), px(325.)));
            shot.move_to(point(px(640.), px(700.)), None);
        }),
        // The first prompt included: each shows its heading and the day
        // it was saved, then the start of its text in the buffer font,
        // with a chevron to show it all.
        tree_snapshot("24-ai-classifier-prompts", false, |shot| {
            shot.click(point(px(623.), px(325.)));
            shot.click(point(px(640.), px(422.)));
            shot.move_to(point(px(640.), px(30.)), None);
        }),
        // The first two prompts included, back on the 🔬 tab:
        // a box each on the AI Classifiers level, named by its heading,
        // left of a small plus button. The first box is hovered, which
        // shows its remove button.
        tree_snapshot("25-tree-ai-classifiers", false, |shot| {
            shot.click(point(px(623.), px(325.)));
            shot.click(point(px(640.), px(422.)));
            shot.click(point(px(640.), px(524.)));
            shot.key("cmd-w");
            shot.move_to(point(px(623.), px(325.)), None);
        }),
        // Three sources on and two prompts included: an arrow from each
        // source down to each classifier, curving out of the middle of the
        // source's bottom and into the middle of the classifier's top.
        tree_snapshot("26-tree-arrows", false, |shot| {
            shot.click(point(px(623.), px(169.)));
            shot.click(point(px(700.), px(170.)));
            shot.click(point(px(700.), px(382.)));
            shot.key("cmd-w");
            shot.click(point(px(623.), px(325.)));
            shot.click(point(px(640.), px(422.)));
            shot.click(point(px(640.), px(524.)));
            shot.key("cmd-w");
            shot.add_source_on("cov | GPT 5.5 xhigh | 4");
            shot.move_to(point(px(640.), px(700.)), None);
        }),
        // Settings, opened with cmd-,: the providers, each with its kind,
        // a switch, its details and its buttons.
        snapshot("27-settings", |shot| {
            shot.key("cmd-,");
            shot.move_to(point(px(640.), px(30.)), None);
        }),
        // Project Settings, from the app menu: the models for AI
        // suggestions and, by default, AI Classifiers and Analysis or transformation,
        // each in a select.
        snapshot("28-project-settings", |shot| {
            shot.dispatch(Box::new(OpenProjectSettings));
            shot.move_to(point(px(640.), px(30.)), None);
        }),
        // Its select opened: the models, as the web app lists them.
        snapshot("29-project-settings-models", |shot| {
            shot.dispatch(Box::new(OpenProjectSettings));
            shot.click(point(px(807.), px(178.)));
            shot.move_to(point(px(640.), px(30.)), None);
            shot.settle();
        }),
        // Six sources on and five prompts included: four boxes fit on
        // each line beside the plus, and the rest stack under the
        // fourth, which says how many more there are.
        tree_snapshot("30-tree-stacked", false, |shot| {
            for n in 1..=6 {
                shot.add_source_on(&format!("cov | GPT 5.5 xhigh | {n}"));
            }
            shot.include_prompts(5);
            shot.move_to(point(px(640.), px(700.)), None);
        }),
        // The first included prompt's box clicked: its page, "AI
        // Classifier: Study Design Criteria", with the prompt to edit: its
        // heading, allowed answers and text under section headings.
        tree_snapshot("31-prompt-page", false, |shot| {
            shot.click(point(px(623.), px(325.)));
            shot.click(point(px(640.), px(422.)));
            shot.click(point(px(640.), px(524.)));
            shot.key("cmd-w");
            shot.click(point(px(623.), px(325.)));
            shot.move_to(point(px(640.), px(30.)), None);
        }),
        // The sources and classifiers of "26-tree-arrows", with the button
        // in the page's top right corner turned on: no arrows, plus
        // buttons or description, and down the page's right side a
        // button to insert a row in each gap between rows and under the
        // last, a handle on each row but the data sources', and at its
        // edge a remove button on each row but the data sources'.
        tree_snapshot("32-tree-edit-rows", false, |shot| {
            shot.click(point(px(623.), px(169.)));
            shot.click(point(px(700.), px(170.)));
            shot.click(point(px(700.), px(382.)));
            shot.key("cmd-w");
            shot.click(point(px(623.), px(325.)));
            shot.click(point(px(640.), px(422.)));
            shot.click(point(px(640.), px(524.)));
            shot.key("cmd-w");
            shot.add_source_on("cov | GPT 5.5 xhigh | 4");
            shot.click(point(px(1248.), px(90.)));
            shot.move_to(point(px(640.), px(700.)), None);
        }),
        // "32-tree-edit-rows" with the insert button under the data
        // sources clicked: a row there, in a darker band with as much
        // band above and below its add boxes, for an AI Classifier and an
        // Analysis or transformation, as there is page between it and the rows
        // next to it, the insert buttons on its band's edges; its handle,
        // and its remove button right of that, as the rows under it have.
        tree_snapshot("33-tree-inserted-row", false, |shot| {
            shot.click(point(px(623.), px(169.)));
            shot.click(point(px(700.), px(170.)));
            shot.click(point(px(700.), px(382.)));
            shot.key("cmd-w");
            shot.click(point(px(623.), px(325.)));
            shot.click(point(px(640.), px(422.)));
            shot.click(point(px(640.), px(524.)));
            shot.key("cmd-w");
            shot.add_source_on("cov | GPT 5.5 xhigh | 4");
            shot.click(point(px(1248.), px(90.)));
            shot.click(point(px(1208.), px(278.)));
            shot.move_to(point(px(640.), px(780.)), None);
        }),
        // A row inserted under the AI Classifiers, dragged by its handle up
        // past the AI Classifiers' middle and not yet dropped: it has
        // traded places with them, dimmed, and the pointer carries its
        // handle.
        tree_snapshot("34-tree-drag-row", false, |shot| {
            shot.click(point(px(623.), px(169.)));
            shot.click(point(px(700.), px(170.)));
            shot.click(point(px(700.), px(382.)));
            shot.key("cmd-w");
            shot.click(point(px(623.), px(325.)));
            shot.click(point(px(640.), px(422.)));
            shot.click(point(px(640.), px(524.)));
            shot.key("cmd-w");
            shot.add_source_on("cov | GPT 5.5 xhigh | 4");
            shot.click(point(px(1248.), px(90.)));
            shot.click(point(px(1208.), px(451.)));
            shot.drag_to(point(px(1208.), px(520.)), point(px(1208.), px(340.)));
        }),
        // Three rows inserted under the data sources, more than the
        // page holds, scrolled to the end: the last row as far above
        // the page's bottom as the first sits below its top, the dots
        // scrolled with the rows, and insert buttons in the half gaps
        // between the inserted rows.
        tree_snapshot("35-tree-scrolled", false, |shot| {
            shot.click(point(px(1248.), px(90.)));
            shot.click(point(px(1208.), px(278.)));
            shot.click(point(px(1208.), px(258.)));
            shot.click(point(px(1208.), px(258.)));
            shot.scroll(point(px(640.), px(400.)), point(px(0.), px(-10000.)));
            shot.move_to(point(px(100.), px(700.)), None);
        }),
        // The sources and classifiers of "26-tree-arrows", running: the
        // play button in the page's top left corner clicked, a pause
        // button in its place, and the arrows dashed, at the start of
        // their flow. The data sources' "…" button is hovered: the
        // row's name, and the records the sources hold in all.
        tree_snapshot("36-tree-running", false, |shot| {
            shot.click(point(px(623.), px(169.)));
            shot.click(point(px(700.), px(170.)));
            shot.click(point(px(700.), px(382.)));
            shot.key("cmd-w");
            shot.click(point(px(623.), px(325.)));
            shot.click(point(px(640.), px(422.)));
            shot.click(point(px(640.), px(524.)));
            shot.key("cmd-w");
            shot.add_source_on("cov | GPT 5.5 xhigh | 4");
            shot.click(point(px(272.), px(90.)));
            shot.move_to(point(px(1248.), px(192.)), None);
        }),
        // The AI Classifiers row's "…" button clicked: pressed, with its
        // menu under it, "Row Settings" and "Remove Row", and the row
        // highlighted.
        tree_snapshot("37-tree-row-actions-menu", false, |shot| {
            shot.click(point(px(1248.), px(364.)));
            shot.settle();
        }),
        // The sources and classifiers of "26-tree-arrows", the pointer over
        // the AI Classifiers row's "…" button: the row's band, under the
        // arrows, half way to the rows above and below.
        tree_snapshot("38-tree-row-highlight", false, |shot| {
            shot.click(point(px(623.), px(169.)));
            shot.click(point(px(700.), px(170.)));
            shot.click(point(px(700.), px(382.)));
            shot.key("cmd-w");
            shot.click(point(px(623.), px(325.)));
            shot.click(point(px(640.), px(422.)));
            shot.click(point(px(640.), px(524.)));
            shot.key("cmd-w");
            shot.add_source_on("cov | GPT 5.5 xhigh | 4");
            shot.move_to(point(px(1248.), px(364.)), None);
            shot.settle();
        }),
        // "33-tree-inserted-row" with row editing turned off again and the
        // inserted row's band faded away, as it marks the row new only:
        // its "…" button where its remove button was.
        tree_snapshot("39-tree-inserted-row-faded", false, |shot| {
            shot.click(point(px(623.), px(169.)));
            shot.click(point(px(700.), px(170.)));
            shot.click(point(px(700.), px(382.)));
            shot.key("cmd-w");
            shot.click(point(px(623.), px(325.)));
            shot.click(point(px(640.), px(422.)));
            shot.click(point(px(640.), px(524.)));
            shot.key("cmd-w");
            shot.add_source_on("cov | GPT 5.5 xhigh | 4");
            shot.click(point(px(1248.), px(90.)));
            shot.click(point(px(1208.), px(278.)));
            shot.click(point(px(1248.), px(90.)));
            shot.move_to(point(px(640.), px(780.)), None);
            for _ in 0..3 {
                shot.settle();
            }
        }),
        // The AI Classifiers row's Row Settings page, from its "…" menu:
        // the row's name to change.
        tree_snapshot("40-row-settings", false, |shot| {
            shot.click(point(px(1248.), px(364.)));
            shot.settle();
            for key in ["down", "down", "down", "enter"] {
                shot.key(key);
            }
            shot.settle();
        }),
        // The 🔬 tab split right: two panes of about 520px, too narrow
        // for each level's description to clear its "…" button, so the
        // descriptions are hidden and each add box centred alone.
        tree_snapshot("41-tree-narrow", false, |shot| {
            shot.key("cmd-k");
            shot.key("right");
            shot.move_to(point(px(100.), px(700.)), None);
        }),
        // Two sources, two prompts in the AI Classifiers row, and a second
        // AI Classifier row under it with a fourth, its band faded: arrows
        // from each source to each classifier of the first row, and from
        // each of those to the second row's.
        tree_snapshot("42-tree-arrows-rows", false, |shot| {
            shot.add_source_on("cov | GPT 5.5 xhigh | 1");
            shot.add_source_on("cov | GPT 5.5 xhigh | 2");
            shot.include_prompts(2);
            shot.add_classifier_row(2, 3..4);
            shot.move_to(point(px(100.), px(780.)), None);
            for _ in 0..3 {
                shot.settle();
            }
        }),
        // A source on and a prompt included, then left out again: with
        // nothing to run, the play button that showed stays, a disabled
        // stop sign.
        tree_snapshot("43-tree-stopped", false, |shot| {
            shot.add_source_on("cov | GPT 5.5 xhigh | 1");
            shot.include_prompts(1);
            shot.include_prompts(1);
            shot.move_to(point(px(100.), px(780.)), None);
        }),
        // The Data Source page with the pointer on its "Add Data Source"
        // button, which spans about 1123 to 1264 across and 75 to 98
        // down: its menu under it, right-aligned: "New…", the Europe PMC
        // sources, the patient records, locked, the kinds of source, and
        // "Other Forska Projects", each section apart.
        tree_snapshot("44-data-source-add-menu", false, |shot| {
            shot.click(point(px(623.), px(169.)));
            shot.move_to(point(px(1194.), px(86.)), None);
            shot.settle();
        }),
        // The sources and classifiers of "26-tree-arrows", the 🔬 tab
        // split right, and the `{}` button of the page on the right
        // clicked, which spans about 1211 to 1233 across: that page shows
        // the layout as TOML in its rows' place, the data sources' routes
        // and the prompts' ids in the rows, under its buttons, the `{}`
        // pressed, beside the rows of the 🔬 page on the left.
        tree_snapshot("45-tree-toml", false, |shot| {
            shot.click(point(px(623.), px(169.)));
            shot.click(point(px(700.), px(170.)));
            shot.click(point(px(700.), px(382.)));
            shot.key("cmd-w");
            shot.click(point(px(623.), px(325.)));
            shot.click(point(px(640.), px(422.)));
            shot.click(point(px(640.), px(524.)));
            shot.key("cmd-w");
            shot.key("cmd-k");
            shot.key("right");
            shot.click(point(px(1222.), px(90.)));
            shot.move_to(point(px(100.), px(780.)), None);
        }),
        // The TOML of "45-tree-toml" with its last quote deleted: it
        // says why it doesn't apply under the text, and with nothing to
        // run, both 🔬 pages' play buttons are stop signs. The
        // scrollbars that going to the end showed have faded.
        tree_snapshot("46-tree-toml-error", false, |shot| {
            shot.click(point(px(623.), px(169.)));
            shot.click(point(px(700.), px(170.)));
            shot.click(point(px(700.), px(382.)));
            shot.key("cmd-w");
            shot.click(point(px(623.), px(325.)));
            shot.click(point(px(640.), px(422.)));
            shot.click(point(px(640.), px(524.)));
            shot.key("cmd-w");
            shot.key("cmd-k");
            shot.key("right");
            shot.click(point(px(1222.), px(90.)));
            shot.key("cmd-down");
            shot.key("backspace");
            shot.key("backspace");
            shot.move_to(point(px(100.), px(780.)), None);
            shot.hide_scrollbars();
        }),
        // The demo as it opens, the agent panel's thread empty: its
        // hint, the example questions, and the composer with the model
        // picker and the send button, muted with nothing to send.
        agent_snapshot("47-agent-panel", |_| {}),
        // Two Europe PMC sources on, a question answered with a
        // Markdown table, and a follow-up answered with a list.
        agent_snapshot("48-agent-conversation", |shot| {
            shot.europe_pmc_on();
            shot.ask("How many data sources are on and what are their record counts?");
            shot.ask("Which AI Classifier prompts does the tree use?");
        }),
        // "Branch From Here" on the Analysis or transformation row, the last: a border
        // around it alone, with two tabs, Branch 2 and Branch 3, each
        // holding an Analysis or transformation row with its add box, Branch 3, the copy,
        // shown, and no border around the rows above it.
        tree_snapshot("49-tree-branch-last-row", false, |shot| {
            shot.branch_rows(&[2]);
            shot.move_to(point(px(100.), px(780.)), None);
        }),
        // Two sources on and two prompts included, then "Branch From Here"
        // on the data sources row: one border around every row, Branch 1's
        // set, with tabs Branch 1 and Branch 2, Branch 2's copy shown, with
        // the same sources and prompts.
        tree_snapshot("50-tree-branch-from-here", false, |shot| {
            shot.add_source_on("cov | GPT 5.5 xhigh | 1");
            shot.add_source_on("cov | GPT 5.5 xhigh | 2");
            shot.include_prompts(2);
            shot.branch_rows(&[0]);
            shot.move_to(point(px(100.), px(780.)), None);
        }),
        // The sources and prompts of "50-tree-branch-from-here",
        // "Branch From Here" on the AI Classifiers row, then "Add Branch"
        // on its copy, which starts its tab: a set of three tabs from the
        // AI Classifiers row down, the third shown, the data sources row
        // above outside, the arrows running across the border's top edge.
        tree_snapshot("51-tree-add-branch-second", false, |shot| {
            shot.add_source_on("cov | GPT 5.5 xhigh | 1");
            shot.add_source_on("cov | GPT 5.5 xhigh | 2");
            shot.include_prompts(2);
            shot.branch_rows(&[1, 1]);
            shot.move_to(point(px(100.), px(780.)), None);
        }),
        // "Branch From Here" on the AI Classifiers row: a border around it
        // and the Analysis or transformation row, the data sources row above it outside.
        tree_snapshot("52-tree-branch-from-here-second", false, |shot| {
            shot.add_source_on("cov | GPT 5.5 xhigh | 1");
            shot.add_source_on("cov | GPT 5.5 xhigh | 2");
            shot.include_prompts(2);
            shot.branch_rows(&[1]);
            shot.move_to(point(px(100.), px(780.)), None);
        }),
        // "Branch From Here" on the data sources row, then "Add Branch" on
        // Branch 2's top row: a third tab, a copy of Branch 2, after it,
        // shown.
        tree_snapshot("53-tree-branch-third-tab", false, |shot| {
            shot.add_source_on("cov | GPT 5.5 xhigh | 1");
            shot.branch_rows(&[0, 0]);
            shot.move_to(point(px(100.), px(780.)), None);
        }),
        // Branch 1 and Branch 2 around every row, then in Branch 2's tab
        // the Analysis or transformation row branched, and its copy, alone in its tab:
        // a set in the tab, and a set in that, each with its border
        // further in, the inner set's tabs beside the outer's, a step down.
        tree_snapshot("54-tree-branch-nested", false, |shot| {
            shot.add_source_on("cov | GPT 5.5 xhigh | 1");
            shot.add_source_on("cov | GPT 5.5 xhigh | 2");
            shot.include_prompts(2);
            shot.branch_rows(&[0, 2, 2]);
            shot.move_to(point(px(100.), px(780.)), None);
            for _ in 0..3 {
                shot.settle();
            }
        }),
        // The AI Classifiers row branched, then its copy, shown, made an AI
        // analysis row and Branch 2's tab clicked: the AI Classifiers row
        // with its two prompts, while Branch 3 holds Analysis or transformation rows.
        tree_snapshot("55-tree-branch-tabs-switched", false, |shot| {
            shot.add_source_on("cov | GPT 5.5 xhigh | 1");
            shot.add_source_on("cov | GPT 5.5 xhigh | 2");
            shot.include_prompts(2);
            shot.branch_rows(&[1]);
            shot.make_analysis(1);
            shot.click(point(px(294.), px(305.)));
            shot.move_to(point(px(100.), px(780.)), None);
        }),
        // The branches of "54-tree-branch-nested", the data sources row's
        // "…" button clicked: the row highlighted across the page, under
        // the borders, and its menu, with the row first in its tab "Add
        // Row Above Outside the Branch" first, disabled as "Add Row
        // Above" is, "Add Branch" and "Branch Settings" now that there are
        // branches, and no item that adds a row under the tab.
        tree_snapshot("56-tree-branches-row-actions-menu", false, |shot| {
            shot.add_source_on("cov | GPT 5.5 xhigh | 1");
            shot.add_source_on("cov | GPT 5.5 xhigh | 2");
            shot.include_prompts(2);
            shot.branch_rows(&[0, 2, 2]);
            shot.click(point(px(1203.), px(228.)));
            shot.move_to(point(px(100.), px(780.)), None);
            shot.settle();
        }),
        // The branches of "54-tree-branch-nested" while editing rows, with
        // a row inserted under the AI Classifiers row, in its tab: the new
        // row's band across the page, under the borders, and the edges
        // moved apart for an insert button on each side of every edge,
        // and one under the last row, inside every set.
        tree_snapshot("57-tree-branches-edit-rows", false, |shot| {
            shot.add_source_on("cov | GPT 5.5 xhigh | 1");
            shot.add_source_on("cov | GPT 5.5 xhigh | 2");
            shot.include_prompts(2);
            shot.branch_rows(&[0, 2, 2]);
            shot.click(point(px(1248.), px(90.)));
            shot.insert_row_below(1);
            shot.move_to(point(px(100.), px(780.)), None);
        }),
        // The Branch Settings page of the AI Classifiers row's tab, Branch
        // 4, with its name to change, its rows, and "Remove Branch" top
        // right.
        tree_snapshot("58-branch-settings", false, |shot| {
            shot.add_source_on("cov | GPT 5.5 xhigh | 1");
            shot.include_prompts(2);
            shot.branch_rows(&[0, 1]);
            shot.show_branch_settings(4);
            shot.move_to(point(px(640.), px(30.)), None);
            shot.settle();
        }),
        // The branches of "54-tree-branch-nested" on the 🔬 page split
        // right, and the page on the right showing the TOML, its cursor
        // gone down to the first set in a tab: Branch 1's set is the top
        // level, its `[[branches]]`, and each set the last item of a tab's
        // rows, its `[[branches.rows.branches]]`.
        tree_snapshot("59-tree-branches-toml", false, |shot| {
            shot.add_source_on("cov | GPT 5.5 xhigh | 1");
            shot.add_source_on("cov | GPT 5.5 xhigh | 2");
            shot.include_prompts(2);
            shot.branch_rows(&[0, 2, 2]);
            shot.key("cmd-k");
            shot.key("right");
            shot.click(point(px(1222.), px(90.)));
            for _ in 0..51 {
                shot.key("down");
            }
            shot.move_to(point(px(100.), px(780.)), None);
            shot.hide_scrollbars();
        }),
        // The Analysis or transformation row branched, and its copy, alone in its tab,
        // then "Branch From Here" on the data sources row: the whole tree
        // copied, a border around every row with tabs Branch 1 and Branch
        // 8, the copy, shown, and in it copies of both sets, each showing
        // the copy of the tab that showed.
        tree_snapshot("60-tree-branch-from-here-wraps-sets", false, |shot| {
            shot.add_source_on("cov | GPT 5.5 xhigh | 1");
            shot.add_source_on("cov | GPT 5.5 xhigh | 2");
            shot.include_prompts(2);
            shot.branch_rows(&[2, 2, 0]);
            shot.move_to(point(px(100.), px(780.)), None);
            for _ in 0..3 {
                shot.settle();
            }
        }),
        // "47-agent-panel" with the dock at its narrowest: the
        // composer's placeholder wraps onto a second line, as typed
        // text would, and the composer stays four lines tall.
        agent_snapshot("61-agent-panel-narrow", |shot| {
            shot.resize_left_dock(AGENT_PANEL_MIN_WIDTH);
        }),
        // Branch 1 and Branch 2 around every row, Branch 2 shown, and the
        // AI Classifiers row branched, the pointer over Branch 1's tab: its
        // close button shows after its name, in the room the tab keeps for
        // it, and no other tab's does.
        tree_snapshot("62-tree-branch-tab-close", false, |shot| {
            shot.add_source_on("cov | GPT 5.5 xhigh | 1");
            shot.add_source_on("cov | GPT 5.5 xhigh | 2");
            shot.include_prompts(2);
            shot.branch_rows(&[0, 1]);
            shot.move_to(point(px(290.), px(132.)), None);
        }),
        // "26-tree-arrows" zoomed in three steps with cmd-=, to an 18px
        // buffer font: the page, its boxes, text, arrows, dots and
        // buttons a fifth larger, the tab bar and dock as they were.
        tree_snapshot("63-tree-zoomed", false, |shot| {
            shot.click(point(px(623.), px(169.)));
            shot.click(point(px(700.), px(170.)));
            shot.click(point(px(700.), px(382.)));
            shot.key("cmd-w");
            shot.click(point(px(623.), px(325.)));
            shot.click(point(px(640.), px(422.)));
            shot.click(point(px(640.), px(524.)));
            shot.key("cmd-w");
            shot.add_source_on("cov | GPT 5.5 xhigh | 4");
            shot.move_to(point(px(640.), px(780.)), None);
            for _ in 0..3 {
                shot.key("cmd-=");
            }
        }),
        // The first question of "48-agent-conversation" answered, then
        // the panel, focused, zoomed in three steps: its
        // UI font 19px and its buffer font 15px, the table's columns
        // still fitting their text; the 🔬 page as it was.
        agent_snapshot("64-agent-panel-zoomed", |shot| {
            shot.europe_pmc_on();
            shot.ask("How many data sources are on and what are their record counts?");
            // A click in the composer, at about 200 by 690, focuses it.
            shot.click(point(px(200.), px(690.)));
            for _ in 0..3 {
                shot.key("cmd-=");
            }
        }),
        // "10-editor" zoomed in three steps: the buffer font 18px, its
        // lines and line numbers taller.
        editor_snapshot("65-editor-zoomed", |shot| {
            for _ in 0..5 {
                shot.key("down");
            }
            for _ in 0..3 {
                shot.key("cmd-=");
            }
        }),
        // The Analysis or transformation page, opened from its add box: the analyses,
        // the Filter, Deduplicate and Count records, each with its icon,
        // what it does and a switch, off.
        tree_snapshot("66-ai-analysis-page", false, |shot| {
            shot.click(point(px(623.), px(513.)));
            shot.move_to(point(px(640.), px(700.)), None);
        }),
        // Its switch on: the row runs the Filter.
        tree_snapshot("67-ai-analysis-filter-on", false, |shot| {
            shot.click(point(px(623.), px(513.)));
            shot.run_ai_filter(2);
            shot.move_to(point(px(640.), px(700.)), None);
        }),
        // A source on, a prompt included and the Filter run: the AI
        // analysis row's box, named after it, an arrow into it from the
        // AI Classifier's box, and under its name its three square
        // buttons, an eye, a cog wheel and "…". The pointer is over the
        // box, which shows its remove button.
        tree_snapshot("68-tree-ai-filter", false, |shot| {
            shot.add_source_on("cov | GPT 5.5 xhigh | 1");
            shot.include_prompts(1);
            shot.run_ai_filter(2);
            shot.move_to(point(px(721.), px(508.)), None);
        }),
        // Its "…" button clicked: pressed, with its menu under it, "Show
        // Filter analysis", "Show Filter settings" and "Remove
        // Analysis".
        tree_snapshot("69-tree-ai-filter-menu", false, |shot| {
            shot.add_source_on("cov | GPT 5.5 xhigh | 1");
            shot.include_prompts(1);
            shot.run_ai_filter(2);
            shot.click(point(px(757.), px(552.)));
            shot.settle();
        }),
        // A Covidence import on: its eye clicked, the "Filter analysis"
        // page, after the 🔬 tab, under the row's name: the import's records
        // of the sample articles, after the web app's reviews page, the
        // filters over them.
        tree_snapshot("70-filter-analysis-page", false, |shot| {
            shot.add_source_on("cov | GPT 5.5 xhigh | 1");
            shot.include_prompts(1);
            shot.run_ai_filter(2);
            shot.click(point(px(685.), px(552.)));
            shot.move_to(point(px(120.), px(400.)), None);
        }),
        // The Europe PMC PubMed Mirror and OpenAlex on instead, the dock
        // hidden and the page scrolled to the rows: the first 50 of their
        // 130 records, an article both hold twice, one under the other,
        // each with its source.
        tree_snapshot("71-filter-analysis-table", false, |shot| {
            shot.sources_on(&[
                "/api/datasources/import/pubmed",
                "/api/datasources/import/openalex",
            ]);
            shot.include_prompts(1);
            shot.run_ai_filter(2);
            shot.click(point(px(685.), px(552.)));
            shot.key("cmd-b");
            shot.scroll(point(px(640.), px(500.)), point(px(0.), px(-300.)));
            shot.move_to(point(px(900.), px(86.)), None);
        }),
        // The Filter run with no data source on and no prompt in
        // the AI Classifier: its eye clicked, the Filter analysis page
        // says what it lacks in place of the articles.
        tree_snapshot("72-filter-analysis-not-connected", false, |shot| {
            shot.run_ai_filter(2);
            shot.click(point(px(685.), px(552.)));
            shot.move_to(point(px(120.), px(400.)), None);
        }),
        // October 2026's upload days picked, and the calendar button,
        // which shows them, clicked again: the calendar opens under it
        // on October with the days picked, and "Clear Dates".
        tree_snapshot("73-filter-analysis-dates", false, |shot| {
            shot.add_source_on("cov | GPT 5.5 xhigh | 1");
            shot.include_prompts(1);
            shot.run_ai_filter(2);
            shot.click(point(px(685.), px(552.)));
            shot.pick_upload_days("2026-10-01", "2026-10-31");
            // The calendar button, at about 805 by 247, under the answer
            // filter.
            shot.click(point(px(805.), px(247.)));
            shot.move_to(point(px(120.), px(400.)), None);
        }),
        // "31-prompt-page" with Range picked from its Valid
        // Classifications select, four items down from "Yes, No or
        // Maybe": its bounds, From 1 to 10, side by side under it.
        tree_snapshot("74-prompt-page-range", false, |shot| {
            shot.click(point(px(623.), px(325.)));
            shot.click(point(px(640.), px(422.)));
            shot.click(point(px(640.), px(524.)));
            shot.key("cmd-w");
            shot.click(point(px(623.), px(325.)));
            // The select, at about 758 by 252.
            shot.click(point(px(758.), px(252.)));
            for key in ["down", "down", "down", "down", "enter"] {
                shot.key(key);
            }
            shot.move_to(point(px(640.), px(30.)), None);
        }),
        // "31-prompt-page" with Custom text picked, two items down from
        // "Yes, No or Maybe": its answers, yes, no and maybe, one to a
        // row, each with a remove button on its right, and "Add
        // Classification" under them.
        tree_snapshot("75-prompt-page-custom-text", false, |shot| {
            shot.click(point(px(623.), px(325.)));
            shot.click(point(px(640.), px(422.)));
            shot.click(point(px(640.), px(524.)));
            shot.key("cmd-w");
            shot.click(point(px(623.), px(325.)));
            shot.click(point(px(758.), px(252.)));
            for key in ["down", "down", "enter"] {
                shot.key(key);
            }
            shot.move_to(point(px(640.), px(30.)), None);
        }),
        // The Filter's cog wheel clicked: the "Filter settings"
        // page, after the 🔬 tab, listing the AI Classifier row's two
        // prompts, with no branch's name, as there is only the default
        // branch.
        tree_snapshot("76-ai-filter-settings", false, |shot| {
            shot.add_source_on("cov | GPT 5.5 xhigh | 1");
            shot.include_prompts(2);
            shot.run_ai_filter(2);
            // The cog wheel, right of the eye.
            shot.click(point(px(721.), px(552.)));
            shot.move_to(point(px(120.), px(400.)), None);
        }),
        // "Branch From Here" on the AI Classifier row: the copy of the AI
        // filter's page lists the prompts of the copy of the AI Classifier
        // row, above it in its branch, in one list, and at the top the
        // branches around it, "Branch 1 » Branch 3".
        tree_snapshot("77-ai-filter-settings-branches", false, |shot| {
            shot.add_source_on("cov | GPT 5.5 xhigh | 1");
            shot.include_prompts(2);
            shot.run_ai_filter(2);
            shot.branch_rows(&[1]);
            shot.show_analysis_settings(2);
            shot.move_to(point(px(120.), px(400.)), None);
        }),
        // Answers picked to keep, one to a line, yes and maybe of the
        // first prompt; a range slider over the second's answers, whole
        // numbers from 1 to 10, its ends at 4 and 8; and the third, whose
        // answers are any text, with "LLM as a judge" picked and its
        // criteria under it.
        tree_snapshot("78-ai-filter-settings-answers", false, |shot| {
            shot.add_source_on("cov | GPT 5.5 xhigh | 1");
            shot.set_answer_type(1, "1 <= number.integer <= 10");
            shot.set_answer_type(2, "");
            shot.include_prompts(3);
            shot.run_ai_filter(2);
            shot.keep_answers(2, &[(0, "yes"), (0, "maybe")]);
            shot.keep_range(2, 1, (4, 8));
            shot.keep_text(
                2,
                2,
                TextKeep::Judge,
                "The participants are adults, 18 or older.",
            );
            shot.show_analysis_settings(2);
            shot.move_to(point(px(120.), px(400.)), None);
        }),
        // A prompt whose answers are any text, with "Matches regex" picked
        // and a pattern that isn't one, which the line under it says.
        tree_snapshot("79-ai-filter-settings-regex", false, |shot| {
            shot.add_source_on("cov | GPT 5.5 xhigh | 1");
            shot.set_answer_type(0, "");
            shot.include_prompts(1);
            shot.run_ai_filter(2);
            shot.keep_text(2, 0, TextKeep::Regex, "(?i)\\b(adults?");
            shot.show_analysis_settings(2);
            shot.move_to(point(px(120.), px(400.)), None);
        }),
        // A line typed while another app rewrote the file: the write
        // leaves the file alone, and the tab shows Zed's conflict dot, in
        // its warning yellow, until one version is picked.
        writable_editor_snapshot("80-editor-changed-on-disk", |shot| {
            shot.key("cmd-down");
            shot.type_text("unsaved line");
            std::fs::write(super::writable_welcome(), "# Rewritten elsewhere\n").unwrap();
            shot.hide_scrollbars();
        }),
        // "70-filter-analysis-page" with the AI Classifier's answer filter
        // clicked: its list opens under it, where the arrow keys and enter
        // pick yes and maybe, which show as chips in the select, ticked in
        // the list, and the articles narrow to those that gave one; beside
        // it "Save Configuration", now that they differ from what the AI
        // filter keeps.
        tree_snapshot("81-filter-analysis-answers", false, |shot| {
            shot.add_source_on("cov | GPT 5.5 xhigh | 1");
            shot.include_prompts(1);
            shot.run_ai_filter(2);
            shot.click(point(px(685.), px(552.)));
            // The select, at about 400 by 162.
            shot.click(point(px(400.), px(162.)));
            for key in ["down", "enter", "down", "down", "enter"] {
                shot.key(key);
            }
            shot.move_to(point(px(120.), px(400.)), None);
        }),
        // The Europe PMC PubMed Mirror and OpenAlex on, a prompt included
        // and Count records run: its box shows under its name the 130
        // records the row receives, in place of the buttons. The pointer is
        // over the box, which shows its remove button.
        tree_snapshot("82-tree-count-records", false, |shot| {
            shot.sources_on(&[
                "/api/datasources/import/pubmed",
                "/api/datasources/import/openalex",
            ]);
            shot.include_prompts(1);
            shot.run_analysis(2, Analysis::CountRecords);
            shot.move_to(point(px(721.), px(508.)), None);
        }),
        // Running Deduplicate instead: its box shows under its name that 30
        // of the 130 records are duplicates, and 100 remain.
        tree_snapshot("83-tree-deduplicate", false, |shot| {
            shot.sources_on(&[
                "/api/datasources/import/pubmed",
                "/api/datasources/import/openalex",
            ]);
            shot.include_prompts(1);
            shot.run_analysis(2, Analysis::Deduplicate);
            shot.move_to(point(px(640.), px(700.)), None);
        }),
        // An article's page, as its title on the Filter analysis page shows
        // it: one whose study Covidence holds two records of, the human
        // reviewers' decision agreeing with the LLM's, its six judgments.
        tree_snapshot("84-article-page", false, |shot| {
            shot.show_article(92);
            shot.move_to(point(px(120.), px(400.)), None);
        }),
    ]
}
