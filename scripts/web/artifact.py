#!/usr/bin/env python3
"""Build and verify bounded, run-bound static-site artifacts."""
import argparse
import gzip
import hashlib
import io
import json
import os
from pathlib import Path
import re
import subprocess
import tarfile

ROOT = Path(__file__).resolve().parents[2]
SHA = re.compile(r'[0-9a-f]{40}\Z')


def sha256(path):
    h = hashlib.sha256()
    with path.open('rb') as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b''):
            h.update(chunk)
    return h.hexdigest()


def identity(site, attempt=None):
    sites = json.loads((ROOT / 'scripts/web/sites.json').read_text())
    if site not in sites:
        raise ValueError('unknown site')
    sha = os.environ['GITHUB_SHA']
    run = os.environ['GITHUB_RUN_ID']
    attempt = attempt or os.environ['GITHUB_RUN_ATTEMPT']
    if not SHA.fullmatch(sha) or not run.isdecimal() or not attempt.isdecimal():
        raise ValueError('invalid workflow identity')
    return sites[site], {'site': site, 'sha': sha, 'run_id': run, 'attempt': attempt}


def create(site, dest):
    spec, manifest = identity(site)
    head = subprocess.check_output(['git', 'rev-parse', '--verify', 'HEAD'], cwd=ROOT, text=True).strip()
    if head != manifest['sha']:
        raise ValueError('artifact SHA does not match checkout')
    source = ROOT / spec['output']
    if not (source / 'index.html').is_file():
        raise ValueError('site has no index.html')
    dest.mkdir(parents=True, exist_ok=True)
    archive = dest / 'site.tar.gz'
    with archive.open('wb') as raw, gzip.GzipFile(filename='', fileobj=raw, mode='wb', mtime=0) as zipped, tarfile.open(fileobj=zipped, mode='w') as tar:
        marker = (manifest['sha'] + '\n').encode()
        info = tarfile.TarInfo('site/deployment-sha.txt')
        info.size, info.mode, info.mtime = len(marker), 0o644, 0
        tar.addfile(info, io.BytesIO(marker))
        for item in sorted(source.rglob('*')):
            if item.is_symlink() or not (item.is_file() or item.is_dir()):
                raise ValueError('site contains a symlink or special file')
            name = 'site/' + item.relative_to(source).as_posix()
            if name == 'site/deployment-sha.txt':
                raise ValueError('site already contains deployment marker')
            info = tarfile.TarInfo(name)
            info.mode, info.mtime = (0o755 if item.is_dir() else 0o644), 0
            if item.is_dir():
                info.type = tarfile.DIRTYPE
                tar.addfile(info)
            else:
                info.size = item.stat().st_size
                with item.open('rb') as stream:
                    tar.addfile(info, stream)
    manifest['digest'] = sha256(archive)
    (dest / 'manifest.json').write_text(json.dumps(manifest, sort_keys=True) + '\n')


def verify(site, dest):
    _, expected = identity(site, os.environ.get('ARTIFACT_BUILD_ATTEMPT'))
    manifest = json.loads((dest / 'manifest.json').read_text())
    if set(manifest) != set(expected) | {'digest'} or any(manifest.get(k) != v for k, v in expected.items()):
        raise ValueError('artifact identity mismatch')
    digest = sha256(dest / 'site.tar.gz')
    if manifest['digest'] != digest:
        raise ValueError('artifact digest mismatch')
    return manifest


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('operation', choices=('create', 'verify'))
    parser.add_argument('site', choices=('docs', 'landing'))
    parser.add_argument('directory', type=Path)
    args = parser.parse_args()
    if args.operation == 'create':
        create(args.site, args.directory)
    else:
        print(json.dumps(verify(args.site, args.directory)))


if __name__ == '__main__':
    main()
