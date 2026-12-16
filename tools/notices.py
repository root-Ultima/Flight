"""Assemble a dependency inventory and available notice files for this target."""

from pathlib import Path
import json
import subprocess


def collect(root):
    host = next(
        line.split()[1]
        for line in subprocess.check_output(["rustc", "-vV"], text=True).splitlines()
        if line.startswith("host:")
    )
    packages = {}
    for manifest in ["Cargo.toml", "worker/Cargo.toml", "engine/Cargo.toml"]:
        data = json.loads(
            subprocess.check_output(
                [
                    "cargo",
                    "metadata",
                    "--locked",
                    "--format-version",
                    "1",
                    "--filter-platform",
                    host,
                    "--manifest-path",
                    manifest,
                ]
                + (
                    ["--features", "media,directx" if "windows" in host else "media"]
                    if manifest.startswith("engine/")
                    else []
                ),
                cwd=root,
            )
        )
        for dep in data["packages"]:
            if dep["source"]:
                packages[(dep["name"], dep["version"])] = dep
    out = root / "outputs/THIRD_PARTY_NOTICES.txt"
    with out.open("w", encoding="utf-8") as f:
        print("Flight dependency inventory for", host, file=f)
        print(
            "Includes build and transitive packages. Check upstream terms before redistribution.",
            file=f,
        )
        for (name, version), dep in sorted(packages.items()):
            print(
                "\n----",
                name,
                version,
                dep["license"] or "See upstream license",
                "----",
                file=f,
            )
            print(f"https://crates.io/crates/{name}/{version}", file=f)
            for p in sorted(Path(dep["manifest_path"]).parent.iterdir()):
                if p.is_file() and p.name.upper().startswith(
                    ("LICENSE", "LICENCE", "NOTICE", "COPYING")
                ):
                    print(p.read_text(encoding="utf-8", errors="replace"), file=f)


if __name__ == "__main__":
    collect(Path(__file__).resolve().parents[1])
