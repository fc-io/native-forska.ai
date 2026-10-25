//! File names made from what the user calls a thing: a project's name or a
//! prompt's heading. A slug is the same on every system the app runs on:
//! lowercase ASCII letters, digits and single hyphens between them, the
//! rest transliterated (`deunicode`: "Åsa's Ögon-studie" is
//! `asas-ogon-studie`), at most [`MAX_LEN`] characters, never empty and
//! never a name Windows keeps for a device (`con`, `nul`, `com1` and so
//! on). Two files in one folder never have names that differ only in case,
//! as they can't on macOS and Windows: [`free_path`] numbers a slug on
//! (`-2`, `-3`…) while a file has it in any case.

use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

/// The longest a slug is, in characters.
pub const MAX_LEN: usize = 80;

/// The names Windows keeps for devices, whatever their extension.
const RESERVED: [&str; 22] = [
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8",
    "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

/// The slug of `title` (see the module's docs): its letters and digits
/// transliterated to ASCII and lowercased, apostrophes dropped and every
/// other run of characters one hyphen, cut to [`MAX_LEN`]; `fallback` when
/// nothing is left, and with `-` and `fallback` after a device name.
pub fn slug(title: &str, fallback: &str) -> String {
    let ascii = deunicode::deunicode(title);
    let mut slug = String::new();
    for c in ascii.chars() {
        if c.is_ascii_alphanumeric() {
            if slug.len() == MAX_LEN {
                break;
            }
            slug.push(c.to_ascii_lowercase());
        } else if matches!(c, '\'' | '`') {
            // "Åsa's" is one word.
        } else if !slug.is_empty() && !slug.ends_with('-') {
            if slug.len() + 1 >= MAX_LEN {
                break;
            }
            slug.push('-');
        }
    }
    let slug = slug.trim_end_matches('-');
    match slug {
        "" => fallback.to_string(),
        slug if RESERVED.contains(&slug) => format!("{slug}-{fallback}"),
        slug => slug.to_string(),
    }
}

/// Whether a file named `stem` is named for `slug`: it is `slug`, or
/// `slug` numbered on as [`free_path`] does, in any case.
pub fn is_named_for(stem: &str, slug: &str) -> bool {
    let stem = stem.to_lowercase();
    match stem.strip_prefix(slug) {
        Some("") => true,
        Some(rest) => rest
            .strip_prefix('-')
            .and_then(|n| n.parse::<u32>().ok())
            .is_some_and(|n| n >= 2 && rest == format!("-{n}")),
        None => false,
    }
}

/// A path in `dir` for a file named `slug` with `extension`: `slug`, or
/// while a file there has that name in any case, or `taken` says it is
/// taken, `slug-2`, `slug-3` and so on. `own`, the file being renamed, if
/// it is, doesn't count.
pub fn free_path(
    dir: &Path,
    slug: &str,
    extension: &str,
    own: Option<&Path>,
    taken: impl Fn(&Path) -> bool,
) -> PathBuf {
    let own = own
        .and_then(Path::file_name)
        .map(|name| name.to_string_lossy().to_lowercase());
    let names: HashSet<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().to_lowercase())
        .filter(|name| Some(name) != own.as_ref())
        .collect();
    (1..)
        .map(|n| match n {
            1 => format!("{slug}.{extension}"),
            n => format!("{slug}-{n}.{extension}"),
        })
        .map(|name| dir.join(name))
        .find(|path| {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            !names.contains(&name.to_lowercase()) && !taken(path)
        })
        .expect("a free name")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slug_is_lowercase_ascii_kebab_case() {
        assert_eq!(slug("Åsa's Ögon-studie", "project"), "asas-ogon-studie");
        assert_eq!(
            slug("Intervention / Exposure Criteria", "prompt"),
            "intervention-exposure-criteria"
        );
        assert_eq!(slug("  Läkemedel (ATC) ", "prompt"), "lakemedel-atc");
        assert_eq!(slug("somatostatin_2", "prompt"), "somatostatin-2");
        assert_eq!(slug("Straße – Café", "project"), "strasse-cafe");
        assert_eq!(slug("Untitled Project 2", "project"), "untitled-project-2");
        assert_eq!(slug("北京", "project"), "bei-jing");
        assert_eq!(slug("--a--b--", "project"), "a-b");
    }

    #[test]
    fn a_slug_is_never_empty_or_a_device_name() {
        assert_eq!(slug("", "project"), "project");
        assert_eq!(slug("???", "prompt"), "prompt");
        assert_eq!(slug("CON", "project"), "con-project");
        assert_eq!(slug("nul", "prompt"), "nul-prompt");
        assert_eq!(slug("com1", "project"), "com1-project");
        assert_eq!(slug("LPT9", "project"), "lpt9-project");
        // Only the whole name is a device's.
        assert_eq!(slug("Con artists", "project"), "con-artists");
        assert_eq!(slug("com10", "project"), "com10");
    }

    #[test]
    fn a_slug_is_at_most_80_characters() {
        assert_eq!(slug(&"a".repeat(100), "project"), "a".repeat(80));
        // It never ends in a hyphen where it is cut.
        let cut = slug(&format!("{} bcd", "a".repeat(79)), "project");
        assert_eq!(cut, "a".repeat(79));
        let words = slug(&"word ".repeat(30), "project");
        assert!(words.len() <= MAX_LEN && !words.ends_with('-'), "{words}");
    }

    #[test]
    fn a_free_path_is_numbered_on_while_a_file_has_it_in_any_case() {
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path();
        let free = |own: Option<&Path>| free_path(dir, "trial", "toml", own, |_| false);
        assert_eq!(free(None), dir.join("trial.toml"));
        std::fs::write(dir.join("Trial.toml"), "").unwrap();
        assert_eq!(free(None), dir.join("trial-2.toml"));
        std::fs::write(dir.join("TRIAL-2.toml"), "").unwrap();
        assert_eq!(free(None), dir.join("trial-3.toml"));
        // A file being renamed doesn't stand in its own way.
        assert_eq!(free(Some(&dir.join("Trial.toml"))), dir.join("trial.toml"));
        // Nor does a file of another kind.
        assert_eq!(
            free_path(dir, "trial", "json", None, |_| false),
            dir.join("trial.json")
        );
        // What `taken` says is taken is.
        let taken = free_path(dir, "other", "toml", None, |path| {
            path.ends_with("other.toml")
        });
        assert_eq!(taken, dir.join("other-2.toml"));
    }

    #[test]
    fn a_file_is_named_for_its_slug_or_the_slug_numbered_on() {
        assert!(is_named_for("trial", "trial"));
        assert!(is_named_for("Trial", "trial"));
        assert!(is_named_for("trial-2", "trial"));
        assert!(is_named_for("trial-17", "trial"));
        assert!(!is_named_for("trial-1", "trial"));
        assert!(!is_named_for("trial-02", "trial"));
        assert!(!is_named_for("trial-x", "trial"));
        assert!(!is_named_for("trials", "trial"));
        assert!(!is_named_for("Untitled Project", "untitled-project"));
    }
}
