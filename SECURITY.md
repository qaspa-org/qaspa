# Security Policy

## Supported Versions

Please report vulnerabilities affecting the current `master` branch.
Older revisions, unmerged pull requests and generated artifacts may not receive
security updates.

## Reporting a Vulnerability

Please report suspected security vulnerabilities privately through GitHub:

1. Open the repository's [Security advisories page](https://github.com/qaspa-org/qaspa/security/advisories).
2. Click **Report a vulnerability**.
3. Complete and submit the private vulnerability report.

Do not disclose or discuss a suspected vulnerability in public channels (including
GitHub issues, discussions, pull requests or social media) before it has been
investigated and a fix has been coordinated.

Please include as much of the following information as possible:

- A description of the vulnerability and its potential impact.
- The affected revision, component, network profile and configuration.
- Steps or a minimal example that reproduces the issue.
- Any suggested mitigation or fix.
- Whether the vulnerability has been disclosed elsewhere.

The maintainers will acknowledge the report as soon as practical, investigate it,
and coordinate remediation and disclosure with the reporter. Please keep the report
and related details private until the maintainers confirm that disclosure is safe.

Qaspa does not currently run a bug bounty or reward program.

## What to Report Privately

Report these privately even if you are not sure of the impact:

- Consensus or validation bugs, including any way to spend post-quantum (ML-DSA)
  protected funds without the required authorization, or to bypass the supported
  script/output version rules.
- Signing, key generation, key storage, backup or restore bugs that could expose
  keys or lose funds.
- Remote crashes, memory exhaustion or other denial of service reachable through
  the P2P network or the Stratum bridge, and node crashes triggered through RPC.
  (Resource use caused solely by expensive RPC requests is a regular issue; see below.)
- Bugs in network identity or address handling that could make funds move on the
  wrong network.

## Regular Issues, Not Security Advisories

Please use the [public issue tracker](https://github.com/qaspa-org/qaspa/issues)
for the following issues when they have no additional security impact:

- Wallet panics.
- RPC or wallet client requests that cause high memory or CPU consumption on the
  server, including slowdown or stalling caused solely by that resource use.
- Issues related to `rothschild`.
- Issues related to `simpa`.

These are regular project issues, not security advisories on their own.
If the same defect also enables a separate security impact, report that impact
privately through the security advisory process above. Use the public issue tracker
for other ordinary bugs, feature requests, and usage questions.
