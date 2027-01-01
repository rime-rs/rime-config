"""Compare full persisted configuration trees against a native librime build.

Uses the public deployment API and an isolated user profile. The native
library and its matching header are supplied by the caller, never downloaded
or linked by the Rust crate.
"""

import argparse
import ctypes as c
import hashlib
import json
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile


class Traits(c.Structure):
    _fields_ = [
        ("size", c.c_int),
        *[(name, c.c_char_p) for name in ("shared", "user", "name", "code", "version", "app")],
        ("modules", c.c_void_p),
        ("level", c.c_int),
        *[(name, c.c_char_p) for name in ("log", "prebuilt", "staging")],
    ]


def encode(path):
    return str(path.resolve()).encode("utf-8")


def api_functions(dll, header):
    text = header.read_text(encoding="utf-8")
    start = text.index("typedef struct RIME_FLAVORED(rime_api_t)")
    end = text.index("} RIME_FLAVORED(RimeApi);", start)
    names = re.findall(r"\(\*(\w+)\)\s*\(", text[start:end])

    class Api(c.Structure):
        _fields_ = [("size", c.c_int), *[(name, c.c_void_p) for name in names]]

    lib = c.CDLL(str(dll.resolve()))
    lib.rime_get_api.restype = c.POINTER(Api)
    api = lib.rime_get_api().contents

    def function(name, result, *args):
        address = getattr(api, name)
        offset = getattr(Api, name).offset
        if offset + c.sizeof(c.c_void_p) > api.size + c.sizeof(c.c_int) or not address:
            raise RuntimeError(f"missing Rime API: {name}")
        return c.CFUNCTYPE(result, *args)(address)

    return lib, function


def snapshot(exe, *args):
    result = subprocess.run([str(exe.resolve()), *map(str, args)], capture_output=True, check=True, encoding="utf-8")
    return json.loads(result.stdout)


def differences(left, right, path="$"):
    if type(left) is not type(right):
        yield path, left, right
    elif isinstance(left, dict):
        for key in sorted(left.keys() | right.keys()):
            if key not in left or key not in right:
                yield f"{path}/{key}", left.get(key, "<missing>"), right.get(key, "<missing>")
            else:
                yield from differences(left[key], right[key], f"{path}/{key}")
    elif isinstance(left, list):
        if len(left) != len(right):
            yield f"{path}/length", len(left), len(right)
        for index, (a, b) in enumerate(zip(left, right)):
            yield from differences(a, b, f"{path}/@{index}")
    elif left != right:
        yield path, left, right


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--dll", type=Path, required=True)
    parser.add_argument("--header", type=Path, required=True)
    parser.add_argument("--snapshot", type=Path, required=True)
    parser.add_argument("--shared", type=Path, required=True)
    parser.add_argument("--resource", nargs="+", required=True)
    parser.add_argument("--rabbit-baseline", action="store_true")
    parser.add_argument("--custom", type=Path, action="append", default=[])
    parser.add_argument("--digest-report", type=Path)
    args = parser.parse_args()

    output = Path("build/oracle")
    output.mkdir(parents=True, exist_ok=True)
    user = Path(tempfile.mkdtemp(prefix="profile-", dir=output)).resolve()
    build = user / "build"
    build.mkdir()
    if args.rabbit_baseline:
        baseline = build / ".rabbit" / "weasel-base.custom.yaml"
        baseline.parent.mkdir()
        shutil.copyfile(args.shared / "weasel.yaml", baseline)
    for custom in args.custom:
        if not custom.name.endswith(".custom.yaml"):
            raise ValueError(f"not a custom patch: {custom}")
        shutil.copyfile(custom, user / custom.name)

    lib, function = api_functions(args.dll, args.header)
    traits = Traits()
    traits.size = c.sizeof(Traits) - c.sizeof(c.c_int)
    traits.shared = encode(args.shared)
    traits.user = encode(user)
    traits.app = b"rime.config.oracle"
    traits.level = 3
    traits.log = encode(user)
    traits.staging = encode(build)

    setup = function("setup", None, c.POINTER(Traits))
    initialize = function("deployer_initialize", None, c.POINTER(Traits))
    deploy = function("deploy_config_file", c.c_int, c.c_char_p, c.c_char_p)
    finalize = function("finalize", None)

    setup(c.byref(traits))
    initialize(c.byref(traits))
    failed = 0
    digests = {}
    try:
        for item in args.resource:
            name = item.removesuffix(".yaml")
            version = b"schema/version" if name.endswith(".schema") else b"config_version"
            if not deploy((name + ".yaml").encode(), version):
                print(f"FAIL {name}: native deployment failed")
                failed += 1
                continue
            try:
                native = snapshot(args.snapshot, "raw", build / (name + ".yaml"))
                rust = snapshot(args.snapshot, "compile", args.shared, user, name)
            except subprocess.CalledProcessError as error:
                print(f"FAIL {name}: {error.stderr.strip()}")
                failed += 1
                continue
            delta = list(differences(native, rust))
            if delta:
                print(f"FAIL {name}: {len(delta)} differences")
                for path, a, b in delta[:8]:
                    print(f"  {path}: native={a!r} rust={b!r}")
                failed += 1
            else:
                print(f"PASS {name}: equal configuration tree")
                canonical = json.dumps(native, sort_keys=True, ensure_ascii=False, separators=(",", ":"))
                digests[name] = hashlib.sha256(canonical.encode("utf-8")).hexdigest()
    finally:
        finalize()
        del lib
    if args.digest_report:
        canonical = json.dumps(digests, sort_keys=True, separators=(",", ":"))
        args.digest_report.write_text(json.dumps({"count": len(digests), "sha256": hashlib.sha256(canonical.encode("utf-8")).hexdigest()}, indent=2) + "\n", encoding="utf-8")
    print(f"{len(args.resource) - failed}/{len(args.resource)} equal; isolated profile: {user}")
    return int(failed != 0)


if __name__ == "__main__":
    sys.exit(main())
