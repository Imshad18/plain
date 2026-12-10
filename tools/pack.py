#!/usr/bin/env python3
"""Pack a Plain program and every file in its folder into one .pack file.

Usage: python3 tools/pack.py path/to/game.plain out.pack

This is the same format `plain build` uses. The browser and phone players
read it to run the program.
"""
import os
import struct
import sys

SKIP_DIRS = {".git", "target", "dist", "node_modules"}


def main():
    if len(sys.argv) != 3:
        print(__doc__)
        sys.exit(1)
    script, out = sys.argv[1], sys.argv[2]
    root = os.path.dirname(os.path.abspath(script))
    files = []
    for dirpath, dirnames, filenames in os.walk(root):
        dirnames[:] = [d for d in dirnames if d not in SKIP_DIRS and not d.startswith(".")]
        for f in sorted(filenames):
            if f.startswith(".") or f.endswith(".exe"):
                continue
            full = os.path.join(dirpath, f)
            rel = os.path.relpath(full, root).replace(os.sep, "/")
            with open(full, "rb") as fh:
                files.append((rel, fh.read()))
    main_rel = os.path.relpath(os.path.abspath(script), root).replace(os.sep, "/").encode()
    data = struct.pack("<I", len(main_rel)) + main_rel + struct.pack("<I", len(files))
    for rel, content in files:
        r = rel.encode()
        data += struct.pack("<I", len(r)) + r + struct.pack("<Q", len(content)) + content
    os.makedirs(os.path.dirname(os.path.abspath(out)), exist_ok=True)
    with open(out, "wb") as fh:
        fh.write(data)
    print(f"Packed {len(files)} files into {out}")


if __name__ == "__main__":
    main()
