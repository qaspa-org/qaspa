/**
 * Vitest Configuration for E2E Tests
 *
 * Separate config for E2E tests that run against real devnet infrastructure.
 * Uses longer timeouts and sequential execution.
 */

import { defineConfig } from 'vitest/config';

export default defineConfig({
  test: {
    globals: true,
    environment: 'node',

    // Only include devnet E2E tests
    include: ['test/e2e/devnet/**/*.test.ts'],

    // Exclude regular E2E tests that use mocks
    exclude: [
      'test/e2e/*.test.ts',
      'test/unit/**',
      'node_modules/**',
    ],

    // Long timeouts for real network operations
    testTimeout: 300000, // 5 minutes
    hookTimeout: 60000, // 1 minute

    // Setup file
    setupFiles: ['./test/e2e/devnet/setup/global-setup.ts'],

    // Run tests sequentially (they share database)
    pool: 'forks',
    maxWorkers: 1,

    // Reporter configuration
    reporters: ['verbose'],

    // Fail on first error in CI
    bail: process.env.CI ? 1 : 0,

    // Coverage is not needed for E2E tests
    coverage: {
      enabled: false,
    },
  },
});
