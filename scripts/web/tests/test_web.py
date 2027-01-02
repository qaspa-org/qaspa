import hashlib
import io
import json
import os
from pathlib import Path
import subprocess
import sys
import tarfile
import tempfile
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import affected
import artifact
import deploy


class ArtifactTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        (self.root / 'scripts/web').mkdir(parents=True)
        (self.root / 'scripts/web/sites.json').write_text(json.dumps({'docs': {'output': 'out'}}))
        (self.root / 'out').mkdir()
        (self.root / 'out/index.html').write_text('hello')
        self.environment = mock.patch.dict(os.environ, {'GITHUB_SHA': 'a' * 40, 'GITHUB_RUN_ID': '123', 'GITHUB_RUN_ATTEMPT': '2'})
        self.environment.start()
        self.addCleanup(self.environment.stop)
        self.patch = mock.patch.object(artifact, 'ROOT', self.root)
        self.patch.start()
        self.addCleanup(self.patch.stop)
        self.output = self.root / 'artifact'
        self.head = mock.patch.object(artifact.subprocess, 'check_output', return_value='a' * 40 + '\n')
        self.head.start()
        self.addCleanup(self.head.stop)

    def test_identity_integrity_and_expected_payload(self):
        artifact.create('docs', self.output)
        self.assertEqual(artifact.verify('docs', self.output)['site'], 'docs')
        with tarfile.open(self.output / 'site.tar.gz', 'r:gz') as tar:
            self.assertEqual(tar.extractfile('site/index.html').read(), b'hello')
            self.assertEqual(tar.extractfile('site/deployment-sha.txt').read(), b'a' * 40 + b'\n')
        with mock.patch.dict(os.environ, {'GITHUB_RUN_ATTEMPT': '3'}):
            with self.assertRaisesRegex(ValueError, 'identity'):
                artifact.verify('docs', self.output)
            with mock.patch.dict(os.environ, {'ARTIFACT_BUILD_ATTEMPT': '2'}):
                self.assertEqual(artifact.verify('docs', self.output)['attempt'], '2')
        with (self.output / 'site.tar.gz').open('ab') as out:
            out.write(b'bad')
        with self.assertRaisesRegex(ValueError, 'digest'):
            artifact.verify('docs', self.output)

    def test_reject_checkout_mismatch(self):
        self.head.stop()
        with mock.patch.object(artifact.subprocess, 'check_output', return_value='b' * 40 + '\n'), self.assertRaisesRegex(ValueError, 'checkout'):
            artifact.create('docs', self.output)

    def test_reject_symlink_and_marker_collision(self):
        (self.root / 'out/link').symlink_to('/etc/passwd')
        with self.assertRaisesRegex(ValueError, 'symlink'):
            artifact.create('docs', self.output)
        (self.root / 'out/link').unlink()
        (self.root / 'out/deployment-sha.txt').write_text('forged')
        with self.assertRaisesRegex(ValueError, 'marker'):
            artifact.create('docs', self.output)


class AffectedTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        subprocess.run(['git', 'init', '-q', str(self.root)], check=True)
        subprocess.run(['git', 'config', 'user.name', 'iliya'], cwd=self.root, check=True)
        subprocess.run(['git', 'config', 'user.email', 'iliyazelenkog@gmail.com'], cwd=self.root, check=True)
        self.patch = mock.patch.object(affected, 'ROOT', self.root)
        self.patch.start()
        self.addCleanup(self.patch.stop)
        self.base = self.commit('start', 'baseline')

    def commit(self, path, text):
        file = self.root / path
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_text(text)
        subprocess.run(['git', 'add', '-A'], cwd=self.root, check=True)
        subprocess.run(['git', 'commit', '-qm', 'test: ' + text], cwd=self.root, check=True)
        return subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=self.root, text=True).strip()

    def test_independent_sites_shared_and_unknown(self):
        docs = self.commit('ladning/product-docs/index.md', 'docs')
        self.assertTrue(affected.affected('docs', docs, self.base))
        self.assertFalse(affected.affected('landing', docs, self.base))
        landing = self.commit('ladning/src/example.ts', 'landing')
        self.assertTrue(affected.affected('landing', landing, docs))
        self.assertFalse(affected.affected('docs', landing, docs))
        shared = self.commit('ladning/src/features/site-analytics/a.ts', 'shared')
        self.assertTrue(affected.affected('landing', shared, landing))
        self.assertTrue(affected.affected('docs', shared, landing))
        unknown = self.commit('unclassified', 'unknown')
        self.assertTrue(affected.affected('landing', unknown, shared))
        self.assertTrue(affected.affected('docs', unknown, shared))
        self.assertTrue(affected.affected('docs', unknown, 'f' * 40))
        self.assertTrue(affected.affected('docs', unknown, 'invalid'))

    def test_publication_selection_tracks_each_sites_published_sha(self):
        digest = 'd' * 64
        active = {'docs': self.base, 'landing': self.base}
        published = []
        artifact_temp = tempfile.TemporaryDirectory(prefix='qaspa-artifact-fixture-')
        self.addCleanup(artifact_temp.cleanup)
        directory = Path(artifact_temp.name)
        (directory / 'site.tar.gz').write_bytes(b'fixture archive')

        def status(_ssh, site):
            return {'site': site, 'current': active[site] + '-' + digest, 'digest': digest, 'verified': True}

        def send(ssh, operation, data=None):
            site = ssh[0]
            command, sha, actual_digest, previous = operation.split()
            self.assertEqual(command, 'publish')
            self.assertEqual(previous, active[site] + '-' + digest)
            self.assertEqual(data.read(), b'fixture archive')
            active[site] = sha
            published.append(site)
            receipt = {'site': site, 'sha': sha, 'digest': actual_digest,
                       'release': sha + '-' + actual_digest, 'previous': previous}
            return subprocess.CompletedProcess([], 0, json.dumps(receipt), '')

        def run(candidate):
            published.clear()
            with mock.patch.object(deploy.artifact, 'verify', return_value={'sha': candidate, 'digest': digest}), \
                 mock.patch.object(deploy, 'latest_master', return_value=candidate), \
                 mock.patch.object(deploy, 'ssh_options', side_effect=lambda site, _temp: [site]), \
                 mock.patch.object(deploy, 'status', side_effect=status), \
                 mock.patch.object(deploy.affected, 'read_baseline', side_effect=lambda site: active[site]), \
                 mock.patch.object(deploy, 'run_ssh', side_effect=send):
                deploy.publish('docs', directory)
                deploy.publish('landing', directory)
            return list(published)

        docs = self.commit('ladning/product-docs/index.md', 'docs-only')
        self.assertEqual(run(docs), ['docs'])
        landing = self.commit('ladning/src/example.ts', 'landing-only')
        self.assertEqual(run(landing), ['landing'])
        shared = self.commit('ladning/src/features/site-analytics/a.ts', 'shared')
        self.assertEqual(run(shared), ['docs', 'landing'])
        self.assertEqual(active, {'docs': shared, 'landing': shared})

    def test_baseline_request_uses_an_explicit_user_agent(self):
        response = mock.MagicMock()
        response.__enter__.return_value.read.return_value = b'a' * 40 + b'\n'
        with mock.patch.object(affected.urllib.request, 'urlopen', return_value=response) as opened:
            self.assertEqual(affected.read_baseline('docs'), 'a' * 40)
            request = opened.call_args.args[0]
            self.assertEqual(request.get_header('User-agent'), 'qaspa-static-publisher/1')

    def test_renaming_out_of_docs_affects_both(self):
        first = self.commit('ladning/product-docs/a', 'a')
        (self.root / 'ladning/src').mkdir(parents=True)
        subprocess.run(['git', 'mv', 'ladning/product-docs/a', 'ladning/src/a'], cwd=self.root, check=True)
        subprocess.run(['git', 'commit', '-qm', 'test: rename'], cwd=self.root, check=True)
        head = subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=self.root, text=True).strip()
        self.assertTrue(affected.affected('docs', head, first))
        self.assertTrue(affected.affected('landing', head, first))


