"""The shared harness cannot silently retarget the pilot handoff; unknown profiles start no processes."""

import os
import subprocess
import tempfile
import unittest
from pathlib import Path

E2E = Path(__file__).resolve().parents[1]


class ProfileSelectionTests(unittest.TestCase):
    def selection(self, profile=None):
        # An environment intended for run.sh must not relabel an existing H2/H3/H4 caller of lib.sh.
        command = 'set -euo pipefail; source "$1"; '
        if profile is not None:
            command += 'wallet_select_profile "$2"; '
        command += 'printf "%s|%s|%s|%s" "$WALLET_PROFILE" "$WALLET_CLI_NETWORK" "$WALLET_ADDRESS_PREFIX" "$WALLET_NODE_FLAG"'
        return subprocess.run(
            ['bash', '-c', command, 'test', str(E2E / 'lib.sh'), profile or ''],
            env=dict(os.environ, WALLET_E2E_PROFILE='pq-t32-devnet-1'),
            capture_output=True, text=True, check=False, timeout=10,
        )

    def test_existing_callers_keep_pilot_even_with_t32_environment(self):
        result = self.selection()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout, 'pq-devnet-1|devnet|qaspa-dev1|--pq-devnet')

    def test_explicit_t32_selection_binds_all_three_consumers(self):
        result = self.selection('pq-t32-devnet-1')
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout, 'pq-t32-devnet-1|devnet-32|qaspa-t32d1|--pq-t32-devnet')

    def test_explicit_public_selection_binds_all_three_consumers(self):
        result = self.selection('pq-testnet-1')
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout, 'pq-testnet-1|testnet-1|qaspa-test1|--pq-testnet')

    def test_unknown_profile_starts_neither_daemon_miner_nor_cli(self):
        with tempfile.TemporaryDirectory() as directory:
            directory = Path(directory)
            marker = directory / 'started'
            program = directory / 'must-not-run'
            program.write_text('#!/bin/sh\nprintf started > "$PROFILE_TEST_MARKER"\nexit 99\n')
            program.chmod(0o755)
            env = dict(os.environ, WALLET_E2E_PROFILE='pq-unknown', PROFILE_TEST_MARKER=str(marker))
            for variable in ('KASPAD_BIN', 'MINER_BIN', 'CLI_LINUX_BIN', 'OBSERVER_PYTHON'):
                env[variable] = str(program)
            result = subprocess.run(['bash', str(E2E / 'run.sh')], env=env, capture_output=True, text=True, timeout=10)
            self.assertEqual(result.returncode, 2, result.stderr)
            self.assertIn('unsupported wallet E2E profile', result.stderr)
            self.assertFalse(marker.exists())


if __name__ == '__main__':
    unittest.main()
