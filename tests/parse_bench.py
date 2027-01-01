"""A/B raw YAML parsing and destruction against the public native config API."""

import argparse
import ctypes as c
import json
from pathlib import Path
import statistics
import subprocess
import time

from oracle import api_functions


class Config(c.Structure):
    _fields_ = [("ptr", c.c_void_p)]


def native_samples(load, close, text, iterations):
    samples = []
    for index in range(iterations + 10):
        config = Config()
        start = time.perf_counter_ns()
        success = load(c.byref(config), text)
        closed = close(c.byref(config))
        elapsed = time.perf_counter_ns() - start
        if not success or not closed:
            raise RuntimeError("native parse/close failed")
        if index >= 10:
            samples.append(elapsed)
    return samples


def rust_samples(exe, file, iterations):
    return json.loads(subprocess.check_output([str(exe.resolve()), str(file.resolve()), str(iterations)], encoding="utf-8"))


def summarize(values):
    values = sorted(values)
    return statistics.median(values) / 1000, values[(len(values) - 1) * 95 // 100] / 1000


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--dll", type=Path, required=True)
    parser.add_argument("--header", type=Path, required=True)
    parser.add_argument("--bench", type=Path, required=True)
    parser.add_argument("--iterations", type=int, default=500)
    parser.add_argument("--rounds", type=int, default=3)
    parser.add_argument("files", nargs="+", type=Path)
    args = parser.parse_args()
    if args.iterations < 1 or args.rounds < 1:
        parser.error("iterations and rounds must be positive")

    lib, function = api_functions(args.dll, args.header)
    load = function("config_load_string", c.c_int, c.POINTER(Config), c.c_char_p)
    close = function("config_close", c.c_int, c.POINTER(Config))
    for file in args.files:
        text = file.read_bytes()
        native = []
        rust = []
        for round_index in range(args.rounds):
            if round_index % 2:
                rust.extend(rust_samples(args.bench, file, args.iterations))
                native.extend(native_samples(load, close, text, args.iterations))
            else:
                native.extend(native_samples(load, close, text, args.iterations))
                rust.extend(rust_samples(args.bench, file, args.iterations))
        n50, n95 = summarize(native)
        r50, r95 = summarize(rust)
        print(f"{file.name}: {len(text)} bytes, n={len(native)}, native p50={n50:.2f}us p95={n95:.2f}us, rust p50={r50:.2f}us p95={r95:.2f}us, ratio={n50/r50:.2f}x")
    del lib


if __name__ == "__main__":
    main()
