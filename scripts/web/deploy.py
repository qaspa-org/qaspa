#!/usr/bin/env python3
"""Deploy a verified same-run artifact using the site's restricted SSH key."""
import argparse
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile

import affected
import artifact

HOST = '37.27.125.57'
USERS = {'docs': 'qaspa-docs-deploy', 'landing': 'qaspa-landing-deploy'}
RELEASE = re.compile(r'(?:legacy-[0-9a-f]{9,40}|[0-9a-f]{40}-[0-9a-f]{64})\Z')


def latest_master():
    result = subprocess.run(['git', 'ls-remote', 'https://github.com/qaspa-org/qaspa.git', 'refs/heads/master'], check=True, capture_output=True, text=True, timeout=30)
    lines = result.stdout.splitlines()
    if len(lines) != 1:
        raise RuntimeError('cannot identify master')
    sha, ref = lines[0].split()
    if not artifact.SHA.fullmatch(sha) or ref != 'refs/heads/master':
        raise RuntimeError('invalid master response')
    return sha


def run_ssh(args, operation, data=None):
    return subprocess.run([*args, operation], stdin=data or subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, timeout=660)


def status(args, site):
    result = run_ssh(args, 'status')
    if result.returncode:
        raise RuntimeError('restricted SSH status failed: ' + result.stderr[-1000:])
    info = json.loads(result.stdout)
    if info.get('site') != site or not RELEASE.fullmatch(info.get('current', '')):
        raise RuntimeError('invalid server status')
    return info


def ssh_options(site, temp):
    key = os.environ.get('DEPLOY_SSH_KEY', '')
    known = os.environ.get('DEPLOY_KNOWN_HOSTS', '')
    fingerprint = os.environ.get('DEPLOY_HOST_FINGERPRINT', '')
    if not key or not known or not re.fullmatch(r'SHA256:[A-Za-z0-9+/]{43}', fingerprint):
        raise RuntimeError('deployment key or pinned host identity missing')
    keyfile, hosts = temp / 'key', temp / 'known_hosts'
    keyfile.write_text(key.rstrip() + '\n')
    keyfile.chmod(0o600)
    hosts.write_text(known.rstrip() + '\n')
    # Require an independently pinned fingerprint in addition to known_hosts.
    matched = subprocess.run(['ssh-keygen', '-F', HOST, '-f', str(hosts)], check=True, capture_output=True, text=True)
    pinned = temp / 'host-entries'
    pinned.write_text(matched.stdout)
    result = subprocess.run(['ssh-keygen', '-lf', str(pinned), '-E', 'sha256'], check=True, capture_output=True, text=True)
    lines = result.stdout.splitlines()
    if len(lines) != 1 or fingerprint not in lines[0].split() or '(ED25519)' not in lines[0]:
        raise RuntimeError('host fingerprint does not match known_hosts')
    return ['ssh', '-i', str(keyfile), '-o', 'BatchMode=yes', '-o', 'IdentitiesOnly=yes', '-o', 'StrictHostKeyChecking=yes', '-o', 'HostKeyAlgorithms=ssh-ed25519', '-o', f'UserKnownHostsFile={hosts}', '-o', 'GlobalKnownHostsFile=/dev/null', '-o', 'ConnectTimeout=10', '-o', 'ServerAliveInterval=15', '-o', 'ServerAliveCountMax=4', f'{USERS[site]}@{HOST}']


def publish(site, directory, force=False):
    manifest = artifact.verify(site, directory)
    sha, digest = manifest['sha'], manifest['digest']
    with tempfile.TemporaryDirectory(prefix='qaspa-deploy-') as path:
        ssh = ssh_options(site, Path(path))
        for attempt in range(3):
            if latest_master() != sha:
                print('Skipping obsolete run: candidate is no longer master')
                return
            before = status(ssh, site)
            public = affected.read_baseline(site)
            active_sha = before['current'].split('-', 1)[0]
            if artifact.SHA.fullmatch(active_sha) and not affected.is_ancestor(active_sha, sha):
                raise RuntimeError('active release is not an ancestor of the candidate')
            if not force and public is not None and public == active_sha and not affected.affected(site, sha, public):
                print('No changes since the published site revision')
                return
            if before['current'] == sha + '-' + digest and before.get('digest') == digest and before.get('verified') is True:
                print('Artifact is already active')
                return
            with (directory / 'site.tar.gz').open('rb') as stream:
                result = run_ssh(ssh, f'publish {sha} {digest} {before["current"]}', stream)
            if result.returncode == 0:
                response = json.loads(result.stdout)
                if response.get('site') != site or response.get('sha') != sha or response.get('digest') != digest or response.get('release') != sha + '-' + digest or response.get('previous') != before['current']:
                    raise RuntimeError('invalid publication receipt')
                print(json.dumps(response))
                return
            if 'current target changed' not in result.stderr:
                # An interrupted connection can have an unknown outcome. Do not replay it.
                raise RuntimeError('publish failed; inspect server status before retry: ' + result.stderr[-1000:])
            print('Current release changed; recomputing selection')
        raise RuntimeError('release changed repeatedly; retry after inspecting state')


def rollback(site, target, expected):
    if not RELEASE.fullmatch(target) or not artifact.SHA.fullmatch(target.split('-', 1)[0]):
        raise ValueError('rollback target must be a full release ID')
    if not RELEASE.fullmatch(expected):
        raise ValueError('expected current release ID is invalid')
    if latest_master() != os.environ['GITHUB_SHA']:
        raise RuntimeError('rollback workflow is not at current master')
    with tempfile.TemporaryDirectory(prefix='qaspa-deploy-') as path:
        ssh = ssh_options(site, Path(path))
        before = status(ssh, site)
        if before['current'] != expected:
            raise RuntimeError('current release differs from the requested expected release')
        result = run_ssh(ssh, f'rollback {target} {expected}')
        if result.returncode:
            raise RuntimeError('rollback failed; inspect server status before retry: ' + result.stderr[-1000:])
        receipt = json.loads(result.stdout)
        if receipt.get('site') != site or receipt.get('release') != target:
            raise RuntimeError('invalid rollback receipt')
        print(json.dumps(receipt))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('operation', choices=('publish', 'rollback'))
    parser.add_argument('site', choices=USERS)
    parser.add_argument('value', help='artifact directory or rollback SHA')
    parser.add_argument('--force', action='store_true')
    parser.add_argument('--expected-current', default='')
    args = parser.parse_args()
    if args.operation == 'publish':
        publish(args.site, Path(args.value), args.force)
    else:
        rollback(args.site, args.value, args.expected_current)


if __name__ == '__main__':
    main()
