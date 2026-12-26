"""doctor.py, the Services bundle's doctor (doctor plan D2): its judges, the qaspa.doctor.v1 contract, the invariant
with `pilot.sh status`, the catalog, redaction, root refusal and a read-only bounded run."""
import copy
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time
import unittest
from unittest.mock import patch

import doctor
import services_report
from test_services_report import report

HERE = Path(__file__).resolve().parent
CONTRACTS = HERE.parents[1] / "docs/product/contracts"
GIB = 1 << 30


def healthy():
    r = report()
    for p in r["processes"]:
        p["exe"] = {"indexer": "/h/bundle/services/bin/qaspa-indexer", "api": "/h/bundle/services/bin/api"}.get(p["name"])
        p["cwd"] = {"socket": "/h/bundle/services/socket", "explorer": "/h/explorer"}.get(p["name"])
    return {"report": r,
            "disk": {"status": "ok", "volumes": [{"path": "/h", "available_bytes": 50 * GIB, "total_bytes": 100 * GIB}]},
            "clock": {"status": "ok", "ntp_synchronized": "yes"},
            "miners": {"status": "ok", "miners": {"miner-1": {"process": {"state": "running"},
                                                              "stats": {"accepted_submissions": 4}}}}}


def at(facts, pointer):
    parent, key = pointer.rsplit("/", 1)
    node = facts
    for part in [p for p in parent.split("/") if p]:
        node = node[int(part)] if isinstance(node, list) else node[part]
    return node, int(key) if isinstance(node, list) else key


def with_(facts, pointer, value):
    facts = copy.deepcopy(facts)
    node, key = at(facts, pointer)
    node[key] = value
    return facts


def status_of(facts, check_id):
    return next(c for c in doctor.judge(facts) if c["id"] == check_id)


