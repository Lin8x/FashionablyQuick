#!/usr/bin/env bash
# Every relative link and #anchor in the Markdown docs points at something that exists
# (GitHub's heading anchors: lower case, punctuation dropped, spaces to dashes).
set -euo pipefail
cd "$(dirname "$0")/../.."
python3 - <<'PY'
import os, re, subprocess, sys
files = [f for f in subprocess.run(["git", "ls-files", "*.md"], capture_output=True, text=True, check=True).stdout.split() if os.path.exists(f)]
files += [f for f in subprocess.run(["git", "ls-files", "--others", "--exclude-standard", "*.md"], capture_output=True, text=True).stdout.split()]

def slug(h):
    h = re.sub(r"<[^>]+>", "", h).strip().lower()
    h = re.sub(r"[`*_\[\]()]", "", h)
    h = re.sub(r"[^\w\- ]", "", h)
    return h.replace(" ", "-")

def anchors(path):
    out, seen, fence = set(), {}, False
    for line in open(path, encoding="utf-8"):
        if line.startswith("```"):
            fence = not fence
        if fence:
            continue
        m = re.match(r"^#{1,6}\s+(.*?)\s*#*\s*$", line)
        if m:
            s = slug(m.group(1))
            n = seen.get(s, 0)
            seen[s] = n + 1
            out.add(s if n == 0 else f"{s}-{n}")
    return out

bad = []
for f in files:
    text = open(f, encoding="utf-8").read()
    text = re.sub(r"```.*?```", "", text, flags=re.S)
    links = re.findall(r"\]\(([^)\s]+)\)", text) + re.findall(r'(?:href|src)="([^"]+)"', text)
    for link in links:
        if re.match(r"^[a-z]+:", link) or link.startswith("//"):
            continue
        target, _, frag = link.partition("#")
        path = os.path.normpath(os.path.join(os.path.dirname(f), target)) if target else f
        if not os.path.exists(path):
            bad.append(f"{f}: {link} (no such file)")
        elif frag and path.endswith(".md") and frag not in anchors(path):
            bad.append(f"{f}: {link} (no such heading)")
if bad:
    print("\n".join("FAIL: " + b for b in bad))
    sys.exit(1)
print(f"ok: docs links ({len(files)} files)")
PY
