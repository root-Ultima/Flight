# Changelog

Versions below describe development milestones. The initial public snapshot includes both milestones in one commit.

## Unreleased

## 0.4.0 · 2026-12-16

- Added Servo live tabs, JavaScript, interactive navigation and WebGL rendering.
- Added Windows ANGLE staging, GStreamer playback and an experimental bounded MediaSource implementation.
- Added three default live checks for YouTube, Discord and Three.js plus a local frame and navigation test.
- Retained the static reader fallback. Live pages now run scripts, so review [security boundaries](SECURITY.md) before testing.

## 0.3.0 · 2026-12-16

### Added

- Headless live probes for seven web cases with per-process reports and explicit unsupported outcomes.
- A separate Rust JavaScript worker for opt-in loopback fixtures, basic text mutations and execution limits.
- Same-origin GET form controls and in-memory navigation cookies.
- Public YouTube search metadata and thumbnails. Playback remains unavailable.
- OpenAI, OpenRouter and compatible chat providers alongside Ollama. URL proposals require approval.
- A three-platform worker verification step and dependency inventory tooling.

### Changed

- Closed tabs now retain history instead of full documents. Reopening a page fetches it again.
- The renderer drops unused script payloads, coalesces resource notifications and skips unchanged scroll positions.

### Known limitations

No production sandbox, public JavaScript, video, WebRTC, WebGL or browser extension support. See [the compatibility lab](docs/COMPATIBILITY.md).

## 0.2.0 · 2026-12-16

### Added

- HTML and CSS layout with Blitz, CPU rendering with Vello, and linked images.
- A dark tab strip integrated into the window, draggable tabs, overflow navigation and a new tab search field.
- Linux X11 and Wayland features, macOS title bar integration and a three-platform CI workflow.
- A loopback rendering test that checks external CSS, PNG pixels and image link destinations.

### Changed

- Pages now open in visual mode. The Reader control switches to the previous text view.
- Primary keyboard shortcuts use Command on macOS and Ctrl on Windows and Linux.

### Known limitations

JavaScript, authenticated sessions, interactive forms, WebGL, WebRTC, video playback, extensions and process sandboxing remain unsupported. Some pages will render incompletely or appear blank.

## 0.1.0 · 2026-12-16

Local prototype with HTTP and HTTPS requests, text extraction, tabs, navigation history, session bookmarks and an optional Ollama draft panel.
