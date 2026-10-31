# Production builds

How the app's production bundles are built, signed and released. See
[Development](development.md) for running and testing the app.

Production bundles use the `dist` profile (`release` plus fat LTO, one codegen
unit, stripped symbols and `panic = "abort"`; see "Panics" below) and are
packaged with
[cargo-packager](https://github.com/crabnebula-dev/cargo-packager). Every crate
with a `[package.metadata.packager]` table is an app: `forska`
ships as "forska.ai" (`ai.forska.app`). The bundle scripts build every app, or only the packages
you name (`script/bundle-mac forska`), and put the results in
`target/packages/`, named after the product and version.

Install the packager once: `cargo install cargo-packager --version 0.11.8 --locked`.

| OS | Command | Result in `target/packages/`, for "forska.ai" 0.1.0 |
| --- | --- | --- |
| macOS, Apple Silicon (11.0+) | `script/bundle-mac` | `forska.ai.app`, `forska.ai-0.1.0-macos-aarch64.dmg` |
| Linux x86_64 (glibc 2.35+) | `script/bundle-linux` | `forska.ai-0.1.0-linux-x86_64.AppImage`, `forska_0.1.0_amd64.deb`, `forska.ai-0.1.0-linux-x86_64.tar.gz` |
| Windows x86_64 | `script/bundle-windows` (Git Bash) | `forska.ai-0.1.0-windows-x86_64-setup.exe` (NSIS), `forska.ai-0.1.0-windows-x86_64.msi` |

- **macOS**: needs only Xcode's command line tools. The app is ad-hoc signed
  unless the signing variables below are set.
- **Linux**: on Linux the script builds on the host after
  `script/install-linux-deps` (apt). On macOS it runs itself in an Ubuntu 22.04
  Docker container (OrbStack or Docker Desktop), as the release workflow does.
  `LINUX_ARCH=arm64 script/bundle-linux` builds natively on Apple Silicon,
  which is much faster than the emulated x86_64 default, for a local check.
  At runtime the app needs X11 or Wayland and a GPU driver (Mesa or a vendor
  driver). It renders with Vulkan and falls back to OpenGL ES through EGL; the
  .deb depends on both loaders, and on Noto Color Emoji
  (`fonts-noto-color-emoji`) for the 🔬 tab's title. cargo-packager can't
  write a Recommends field, so it is a Depends.
- **Windows**: there is no cross-compile from macOS; build on a Windows
  machine or let the release workflow do it. You need the Visual Studio Build
  Tools with the "Desktop development with C++" workload (MSVC and a Windows
  SDK), rustup's default `x86_64-pc-windows-msvc` toolchain, Git for Windows
  and cargo-packager. Then run `script/bundle-windows` in Git Bash.
  cargo-packager downloads NSIS and WiX itself.

To replace the placeholder icon (the forska.ai favicon's navy disc, with an
"F"), run `script/make-icons path/to/logo-1024.png`. It regenerates every
format in `resources/icons/`.

## Releasing

1. Set `version` in `[workspace.package]` in `Cargo.toml`, then commit.
2. Tag and push: `git tag v0.1.0 && git push origin v0.1.0`.
3. The Release workflow (`.github/workflows/release.yml`) builds on macOS,
   Windows and Linux runners and collects every bundle, plus
   `SHA256SUMS.txt`, into a **draft** GitHub Release named "forska.ai v0.1.0".
   Check it on the Releases page, then publish it.

To build all three without releasing, run `gh workflow run release.yml`;
`-f macos=false` (or `windows`, `linux`) skips a platform. The bundles are
attached to the run as artifacts (`macos-aarch64`, `windows-x86_64`,
`linux-x86_64`), and `gh run download <run-id>` fetches them.

## Panics

A panic on any thread quits a production build (`panic = "abort"`), as
Firefox's does and Zed's panic hook does. An app that kept running without
the thread would look fine and have quietly stopped that thread's work, and
quitting puts nothing typed at risk: the journal and the outbox survive a
crash (Development, "Saving"). Aborting also drops the code and tables that
unwinding needs, which made the macOS binary 3.9 MB (16%) smaller.

Before it quits, the app writes the panic to `panics.log`
(`crates/forska/src/panic_log.rs`): in `~/Library/Logs/forska.ai/` on
macOS, where Console lists it under Log Reports, and in `logs/` in the data
directory on Linux and Windows, or in `FORSKA_DATA_DIR`'s when that is set.
Each entry has the time, the version and platform, the thread, the file and
line that panicked, the message and a backtrace. The next panic starts a log
past 1 MB over. macOS writes a crash report of its own too, in
`~/Library/Logs/DiagnosticReports/`.

The binary is stripped, so the backtrace has each frame's address but not its
name. `script/bundle-mac` builds line tables into a dSYM beside it,
`forska.ai-<version>-macos-aarch64.dSYM.zip`, which the release has beside
the .dmg; it names the frames of that build alone (`dwarfdump --uuid` shows
the binary's and the dSYM's), so a build of the same commit later won't do.
Unzip it, and look an entry's addresses up with its `slide`:

```bash
atos -o forska.dSYM -s <slide> <address>...
```

Each line has the function, in Rust's mangled form (`rustfilt` reads it), and
its file and line. The same dSYM reads the addresses in macOS's crash report.

## Running unsigned builds

Until signing is set up, the bundles are unsigned (ad-hoc signed on macOS).
Builds made on your own machine run normally; downloaded ones are flagged:

- **macOS**: Gatekeeper blocks a downloaded app ("Apple could not verify…").
  Open it once, then choose System Settings → Privacy & Security → Open
  Anyway. Or remove the quarantine flag:
  `xattr -dr com.apple.quarantine /Applications/forska.ai.app`.
- **Windows**: SmartScreen shows "Windows protected your PC". Choose More
  info → Run anyway. The installer is per-user and needs no admin rights.
- **Linux**: nothing is signed or checked. Use `chmod +x
  forska.ai-0.1.0-linux-x86_64.AppImage` and run it, or `sudo apt install
  ./forska_0.1.0_amd64.deb`, or `tar -xzf forska.ai-0.1.0-linux-x86_64.tar.gz
  -C ~/.local --strip-components=1`.

## Signing

Signing turns on when its secrets exist (Settings → Secrets and variables →
Actions). Without them the release workflow skips signing and still succeeds.
The scripts read the same names from the environment for local signed builds.

macOS needs the Apple Developer Program ($99/year). Create a "Developer ID
Application" certificate in it.

| Secret | Value |
| --- | --- |
| `APPLE_SIGNING_IDENTITY` | `Developer ID Application: <Name> (<TEAMID>)` |
| `APPLE_CERTIFICATE` | The certificate and its private key exported as .p12, base64 (`base64 -i cert.p12`) |
| `APPLE_CERTIFICATE_PASSWORD` | The .p12 export password |
| `APPLE_API_KEY`, `APPLE_API_ISSUER`, `APPLE_API_KEY_P8` | Notarization with an App Store Connect API key: key ID, issuer ID and the `.p8` file's contents. Locally, use `APPLE_API_KEY_PATH` (the path to the .p8) instead of `_P8`. |
| `APPLE_ID`, `APPLE_PASSWORD`, `APPLE_TEAM_ID` | Or notarization with an Apple ID: the Apple ID, an app-specific password and the team ID |

With an identity, the app is signed with the hardened runtime and a secure
timestamp, and so is the .dmg. With notarization credentials too, the .dmg is
notarized and the ticket is stapled. Locally, an identity in the login
keychain is enough; leave `APPLE_CERTIFICATE` unset.

Windows needs one of these:

| Secret | Value |
| --- | --- |
| `AZURE_TENANT_ID`, `AZURE_CLIENT_ID`, `AZURE_CLIENT_SECRET` | [Azure Artifact Signing](https://learn.microsoft.com/azure/artifact-signing/) (formerly Trusted Signing, about $10/month): an app registration that has the "Artifact Signing Certificate Profile Signer" role |
| `AZURE_SIGNING_ENDPOINT`, `AZURE_SIGNING_ACCOUNT`, `AZURE_CERTIFICATE_PROFILE` | The account's regional endpoint (e.g. `https://weu.codesigning.azure.net/`), the account name and the certificate profile name |
| `WINDOWS_CERTIFICATE`, `WINDOWS_CERTIFICATE_PASSWORD` | Or a code-signing certificate as a base64 .pfx and its password, used with `signtool`. New publicly trusted certificates come on hardware tokens or cloud HSMs and can't be exported as .pfx, so Artifact Signing is the simpler route. |

Either way, the executable is signed before it is packaged and the installers
after. Linux bundles are not signed.

## Adding an app

The scripts and both workflows pick up every crate that has a
`[package.metadata.packager]` table. To ship another app:

1. Copy the `[package.metadata.packager]` tables from
   `crates/forska/Cargo.toml`. Change `product-name`, `identifier` and
   `package-name`, and add a `description`.
2. Copy `build = "../../resources/windows/build.rs"` and the
   `[target.'cfg(windows)'.build-dependencies]` entry. They embed the icon
   and version info into the .exe.
3. Add `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]` to
   its `main.rs`, so the Windows build doesn't open a console window.
