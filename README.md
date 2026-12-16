<div align="center">
  <img src="docs/flight.svg" width="76" alt="">
  <h1>Flight</h1>
  <p>A standalone desktop browser experiment in Rust</p>

[![Desktop](https://github.com/root-Ultima/Flight/actions/workflows/desktop.yml/badge.svg)](https://github.com/root-Ultima/Flight/actions/workflows/desktop.yml)
![Stage](https://img.shields.io/badge/status-developer_preview-9379ef)
![Platforms](https://img.shields.io/badge/desktop-Windows%20%C2%B7%20macOS%20%C2%B7%20Linux-4368ab)

[Build](#build-and-run) · [Compatibility](docs/COMPATIBILITY.md) · [Architecture](docs/ARCHITECTURE.md) · [Roadmap](docs/ROADMAP.md) · [Changelog](CHANGELOG.md)
</div>

![Flight's dark desktop window with integrated tabs](docs/new-tab.png)

Flight is a standalone Rust desktop browser built around [Servo](https://servo.org/). Each live tab runs a separate web process. Flight uses SpiderMonkey for JavaScript, GStreamer for media and ANGLE for Windows graphics. It requires no installed browser, Chromium runtime or imported profile. Google is the default search engine.

> [!WARNING]
> Live tabs execute public JavaScript without an OS sandbox. Use trusted test pages and synthetic data. Avoid sensitive accounts, payments and confidential documents.

## Current capabilities

| Windows preview | Verified behavior | Remaining work |
| --- | --- | --- |
| Live pages | JavaScript, links, form input, cookies and navigation | Persistent profiles, permissions and isolation |
| YouTube | Segmented WebM and MP4 playback starts on supported streams | Sustained playback, audio sync, seeking and protected content |
| Discord | The app reached its sign-in form | Authenticated chat, WebRTC and calls |
| Three.js | Animated cube and separate WebGL 2 pixel check | More games, GPU drivers and context recovery |

See the [test criteria](docs/COMPATIBILITY.md). Extensions and browser account sync are unavailable.

## Build and run

Use current stable Rust, Python 3.10+ and a native C++ toolchain. For Windows x64 install Visual Studio C++ Build Tools, CMake, Ninja, LLVM with libclang and the GStreamer MSVC x64 runtime and development SDK (tested with 1.26.10). Put the build tools on PATH, set LIBCLANG_PATH to the libclang directory and GSTREAMER_1_0_ROOT_MSVC_X86_64 to the SDK root containing bin/pkg-config.exe.

~~~sh
git clone https://github.com/root-Ultima/Flight.git
cd Flight
python tools/verify.py
python tools/build_web.py
python tools/notices.py
python tools/framecheck.py
python tools/webcheck.py
~~~

Open **Flight.exe** in the project root on Windows. Keep the entire **web** folder beside it. A second copy lives in **outputs**. Without the web process, Flight falls back to a limited static reader.

The [desktop workflow](.github/workflows/desktop.yml) checks the shell and script worker on Windows, macOS and Linux. Its artifacts contain the reader only. Live builds on Linux and macOS require native Servo build dependencies and GStreamer development packages. These builds are unverified. Launch with **./outputs/flight** after staging the engine.

## Keyboard shortcuts

| Action | Windows and Linux | macOS |
| --- | --- | --- |
| Address bar | Ctrl+L | Command+L |
| Open or close tab | Ctrl+T / Ctrl+W | Command+T / Command+W |
| Restore tab | Ctrl+Shift+T | Command+Shift+T |
| Reload | Ctrl+R | Command+R |
| Session bookmark | Ctrl+D | Command+D |
| Next or previous tab | Ctrl+Tab / Ctrl+Shift+Tab | Ctrl+Tab / Ctrl+Shift+Tab |
| Open link in background | Ctrl+click or middle-click | Command+click or middle-click |
| Zoom in, out or reset | Ctrl+Plus / Minus / 0 | Command+Plus / Minus / 0 |

## Flight AI

Open **Flight AI** and choose a provider. Enter a model ID and a session API key when required. Ollama defaults to localhost port 11434. For OpenRouter, copy the sign-in URL and complete authorization in a trusted browser. Check the selected provider and draft before sending. See [provider setup](docs/AI.md).

## Quality and participation

- [Run the headless suite](docs/COMPATIBILITY.md) and inspect what each test measures.
- [Report a reproducible problem](https://github.com/root-Ultima/Flight/issues/new/choose) or read the [contribution guide](CONTRIBUTING.md).
- Review [security boundaries](SECURITY.md), [release checks](docs/RELEASING.md) and [third-party notices](THIRD_PARTY.md).

No project distribution license has been selected. Dependency licenses are separate.
