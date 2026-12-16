# Changelog

Versions below describe development milestones. The initial public snapshot includes both milestones in one commit.

## Unreleased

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