class DeployTests(unittest.TestCase):
    def test_reject_invalid_rollback_id_without_ssh(self):
        with self.assertRaises(ValueError):
            deploy.rollback('docs', '../../landing', 'a' * 40)

    def test_host_pin_rejects_additional_host_key(self):
        with tempfile.TemporaryDirectory() as name:
            root = Path(name)
            for label in ('first', 'second'):
                subprocess.run(['ssh-keygen', '-q', '-t', 'ed25519', '-N', '', '-f', str(root / label)], check=True)
            first = (root / 'first.pub').read_text().strip()
            second = (root / 'second.pub').read_text().strip()
            fingerprint = subprocess.check_output(['ssh-keygen', '-lf', str(root / 'first.pub')], text=True).split()[1]
            values = {'DEPLOY_SSH_KEY': (root / 'first').read_text(), 'DEPLOY_KNOWN_HOSTS': '37.27.125.57 ' + first, 'DEPLOY_HOST_FINGERPRINT': fingerprint}
            (root / 'one').mkdir()
            (root / 'two').mkdir()
            with mock.patch.dict(os.environ, values):
                self.assertIn('StrictHostKeyChecking=yes', deploy.ssh_options('docs', root / 'one'))
                os.environ['DEPLOY_KNOWN_HOSTS'] += '\n37.27.125.57 ' + second
                with self.assertRaisesRegex(RuntimeError, 'fingerprint'):
                    deploy.ssh_options('docs', root / 'two')

    def test_stale_public_marker_cannot_hide_a_server_rollback(self):
        sha, digest, other = 'a' * 40, 'b' * 64, 'c' * 40 + '-' + 'd' * 64
        receipt = {'site': 'docs', 'sha': sha, 'digest': digest, 'release': sha + '-' + digest, 'previous': other}
        completed = subprocess.CompletedProcess([], 0, json.dumps(receipt), '')
        with tempfile.TemporaryDirectory() as name:
            directory = Path(name)
            (directory / 'site.tar.gz').write_bytes(b'artifact')
            with mock.patch.object(deploy.artifact, 'verify', return_value={'sha': sha, 'digest': digest}), \
                 mock.patch.object(deploy, 'ssh_options', return_value=['ssh']), \
                 mock.patch.object(deploy, 'latest_master', return_value=sha), \
                 mock.patch.object(deploy, 'status', return_value={'current': other}), \
                 mock.patch.object(deploy.affected, 'read_baseline', return_value=sha), \
                 mock.patch.object(deploy.affected, 'is_ancestor', return_value=True), \
                 mock.patch.object(deploy.affected, 'affected') as classify, \
                 mock.patch.object(deploy, 'run_ssh', return_value=completed) as ssh:
                deploy.publish('docs', directory)
                classify.assert_not_called()
                self.assertEqual(ssh.call_count, 1)

    def test_newer_active_release_cannot_be_overwritten(self):
        sha, digest, newer = 'a' * 40, 'b' * 64, 'c' * 40 + '-' + 'd' * 64
        with mock.patch.object(deploy.artifact, 'verify', return_value={'sha': sha, 'digest': digest}), \
             mock.patch.object(deploy, 'ssh_options', return_value=['ssh']), \
             mock.patch.object(deploy, 'latest_master', return_value=sha), \
             mock.patch.object(deploy, 'status', return_value={'current': newer}), \
             mock.patch.object(deploy.affected, 'read_baseline', return_value=None), \
             mock.patch.object(deploy.affected, 'is_ancestor', return_value=False), \
             mock.patch.object(deploy, 'run_ssh') as ssh:
            with self.assertRaisesRegex(RuntimeError, 'not an ancestor'):
                deploy.publish('docs', Path('/unused'), force=True)
            ssh.assert_not_called()

    def test_stale_candidate_is_never_published(self):
        with mock.patch.object(deploy.artifact, 'verify', return_value={'sha': 'a' * 40, 'digest': 'b' * 64}), \
             mock.patch.object(deploy, 'ssh_options', return_value=['ssh']), \
             mock.patch.object(deploy, 'latest_master', return_value='c' * 40), \
             mock.patch.object(deploy, 'run_ssh') as ssh:
            deploy.publish('docs', Path('/unused'), force=True)
            ssh.assert_not_called()


if __name__ == '__main__':
    unittest.main()
