#!/usr/bin/env python3
"""Compare a git ls-tree -r -z manifest with a disposable source tree.

Read-only: Git object IDs are used solely to compare source contents and modes.
The manifest is supplied separately so the inspected tree need not contain .git.
Untracked files, build outputs and the historical state of an existing binary are
not covered. Print JSON to stdout; do not pass private wallet data as the tree.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path, PurePosixPath

parser = argparse.ArgumentParser()
parser.add_argument('manifest', type=Path, help='git ls-tree -r -z --full-tree output')
parser.add_argument('tree', type=Path, help='source tree to compare')
parser.add_argument('--reference', required=True, help='reference commit label, recorded but not verified')
args = parser.parse_args()
root = args.tree.resolve(strict=True)
counts = {'matched': 0, 'changed': 0, 'missing': 0, 'mode_changed': 0, 'other': 0}
differences = []
for entry in args.manifest.read_bytes().split(b'\0'):
    if not entry:
        continue
    header, path_bytes = entry.split(b'\t', 1)
    mode, kind, expected = header.split()
    path = os.fsdecode(path_bytes)
    parts = PurePosixPath(path)
    if parts.is_absolute() or '..' in parts.parts:
        raise ValueError(f'unsafe manifest path: {path!r}')
    file = root.joinpath(*parts.parts)
    if not file.parent.resolve().is_relative_to(root):
        raise ValueError(f'manifest path traverses a symlink outside the tree: {path!r}')
    if kind != b'blob':
        counts['other'] += 1
        continue
    if not file.exists() and not file.is_symlink():
        counts['missing'] += 1
        differences.append({'status': 'missing', 'path': path})
        continue
    if file.is_symlink():
        data = os.fsencode(os.readlink(file))
        actual_mode = b'120000'
    elif file.is_file():
        data = file.read_bytes()
        actual_mode = b'100755' if file.stat().st_mode & 0o111 else b'100644'
    else:
        counts['other'] += 1
        differences.append({'status': 'not-file', 'path': path})
        continue
    actual = hashlib.sha1(b'blob ' + str(len(data)).encode() + b'\0' + data).hexdigest().encode()
    if actual != expected:
        counts['changed'] += 1
        differences.append({'status': 'changed', 'path': path, 'expected': expected.decode(), 'actual': actual.decode()})
    elif actual_mode != mode:
        counts['mode_changed'] += 1
        differences.append({'status': 'mode', 'path': path, 'expected': mode.decode(), 'actual': actual_mode.decode()})
    else:
        counts['matched'] += 1
print(json.dumps({'reference': args.reference, 'counts': counts, 'differences': differences}, indent=2))
