#!/usr/bin/env python3
"""Time the release binary: startup, and routing a batch of paths.

Usage: python3 tests/timing.py target/release/agentowners

Each figure is the median wall time of one whole process, spawn to exit,
so it includes process startup and JSON input and output. Nothing here
passes or fails; the numbers are for the record.
"""
import json
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

RUNS = 50
FILES = 20
PATHS = 10_000


def median_ms(cmd, stdin):
    times = []
    for _ in range(RUNS):
        start = time.perf_counter()
        subprocess.run(cmd, input=stdin, capture_output=True, check=True)
        times.append((time.perf_counter() - start) * 1000)
    return statistics.median(times), min(times), max(times)


def main():
    binary = sys.argv[1]
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        (root / "AGENTOWNERS").write_text("triage\nper-file **/*.rs rust-review\n")
        for i in range(FILES - 1):
            area = root / f"area{i}"
            area.mkdir()
            (area / "AGENTOWNERS").write_text(f"skill{i} shared\n")
            for d in range(7):
                (area / f"dir{d}").mkdir()
        paths = [f"area{i % 25}/dir{i % 7}/file{i}.rs" for i in range(PATHS)]
        cmd = [binary, "resolve", "--root", str(root)]

        subprocess.run(cmd, input=b"[]", capture_output=True, check=True)  # warm the cache
        cases = [
            ("startup: resolve with no paths", b"[]"),
            (f"batch: resolve {PATHS} paths", json.dumps(paths).encode()),
        ]
        print(f"{FILES} AGENTOWNERS files, {RUNS} runs each, milliseconds")
        for name, stdin in cases:
            med, low, high = median_ms(cmd, stdin)
            print(f"{name}: median {med:.1f}, min {low:.1f}, max {high:.1f}")


if __name__ == "__main__":
    main()
