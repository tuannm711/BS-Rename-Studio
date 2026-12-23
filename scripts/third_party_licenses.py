"""Write the licence notices of every library linked into the Windows exe.

    python scripts/third_party_licenses.py <output file>

Run by CI, so the notices always match Cargo.lock.
"""
import json
import subprocess
import sys
from pathlib import Path

TARGET = "x86_64-pc-windows-msvc"
MARKS = ("LICEN", "COPYING", "NOTICE", "UNLICENSE", "OFL", "UFL")
MIT = """Permission is hereby granted, free of charge, to any person obtaining a copy of this software and
associated documentation files (the "Software"), to deal in the Software without restriction,
including without limitation the rights to use, copy, modify, merge, publish, distribute,
sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or
substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT
NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND
NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM,
DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT
OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE."""


def linked_packages():
    cmd = ["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", TARGET]
    meta = json.loads(subprocess.check_output(cmd))
    packages = {p["id"]: p for p in meta["packages"]}
    nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
    todo = [i for i, p in packages.items() if p["name"] in ("srs-app", "srs-cli")]
    seen = set()
    while todo:
        i = todo.pop()
        if i not in seen:
            seen.add(i)
            # kind None = normal dependency; build and dev dependencies are not shipped
            todo += [d["pkg"] for d in nodes[i]["deps"] if any(k["kind"] is None for k in d["dep_kinds"])]
    return sorted((packages[i] for i in seen if packages[i]["source"]), key=lambda p: (p["name"], p["version"]))


def texts(package):
    root = Path(package["manifest_path"]).parent
    files = [f for f in sorted(root.glob("*")) + sorted(root.glob("fonts/*.txt")) if f.is_file()]
    found = [f for f in files if f.parent.name == "fonts" or any(m in f.name.upper() for m in MARKS)]
    if found:
        return [f.read_text("utf-8", "replace").strip() for f in found]
    if package["license"] == "BSL-1.0":
        # The Boost licence asks for no notice in compiled programs; name it anyway.
        return ["Boost Software License 1.0: https://www.boost.org/LICENSE_1_0.txt"]
    if "MIT" not in package["license"]:
        sys.exit(f"{package['name']}: no licence file and not MIT ({package['license']}): add its text by hand")
    authors = ", ".join(a.split(" <")[0] for a in package["authors"]) or f"the {package['name']} authors"
    return [f"MIT License\n\nCopyright (c) {authors}\n\n{MIT}"]


def main():
    packages = linked_packages()
    by_text = {}
    out = ["Smart Rename Studio includes the following third-party libraries and fonts.", ""]
    for p in packages:
        out.append(f"{p['name']} {p['version']}  |  {p['license']}  |  {p['repository'] or ''}".rstrip(" |"))
        for t in texts(p):
            key = "\n".join(line.rstrip() for line in t.splitlines())
            by_text.setdefault(key, []).append(f"{p['name']} {p['version']}")
    for text, users in by_text.items():
        out += ["", "=" * 100, "Applies to: " + ", ".join(users), "=" * 100, "", text]
    Path(sys.argv[1]).write_text("\n".join(out) + "\n", "utf-8")
    print(f"{len(packages)} packages, {len(by_text)} distinct texts")


main()
