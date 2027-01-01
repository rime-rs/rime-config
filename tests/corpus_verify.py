"""Run the pinned real-world Rime corpus matrix with isolated native profiles."""

import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile


def verified_corpus(root, manifest_path):
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    for repo, entry in manifest.items():
        for name, expected in entry["files"].items():
            path = root / entry["group"] / name
            actual = hashlib.sha256(path.read_bytes()).hexdigest()
            if actual != expected:
                raise RuntimeError(f"SHA-256 mismatch: {repo}@{entry['commit']}:{name}")
    print(f"Verified {sum(len(entry['files']) for entry in manifest.values())} source SHA-256 digests", flush=True)


def overlay(root, output, name, base, extra):
    target = output / name
    target.mkdir(parents=True, exist_ok=True)
    for source in sorted((root / base).glob("*.yaml")):
        shutil.copyfile(source, target / source.name)
    for source in extra:
        shutil.copyfile(source, target / source.name)
    return target


def ids(paths):
    return [path.name.removesuffix(".yaml") for path in sorted(paths)]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--dll", type=Path, required=True)
    parser.add_argument("--header", type=Path, required=True)
    parser.add_argument("--snapshot", type=Path, required=True)
    parser.add_argument("--corpus", type=Path, required=True)
    parser.add_argument("--manifest", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--expected", type=Path, help="optional pinned normalized tree digests")
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=True)
    args.output = Path(tempfile.mkdtemp(prefix="run-", dir=args.output)).resolve()
    expected = json.loads(args.expected.read_text(encoding="utf-8")) if args.expected else None
    results = {}
    verified_corpus(args.corpus, args.manifest)
    oracle = Path(__file__).with_name("oracle.py")
    flags = [
        sys.executable, str(oracle), "--dll", str(args.dll.resolve()),
        "--header", str(args.header.resolve()), "--snapshot", str(args.snapshot.resolve()),
    ]

    def run(name, shared, resources, patches=()):
        digest_path = args.output / f"{name}.json"
        cmd = flags + ["--shared", str(shared.resolve()), "--digest-report", str(digest_path), "--resource", *resources]
        for patch in patches:
            cmd += ["--custom", str(patch.resolve())]
        result = subprocess.run(cmd, capture_output=True, text=True, encoding="utf-8")
        report = result.stdout + result.stderr
        (args.output / f"{name}.log").write_text(report, encoding="utf-8")
        print(f"--- {name} ---\n{report}", flush=True)
        if digest_path.exists():
            results[name] = json.loads(digest_path.read_text(encoding="utf-8"))
        return result.returncode

    failed = 0
    for group in ("official", "ice", "wanxiang"):
        shared = args.corpus / group
        failed |= run(group, shared, ids(shared.glob("*.yaml")))

    ice = args.corpus / "ice"
    patches = sorted((ice / "others/patch_examples").glob("*.custom.yaml"))
    failed |= run("ice-custom", ice, [p.name.replace(".custom.yaml", ".schema") for p in patches] + ["default"], patches)
    alternatives = sorted((ice / "others/no_lua_schema").glob("*.schema.yaml"))
    shared = overlay(args.corpus, args.output, "ice-no-lua", "ice", alternatives)
    failed |= run("ice-no-lua", shared, ids(alternatives))

    wan = args.corpus / "wanxiang"
    alternatives = sorted((wan / "custom").glob("*.schema.yaml"))
    shared = overlay(args.corpus, args.output, "wanxiang-custom", "wanxiang", alternatives)
    patches = sorted((wan / "custom").glob("*.custom.yaml"))
    failed |= run("wanxiang-custom", shared, ids(shared.glob("*.schema.yaml")) + ["default", "weasel"], patches)
    (args.output / "digests.json").write_text(json.dumps(results, sort_keys=True, indent=2) + "\n", encoding="utf-8")
    if expected is not None and results != expected:
        print("Pinned normalized corpus digest mismatch", flush=True)
        failed = 1
    elif expected is not None:
        print("All pinned normalized corpus digests match", flush=True)
    print(f"Report directory: {args.output}", flush=True)
    return int(failed != 0)


if __name__ == "__main__":
    sys.exit(main())
