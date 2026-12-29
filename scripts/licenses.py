#!/usr/bin/env python3
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
"""Prints the license texts of the code of others that is in the app. It fails if one is missing."""

import json
import pathlib
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
metadata = ["cargo", "metadata", "--format-version=1", "--locked", "--filter-platform=aarch64-apple-darwin"]
data = json.loads(subprocess.check_output(metadata, cwd=ROOT))
packages = {package["id"]: package for package in data["packages"]}
needs = {node["id"]: node["deps"] for node in data["resolve"]["nodes"]}

# From the app to everything it is built of, without the tools for building and testing.
todo, used = [id for id, package in packages.items() if package["name"] == "queen-app"], {}
while todo:
    id = todo.pop()
    if id in used or any("proc-macro" in target["kind"] for target in packages[id]["targets"]):
        continue
    used[id] = packages[id]
    todo += [need["pkg"] for need in needs[id] if any(kind["kind"] is None for kind in need["dep_kinds"])]


def texts(package):
    folder = pathlib.Path(package["manifest_path"]).parent
    files = [file for file in sorted(folder.iterdir()) if file.name.upper().startswith(("LICEN", "COPYING", "NOTICE"))]
    if " AND " not in package["license"]:  # The choice is ours, and most of them offer MIT.
        files = [file for file in files if "MIT" in file.name.upper()] or files
    if not files and package["repository"] == "https://github.com/madsmtm/objc2":
        files = [ROOT / "scripts/objc2-license.txt"]  # Their text is only in their repository.
    return [file.read_text().strip() for file in files] or sys.exit(f"{package['name']} has no license text")


same = {}
for package in sorted(used.values(), key=lambda package: package["name"]):
    if package["source"]:
        for text in texts(package):
            same.setdefault(text, []).append(f"{package['name']} {package['version']}")

print("Queen Browser contains code of these open-source projects. Thank you!\n")
print("The Rust standard library, copyright (c) The Rust Project Contributors, is one of them,")
print("with the same text as serde below: https://www.rust-lang.org/policies/licenses")
for text, names in same.items():
    print(f"\n{'=' * 80}\n{', '.join(names)}\n\n{text}")
