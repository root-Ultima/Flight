import argparse
import json
import os
import pathlib
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parents[1]
CASES = ["example", "rust", "wikipedia", "youtube", "search", "discord", "three"]


def measure(exe, case):
    env = dict(os.environ, FLIGHT_CASE=case)
    proc = subprocess.Popen([exe, "--ignored", "--exact", "view::lab::public_site", "--nocapture"],
                            env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    try:
        out = proc.communicate(timeout=45)[0].decode(errors="replace")
    except subprocess.TimeoutExpired:
        proc.kill()
        proc.communicate()
        return {"case": case, "status": "timeout"}
    line = next((s[7:] for s in out.splitlines() if s.startswith("METRIC ")), None)
    row = json.loads(line) if line else {"case": case, "status": "error"}
    if not line:
        print(out[-700:], file=sys.stderr)
    if proc.returncode and row["status"] == "static-pass":
        row["status"] = "error"
    if os.name == "nt":
        import ctypes as ct
        counts = (ct.c_size_t * 12)()
        size = ct.sizeof(counts)
        if ct.windll.psapi.GetProcessMemoryInfo(ct.c_void_p(int(proc._handle)), counts, size):
            row["peak_working_set_mib"] = round(counts[1] / 1048576, 1)
    return row


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", default="outputs/sites.json")
    parser.add_argument("--compiled", action="store_true", help="Use existing target/lab.jsonl")
    parser.add_argument("cases", nargs="*")
    args = parser.parse_args()
    os.chdir(ROOT)
    build = pathlib.Path("target/lab.jsonl")
    if not args.compiled:
        build.parent.mkdir(exist_ok=True)
        with build.open("wb") as f:
            subprocess.run(["cargo", "test", "--locked", "--release", "--no-run",
                            "--message-format=json"], stdout=f, check=True)
    exe = next(x["executable"] for x in map(json.loads, build.read_text(encoding="utf-8-sig").splitlines())
               if x.get("executable") and x["profile"]["test"] and x["target"]["name"] == "flight")
    results = []
    for case in args.cases or CASES:
        if case not in CASES:
            parser.error("Unknown case")
        results.append(measure(exe, case))
        print(results[-1], flush=True)
    path = pathlib.Path(args.output)
    path.parent.mkdir(exist_ok=True, parents=True)
    path.write_text(json.dumps(results, indent=2) + "\n", encoding="utf-8")
    return int(any(x["status"] != "static-pass" for x in results))


if __name__ == "__main__":
    sys.exit(main())
