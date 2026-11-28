#!/usr/bin/env python3
"""Writes THIRD-PARTY-LICENSES.txt: everything that ends up in a VeloMD release, with its license
expression and the license texts shipped in its source tree: the Rust crates (for Linux, Windows and
macOS together) and the npm packages that are bundled into the page.

Redistributing a binary under MIT/BSD/Apache terms means including the notices of what it contains - this
keeps that file honest. Needs the crates and npm packages already downloaded (`cargo fetch` in src-tauri and
`npm ci`). Usage:  python3 scripts/third_party_licenses.py
"""
import collections, hashlib, json, os, re, subprocess, sys

root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
tauri = os.path.join(root, "src-tauri")
TARGETS = ["x86_64-unknown-linux-gnu", "x86_64-pc-windows-msvc", "aarch64-apple-darwin"]
LICENSE_FILE = re.compile(r"^(LICEN[CS]E|COPYING|UNLICENSE|NOTICE)", re.I)


def license_files(d):
    out = []
    for f in sorted(os.listdir(d)):
        p = os.path.join(d, f)
        if LICENSE_FILE.match(f) and os.path.isfile(p):
            out.append(open(p, encoding="utf-8", errors="replace").read().strip())
    return out


# ------------------------------------------------------------ Rust crates
found = {}  # (name, version) -> package
for target in TARGETS:
    meta = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", target], cwd=tauri))
    pkgs = {p["id"]: p for p in meta["packages"]}
    nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
    # Reachable through *normal* dependencies (build scripts and dev tools are not shipped).
    seen, stack = set(), [meta["resolve"]["root"]]
    while stack:
        i = stack.pop()
        if i in seen:
            continue
        seen.add(i)
        stack += [d["pkg"] for d in nodes[i]["deps"] if any(k["kind"] is None for k in d["dep_kinds"])]
    for i in seen:
        if i != meta["resolve"]["root"]:
            p = pkgs[i]
            found[(p["name"], p["version"])] = p
crates = [found[k] for k in sorted(found)]

# ------------------------------------------------------------ npm packages bundled into the page
tree = json.loads(subprocess.check_output(["npm", "ls", "--omit=dev", "--all", "--json"], cwd=root))
npm = {}


def walk(deps):
    for name, info in (deps or {}).items():
        path = os.path.join(root, "node_modules", name)
        # (a nested copy lives under the parent; the top-level one is what `npm ls` reports first)
        if os.path.isdir(path):
            npm[(name, info.get("version", "?"))] = path
        walk(info.get("dependencies"))


walk(tree.get("dependencies"))

texts = collections.OrderedDict()  # sha -> (text, [users])
rows = []


def add(kind, name, version, lic, files, extra_info):
    n = 0
    for t in files:
        h = hashlib.sha256(" ".join(t.split()).encode()).hexdigest()
        texts.setdefault(h, (t, []))[1].append(f"{name} {version}")
        n += 1
    note = "" if n else f"   [no license file in the package; {extra_info}]"
    rows.append((kind, name, version, (lic or "see source") + note, n))


for p in crates:
    who = ", ".join(a.split("<")[0].strip() for a in p.get("authors", [])[:3])
    add("crate", p["name"], p["version"], p.get("license") or p.get("license_file"),
        license_files(os.path.dirname(p["manifest_path"])),
        f"repository: {p.get('repository') or 'n/a'}" + (f"; authors: {who}" if who else ""))
for (name, version), path in sorted(npm.items()):
    pj = json.load(open(os.path.join(path, "package.json"), encoding="utf-8"))
    lic = pj.get("license") or (pj.get("licenses") or [{}])[0].get("type")
    repo = pj.get("repository")
    repo = repo.get("url") if isinstance(repo, dict) else repo
    add("npm", name, version, lic if isinstance(lic, str) else json.dumps(lic), license_files(path), f"repository: {repo or 'n/a'}")

attention = [f"{n} {v} ({lic.split('   [')[0]})" for k, n, v, lic, _ in rows
             if re.search(r"\b(MPL|L?GPL|AGPL|EPL|CDDL|OFL)", lic.split("   [")[0])]

out = ["VeloMD bundles the following third-party Rust crates and npm packages.", "",
       f"{sum(1 for r in rows if r[0] == 'crate')} Rust crates (the union of the Linux, Windows and macOS builds)",
       f"{sum(1 for r in rows if r[0] == 'npm')} npm packages (what the page bundles)", ""]
if attention:
    out += ["Under licenses with conditions beyond the permissive ones (their source is available unmodified from",
            "crates.io / npmjs.com):", *[f"  - {a}" for a in attention], ""]
out += ["The Linux AppImage also contains system libraries of its build machine (GTK, WebKitGTK, GLib and others,",
        "mostly LGPL-2.1+); their licenses are in the documentation of those libraries' own packages.", ""]
out += ["Where a package is offered under 'A OR B', it is used under the permissive alternative.", "", "=" * 72]
for kind, name, ver, lic, n in rows:
    out.append(f"[{kind}] {name} {ver} - {lic}")
out += ["", "=" * 72, "LICENSE TEXTS", "=" * 72]
for t, users in texts.values():
    out += ["", "-" * 72, "Used by: " + ", ".join(users[:12]) + (f" and {len(users) - 12} more" if len(users) > 12 else ""), "-" * 72, t]
dest = os.path.join(root, "THIRD-PARTY-LICENSES.txt")
open(dest, "w", encoding="utf-8").write("\n".join(out) + "\n")
print(f"wrote {dest}: {len(crates)} crates, {len(npm)} npm packages, {len(texts)} distinct license texts, {os.path.getsize(dest) // 1024} KiB")
if attention:
    print("licenses with conditions:\n  " + "\n  ".join(attention))
missing = [f"{n} {v}" for _, n, v, _, c in rows if c == 0]
if missing:
    print(f"note: {len(missing)} packages ship no license file:", ", ".join(missing[:40]), file=sys.stderr)
