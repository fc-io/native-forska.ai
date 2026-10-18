//! The names the 🔬 page's rows get as they are made: the row's number, in
//! the order the rows were made, then a vitamin and a university picked at
//! random from the lists in `row_names/`, such as "4 Ascorbic Karolinska".

use std::sync::LazyLock;

use gpui_kit::SharedString;

/// The lists' lines, without the comments at their top.
fn entries(list: &'static str) -> Vec<&'static str> {
    list.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect()
}

/// The 13 vitamins essential to the human body, by their chemical names.
pub static VITAMINS: LazyLock<Vec<&'static str>> =
    LazyLock::new(|| entries(include_str!("row_names/vitamins.txt")));

/// 50 universities, mostly known for medicine.
pub static UNIVERSITIES: LazyLock<Vec<&'static str>> =
    LazyLock::new(|| entries(include_str!("row_names/universities.txt")));

/// A name for the `number`th row made, with a vitamin and a university
/// picked at random.
pub fn generate(number: usize) -> SharedString {
    let vitamin = VITAMINS[fastrand::usize(..VITAMINS.len())];
    let university = UNIVERSITIES[fastrand::usize(..UNIVERSITIES.len())];
    format!("{number} {vitamin} {university}").into()
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn the_lists_hold_13_vitamins_and_50_universities_once_each() {
        assert_eq!(VITAMINS.len(), 13);
        assert_eq!(UNIVERSITIES.len(), 50);
        assert_eq!(VITAMINS.iter().collect::<HashSet<_>>().len(), 13);
        assert_eq!(UNIVERSITIES.iter().collect::<HashSet<_>>().len(), 50);
    }

    #[test]
    fn names_are_single_words_and_universities_at_most_10_letters() {
        for name in VITAMINS.iter().chain(UNIVERSITIES.iter()) {
            assert!(name.chars().all(char::is_alphabetic), "{name}");
        }
        for name in UNIVERSITIES.iter() {
            assert!(name.chars().count() <= 10, "{name}");
        }
        for name in ["Karolinska", "Cambridge"] {
            assert!(UNIVERSITIES.contains(&name), "{name}");
        }
        // Vitamin C by its chemical name, without "acid".
        assert!(VITAMINS.contains(&"Ascorbic"));
    }

    #[test]
    fn a_name_is_the_number_then_a_vitamin_then_a_university() {
        fastrand::seed(1);
        for number in 1..100 {
            let name = generate(number);
            let parts: Vec<_> = name.split(' ').collect();
            assert_eq!(parts.len(), 3, "{name}");
            assert_eq!(parts[0], number.to_string());
            assert!(VITAMINS.contains(&parts[1]), "{name}");
            assert!(UNIVERSITIES.contains(&parts[2]), "{name}");
        }
    }
}
