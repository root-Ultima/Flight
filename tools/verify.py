import json
import pathlib
import shutil
import subprocess
import sys

root = pathlib.Path(__file__).resolve().parents[1]
suffix = ".exe" if sys.platform == "win32" else ""


def run(*cmd):
    subprocess.run(cmd, cwd=root, check=True)


def main():
    worker = ["--manifest-path", "worker/Cargo.toml"]
    for options in (worker, []):
        run("cargo", "fmt", *options, "--check")
        run("cargo", "test", *options, "--release", "--locked")
        run("cargo", "build", *options, "--release", "--locked")
    script = "flight-script" + suffix
    release = root / "target/release"
    shutil.copy2(root / "worker/target/release" / script, release / script)
    data = subprocess.check_output(["cargo", "test", "--locked", "--release", "--no-run",
                                    "--message-format=json"], cwd=root, text=True)
    tests = next(pathlib.Path(x["executable"]) for x in map(json.loads, data.splitlines())
                 if x.get("executable") and x["profile"]["test"] and x["target"]["name"] == "flight")
    shutil.copy2(release / script, tests.parent / script)
    run(str(tests), "--ignored", "--exact", "compat::real_script")
    out = root / "outputs"
    out.mkdir(exist_ok=True)
    for name in ["flight" + suffix, script]:
        shutil.copy2(release / name, out / ("Flight.exe" if name == "flight.exe" else name))
    if sys.platform == "win32":
        for name in ("Flight.exe", script):
            dest = root / name
            if not dest.exists() or not dest.samefile(out / name):
                shutil.copy2(out / name, dest)


if __name__ == "__main__":
    main()
