//! A layout read with items after a set, from a file from before branches
//! never merged or from TOML typed in, made into one without: the items
//! after each set go into every tab of it.

use std::collections::HashMap;

use super::*;

impl Layout {
    /// The layout with nothing after a set: in each sequence, the items
    /// after a set are pushed into every tab of it, those of its first tab
    /// the items themselves and those of each other tab a deep copy of
    /// them, and so on into the sets in the tabs, so that each way through
    /// the tabs holds the rows it held, but rows of its own. A copy has new
    /// rows, numbered on from the highest row id, with what was set on the
    /// rows it copies, and new branches, numbered on from the highest branch
    /// id and named after their ids; what an AI filter in it keeps of an AI
    /// Classifier in it is kept of the AI Classifier's copy, and of one
    /// above the set as it was. A layout already without is as it was.
    /// Fails only when there are no ids left for the copies.
    pub(super) fn normalized(mut self) -> Result<Self, String> {
        let mut ids = Ids {
            row: self.tree.rows().iter().map(|row| row.id).max().unwrap_or(0),
            branch: self
                .tree
                .branches()
                .iter()
                .map(|branch| branch.id)
                .fold(DEFAULT_BRANCH_ID, usize::max),
        };
        for branch in &mut self.tree.top.branches {
            push_down(&mut branch.items, &mut ids)?;
        }
        Ok(self)
    }
}

/// The highest ids taken, of the rows and of the branches.
struct Ids {
    row: usize,
    branch: usize,
}

impl Ids {
    /// The next row id, up to [`MAX_ROW_ID`].
    fn row(&mut self) -> Result<usize, String> {
        if self.row >= MAX_ROW_ID {
            return Err(format!(
                "no row ids are left, up to {MAX_ROW_ID}, for the rows a set's branches copy"
            ));
        }
        self.row += 1;
        Ok(self.row)
    }

    /// The next branch id, up to [`MAX_BRANCH_ID`].
    fn branch(&mut self) -> Result<usize, String> {
        if self.branch >= MAX_BRANCH_ID {
            return Err(format!(
                "no branch ids are left, up to {MAX_BRANCH_ID}, for the branches a set's \
                 branches copy"
            ));
        }
        self.branch += 1;
        Ok(self.branch)
    }
}

/// Pushes the items after the first set of `items` into every tab of it,
/// the first tab's the items themselves and the others' copies, the copies
/// made in the tabs' order, then does the same in each tab.
fn push_down(items: &mut Vec<Item<LayoutRow>>, ids: &mut Ids) -> Result<(), String> {
    let Some(at) = items.iter().position(|item| matches!(item, Item::Set(_))) else {
        return Ok(());
    };
    let after: Vec<Item<LayoutRow>> = items.drain(at + 1..).collect();
    let Some(Item::Set(set)) = items.last_mut() else {
        unreachable!("the set is left last")
    };
    if !after.is_empty() {
        for branch in set.branches.iter_mut().skip(1) {
            let copy = copy_items(&after, ids)?;
            branch.items.extend(copy);
        }
        set.branches[0].items.extend(after);
    }
    for branch in &mut set.branches {
        push_down(&mut branch.items, ids)?;
    }
    Ok(())
}

/// A deep copy of `items`: new rows and branches, numbered on in `ids`, and
/// what an AI filter in them keeps of an AI Classifier in them kept of its
/// copy.
fn copy_items(items: &[Item<LayoutRow>], ids: &mut Ids) -> Result<Vec<Item<LayoutRow>>, String> {
    let mut copies = HashMap::new();
    let mut copied = copy_block(items, ids, &mut copies)?;
    remap_kept(&mut copied, &copies);
    Ok(copied)
}

/// A copy of `items`, each row with a new id, which `copies` records by
/// the id of the row it copies, and each branch a new branch named after its
/// id.
fn copy_block(
    items: &[Item<LayoutRow>],
    ids: &mut Ids,
    copies: &mut HashMap<usize, usize>,
) -> Result<Vec<Item<LayoutRow>>, String> {
    items
        .iter()
        .map(|item| match item {
            Item::Row(row) => {
                let id = ids.row()?;
                copies.insert(row.id, id);
                Ok(Item::Row(LayoutRow { id, ..row.clone() }))
            }
            Item::Set(set) => {
                let branches = set
                    .branches
                    .iter()
                    .map(|branch| {
                        let id = ids.branch()?;
                        Ok(Branch::new(id, copy_block(&branch.items, ids, copies)?))
                    })
                    .collect::<Result<_, String>>()?;
                Ok(Item::Set(BranchSet { branches }))
            }
        })
        .collect()
}

