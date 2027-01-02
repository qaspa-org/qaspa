#!/usr/bin/env python3
"""Conservatively classify changes since a site's last published revision."""
import argparse
import json
from pathlib import Path
import re
import subprocess
import urllib.error
import urllib.request

ROOT = Path(__file__).resolve().parents[2]
URLS = {'docs': 'https://docs.qaspa.tech/deployment-sha.txt', 'landing': 'https://qaspa.tech/deployment-sha.txt'}
SHA = re.compile(r'[0-9a-f]{40}\Z')
SITES = json.loads((ROOT / 'scripts/web/sites.json').read_text())


def sites_for(path):
    matches = set()
    for site, spec in SITES.items():
        excluded = any(path.startswith(prefix) for prefix in spec.get('exclude_prefixes', []))
        if not excluded and (path in spec['input_files'] or any(path.startswith(prefix) for prefix in spec['input_prefixes'])):
            matches.add(site)
    # Unknown dependencies are not proof that a site is unaffected.
    return matches or set(SITES)


def read_baseline(site):
    try:
        req = urllib.request.Request(URLS[site], headers={'Cache-Control': 'no-cache', 'User-Agent': 'qaspa-static-publisher/1'})
        with urllib.request.urlopen(req, timeout=5) as response:
            value = response.read(128).decode('ascii').strip()
        return value if SHA.fullmatch(value) else None
    except (OSError, UnicodeError, urllib.error.URLError):
        return None


def is_ancestor(baseline, candidate):
    try:
        result = subprocess.run(['git', 'merge-base', '--is-ancestor', baseline, candidate], cwd=ROOT, stderr=subprocess.DEVNULL)
        return result.returncode == 0
    except OSError:
        return False


def affected(site, candidate, baseline=None):
    if not SHA.fullmatch(candidate):
        raise ValueError('invalid candidate')
    if baseline is None:
        baseline = read_baseline(site)
    if baseline is None:
        return True
    if not SHA.fullmatch(baseline):
        return True
    if not is_ancestor(baseline, candidate):
        return True
    try:
        result = subprocess.run(['git', 'diff', '--no-renames', '--name-only', '-z', baseline, candidate], cwd=ROOT, check=True, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
    except (OSError, subprocess.CalledProcessError):
        return True
    return any(site in sites_for(path.decode('utf-8', errors='surrogateescape')) for path in result.stdout.split(b'\0') if path)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('site', choices=URLS)
    parser.add_argument('candidate')
    args = parser.parse_args()
    print(json.dumps({'site': args.site, 'affected': affected(args.site, args.candidate)}))


if __name__ == '__main__':
    main()
