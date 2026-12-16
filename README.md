# Flight

[![Desktop builds](https://github.com/root-Ultima/Flight/actions/workflows/desktop.yml/badge.svg)](https://github.com/root-Ultima/Flight/actions/workflows/desktop.yml)
[Changelog](CHANGELOG.md) · [Contributing](CONTRIBUTING.md) · [Security](SECURITY.md)

A standalone desktop browser experiment written in Rust. The project pairs a native dark interface with HTML and CSS rendering, a text reader and an optional local AI panel. It runs independently of an installed browser and starts with an empty session.

![The new tab page in the Windows build](docs/new-tab.png)

> **Developer preview** — Use trusted test pages only. This build has no process sandbox. JavaScript, interactive forms, account sessions, extensions, WebRTC and WebGL are not supported. Discord, Three.js games and many Google applications will not work.

## Build and run

Install current stable Rust and a native linker. Use Visual Studio C++ Build Tools on Windows or Xcode Command Line Tools on macOS. For Linux, see the [Ubuntu dependency list](.github/workflows/desktop.yml). Linux builds enable both X11 and Wayland.

~~~sh
cargo run --release --locked
~~~

## Explore

| Action | Windows and Linux | macOS |
| --- | --- | --- |
| Focus address bar | Ctrl+L | Command+L |
| Open or close a tab | Ctrl+T / Ctrl+W | Command+T / Command+W |
| Restore closed tab | Ctrl+Shift+T | Command+Shift+T |
| Reload | Ctrl+R | Command+R |
| Save a session bookmark | Ctrl+D | Command+D |
| Next tab | Ctrl+Tab | Ctrl+Tab |

Enter an HTTP or HTTPS address, or submit a query to Google. Drag tabs to reorder them. Select **Reader** for text and links. Closing the app clears the in-memory history and bookmarks.

**Local AI** connects to Ollama at 127.0.0.1 on port 11434. Enter an installed model name. Type a prompt or copy up to 6,000 characters of page text into the draft. Review it before selecting **Send draft**. No model is bundled.

## How it works

| Module | Responsibility |
| --- | --- |
| [Application](src/main.rs) | Tab state, navigation, reader and AI controls |
| [Window](src/shell.rs) | Tab strip, window controls and resizing |
| [Network](src/engine.rs) | URL handling, HTTP requests, text extraction and Ollama requests |
| [Renderer](src/view.rs) | Blitz layout, resource loading, Vello CPU rendering and link hit testing |

## Verification

~~~sh
cargo fmt --check
cargo test --locked --release
cargo build --locked --release
~~~

The tests use loopback servers to serve HTML, CSS and PNG fixtures. They compare rendered pixels and check link destinations. The [compatibility probe](tests/compat.html) documents the current no-script fallback. Desktop CI builds and tests each platform. Native display behavior still needs manual verification.

## Roadmap

1. Isolate untrusted content and network requests. Add origin, permission and storage tests.
2. Improve layout, scrolling, input and accessibility. Track reproducible failures against browser tests.
3. Evaluate a JavaScript runtime and graphics backend for interactive sites. Test real-time communication and 3D workloads independently.
4. Measure startup, memory, frame pacing and responsiveness on comparable desktop hardware.