class Judges(unittest.TestCase):
    def test_a_healthy_installation_is_ok(self):
        checks = doctor.judge(healthy())
        statuses = {c["id"]: c["status"] for c in checks}
        self.assertEqual(statuses.pop("services.db_disk"), "not_applicable")
        self.assertEqual(set(statuses.values()), {"ok"}, statuses)
        self.assertEqual(doctor.verdict(checks), ("ok", 0))

    def test_every_check_reaches_its_statuses(self):
        h = healthy
        down = {"status": "unavailable", "cause": "deadline", "reason": "x"}
        stopped = copy.deepcopy(h()["report"]["processes"])
        stopped[1]["state"] = "stopped"
        unverified = copy.deepcopy(stopped)
        unverified[1]["state"] = "unverified"
        moved = copy.deepcopy(h()["report"]["processes"])
        moved[1]["exe"] = "/elsewhere/api"
        node_down = copy.deepcopy(h()["report"]["nodes"])
        node_down[2] = {"index": 3, "endpoint": "e", "status": "unavailable", "reason": "AioRpcError"}
        foreign = copy.deepcopy(h()["report"]["nodes"])
        foreign[0]["identity"]["match"] = False
        syncing = copy.deepcopy(h()["report"]["nodes"])
        syncing[1]["synced"] = False

        def ready_with(**checks):
            body = copy.deepcopy(h()["report"]["ready"])
            body["body"]["checks"] = {**body["body"]["checks"], **checks}
            body["body"]["status"] = "ready" if all(v == "ok" for v in body["body"]["checks"].values()) else "not_ready"
            return body

        cases = [
            ("services.processes", with_(h(), "/report/processes", stopped), "fail", "start_services"),
            ("services.processes", with_(h(), "/report/processes", unverified), "fail", "unverified_process"),
            ("services.processes", with_(h(), "/report", down), "unavailable", "check_report"),
            ("services.bundle", with_(h(), "/report/processes", moved), "fail", "verify_installed_bundle"),
            ("services.bundle", with_(h(), "/report/bundle/source_txt", "d" * 40), "fail", "verify_installed_bundle"),
            ("services.bundle", with_(h(), "/report/bundle", {"status": "unavailable", "reason": "x"}), "unavailable",
             "check_bundle"),
            ("services.bundle_resident", with_(h(), "/report/residents/processes", [{"pid": "7", "exe": "/h/bundle/x"}]),
             "warn", "move_out_of_bundle"),
            ("services.nodes", with_(h(), "/report/nodes", node_down), "fail", "pilot_node_down"),
            ("services.nodes", with_(h(), "/report/nodes", foreign), "fail", "wrong_chain"),
            ("services.nodes", with_(h(), "/report/nodes", syncing), "warn", "wait_for_sync"),
            ("services.ready", with_(h(), "/report/ready", ready_with(freshness="stale")), "fail", "ready_not_ready"),
            ("services.ready", with_(h(), "/report/ready", {"code": None, "error": "URLError", "body": None}), "unavailable",
             "api_unreachable"),
            ("services.chain", with_(h(), "/report/ready", ready_with(chain="wrong_chain")), "fail", "wrong_chain"),
            ("services.chain", with_(h(), "/report/ready", ready_with(chain="unconfigured")), "fail", "configure_chain"),
            ("services.chain", with_(h(), "/report/ready", ready_with(node_chain="unverified")), "unavailable",
             "check_chain_source"),
            ("services.lag", with_(h(), "/report/ready", ready_with(freshness="stale")), "fail", "indexer_behind"),
            ("services.lag", with_(h(), "/report/ready", ready_with(freshness="node_behind_index")), "fail",
             "check_node_behind_index"),
            ("services.lag", with_(h(), "/report/ready", ready_with(freshness="unknown")), "unavailable", "check_chain_source"),
            ("services.schema", with_(h(), "/report/ready", ready_with(schema="outdated")), "fail", "schema_mismatch"),
            ("services.schema", with_(h(), "/report/ready", ready_with(schema="newer_than_supported")), "fail",
             "schema_mismatch"),
            ("services.socket", with_(h(), "/report/socket/ready/code", 503), "fail", "socket_down"),
            ("services.explorer", with_(h(), "/report/explorer/code", 502), "fail", "explorer_down"),
            ("services.explorer", with_(h(), "/report/explorer", {"code": None, "error": "URLError"}), "unavailable",
             "explorer_down"),
            ("services.disk", with_(h(), "/disk/volumes/0/available_bytes", GIB // 2), "warn", "free_disk"),
            ("services.disk", with_(h(), "/disk/volumes/0/available_bytes", 4 * GIB), "warn", "free_disk"),  # < 5 %
            ("services.disk", with_(h(), "/disk", down), "unavailable", "check_disk"),
            ("services.miners", with_(h(), "/miners/miners/miner-1/process/state", "stopped"), "info", None),
            ("services.miners", with_(h(), "/miners", {"status": "not_applicable", "reason": "no launcher"}),
             "not_applicable", None),
            ("services.miners", with_(h(), "/miners", down), "unavailable", "check_launcher"),
            ("host.clock", with_(h(), "/clock/ntp_synchronized", "no"), "warn", "check_ntp"),
            ("host.clock", with_(h(), "/clock", {"status": "not_applicable", "container": "docker"}), "not_applicable", None),
            ("host.clock", with_(h(), "/clock", {"status": "unavailable", "cause": "error", "reason": "x"}), "unavailable",
             "check_clock_source"),
        ]
        for check_id, facts, status, action in cases:
            with self.subTest(check=check_id, status=status, action=action):
                c = status_of(facts, check_id)
                self.assertEqual((c["status"], c["action"]), (status, action), c)
                self.assertEqual(c["cause"] is not None, status == "unavailable", c)

    def test_unknown_is_never_ok(self):
        """Plan §6: every dependency of every check, removed, null, unavailable or garbage, never leaves it ok, info or
        not_applicable, and the verdict is never ok."""
        mutations = [None, "null", {"status": "unavailable", "reason": "x"}, "garbage"]
        for index, (check_id, judge, deps) in enumerate(doctor.CHECKS):
            self.assertEqual(judge(healthy())["status"], "not_applicable" if judge is doctor.db_disk else "ok", check_id)
            self.assertEqual(judge(healthy())["id"], check_id)
            for dep in deps:
                for mutation in mutations:
                    facts = copy.deepcopy(healthy())
                    node, key = at(facts, dep)
                    if mutation is None:
                        del node[key]  # noqa
                    else:
                        node[key] = None if mutation == "null" else mutation
                    c = doctor.judge(facts)[index]  # through judge(): a malformed fact is unavailable
                    with self.subTest(check=c["id"], dep=dep, mutation=mutation):
                        self.assertNotIn(c["status"], ("ok", "info", "not_applicable"), c)
                        self.assertNotEqual(doctor.verdict(doctor.judge(facts))[0], "ok")

    def test_not_applicable_only_from_its_fact(self):
        self.assertEqual(status_of(with_(healthy(), "/clock", {"status": "not_applicable", "container": ""}), "host.clock")
                         ["status"], "unavailable")
        self.assertEqual(status_of(with_(healthy(), "/miners", {"status": "not_applicable"}), "services.miners")["status"],
                         "unavailable")
        # db_disk is not_applicable by construction (doctor reads no services.env), whatever the other facts say
        self.assertEqual(doctor.db_disk({})["status"], "not_applicable")

    def test_never_better_than_pilot_status(self):
        """Plan 3.3 invariant: on a report `pilot.sh status` calls DEGRADED, the verdict is never ok."""
        h = healthy()["report"]
        degraded = []
        r = copy.deepcopy(h); r["processes"][0]["state"] = "stopped"; degraded.append(r)
        r = copy.deepcopy(h); r["nodes"][1] = {"index": 2, "endpoint": "e", "status": "unavailable", "reason": "x"}; degraded.append(r)
        r = copy.deepcopy(h); r["ready"]["body"]["status"] = "not_ready"; r["ready"]["body"]["checks"]["freshness"] = "stale"; degraded.append(r)
        r = copy.deepcopy(h); r["ready"] = {"code": None, "error": "URLError", "body": None}; degraded.append(r)
        r = copy.deepcopy(h); r["cursor"]["behind"] = "error AioRpcError"; degraded.append(r)
        r = copy.deepcopy(h); r["socket"]["handshake"]["ok"] = False; degraded.append(r)
        r = copy.deepcopy(h); r["socket"]["ready"]["code"] = 503; degraded.append(r)
        r = copy.deepcopy(h); r["explorer"]["code"] = None; degraded.append(r)
        for r in degraded:
            self.assertFalse(services_report.healthy(r))
            facts = {**healthy(), "report": r}
            self.assertNotEqual(doctor.verdict(doctor.judge(facts))[0], "ok", r)

    def test_verdicts_and_exit_codes(self):
        c = lambda s: {"status": s}  # noqa: E731
        self.assertEqual(doctor.verdict([c("ok"), c("info"), c("not_applicable")]), ("ok", 0))
        self.assertEqual(doctor.verdict([c("ok"), c("warn")]), ("warn", 10))
        self.assertEqual(doctor.verdict([c("warn"), c("unavailable")]), ("incomplete", 12))
        self.assertEqual(doctor.verdict([c("unavailable"), c("fail")]), ("fail", 11))


def validate(schema, value, at=""):
    """The subset of JSON Schema doctor.v1 uses (as the helper's test)."""
    errors = []
    if "const" in schema and value != schema["const"]:
        errors.append(f"{at}: const")
    if "enum" in schema and value not in schema["enum"]:
        errors.append(f"{at}: {value!r} not in enum")
    kinds = schema.get("type")
    if kinds:
        kinds = kinds if isinstance(kinds, list) else [kinds]
        py = {"object": dict, "array": list, "string": str, "integer": int, "null": type(None)}
        if not any(isinstance(value, py[k]) and not (k == "integer" and isinstance(value, bool)) for k in kinds):
            errors.append(f"{at}: not {kinds}")
            return errors
    if isinstance(value, dict):
        for key in schema.get("required", []):
            if key not in value:
                errors.append(f"{at}: missing {key}")
        props = schema.get("properties", {})
        if schema.get("additionalProperties") is False:
            errors += [f"{at}: extra {k}" for k in value if k not in props]
        for k, v in value.items():
            if k in props:
                errors += validate(props[k], v, f"{at}/{k}")
    if isinstance(value, list):
        if len(value) < schema.get("minItems", 0):
            errors.append(f"{at}: too few items")
        for i, v in enumerate(value):
            errors += validate(schema.get("items", {}), v, f"{at}/{i}")
    if isinstance(value, str) and len(value) < schema.get("minLength", 0):
        errors.append(f"{at}: too short")
    if isinstance(value, int) and "minimum" in schema and value < schema["minimum"]:
        errors.append(f"{at}: below minimum")
    if isinstance(value, str) and "pattern" in schema:
        import re
        if not re.search(schema["pattern"], value):
            errors.append(f"{at}: {value!r} does not match")
    return errors


class Contract(unittest.TestCase):
    def test_wrong_chain_reason_is_escaped_only_in_text(self):
        chain_id = "ab\r\ncd\x1bef\x9b\u2028"
        facts = with_(healthy(), "/report/nodes/0/identity", {"chain_id": chain_id, "match": False})
        doc, code = doctor.result(facts, "pilot", time.monotonic())
        self.assertEqual((doc["verdict"], code), ("fail", 11))
        row = next(c for c in json.loads(json.dumps(doc))["checks"] if c["id"] == "services.nodes")
        self.assertTrue(row["reason"].endswith(chain_id))
        rendered = doctor.text(doc).splitlines()
        self.assertEqual(next(line for line in rendered if line.startswith("services.nodes")),
                         r"services.nodes             fail            node 1 127.0.0.1:16610 serves chain ab\r\ncd\x1bef\x9b\u2028")
        self.assertEqual(rendered[-1], "doctor: fail (exit 11)")

    def test_output_matches_the_contract_for_every_verdict(self):
        schema = json.loads((CONTRACTS / "doctor.v1.schema.json").read_text())
        variants = [healthy(), with_(healthy(), "/disk/volumes/0/available_bytes", GIB // 2),
                    with_(healthy(), "/report/explorer/code", 502),
                    with_(healthy(), "/report", {"status": "unavailable", "cause": "deadline", "reason": "x"})]
        verdicts = set()
        for layout in ("pilot", "runbook"):
            for facts in variants:
                doc, code = doctor.result(facts, layout, time.monotonic())
                self.assertEqual(validate(schema, doc), [], doc)
                verdicts.add(doc["verdict"])
                self.assertEqual(code, doctor.EXITS[doc["verdict"]])
                for c in doc["checks"]:
                    quiet = c["status"] in ("ok", "info", "not_applicable")
                    self.assertEqual(c["next_action"] is None, quiet, c)
                    self.assertEqual(c["doc"] is None, quiet, c)
                self.assertTrue(doctor.text(doc).endswith(f"doctor: {doc['verdict']} (exit {code})"))
        self.assertEqual(verdicts, {"ok", "warn", "fail", "incomplete"})

    def test_the_catalog_is_complete_and_its_sections_exist(self):
        docs = {"pilot": (HERE / "PILOT.md").read_text(), "runbook": (HERE / "RUNBOOK.md").read_text()}
        keys = set(doctor.CATALOG["actions"])
        for key, entry in doctor.CATALOG["actions"].items():
            for layout, text in docs.items():
                words, doc = doctor.action_text(key, layout)
                self.assertTrue(words, key)
                number = doc.rsplit("§", 1)[1]
                self.assertTrue(any(line.startswith(f"## {number}. ") for line in text.splitlines()), f"{key}: {doc}")
        # every action the judges name, over the healthy facts and each dependency mutated, is in the catalog
        named = set()
        for _, _, deps in doctor.CHECKS:
            for dep in deps:
                for value in (None, {"status": "unavailable", "reason": "x"}, "garbage"):
                    named |= {c["action"] for c in doctor.judge(with_(healthy(), dep, value)) if c["action"]}
        self.assertTrue(named)
        self.assertEqual(named - keys, set())

    def test_host_clock_texts_are_the_shared_ones(self):
        shared = json.loads((CONTRACTS / "doctor.v1/host_clock.json").read_text())["next_action"]
        for key, text in shared.items():
            self.assertEqual(doctor.CATALOG["actions"][key]["text"], text)

    def test_secrets_never_reach_the_output(self):
        secret = "postgresql://qaspa_user_marker:pw_marker@db/qaspa?sslpassword=k_marker"
        facts = with_(healthy(), "/report/nodes/0", {"index": 1, "endpoint": "e", "status": "unavailable", "reason": secret})
        doc, _ = doctor.result(facts, "pilot", time.monotonic())
        for out in (json.dumps(doc), doctor.text(doc)):
            for marker in ("qaspa_user_marker", "pw_marker", "k_marker"):
                self.assertNotIn(marker, out)
        json.loads(json.dumps(doc))


class Process(unittest.TestCase):
    def test_render_deadline_returns_an_incomplete_document(self):
        make_result = doctor.result

        def slow_result(facts, *args):
            if facts["report"].get("schema") == services_report.SCHEMA:
                time.sleep(2)
                self.fail("result construction should have been interrupted")
            return make_result(facts, *args)

        started = time.monotonic()
        with patch.object(doctor, "result", side_effect=slow_result):
            output, code = doctor.render(healthy(), "pilot", started, started + 0.2, True)
        doc = json.loads(output)
        self.assertEqual((code, doc["schema"], doc["verdict"]), (12, doctor.SCHEMA, "incomplete"))
        self.assertNotEqual(doc["observation"].get("schema"), services_report.SCHEMA)
        self.assertEqual({c["cause"] for c in doc["checks"] if c["status"] == "unavailable"}, {"deadline"})

    def run_doctor(self, home, *args, timeout=60):
        return subprocess.run([sys.executable, "-I", "-B", str(HERE / "doctor.py"), "--home", str(home), "--layout", "pilot",
                               *args, "--", "127.0.0.1:1"], capture_output=True, text=True, timeout=timeout,
                              env={**os.environ, "PATH": os.environ["PATH"]})

    def test_root_is_refused_and_a_run_is_bounded_and_read_only(self):
        home = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, home, True)
        if os.geteuid() == 0:
            r = self.run_doctor(home)
            self.assertEqual(r.returncode, 2)
            self.assertIn("refused as root", r.stderr)
            self.assertEqual(r.stdout, "")
            return
        before = sorted(p.relative_to(home).as_posix() for p in home.rglob("*"))
        started = time.monotonic()
        r = self.run_doctor(home, "--json")
        self.assertLess(time.monotonic() - started, doctor.DEADLINE_S + 5)
        doc = json.loads(r.stdout)
        self.assertEqual(r.returncode, doctor.EXITS[doc["verdict"]])
        self.assertNotEqual(doc["verdict"], "ok")
        self.assertEqual(sorted(p.relative_to(home).as_posix() for p in home.rglob("*")), before, "doctor created files")

    def test_a_timeout_kills_the_whole_group(self):
        marker = Path(tempfile.mkdtemp()) / "grandchild"
        self.addCleanup(shutil.rmtree, marker.parent, True)
        with self.assertRaises(subprocess.TimeoutExpired):
            doctor.run_bounded(["sh", "-c", f"sleep 30 & echo $! > {marker}; wait"], 0.5)
        pid = int(marker.read_text())
        for _ in range(50):
            try:
                os.kill(pid, 0)
            except ProcessLookupError:
                return
            time.sleep(0.02)
        self.fail(f"the grandchild {pid} survived the timeout")


if __name__ == "__main__":
    unittest.main()
