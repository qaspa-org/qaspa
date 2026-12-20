# `qaspa.doctor.v1` fixtures

Shared by the two implementations of `doctor` (doctor plan §2.1): `qaspa-operator doctor` in `operator/helper` and
`pilot.sh doctor` in `services/release-bundle`. Owner and single writer: artemrootman. Others propose changes.

- `host_clock.json`: the texts of `host.clock`, the one check both run.
- `redaction.json`: input and expected output of the one redaction rule set (URL userinfo, `password`, `sslpassword`,
  `passfile`, with libpq quoted values, spaces around `=` and escaped quotes). JSON output is masked string by string,
  never as serialized text, so it stays valid JSON.
- `example-*.json`: results valid against `../doctor.v1.schema.json`; each implementation's tests also validate their
  own output.

Rules the schema cannot express, checked by the implementations' tests:
- `cause` is set only for `unavailable`;
- `next_action` and `doc` are set for `warn`, `fail` and `unavailable`, and null for `ok`, `info` and `not_applicable`;
- `verdict` is `fail` if any check fails, else `incomplete` if any is unavailable, else `warn` if any warns, else `ok`.
