# Shared helpers for the bundle scripts. Source it; don't run it.

root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
# Final artifacts. Intermediate files go to target/packager/<package>.
packages_dir="$root/target/packages"

# App crates: workspace crates with a [package.metadata.packager] table.
app_packages() {
  local manifest
  for manifest in "$root"/crates/*/Cargo.toml; do
    if grep -q '^\[package\.metadata\.packager\]' "$manifest"; then
      sed -n 's/^name = "\(.*\)"$/\1/p' "$manifest" | head -n 1
    fi
  done
}

manifest_of() {
  local manifest
  for manifest in "$root"/crates/*/Cargo.toml; do
    if grep -q "^name = \"$1\"$" "$manifest"; then
      echo "$manifest"
      return
    fi
  done
  echo "unknown package: $1" >&2
  return 1
}

# A string field of the package's [package.metadata.packager] table.
packager_field() {
  sed -n "s/^$2 = \"\\(.*\\)\"$/\\1/p" "$(manifest_of "$1")" | head -n 1
}

package_version() {
  (cd "$root" && cargo pkgid -p "$1") | sed 's/.*[@#]//'
}

# "Forska Review" 0.1.0 -> Forska-Review-0.1.0, the stem of artifact names.
artifact_stem() {
  local product
  product=$(packager_field "$1" product-name)
  echo "${product// /-}-$(package_version "$1")"
}

# Packages named on the command line, or every app crate.
selected_packages() {
  if [ "$#" -gt 0 ]; then
    printf '%s\n' "$@"
  else
    app_packages
  fi
}

require_packager() {
  if ! cargo packager --version >/dev/null 2>&1; then
    echo "cargo-packager is missing: cargo install cargo-packager --locked" >&2
    exit 1
  fi
}
