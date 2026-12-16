"""Keep external browser engines out of the shipped dependency graphs."""

from pathlib import Path
import re

root = Path(__file__).resolve().parents[1]
for path in [
    root / "Cargo.lock",
    root / "worker/Cargo.lock",
    root / "engine/Cargo.lock",
]:
    names = re.findall(r'^name = "([^"]+)"', path.read_text(), re.MULTILINE)
    for name in names:
        if name.startswith(
            ("chromium", "cef-", "webview2", "headless_chrome")
        ) or name in ("cef", "wry"):
            raise SystemExit(f"Unexpected browser dependency: {name}")
for name in ("chrome.exe", "libcef.dll", "msedgewebview2.exe", "chrome.dll"):
    if any(
        (root / folder / name).exists()
        for folder in ["", "outputs", "web", "outputs/web"]
    ):
        raise SystemExit(f"Unexpected runtime: {name}")
print("Browser dependency guard passed")
