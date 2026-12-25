//! The 🔬 project: what it is set up with, and the pages that show and
//! edit it, a folder per feature.
//!
//! The model the pages share is at the top: the rows and their kinds
//! ([`level`]), the setup with its run and revision ([`setup`]), and the
//! record counts ([`records`]). Each feature's folder holds its model in
//! `mod.rs` and its pages beside it: [`tree`] is the 🔬 page, [`layout`]
//! its TOML, [`file`] the project files that TOML is kept in, [`branches`]
//! the tabbed branches of rows, [`rows`] a row's name and settings, and
//! [`data_sources`], [`ai_classifiers`], [`human_classifiers`], [`analyses`]
//! and [`reviews`] what a row draws on, screens with, has people decide,
//! runs and judged, and [`answers`] what the articles answer the AI
//! Classifiers, which every page reads. [`app_folders`] is where
//! the project files and the AI Classifier prompts are kept, and [`slug`]
//! how both are named.
//!
//! It depends on `ui`, `workspace` and `editor`, whose code editor shows
//! the JSON and whose writes the project files' follow.

pub mod ai_classifiers;
pub mod analyses;
pub mod answers;
pub mod app_folders;
pub mod branches;
pub mod data_sources;
pub mod file;
pub mod human_classifiers;
pub mod layout;
pub mod level;
pub mod records;
pub mod reviews;
pub mod rows;
pub mod setup;
pub mod slug;
pub mod tree;
