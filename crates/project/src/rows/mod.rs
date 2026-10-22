//! A 🔬 row's own: the name it gets when it is made, and its Row Settings
//! page.

pub mod names;
mod settings_page;

pub use settings_page::{
    ROW_NAME_FIELD_LABEL, ROW_SETTINGS_TITLE, ROW_TYPES, RowSettingsPage, open_row_settings,
};