/// Makes what each AI filter in `items` keeps of a row that `copies` has a
/// copy of kept of the copy.
fn remap_kept(items: &mut [Item<LayoutRow>], copies: &HashMap<usize, usize>) {
    for item in items {
        match item {
            Item::Row(row) => {
                for kept in row.keep.iter_mut().flatten() {
                    if let Some(&copy) = copies.get(&kept.row) {
                        kept.row = copy;
                    }
                }
            }
            Item::Set(set) => {
                for branch in &mut set.branches {
                    remap_kept(&mut branch.items, copies);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    // `gpui_kit::*` has a `test` attribute of its own.
    use core::prelude::v1::test;

    use super::*;

    /// The items of `layout` by their ids, a set's as "{B2: … | B3: …}".
    fn outline(layout: &Layout) -> String {
        fn items(sequence: &[Item<LayoutRow>]) -> String {
            let parts: Vec<String> = sequence
                .iter()
                .map(|item| match item {
                    Item::Row(row) => row.id.to_string(),
                    Item::Set(set) => {
                        let tabs: Vec<String> = set
                            .branches
                            .iter()
                            .map(|branch| format!("B{}: {}", branch.id, items(&branch.items)))
                            .collect();
                        format!("{{{}}}", tabs.join(" | "))
                    }
                })
                .collect();
            parts.join(" ")
        }
        let tabs: Vec<String> = layout
            .tree
            .top
            .branches
            .iter()
            .map(|branch| items(&branch.items))
            .collect();
        tabs.join(" | ")
    }

    /// A row by its name, kind and prompts, which a copy shares with what
    /// it copies.
    type Copied = (String, Option<LevelKind>, Option<Vec<String>>);

    /// The rows of every way through the tabs, each as [`Copied`] has it.
    fn ways(layout: &Layout) -> Vec<Vec<Copied>> {
        layout
            .tree
            .paths()
            .iter()
            .map(|path| {
                path.iter()
                    .map(|row| (row.name.clone(), row.kind, row.prompts.clone()))
                    .collect()
            })
            .collect()
    }

    /// The layout in `toml` as written, before it is normalized.
    fn as_written(toml: &str) -> Layout {
        toml::from_str(toml).expect("a layout")
    }

    const SOURCES: &str = r#"{ id = 1, name = "Sources", kind = "data_sources" }"#;

    fn classifier(id: usize, name: &str) -> String {
        format!(r#"{{ id = {id}, name = "{name}", kind = "ai_classifier", prompts = ["{name}"] }}"#)
    }

    #[test]
    fn rows_after_a_set_go_into_every_tab_of_it() {
        let filter = r#"{ id = 5, name = "Filter", kind = "ai_analysis", analysis = "ai_filter",
            keep = [{ row = 2, prompt = "a", answers = ["yes"] },
                    { row = 4, prompt = "c", answers = ["no"] }] }"#;
        let toml = format!(
            "rows = [{SOURCES}, {{ branches = [{{ id = 2, rows = [{}] }}, \
             {{ id = 3, rows = [{}] }}] }}, {}, {filter}]",
            classifier(2, "a"),
            classifier(3, "b"),
            classifier(4, "c"),
        );
        let before = as_written(&toml);
        assert!(!before.tree.never_merges());
        let layout = Layout::parse(&toml).unwrap();
        // The first tab takes the rows themselves, the second copies, new
        // rows numbered on from the highest id.
        assert_eq!(outline(&layout), "1 {B2: 2 4 5 | B3: 3 6 7}");
        assert!(layout.tree.never_merges() && layout.tree.keeps_its_rows_whole());
        // Each way through the tabs holds the rows it held.
        assert_eq!(ways(&layout), ways(&before));
        // The copy of the filter keeps of the copy of the AI Classifier
        // under the set, and of the one in the set's first tab, above it,
        // as it did; the filter itself as it did.
        let keeps = |id: usize| -> Vec<usize> {
            let row = layout.rows().into_iter().find(|row| row.id == id).unwrap();
            row.keep.iter().flatten().map(|kept| kept.row).collect()
        };
        assert_eq!(keeps(5), [2, 4]);
        assert_eq!(keeps(7), [2, 6]);
        // Written out, nothing follows the set, and it reads back as it is.
        let written = layout.to_toml();
        assert_eq!(Layout::parse(&written), Ok(layout.clone()));
        assert_eq!(as_written(&written), layout);
    }

    #[test]
    fn rows_after_a_set_go_on_into_the_sets_in_its_tabs() {
        let inner = format!(
            "{{ branches = [{{ id = 4, rows = [{}] }}, {{ id = 5, rows = [{}] }}] }}",
            classifier(3, "c"),
            classifier(4, "d"),
        );
        let toml = format!(
            "rows = [{SOURCES}, {{ branches = [{{ id = 2, rows = [{}, {inner}] }}, \
             {{ id = 3, rows = [{}] }}] }}, {}]",
            classifier(2, "b"),
            classifier(5, "e"),
            classifier(6, "f"),
        );
        let before = as_written(&toml);
        let layout = Layout::parse(&toml).unwrap();
        assert_eq!(outline(&layout), "1 {B2: 2 {B4: 3 6 | B5: 4 8} | B3: 5 7}");
        assert_eq!(ways(&layout), ways(&before));
        assert!(layout.tree.never_merges());
    }

    #[test]
    fn a_set_after_a_set_is_copied_with_new_branches() {
        let toml = format!(
            "rows = [{SOURCES}, {{ branches = [{{ id = 2, rows = [{}] }}, \
             {{ id = 3, rows = [{}] }}] }}, {}, {{ branches = [{{ id = 4, name = \"Kept\", \
             rows = [{}] }}, {{ id = 5, rows = [{}] }}] }}]",
            classifier(2, "a"),
            classifier(3, "b"),
            classifier(4, "c"),
            classifier(5, "d"),
            classifier(6, "e"),
        );
        let before = as_written(&toml);
        let layout = Layout::parse(&toml).unwrap();
        assert_eq!(
            outline(&layout),
            "1 {B2: 2 4 {B4: 5 | B5: 6} | B3: 3 7 {B6: 8 | B7: 9}}"
        );
        assert_eq!(ways(&layout), ways(&before));
        // The set itself keeps its branches' names, none but "Kept" here,
        // and its copy's are named after their ids.
        let names: Vec<String> = layout
            .tree
            .branches()
            .iter()
            .map(|branch| branch.name.to_string())
            .collect();
        assert_eq!(
            names,
            ["Branch 1", "", "Kept", "", "", "Branch 6", "Branch 7"]
        );
    }

    #[test]
    fn rows_after_the_top_sets_tabs_go_into_them() {
        let toml = format!(
            "branches = [{{ id = 7, rows = [{{ branches = [\
             {{ id = 1, rows = [{SOURCES}, {}] }}, \
             {{ id = 2, rows = [{{ id = 3, kind = \"data_sources\" }}, {}] }}] }}, {}] }}]",
            classifier(2, "a"),
            classifier(4, "b"),
            classifier(5, "c"),
        );
        let before = as_written(&toml);
        let layout = Layout::parse(&toml).unwrap();
        assert_eq!(outline(&layout), "{B1: 1 2 5 | B2: 3 4 6}");
        assert_eq!(ways(&layout), ways(&before));
    }

    #[test]
    fn a_layout_without_merges_is_as_it_was() {
        let toml = format!(
            "rows = [{SOURCES}, {}, {{ branches = [{{ id = 2, rows = [{}] }}, \
             {{ id = 3, rows = [{}] }}] }}]",
            classifier(2, "a"),
            classifier(3, "b"),
            classifier(4, "c"),
        );
        assert_eq!(Layout::parse(&toml), Ok(as_written(&toml)));
    }

    #[test]
    fn with_no_ids_left_for_the_copies_there_is_no_layout() {
        let toml = format!(
            "rows = [{SOURCES}, {{ branches = [{{ id = 2, rows = [{}] }}, \
             {{ id = 3, rows = [{}] }}] }}, {{ id = {MAX_ROW_ID} }}]",
            classifier(2, "a"),
            classifier(3, "b"),
        );
        let error = Layout::parse(&toml).unwrap_err();
        assert!(error.contains("no row ids are left"), "{error}");
    }
}
