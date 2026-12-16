# Contributing

Start with a small, reproducible issue. For a rendering bug, reduce the problem to a local HTML document and use a synthetic image. Avoid sharing personal pages or cookies.

1. Branch from main and keep each change focused.
2. Run cargo fmt --check, cargo test --locked --release and cargo build --locked --release.
3. Include a regression test and an Unreleased entry in CHANGELOG.md for user-visible changes.
4. Describe the platforms actually tested. Check Windows, macOS and Linux CI before merging. Record any missing manual checks.

For changes to the window, test resizing from each edge, dragging the title area, maximizing, restoring, closing and reopening tabs, moving tabs, keyboard focus and scaling at 100% and 150%. Include a narrow window with the AI panel open. On Linux cover both Wayland and X11. On macOS check native window controls and Command shortcuts.

Keep credentials, downloaded browsing data and build products out of commits.
