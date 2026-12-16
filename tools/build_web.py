"""Build and stage the independent Flight rendering process."""

import os
from pathlib import Path
import shutil
from stage_copy import install
import subprocess
import sys

root = Path(__file__).resolve().parents[1]
os.chdir(root)
windows = sys.platform == "win32"
sdk = Path(
    os.environ.get(
        "GSTREAMER_1_0_ROOT_MSVC_X86_64",
        "target/gst/PFiles64/gstreamer/1.0/msvc_x86_64",
    )
).resolve()
if windows:
    if not (sdk / "bin/pkg-config.exe").exists():
        sys.exit(
            "Set GSTREAMER_1_0_ROOT_MSVC_X86_64 to the GStreamer runtime and development SDK directory."
        )
    os.environ["PATH"] = str(sdk / "bin") + os.pathsep + os.environ["PATH"]
    os.environ["PKG_CONFIG_PATH"] = (
        str(sdk / "lib/pkgconfig") + os.pathsep + str(sdk / "share/pkgconfig")
    )
os.environ.setdefault("CARGO_PROFILE_RELEASE_OPT_LEVEL", "2")
os.environ.setdefault("CARGO_PROFILE_RELEASE_CODEGEN_UNITS", "32")
features = "media,directx" if windows else "media"
subprocess.run(
    [
        "cargo",
        "build",
        "--locked",
        "--manifest-path",
        "engine/Cargo.toml",
        "--release",
        "--features",
        features,
    ],
    check=True,
)
release = root / "engine/target/release"
engine = release / ("flight-web.exe" if windows else "flight-web")
web = root / "web"
web.mkdir(exist_ok=True)
if windows:
    subprocess.run(
        [sys.executable, "tools/stage_media.py", str(sdk), str(web), str(engine)],
        check=True,
    )
    for dll in ("libEGL.dll", "libGLESv2.dll"):
        libs = list((release / "build").glob("mozangle*/**/" + dll))
        if not libs:
            sys.exit("Missing " + dll)
        install(max(libs, key=lambda f: f.stat().st_mtime), web / dll)
else:
    install(engine, web / engine.name)
shutil.copytree(web, root / "outputs/web", dirs_exist_ok=True)
print("Installed", web / engine.name)
