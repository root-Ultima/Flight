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

Flight owns its window, networking, document layout and painting. It uses Blitz, Vello CPU and egui, with an optional Boa script worker. It runs without an installed browser or an imported browser profile. The default search engine is Google.

> [!WARNING]
> Developer preview for trusted test pages. There is no production process sandbox. Avoid real accounts, sensitive documents and payments. Modern web apps, video playback, WebRTC, WebGL and extensions are unfinished.

## What works today

| Area | Available | Boundary |
| --- | --- | --- |
| Browsing | Tabs, history, session bookmarks, HTTP and HTTPS | No profile import or sync |
| Rendering | HTML, CSS, images, links and text view | Partial layout and event support |
| Forms | Review and submit same-origin GET fields in Page forms | No POST, passwords or file upload |
| Sessions | In-memory cookies on top-level requests | No persistent login guarantee |
| JavaScript | Optional isolated worker for loopback fixtures | Small DOM bridge, public scripts off |
| AI | Ollama, OpenAI, OpenRouter and compatible chat endpoints | User-approved URL suggestions, no unattended desktop actions |

## Build and run

Use current stable Rust, Python 3.10+ and a native linker. Install the Visual Studio C++ Build Tools on Windows or Xcode Command Line Tools on macOS. The [CI workflow](.github/workflows/desktop.yml) lists Ubuntu packages for X11 and Wayland.

~~~sh
git clone https://github.com/root-Ultima/Flight.git
cd Flight
python tools/verify.py
python tools/notices.py
~~~

On Windows open **Flight.exe** in the project root. On macOS or Linux run **./outputs/flight**. Keep the script worker alongside the executable when testing local scripts. The normal launch leaves it idle.

## Keyboard shortcuts

| Action | Windows and Linux | macOS |
| --- | --- | --- |
| Address bar | Ctrl+L | Command+L |
| Open or close tab | Ctrl+T / Ctrl+W | Command+T / Command+W |
| Restore tab | Ctrl+Shift+T | Command+Shift+T |
| Reload | Ctrl+R | Command+R |
| Session bookmark | Ctrl+D | Command+D |
| Next tab | Ctrl+Tab | Ctrl+Tab |

## Flight AI

Open **Flight AI** and choose a provider. Enter a model ID and a session API key when required. Ollama defaults to localhost port 11434. For OpenRouter, copy the sign-in URL and complete authorization in a trusted browser. Check the selected provider and draft before sending. See [provider setup](docs/AI.md).

## Quality and participation

- [Run the headless suite](docs/COMPATIBILITY.md) and inspect what each test measures.
- [Report a reproducible problem](https://github.com/root-Ultima/Flight/issues/new/choose) or read the [contribution guide](CONTRIBUTING.md).
- Review [security boundaries](SECURITY.md), [release checks](docs/RELEASING.md) and [third-party notices](THIRD_PARTY.md).

No project distribution license has been selected. Dependency licenses are separate.
