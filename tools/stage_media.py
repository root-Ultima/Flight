import sys
from pathlib import Path
from stage_copy import install
import re

sdk = Path(sys.argv[1])
output = Path(sys.argv[2])
output.mkdir(exist_ok=True, parents=True)
plugins = """gstcoreelements gstnice gstapp gstaudioconvert gstaudioresample gstgio gstogg gstopengl gstopus gstplayback gsttheora gsttypefindfunctions gstvideoconvertscale gstvolume gstvorbis gstaudiofx gstaudioparsers gstautodetect gstdeinterlace gstid3demux gstinterleave gstisomp4 gstmatroska gstrtp gstrtpmanager gstvideofilter gstvpx gstwavparse gstaudiobuffersplit gstdtls gstid3tag gstproxy gstvideoparsersbad gstwebrtc gstlibav gstwasapi gstvideoparsersbad gstvideorate gstvideocrop gstvideobox gstjpeg gstpng gstvideomixer gstrawparse gstcompositor gstvideotestsrc gstwavenc""".split()
dlls = {f.name.lower(): f for f in (sdk / "bin").glob("*.dll")}


def copy(src, folder=output):
    dst = folder / src.name
    if (
        dst.is_file()
        and dst.stat().st_size == src.stat().st_size
        and dst.stat().st_mtime_ns == src.stat().st_mtime_ns
    ):
        return
    install(src, dst)
    for dep in set(
        re.findall(rb"[a-zA-Z0-9_.+-]{2,90}\.dll\x00", src.read_bytes(), re.I)
    ):
        name = dep[:-1].decode().lower()
        if name in dlls:
            copy(dlls[name])


for name in plugins:
    path = sdk / "lib/gstreamer-1.0" / (name + ".dll")
    if path.exists():
        copy(path)
    else:
        print("Missing plugin", name)
copy(Path(sys.argv[3]))
(output / "bin").mkdir(exist_ok=True)
(output / "lib/gstreamer-1.0").mkdir(parents=True, exist_ok=True)


# These plugins are discovered by the registry, outside Servo's explicit list.
for name in ("gstsrtp.dll", "gstsctp.dll"):
    src = sdk / "lib/gstreamer-1.0" / name
    copy(src, output / "lib/gstreamer-1.0")
