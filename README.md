# native-forska.ai

Forska is an app for systematic analysis of any kind of data record using
LLMs. It's like putting scientists in a data center.

Forska can be used as a hyper-advanced deep research agent for finding drug
targets, for real-time generation of systematic reviews on any topic, for
finding and extracting data from internal databases, or for screening news
and social media. It supports plugins and can be modified to support data
extraction and analysis of any kind.

Compared to similar tools, Forska allows for the processing of millions of
records. Another important feature is that Forska is open source and nothing
about how Forska works is hidden. This puts you in control. You can pick what
AI models should be used and what system prompts to apply.

This repository is Forska's native desktop app, built on
[GPUI Kit](https://gpui-kit.com) (GPUI from Zed plus the `gpui-component`
library). The web app and its API server live in a separate repository,
`forska.ai`.

It is a prototype. Much of it runs on local copies and mock data rather than
the API server, and some of its buttons don't act yet.

How the app behaves and how it is tested is in
[docs/development.md](docs/development.md), and how production bundles are
built and released in [docs/production-builds.md](docs/production-builds.md).

## Install

Build and run it from source. You need [rustup](https://rustup.rs), which
installs the Rust that `rust-toolchain.toml` pins on the first build, and, for
the agent panel, the [Claude Code](https://claude.com/claude-code) CLI
(`claude`), signed in.

- **macOS**: Xcode's command line tools (`xcode-select --install`).
- **Linux**: `script/install-linux-deps` (apt) installs a C toolchain and
  GPUI's X11, Wayland and font headers.
- **Windows**: the Visual Studio Build Tools with the "Desktop development
  with C++" workload, and rustup's default `x86_64-pc-windows-msvc` toolchain.

```bash
git clone https://github.com/fc-io/native-forska.ai.git
cd native-forska.ai
cargo run --release -p forska
```

To build an installable bundle (`.app` and `.dmg`, AppImage, `.deb` and
tarball, or `.msi` and setup `.exe`), see
[docs/production-builds.md](docs/production-builds.md).

## License

Forska is open source under the [Apache License, Version 2.0](LICENSE).
