//! Build script shared by the app crates through `package.build`. On Windows
//! it embeds the app icon and version info into the executable; GPUI loads
//! icon resource 1 as the window and taskbar icon. Elsewhere it does nothing.

fn main() {
    println!("cargo:rerun-if-changed=Cargo.toml");
    #[cfg(windows)]
    {
        if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
            windows::embed_resources();
        }
    }
}

#[cfg(windows)]
mod windows {
    use std::{
        env, fs,
        path::{Path, PathBuf},
    };

    pub fn embed_resources() {
        let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
        let workspace = manifest_dir.join("../..");
        let icon = workspace.join("resources/icons/icon.ico");
        println!("cargo:rerun-if-changed={}", icon.display());
        println!(
            "cargo:rerun-if-changed={}",
            workspace.join("resources/windows/build.rs").display()
        );

        let product = product_name(&manifest_dir.join("Cargo.toml"))
            .unwrap_or_else(|| env::var("CARGO_PKG_NAME").unwrap());
        let version = env::var("CARGO_PKG_VERSION").unwrap();
        let numeric = ["MAJOR", "MINOR", "PATCH"]
            .map(|part| env::var(format!("CARGO_PKG_VERSION_{part}")).unwrap())
            .join(",");
        let icon = icon.display().to_string().replace('\\', "\\\\");
        let rc = format!(
            r#"1 ICON "{icon}"
1 VERSIONINFO
FILEVERSION {numeric},0
PRODUCTVERSION {numeric},0
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904b0"
    BEGIN
      VALUE "CompanyName", "forska.ai"
      VALUE "FileDescription", "{product}"
      VALUE "ProductName", "{product}"
      VALUE "FileVersion", "{version}"
      VALUE "ProductVersion", "{version}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#
        );
        let rc_path = PathBuf::from(env::var("OUT_DIR").unwrap()).join("app.rc");
        fs::write(&rc_path, rc).unwrap();
        embed_resource::compile(&rc_path, embed_resource::NONE)
            .manifest_optional()
            .unwrap();
    }

    /// `product-name` from the crate's `[package.metadata.packager]`.
    fn product_name(cargo_toml: &Path) -> Option<String> {
        let contents = fs::read_to_string(cargo_toml).ok()?;
        let line = contents
            .lines()
            .find(|line| line.trim_start().starts_with("product-name"))?;
        let value = line.split_once('=')?.1.trim();
        Some(value.trim_matches('"').to_string())
    }
}
