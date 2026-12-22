"""Verify offline intake, isolated drafting, review and export in one mixed batch."""

import hashlib
import json
import os
import re
import runpy
import secrets
import shutil
import subprocess
import sys
import tempfile
import threading
import zipfile
from contextlib import closing
from http.client import HTTPConnection
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from copy import deepcopy
from io import BytesIO


ROOT = Path(__file__).resolve().parents[2]
FIXTURE = ROOT / "examples/prepared-external-mcp/contract.json"


def check():
    sys.path.insert(0, str(ROOT / "prepared"))
    try:
        expand = runpy.run_path(str(ROOT / "prepared/prepare.py"))["discovery_step_path"]
    finally:
        sys.path.pop(0)
    schema = json.loads(FIXTURE.read_bytes())["tool"]["outputSchema"]
    dotted = ["convert", "target.datetime"]
    assert expand(dotted, {"convert": schema}) == ["convert", "target", "datetime"]
    literal = deepcopy(schema)
    literal["properties"]["target.datetime"] = {"type": "string"}
    assert expand(dotted, {"convert": literal}) == dotted
    assert expand(dotted + ["missing"], {"convert": schema}) == dotted + ["missing"]
    assert expand(dotted, {"convert": None}) == dotted
    with tempfile.TemporaryDirectory() as temporary:
        root = Path(temporary)

        def write(name, value):
            (root / name).write_text(json.dumps(value, ensure_ascii=False), encoding="utf-8")

        # Keeping the selected script in the brief is distinct from executing a source bundle.
        fields_doc = "Use 24-hour HH:MM values. " + "A source example. " * 300
        with zipfile.ZipFile(root / "market.zip", "w") as archive:
            archive.writestr("skill/SKILL.md", "---\nname: time-fixture\ndescription: Convert time zones.\nlicense: LICENSE.txt\n---\n"
                             "See [the schedule](./references/clock.md#today), references/clock.md, "
                             "[an external link](https://example.com/../../references/private.md) and ../outer.md. Convert time.")
            archive.writestr("skill/scripts/time.sh", "printf '%s\\n' source-code-only\n")
            archive.writestr("skill/ignored.py", "raise RuntimeError('not requested')\n")
            archive.writestr("skill/references/clock.md", "Compare a UTC reading with Shanghai today. See [fields](fields%20rules.md).")
            archive.writestr("skill/references/fields rules.md", fields_doc)
            archive.writestr("skill/references/private.md", "Unreferenced local source")
            archive.writestr("skill/LICENSE.txt", "Source license retained in the archive")
            archive.writestr("outer.md", "Not part of the Skill")
        (root / "directory" / "references").mkdir(parents=True)
        (root / "directory" / "SKILL.md").write_text("# Time with references", encoding="utf-8")
        (root / "directory" / "references" / "paths.md").write_text("Use timezone identifiers.", encoding="utf-8")
        contract = json.loads(FIXTURE.read_bytes())
        (root / "contract.json").write_bytes(FIXTURE.read_bytes())
        write("tools.json", {"tools": [contract["tool"], {"name": "unselected", "inputSchema": {"type": "object"}}]})
        recipe = json.loads((ROOT / "prepared/recipes/utc-to-shanghai-1.0.0.json").read_bytes())
        replay = json.loads((ROOT / "prepared/replays/utc-to-shanghai-1.0.0.json").read_bytes())
        write("cases.json", replay)
        wrong = deepcopy(replay[0])
        wrong["result"]["target"]["is_dst"] = int(wrong["result"]["target"]["is_dst"])
        write("wrong.json", [wrong])
        candidate = {"package": recipe, "uncovered": ["Historical shifts"]}
        write("candidate.json", candidate)
        write("wrong-candidate.json", {**candidate, "package": {**recipe, "id": "wrong"}})
        write("unreviewed.json", {**candidate, "package": {**recipe, "id": "unreviewed"}})
        common = {"version": "1.0.0", "task": "Convert today", "contracts": ["contract.json"]}
        metadata = {"title": "今日 UTC 到上海时间", "description": "输入 UTC 时间并返回对应的上海时间。"}
        jobs = [
            {**common, "id": "wrong", "candidate": "wrong-candidate.json", "cases": "wrong.json"},
            {**common, "id": "utc-to-shanghai", "source": "market archive", "skill": "market.zip",
             "include": ["scripts/time.sh"], "candidate": "candidate.json", "cases": "cases.json",
             "description": metadata["description"]},
            {**common, **metadata, "id": "from-directory", "source": "Agent Skills checkout", "skill": "directory",
             "include": ["references/paths.md"], "tools": "tools.json", "select": ["convert_time"], "cases": "cases.json"},
            {**common, "id": "outside", "skill": "market.zip", "include": ["../ignored.py"]},
            {**common, "id": "unsupported", "skill": "directory"},
            {**common, "id": "unreviewed", "candidate": "unreviewed.json"},
        ]
        write("manifest.json", {"format": 1, "jobs": jobs})

        class Model(BaseHTTPRequestHandler):
            ids = []

            def do_POST(self):
                assert self.path == "/v1/chat/completions" and self.headers.get("Authorization") is None
                request = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
                material = json.loads(request["messages"][1]["content"])
                assert all(field not in material for field in ("verified_samples", "cases", "reference"))
                job = material["target_package"]["id"]
                self.ids.append(job)
                if job == "from-directory":
                    assert all(material["target_package"][key] == value for key, value in metadata.items())
                    assert material["source_tools"] == [{"name": "convert_time", "available_capability": "mcp.time.convert"}]
                    assert material["source_skill"]["files"][0]["text"] == "Use timezone identifiers."
                    result = {**candidate, "package": {**recipe, "id": job}}
                elif job == recipe["id"]:
                    result = candidate
                else:
                    assert job == "unsupported"
                    result = {"package": None, "uncovered": ["A required write is outside the available capabilities"]}
                body = json.dumps({"choices": [{"message": {"content": json.dumps(result)}}], "usage": {"total_tokens": 7}})
                self.send_response(200)
                self.end_headers()
                self.wfile.write(body.encode())

            def log_message(self, *_):
                pass

        prepare = [sys.executable, "-X", "utf8", str(ROOT / "prepared/prepare.py"), "batch", "manifest.json"]
        with ThreadingHTTPServer(("127.0.0.1", 0), Model) as server:
            threading.Thread(target=server.serve_forever, daemon=True).start()
            try:
                output = subprocess.run([*prepare, "--output", "converted", "--draft-model", "fixture",
                                         "--draft-port", str(server.server_port)], cwd=root, capture_output=True, timeout=10)
            finally:
                server.shutdown()
        assert output.returncode == 1, output.stderr
        assert Model.ids == ["from-directory", "unsupported"]
        converted = root / "converted"
        report = json.loads(output.stdout)
        assert report == json.loads((converted / "report.json").read_bytes())
        wrong_report, archive, directory, escaped, skipped, unreviewed = report["jobs"]
        assert [job["status"] for job in report["jobs"]] == [
            "rejected", "ready", "ready", "rejected", "uncovered", "needs_replay",
        ]
        assert "已核验样本不同" in wrong_report["error"]
        assert "相对路径" in escaped["error"]
        assert list(archive["source_sha256"]) == ["SKILL.md", "scripts/time.sh"]
        assert archive["uncovered"] == ["Historical shifts"] and skipped["uncovered"]
        for job in (archive, directory):
            skill = converted / job["skill"]
            assert job["execution"] == "portable-mcp" and job["replay"]["passed"] == len(replay)
            assert hashlib.sha256((skill / "package.json").read_bytes()).hexdigest() == job["sha256"]
            assert '--bindings "BINDINGS_FILE"' in (skill / "SKILL.md").read_text(encoding="utf-8")
        assert json.loads((converted / archive["skill"] / "package.json").read_bytes()) == {
            **recipe, "description": metadata["description"],
        }
        assert json.loads((converted / directory["skill"] / "package.json").read_bytes()) == {
            **recipe, **metadata, "id": directory["id"],
        }
        for job in (wrong_report, escaped, skipped, unreviewed):
            assert not list((converted / f"job-{job['id']}").rglob("SKILL.md"))

        draft_token = "fixture-model-token"
        draft_path = "/gateway/team/v1/chat/completions?api-version=1"

        class RepairModel(BaseHTTPRequestHandler):
            feedback = {}
            visits = []

            def do_POST(self):
                self.visits.append(self.path)
                if self.path == "/redirect":
                    self.send_response(307)
                    self.send_header("Location", draft_path)
                    self.end_headers()
                    return
                assert self.path == draft_path and self.headers["Authorization"] == "Bearer " + draft_token
                request = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
                material = json.loads(request["messages"][1]["content"])
                assert not {"verified_samples", "cases", "reference"} & material.keys()
                assert "keep-acceptance-private" not in request["messages"][1]["content"]
                job = material["target_package"]["id"]
                notes = self.feedback.setdefault(job, [])
                notes.append(material.get("validation_error"))
                if job == "repair" and len(notes) == 3:
                    assert "source_skill" not in material
                    previous = material["rejected_candidate"]["package"]["steps"][0]
                    assert previous["schema_sha256"] == "0" * 64
                elif job == "repair":
                    assert "source_skill" in material and "rejected_candidate" not in material
                package = {**deepcopy(recipe), "id": job}
                step, = package["steps"]
                del step["schema_sha256"]
                if job == "repair" and len(notes) == 1:
                    choice = {"finish_reason": "length", "message": {"content": '{"package":'}}
                else:
                    if job == "exhausted" or job == "repair" and len(notes) == 2:
                        step["schema_sha256"] = "0" * 64
                    if job == "holdout":
                        package["result"] = {"wrong": True}
                    if job == "behavior" and len(notes) == 1:
                        assert "development_case" not in material
                        package["result"] = {"wrong": True}
                    if job == "behavior" and len(notes) == 2:
                        trace = json.loads(material["development_case"])
                        assert trace["name"] == "development-only" and trace["inputs"] == replay[1]["inputs"]
                        assert trace["result"] == replay[1]["result"] and "returns" not in trace["calls"][0]
                    draft = {"package": package, "uncovered": []}
                    choice = {"finish_reason": "stop", "message": {"content": json.dumps(draft)}}
                self.send_response(200)
                self.end_headers()
                self.wfile.write(json.dumps({"choices": [choice], "usage": {"total_tokens": 7}}).encode())

            log_message = Model.log_message

        write("development.json", [{**replay[1], "name": "development-only"}])
        write("private.json", [{**replay[0], "name": "keep-acceptance-private"}])
        write("private-wrong.json", [{**wrong, "name": "keep-acceptance-private"}])
        write("overlapping.json", [{**replay[1], "name": "keep-acceptance-private"}])
        overlap_call, = replay[1]["calls"]
        write("overlap-plan.json", {"format": 1, "cases": [{
            "name": "keep-acceptance-private", "inputs": replay[1]["inputs"],
            "calls": [{"id": "recorded", "tool": overlap_call["tool"], "arguments": overlap_call["arguments"]}],
            "result_from": {"$step": ["recorded"]},
        }]})
        write("retry.json", {"format": 1, "jobs": [
            {**common, "id": name, "skill": "market.zip", "cases": "cases.json"} for name in ("repair", "exhausted", "holdout")
        ] + [
            {**common, "id": name, "skill": "market.zip", "draft_cases": "development.json", **case_source}
            for name, case_source in (
                ("behavior", {"cases": "private.json"}), ("overlap", {"cases": "overlapping.json"}),
                ("reference-overlap", {"reference": {"plan": "overlap-plan.json", "bindings": "unused.json"}}),
                ("private-fail", {"cases": "private-wrong.json"}), ("dev-only", {}),
            )
        ]})
        with ThreadingHTTPServer(("127.0.0.1", 0), RepairModel) as server:
            threading.Thread(target=server.serve_forever, daemon=True).start()
            url = f"http://127.0.0.1:{server.server_port}"
            token_option = ["--draft-token-env", "MOCON_TEST_DRAFT_TOKEN"]
            env = {**os.environ, token_option[1]: draft_token}
            try:
                retried = subprocess.run([*prepare[:-1], "retry.json", "--output", "retried", "--draft-model", "fixture",
                                          "--draft-url", url + draft_path, *token_option, "--draft-retries", "2"],
                                         cwd=root, env=env, capture_output=True, timeout=10)
                redirected = subprocess.run([*prepare[:-2], "brief", "--task", "Convert time", "--draft-model", "fixture",
                                             "--draft-url", url + "/redirect", *token_option],
                                            cwd=root, env=env, capture_output=True, timeout=10)
                assert redirected.returncode == 1 and b"HTTP 307" in redirected.stderr
                assert RepairModel.visits.count("/redirect") == 1 and RepairModel.visits[-1] == "/redirect"
            finally:
                server.shutdown()
        assert retried.returncode == 1, retried.stderr
        assert draft_token.encode() not in retried.stdout + retried.stderr
        for bad_url, error in [("http://example.com/v1/chat/completions", "HTTPS"),
                               (url + draft_path, "凭据环境变量缺失")]:
            denied = subprocess.run([*prepare[:-2], "brief", "--task", "Convert time", "--draft-model", "fixture",
                                     "--draft-url", bad_url, *token_option],
                                    cwd=root, env={**env, token_option[1]: ""}, capture_output=True, timeout=10)
            assert denied.returncode == 1 and error in denied.stderr.decode("utf-8")
        fixed, exhausted, holdout, behavior, overlap, reference_overlap, private_fail, dev_only = json.loads(retried.stdout)["jobs"]
        assert [job["status"] for job in (fixed, exhausted, holdout)] == ["ready", "rejected", "rejected"]
        notes = RepairModel.feedback["repair"]
        assert notes[0] is None and "长度上限" in notes[1] and "固定契约" in notes[2]
        assert len(RepairModel.feedback["exhausted"]) == 2 and RepairModel.feedback["holdout"] == [None]
        assert "已核验样本不同" in holdout["error"] and not (root / "retried/job-holdout/verification.json").exists()
        assert sum(attempt["usage"]["total_tokens"] for attempt in fixed["draft_attempts"]) == 21
        assert fixed["replay"]["passed"] == len(replay)
        accepted = json.loads((root / "retried" / fixed["skill"] / "package.json").read_bytes())
        assert accepted["steps"][0]["schema_sha256"] == contract["schema_sha256"]
        assert not list((root / "retried/job-exhausted").rglob("SKILL.md"))
        assert behavior["status"] == "ready" and behavior["draft_replay"]["passed"] == behavior["replay"]["passed"] == 1
        assert len(RepairModel.feedback["behavior"]) == 2 and "开发用例" in RepairModel.feedback["behavior"][1]
        proof = json.loads((root / "retried/job-behavior/verification.json").read_bytes())
        assert [case["name"] for case in proof["cases"]] == ["keep-acceptance-private"]
        for job in (overlap, reference_overlap):
            assert job["status"] == "rejected" and "不同的输入" in job["error"]
            assert job["id"] not in RepairModel.feedback
        assert RepairModel.feedback["private-fail"] == [None]
        assert private_fail["status"] == "rejected" and private_fail["draft_replay"]["passed"] == 1
        assert dev_only["status"] == "needs_replay" and dev_only["draft_replay"]["passed"] == 1
        for job in (overlap, reference_overlap, private_fail, dev_only):
            assert not (root / "retried" / f"job-{job['id']}" / "verification.json").exists()

        catalog_command = [*prepare[:-2], "catalog", "converted"]
        data = json.loads(subprocess.check_output([*catalog_command, "converted", "--title", "Private <catalog>",
                                                   "--output", "release"], cwd=root, timeout=10))
        assert data["packages"] == 2
        release = root / "release"
        catalog = json.loads((release / "index.json").read_bytes())
        assert {row["id"] for row in catalog["packages"]} == {archive["id"], directory["id"]}
        directory_entry = next(row for row in catalog["packages"] if row["id"] == directory["id"])
        assert all(directory_entry[key] == value for key, value in metadata.items())
        skill_text = (converted / directory["skill"] / "SKILL.md").read_text(encoding="utf-8")
        assert f"# {metadata['title']}\n" in skill_text and metadata["description"] in skill_text
        page = (release / "index.html").read_text(encoding="utf-8")
        assert "Private &lt;catalog&gt;" in page
        assert f'data-catalog-sha256="{hashlib.sha256((release / "index.json").read_bytes()).hexdigest()}"' in page
        assert all(f'data-package="{entry["id"]}"' in page for entry in catalog["packages"])
        artifacts = [catalog["runner"], catalog["author"], *catalog["packages"]]
        assert {path.relative_to(release).as_posix() for path in release.rglob("*") if path.is_file()} == {
            "index.html", "index.json", "picker.css", "picker.js", *(artifact["path"] for artifact in artifacts),
        }
        for artifact in artifacts:
            assert hashlib.sha256((release / artifact["path"]).read_bytes()).hexdigest() == artifact["sha256"]
        for entry in catalog["packages"]:
            original = next(row for row in (archive, directory) if row["id"] == entry["id"])
            assert (release / entry["path"]).read_bytes() == (converted / original["skill"] / "package.json").read_bytes()
        entry = catalog["packages"][0]
        fetch = [sys.executable, "-X", "utf8", str(release / "run.py"), "fetch", entry["id"],
                 "--catalog", str(release), "--version", entry["version"]]
        index_path = release / "index.json"
        stored_index = index_path.read_bytes()
        index_pin = hashlib.sha256(stored_index).hexdigest()
        pinned = [*fetch, "--catalog-sha256", index_pin, "--sha256", entry["sha256"], "--output", "downloaded"]
        for _ in range(2):
            result = json.loads(subprocess.check_output(pinned, cwd=root, timeout=10))
            assert result["id"] == entry["id"] and result["sha256"] == entry["sha256"]
            assert (root / result["file"]).read_bytes() == (release / entry["path"]).read_bytes()
        checks = [([*fetch, "--catalog-sha256", "0" * 64], "目录 SHA-256"),
                  ([*fetch, "--sha256", "0" * 64], "包 SHA-256"),
                  (fetch[:-2], "明确版本")]
        for request, message in checks:
            denied = subprocess.run([*request, "--output", "bad-download"], cwd=root, capture_output=True, timeout=10)
            assert denied.returncode == 1 and message in denied.stderr.decode("utf-8")
            assert not (root / "bad-download").exists()
        altered = {**catalog, "packages": [{**entry, "path": "../outside.json"}]}
        write("release/index.json", altered)
        denied = subprocess.run([*fetch, "--output", "bad-download"], cwd=root, capture_output=True, timeout=10)
        assert denied.returncode == 1 and "包路径" in denied.stderr.decode("utf-8")
        assert not (root / "bad-download").exists()
        index_path.write_bytes(stored_index)
        source_package = release / entry["path"]
        source_bytes = source_package.read_bytes()
        source_package.write_bytes(source_bytes + b"\n")
        denied = subprocess.run([*fetch, "--output", "bad-download"], cwd=root, capture_output=True, timeout=10)
        assert denied.returncode == 1 and "流程包 SHA-256" in denied.stderr.decode("utf-8")
        assert not (root / "bad-download").exists()
        source_package.write_bytes(source_bytes)
        existing = root / result["file"]
        existing.write_bytes(b"keep existing content")
        denied = subprocess.run(pinned, cwd=root, capture_output=True, timeout=10)
        assert denied.returncode == 1 and existing.read_bytes() == b"keep existing content"
        scripts_only = root / "scripts-only"
        scripts_only.mkdir()
        for filename in ("prepare.py", "run.py"):
            (scripts_only / filename).write_bytes((release / filename).read_bytes())
        subprocess.run([sys.executable, "-X", "utf8", str(scripts_only / "prepare.py"), "catalog", "converted",
                        "--title", "Private <catalog>", "--output", "republished"],
                       cwd=root, capture_output=True, check=True, timeout=10)
        assert (root / "republished/index.html").read_bytes() == (release / "index.html").read_bytes()
        example = subprocess.check_output([sys.executable, "-X", "utf8", str(scripts_only / "prepare.py"), "brief",
                                           "--task", "Create another workflow"], cwd=root, timeout=10)
        write("format-example.json", json.loads(example)["format_example"])
        subprocess.run([sys.executable, "-X", "utf8", str(scripts_only / "run.py"), "verify", "format-example.json"],
                       cwd=root, capture_output=True, check=True, timeout=10)

        proof_file = converted / f"job-{archive['id']}/verification.json"
        raw_proof = proof_file.read_bytes()
        altered_proof = json.loads(raw_proof)
        altered_proof["cases"][0]["result"] = "wrong output"
        proof_file.write_bytes(json.dumps(altered_proof).encode())
        result = subprocess.run([*catalog_command, "--output", "bad-release"], cwd=root, capture_output=True, timeout=10)
        assert result.returncode == 1 and "SHA-256" in result.stderr.decode("utf-8")
        report_bytes = (converted / "report.json").read_bytes()
        altered_report = json.loads(report_bytes)
        next(item for item in altered_report["jobs"] if item["id"] == archive["id"])["verification_sha256"] = hashlib.sha256(
            proof_file.read_bytes()).hexdigest()
        write("converted/report.json", altered_report)
        result = subprocess.run([*catalog_command, "--output", "bad-release"], cwd=root, capture_output=True, timeout=10)
        assert result.returncode == 1 and "已核验样本不同" in result.stderr.decode("utf-8")
        assert not (root / "bad-release").exists()
        proof_file.write_bytes(raw_proof)
        (converted / "report.json").write_bytes(report_bytes)

        different = {**recipe, "title": "Another title for the same version"}
        write("different-candidate.json", {"package": different, "uncovered": []})
        write("different-batch.json", {"format": 1, "jobs": [
            {**common, "id": recipe["id"], "version": recipe["version"],
             "candidate": "different-candidate.json", "cases": "cases.json"},
        ]})
        subprocess.run([*prepare[:-1], "different-batch.json", "--output", "different"], cwd=root,
                       capture_output=True, check=True, timeout=10)
        result = subprocess.run([*catalog_command, "different", "--output", "version-conflict"], cwd=root,
                                capture_output=True, timeout=10)
        assert result.returncode == 1 and "有不同内容" in result.stderr.decode("utf-8")
        assert not (root / "version-conflict").exists()

        output = subprocess.run([*prepare, "--output", "offline"], cwd=root, capture_output=True, timeout=10)
        assert output.returncode == 1, output.stderr
        assert [job["status"] for job in json.loads(output.stdout)["jobs"]] == [
            "rejected", "ready", "needs_candidate", "rejected", "needs_candidate", "needs_replay",
        ]
        assert (root / "offline/job-from-directory/brief.json").is_file()
        assert not list((root / "offline/job-from-directory").rglob("SKILL.md"))

        (root / "sources/nested/market").mkdir(parents=True)
        (root / "sources/nested/market/SKILL.md").write_text("Convert time.", encoding="utf-8")
        (root / "sources/nested/market/reference.md").write_text("Directory reference", encoding="utf-8")
        (root / "sources/nested/market/.git").write_text("gitdir: outside", encoding="utf-8")
        (root / "sources/market.zip").write_bytes((root / "market.zip").read_bytes())
        with zipfile.ZipFile(root / "sources/notes.zip", "w") as archive:
            archive.writestr("readme.txt", "Unrelated archive")
        archive_path = root / "sources/bundle.skill"
        long_reference = "Second reference\n" * 4000
        with zipfile.ZipFile(archive_path, "w") as archive:
            archive.writestr("first/shared/SKILL.md", "First Skill")
            archive.writestr("first/shared/reference.md", "First reference")
            archive.writestr("second/shared/SKILL.md", "Second Skill")
            archive.writestr("second/shared/reference.md", long_reference)
            archive.writestr("__MACOSX/first/shared/SKILL.md", "Archive metadata")
            archive.writestr("../unsafe/SKILL.md", "Outside archive root")
        writable = deepcopy(contract)
        writable["capability"] = "mcp.fixture.write"
        writable["tool"]["annotations"] = {"readOnlyHint": False, "idempotentHint": True,
                                           "destructiveHint": False, "openWorldHint": False}
        writable["schema_sha256"] = hashlib.sha256(json.dumps(
            writable["tool"], ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode()).hexdigest()
        write("writable.json", writable)
        scan = [*prepare[:-2], "scan", "--contract", "contract.json", "--contract", "writable.json"]
        scanned = json.loads(subprocess.check_output([*scan, "sources", "sources/nested/market/SKILL.md",
                                                     "--snapshot-skills", "--output", "inventory"], cwd=root, timeout=10))
        inventory = json.loads((root / "inventory/jobs.json").read_bytes())
        indexed = {job["id"]: job for job in inventory["jobs"]}
        assert indexed.keys() == {"market", "market-2", "notes", "shared", "shared-2"}
        assert indexed["shared"]["skill_entry"] == "first/shared/SKILL.md"
        assert indexed["shared-2"]["skill_entry"] == "second/shared/SKILL.md"
        assert indexed["shared"]["skill"] == indexed["shared-2"]["skill"]
        assert len(scanned["skill_snapshots"]) == 4
        for job in inventory["jobs"]:
            assert job["skill"].startswith("skills/") and hashlib.sha256(
                (root / "inventory" / job["skill"]).read_bytes()).hexdigest() == job["skill_sha256"]
        indexed["shared-2"]["include"] = ["reference.md"]
        directory_record = next(record for record in scanned["skill_snapshots"] if record["source"] == "market")
        directory_path = Path(directory_record["archive"]).relative_to("inventory").as_posix()
        directory_job = next(job for job in inventory["jobs"] if job["skill"] == directory_path)
        directory_job["include"] = ["reference.md"]
        write("inventory/jobs.json", inventory)
        snapshot = "contracts/mcp.time.convert.json"
        assert all(job["contracts"] == [snapshot] for job in inventory["jobs"])
        assert json.loads((root / "inventory" / snapshot).read_bytes()) == contract
        assert not (root / "inventory/contracts/mcp.fixture.write.json").exists()
        (root / "sources").rename(root / "disconnected")
        shutil.copytree(root / "inventory", root / "other-machine")
        output = subprocess.run([*prepare[:-1], "other-machine/jobs.json", "--output", "scanned-briefs"],
                                cwd=root, capture_output=True, timeout=10)
        assert output.returncode == 1, output.stderr
        scanned_jobs = {job["id"]: job for job in json.loads(output.stdout)["jobs"]}
        assert {name: job["status"] for name, job in scanned_jobs.items()} == {
            "market": "needs_candidate", "market-2": "needs_candidate", "notes": "rejected",
            "shared": "needs_candidate", "shared-2": "needs_candidate",
        }
        assert scanned_jobs["shared-2"]["skill_entry"] == "second/shared/SKILL.md"
        material = json.loads((root / "scanned-briefs/job-shared-2/brief.json").read_bytes())["source_skill"]
        assert material["text"] == "Second Skill" and material["files"][0]["text"] == long_reference
        local_zip = root / "other-machine" / directory_job["skill"]
        with zipfile.ZipFile(local_zip) as archive:
            assert archive.namelist() == ["SKILL.md", "reference.md"]
        material = json.loads((root / "scanned-briefs" / f"job-{directory_job['id']}" / "brief.json").read_bytes())["source_skill"]
        assert material["files"][0]["text"] == "Directory reference"
        local_zip.write_bytes(local_zip.read_bytes() + b"\n")
        rejected = subprocess.run([*prepare[:-1], "other-machine/jobs.json", "--output", "modified-snapshot"],
                                  cwd=root, capture_output=True, timeout=10)
        changed = next(job for job in json.loads(rejected.stdout)["jobs"] if job["id"] == directory_job["id"])
        assert rejected.returncode == 1 and changed["status"] == "rejected" and "Skill 快照 SHA-256" in changed["error"]
        (root / "disconnected").rename(root / "sources")
        brief = [*prepare[:-2], "brief", "--task", "Review the selected Skill", "--skill", str(archive_path)]
        selected = json.loads(subprocess.check_output([*brief, "--skill-entry", "first/shared/SKILL.md",
                                                       "--include", "reference.md"], cwd=root, timeout=10))["source_skill"]
        assert selected["text"] == "First Skill" and selected["files"][0]["text"] == "First reference"
        result = subprocess.run([*brief, "--skill-entry", "../unsafe/SKILL.md"], cwd=root, capture_output=True, timeout=10)
        assert result.returncode == 1 and not result.stdout
        assert not list((root / "scanned-briefs").rglob("SKILL.md"))
        subprocess.run([*prepare[:-2], "scan", "--contract", f"inventory/{snapshot}", "--passthrough", "--output", "tool-inventory"],
                       cwd=root, capture_output=True, check=True, timeout=10)
        tool_manifest = json.loads((root / "tool-inventory/jobs.json").read_bytes())
        tool, = tool_manifest["jobs"]
        assert tool["id"] == "mcp-time-convert" and tool["contracts"] == [snapshot]
        assert tool["passthrough"] == {"tool": contract["capability"]}
        passthrough = [*prepare[:-1], "tool-inventory/jobs.json", "--draft-model", "unused", "--draft-port", "1", "--output"]
        initial, = json.loads(subprocess.check_output([*passthrough, "tool-awaiting-replay"], cwd=root, timeout=10))["jobs"]
        assert initial["status"] == "needs_replay" and initial["strategy"] == "passthrough"
        assert not list((root / "tool-awaiting-replay").rglob("SKILL.md"))
        tool["cases"] = "../cases.json"
        tool["passthrough"]["fixed"] = {"source_timezone": "UTC", "target_timezone": "Asia/Shanghai"}
        write("tool-inventory/jobs.json", tool_manifest)
        direct, = json.loads(subprocess.check_output([*passthrough, "tool-converted"], cwd=root, timeout=10))["jobs"]
        assert direct["status"] == "ready" and direct["replay"]["passed"] == len(replay)
        assert "draft_attempts" not in direct
        wrapped_tool = json.loads((root / "tool-converted" / direct["skill"] / "package.json").read_bytes())
        assert set(wrapped_tool["inputs"]) == {"time"}
        assert wrapped_tool["steps"][0]["arguments"] == {**tool["passthrough"]["fixed"], "time": {"$input": "time"}}
        constrained = deepcopy(contract)
        constrained["tool"]["inputSchema"]["properties"]["time"]["enum"] = ["00:00"]
        constrained["schema_sha256"] = hashlib.sha256(json.dumps(
            constrained["tool"], ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode()).hexdigest()
        write(f"tool-inventory/{snapshot}", constrained)
        unsupported = subprocess.run([*passthrough, "tool-unsupported"], cwd=root, capture_output=True, timeout=10)
        failed, = json.loads(unsupported.stdout)["jobs"]
        assert unsupported.returncode == 1 and failed["status"] == "rejected" and "无法表示的约束" in failed["error"]

        discover = [*prepare[:-2], "scan", "--tools"]
        raw_tool = {**contract["tool"], "title": "A presentation-only title"}
        aliased = {**raw_tool, "name": "Tool.With.Case"}
        write("catalog.json", {"jsonrpc": "2.0", "id": 2, "result": {"tools": [
            raw_tool, aliased, {**writable["tool"], "name": "write"},
            {"name": "unknown", "inputSchema": raw_tool["inputSchema"], "description": "A reviewed read tool"},
        ]}})
        write("second.json", {"tools": [aliased]})
        result = json.loads(subprocess.check_output([
            *discover, "time=catalog.json", "--tools", "second=second.json", "--output", "catalog-inventory",
        ], cwd=root, timeout=10))
        assert result["jobs"] == result["contracts"] == 3
        assert [item["tool"] for item in result["excluded_tools"]] == ["write", "unknown"]
        imported = root / "catalog-inventory/contracts"
        assert json.loads((imported / "mcp.time.convert_time.json").read_bytes()) == {
            **contract, "capability": "mcp.time.convert_time",
        }
        first, = imported.glob("mcp.time.tool-with-case-*.json")
        second, = imported.glob("mcp.second.tool-with-case-*.json")
        assert first.stem.rsplit(".", 1)[1] == second.stem.rsplit(".", 1)[1]
        output = subprocess.run([*prepare[:-1], result["manifest"], "--output", "catalog-briefs"],
                                cwd=root, capture_output=True, check=True, timeout=10)
        assert {job["status"] for job in json.loads(output.stdout)["jobs"]} == {"needs_candidate"}
        write("page.json", {"tools": [raw_tool], "nextCursor": "another-page"})
        output = subprocess.run([*discover, "time=page.json", "--output", "partial"],
                                cwd=root, capture_output=True, timeout=10)
        assert output.returncode == 1 and not (root / "partial").exists()

        (root / "project").mkdir()
        (root / "project/server.py").write_text('''
import hashlib
import json
import os
import sys
from pathlib import Path

tools = json.loads(Path("catalog.json").read_bytes())["result"]["tools"]
assert os.environ["MOCON_FIXTURE_ENV"] == "present-in-process"
skill = "skill://from-mcp/"
other = "skill://another-skill/"
sources = {
    skill: {"SKILL.md": "# MCP Skill", "references/guide.md": "Use timezone identifiers.", "changed.md": "changed"},
    other: {"SKILL.md": "# Second Skill", "references/notes.md": "Additional notes.", "changed.md": "changed"},
}
extension = "io.modelcontextprotocol/skills"
for line in sys.stdin:
    request = json.loads(line)
    if request["method"] == "initialize":
        with Path("initializations").open("ab") as log:
            log.write(b"x")
        capabilities = {} if "--skills-only" in sys.argv else {"tools": {}}
        result = {"protocolVersion": "2025-11-25", "capabilities": capabilities}
        if extension in request["params"]["capabilities"].get("extensions", {}):
            result["capabilities"]["extensions"] = {extension: {}}
    elif request["method"] == "skills/list":
        result = {"skills": [], "nextCursor": "next-skill"}
        if request["params"].get("cursor") == "next-skill":
            result = {"skills": [{"uri": prefix + "SKILL.md", "resources": [
                {"uri": prefix + name, "size": len(data), "digest": "sha256:" +
                 (hashlib.sha256(data.encode()).hexdigest() if name != "changed.md" else "0" * 64)}
                for name, data in files.items()]} for prefix, files in sources.items()]}
        else:
            with Path("skill-listings").open("ab") as log:
                log.write(b"x")
    elif request["method"] == "resources/read":
        uri = request["params"]["uri"]
        prefix, = [prefix for prefix in sources if uri.startswith(prefix)]
        result = {"contents": [{"uri": uri, "text": sources[prefix][uri.removeprefix(prefix)]}]}
    elif request["method"] == "tools/list":
        assert "--skills-only" not in sys.argv
        result = ({"tools": tools[2:]} if request["params"].get("cursor") == "more" else
                  {"tools": tools[:2], "nextCursor": "more"})
    elif request["method"] == "tools/call":
        assert request["params"]["name"] in ("convert_time", "unknown")
        cases = json.loads(Path("reference-returns.json").read_bytes())
        call, = [case["calls"][0] for case in cases
                 if case["calls"][0]["arguments"] == request["params"]["arguments"]]
        result = {"structuredContent": call["returns"]}
    else:
        assert request["method"] == "notifications/initialized"
        continue
    print(json.dumps({"jsonrpc": "2.0", "id": request["id"], "result": result}), flush=True)
''', encoding="utf-8")
        (root / "project/catalog.json").write_bytes((root / "catalog.json").read_bytes())
        local = {"type": "local", "command": [sys.executable, "-X", "utf8", "server.py"],
                 "environment": {"MOCON_FIXTURE_ENV": "{env:MOCON_FIXTURE_ENV}"}}
        write("opencode.json", {"mcp": {
            "local": local,
            "skills-only": {**local, "command": [*local["command"], "--skills-only"]},
            "unused": {"type": "local", "command": ["nonexistent-command"]},
        }})
        scan_client = [*prepare[:-2], "scan", "--client-config", "opencode.json", "--cwd", "project"]
        imported = root / "client-inventory"
        env = {**os.environ, "MOCON_FIXTURE_ENV": "present-in-process"}
        archive_cli = [*prepare[:-2], "fetch-skill", "skill://from-mcp/SKILL.md", "--client-config", "opencode.json",
                       "--cwd", "project", "--server", "local", "--include", "references/guide.md"]
        archive = root / "from-mcp.skill"
        pinned_skill = json.loads(subprocess.check_output([*archive_cli, "--output", str(archive)],
                                                         cwd=root, env=env, timeout=10))
        assert pinned_skill["sha256"] == hashlib.sha256(archive.read_bytes()).hexdigest()
        with zipfile.ZipFile(archive) as bundle:
            assert bundle.namelist() == ["SKILL.md", "references/guide.md"]
            assert bundle.read("references/guide.md") == b"Use timezone identifiers."
        material = json.loads(subprocess.check_output([*prepare[:-2], "brief", "--task", "Read the exported Skill",
                                                       "--skill", str(archive), "--include", "references/guide.md"],
                                                      cwd=root, timeout=10))
        assert material["source_skill"]["sha256"] == pinned_skill["files"]["SKILL.md"]
        failed = subprocess.run([*archive_cli, "--include", "changed.md", "--output", "changed.zip"],
                                cwd=root, env=env, capture_output=True, timeout=10)
        assert failed.returncode == 1 and b"SHA-256" in failed.stderr and not (root / "changed.zip").exists()
        online_skills = [*scan_client, "--server", "local",
                         "--mcp-skill", "local", "skill://from-mcp/SKILL.md", "references/guide.md",
                         "--mcp-skill", "local", "skill://another-skill/SKILL.md"]
        log, catalogs = root / "project/initializations", root / "project/skill-listings"
        before = log.stat().st_size, catalogs.stat().st_size
        remote = json.loads(subprocess.check_output([*online_skills, "references/notes.md", "--output", "remote-skills"],
                                                   cwd=root, env=env, timeout=10))
        assert (log.stat().st_size, catalogs.stat().st_size) == (before[0] + 1, before[1] + 1)
        assert remote["jobs"] == remote["contracts"] == 2
        for snapshot in remote["skill_snapshots"]:
            assert hashlib.sha256((root / snapshot["archive"]).read_bytes()).hexdigest() == snapshot["sha256"]
        manifest = json.loads((root / remote["manifest"]).read_bytes())
        assert [job["source"] for job in manifest["jobs"]] == ["skill://from-mcp/SKILL.md", "skill://another-skill/SKILL.md"]
        assert all(not Path(job["skill"]).is_absolute() for job in manifest["jobs"])
        (root / "remote-skills").rename(root / "relocated")
        briefs = json.loads(subprocess.check_output([*prepare[:-1], "relocated/jobs.json", "--output", "remote-briefs"],
                                                   cwd=root, timeout=10))
        assert [item["status"] for item in briefs["jobs"]] == ["needs_candidate", "needs_candidate"]
        for job, filename in zip(briefs["jobs"], ("references/guide.md", "references/notes.md"), strict=True):
            assert set(job["source_sha256"]) == {"SKILL.md", filename}
        assert (log.stat().st_size, catalogs.stat().st_size) == (before[0] + 1, before[1] + 1)
        failed = subprocess.run([*online_skills, "changed.md", "--output", "bad-remote-skills"],
                                cwd=root, env=env, capture_output=True, timeout=10)
        assert failed.returncode == 1 and b"SHA-256" in failed.stderr and not (root / "bad-remote-skills").exists()
        skills_only = json.loads(subprocess.check_output([*scan_client, "--server", "skills-only",
                                                         "--mcp-skill", "skills-only", "skill://another-skill/SKILL.md",
                                                         "--output", "skills-only"], cwd=root, env=env, timeout=10))
        assert skills_only["jobs"] == 1 and skills_only["contracts"] == 0 and "bindings" not in skills_only
        output = subprocess.run([*scan_client, "--output", "unselected"], cwd=root, capture_output=True, timeout=10)
        assert output.returncode == 1 and not (root / "unselected").exists()
        data = json.loads(subprocess.check_output([*scan_client, "--server", "local", "--output", str(imported)],
                                                cwd=root, env=env, timeout=10))
        assert data["jobs"] == data["contracts"] == 2 and len(data["excluded_tools"]) == 2
        approved = json.loads(subprocess.check_output([*scan_client, "--server", "local", "--read-only", "local=unknown",
                                                        "--output", "approved"], cwd=root, env=env, timeout=10))
        assert approved["contracts"] == 3 and [item["tool"] for item in approved["excluded_tools"]] == ["write"]
        approved_snapshot = json.loads((root / "approved/contracts/mcp.local.unknown.json").read_bytes())
        assert "annotations" not in approved_snapshot["tool"]
        for name, message in (("write", "只读绑定冲突"), ("absent", "未提供指定的只读工具")):
            denied = subprocess.run([*scan_client, "--server", "local", "--read-only", f"local={name}",
                                     "--output", "denied-approval"], cwd=root, env=env, capture_output=True, timeout=10)
            assert denied.returncode == 1 and message in denied.stderr.decode("utf-8")
            assert not (root / "denied-approval").exists()
        bindings_file = Path(data["bindings"])
        assert b"present-in-process" not in bindings_file.read_bytes()
        bindings = json.loads(bindings_file.read_bytes())["bindings"]
        entry = bindings["mcp.local.convert_time"]
        assert Path(entry["cwd"]) == (root / "project").resolve() and entry["env"] == ["MOCON_FIXTURE_ENV"]
        live = subprocess.check_output([sys.executable, "-X", "utf8", str(ROOT / "prepared/run.py"),
                                        "contract", "mcp.local.convert_time", "--bindings", str(bindings_file)],
                                       cwd=imported, env=env, timeout=10)
        assert json.loads(live) == json.loads((imported / "contracts/mcp.local.convert_time.json").read_bytes())

        write("published.json", recipe)
        published = (root / "published.json").read_bytes()
        bind = [*prepare[:-2], "bind", "published.json", "--sha256", hashlib.sha256(published).hexdigest()]
        online = ["--client-config", "opencode.json", "--server", "local", "--cwd", "project"]
        result = json.loads(subprocess.check_output([*bind, *online, "--output", "bound-live.json"],
                                                    cwd=root, env=env, timeout=10))
        assert result["matches"] == {"mcp.time.convert": "mcp.local.convert_time"}
        expected = {"version": 1, "bindings": {"mcp.time.convert": entry}}
        assert json.loads((root / "bound-live.json").read_bytes()) == expected

        install_online = [*prepare[:-2], "catalog-install", "--catalog", "release", *online]
        releases = [["--release", item["id"], item["version"], item["sha256"]] for item in catalog["packages"]]
        started = root / "project/initializations"
        before = started.stat().st_size
        rejected = subprocess.run([*install_online, *releases[0], *releases[1][:-1], "0" * 64, "--output", "bad-online"],
                                  cwd=root, env=env, capture_output=True, timeout=10)
        assert rejected.returncode == 1 and b"SHA-256" in rejected.stderr
        assert started.stat().st_size == before and not (root / "bad-online").exists()
        batch_install = json.loads(subprocess.check_output([*install_online, *releases[0], *releases[1],
                                                          "--output", "installed-online"], cwd=root, env=env, timeout=10))
        assert started.stat().st_size == before + 1
        assert batch_install["environment"] == ["MOCON_FIXTURE_ENV"]
        assert [item["sha256"] for item in batch_install["packages"]] == [item["sha256"] for item in catalog["packages"]]
        for package in batch_install["packages"]:
            assert json.loads((root / package["bindings"]).read_bytes()) == expected

        write("project/reference-returns.json", replay)
        approved_recipe = {**recipe, "steps": [{**recipe["steps"][0], "tool": approved_snapshot["capability"],
                                                "schema_sha256": approved_snapshot["schema_sha256"]}]}
        write("approved-package.json", approved_recipe)
        approved_pin = hashlib.sha256((root / "approved-package.json").read_bytes()).hexdigest()
        approved_install = json.loads(subprocess.check_output([*prepare[:-2], "mcp-config", "approved-package.json",
                                                              "--sha256", approved_pin, "--inventory", "approved",
                                                              "--output", "approved-install"],
                                                             cwd=root, env=env, timeout=10))
        actual = subprocess.check_output([sys.executable, "-X", "utf8", str(ROOT / "prepared/run.py"),
                                          "run", "approved-install/package.json", "--sha256", approved_pin,
                                          "--bindings", approved_install["bindings"], "--input",
                                          f"time={replay[0]['inputs']['time']}"], cwd=root, env=env, timeout=10)
        assert json.loads(actual) == replay[0]["result"]
        args = [sys.executable, "-X", "utf8", str(ROOT / "prepared/run.py"), "stdio", "approved-install/package.json",
                "--sha256", approved_pin, "--bindings", approved_install["bindings"]]
        request = [{"method": "tools/list"}, *({"method": "tools/call", "params": {
            "name": recipe["id"].replace("-", "_"), "arguments": value}} for value in ({"time": "00:00"}, {}))]
        wire = "".join(json.dumps({"jsonrpc": "2.0", "id": i, **frame}) + "\n" for i, frame in enumerate(request)).encode()
        listed, rejected, called = [json.loads(line)["result"] for line in subprocess.check_output(
            [*args, "--input", f"time={replay[0]['inputs']['time']}"], input=wire, cwd=root, env=env, timeout=10).splitlines()]
        assert listed["tools"][0]["inputSchema"]["properties"] == {}
        assert rejected["isError"] is True and called["structuredContent"] == replay[0]["result"]
        plan = {"format": 1, "cases": [
            {"name": case["name"], "inputs": case["inputs"], "calls": [
                {"id": "converted", "tool": "mcp.time.convert", "arguments": case["calls"][0]["arguments"]}
            ], "result_from": {"$step": ["converted"]}, "result": case["result"]}
            for case in replay
        ]}
        write("reference.json", plan)
        approved_plan = deepcopy(plan)
        for case in approved_plan["cases"]:
            case["calls"][0]["tool"] = approved_snapshot["capability"]
        write("approved-reference.json", approved_plan)
        recorded_approval = json.loads(subprocess.check_output([*prepare[:-2], "capture", "approved-reference.json",
                                                                "--inventory", "approved", "--output", "approved-replay.json"],
                                                               cwd=root, env=env, timeout=10))
        assert recorded_approval["cases"] == len(replay)
        bad_plan = deepcopy(plan)
        bad_plan["cases"][0]["result"] = {"wrong": True}
        write("bad-reference.json", bad_plan)
        write("bad-result-candidate.json", {**candidate, "package": {**recipe, "id": "bad-result"}})
        reference = {"plan": "reference.json", "bindings": "bound-live.json", "timeout": 5}
        write("reference-batch.json", {"format": 1, "jobs": [
            {**common, "id": "bad-result", "candidate": "bad-result-candidate.json",
             "reference": {**reference, "plan": "bad-reference.json"}},
            {**common, "id": recipe["id"], "reference": reference},
        ]})
        with ThreadingHTTPServer(("127.0.0.1", 0), Model) as server:
            threading.Thread(target=server.serve_forever, daemon=True).start()
            try:
                recorded = subprocess.run([*prepare[:-1], "reference-batch.json", "--output", "recorded",
                                           "--draft-model", "fixture", "--draft-port", str(server.server_port)],
                                          cwd=root, env=env, capture_output=True, timeout=15)
            finally:
                server.shutdown()
        assert recorded.returncode == 1, recorded.stderr
        bad_job, ready_job = json.loads(recorded.stdout)["jobs"]
        assert bad_job["status"] == "rejected" and "实时结果与预期不同" in bad_job["error"], bad_job
        assert not list((root / "recorded/job-bad-result").rglob("SKILL.md"))
        assert ready_job["status"] == "ready" and ready_job["replay"]["passed"] == len(replay), ready_job
        assert ready_job["usage"]["total_tokens"] == 7 and Model.ids[-1] == recipe["id"]
        assert json.loads((root / "recorded" / ready_job["recorded_cases"]).read_bytes()) == replay

        if sys.version_info >= (3, 11):
            import tomllib

            (root / "config.toml").write_text(f'''[mcp_servers.local]
command = {json.dumps(sys.executable, ensure_ascii=False)}
args = ["-X", "utf8", "server.py"]
cwd = "project"
env_vars = ["MOCON_FIXTURE_ENV"]
enabled_tools = ["convert_time", "Tool.With.Case"]
disabled_tools = ["Tool.With.Case"]
''', encoding="utf-8")
            codex_source = ["--client-config", "config.toml", "--server", "local"]
            result = json.loads(subprocess.check_output([*prepare[:-2], "scan", *codex_source,
                                                          "--output", "codex-inventory"], cwd=root, env=env, timeout=10))
            assert result["contracts"] == 1 and {item["reason"] for item in result["excluded_tools"]} == {"excluded-by-client"}
            assert len(result["excluded_tools"]) == 3
            denied = subprocess.run([*prepare[:-2], "scan", *codex_source, "--read-only", "local=Tool.With.Case",
                                     "--output", "filtered-approval"], cwd=root, env=env, capture_output=True, timeout=10)
            assert denied.returncode == 1 and "客户端配置已排除" in denied.stderr.decode("utf-8")
            assert not (root / "filtered-approval").exists()
            subprocess.run([*bind, *codex_source, "--output", "bound-codex.json"], cwd=root, env=env,
                           capture_output=True, check=True, timeout=10)
            assert (root / "bound-codex.json").read_bytes() == (root / "bound-live.json").read_bytes()
            localized = root / "资料🚀.json"
            localized.write_bytes(published)
            snippet = subprocess.check_output([*prepare[:-2], "mcp-config", str(localized), "--format", "codex",
                                                "--sha256", hashlib.sha256(published).hexdigest(),
                                                "--bindings", "bound-codex.json"], cwd=root, env=env, timeout=10)
            server = tomllib.loads(snippet.decode("utf-8"))["mcp_servers"][recipe["id"]]
            assert server["command"] == sys.executable and str(localized) in server["args"]
            assert "--typed-inputs" in server["args"] and str(root / "bound-codex.json") in server["args"]

        offline_source = ["--inventory", str(imported)]
        subprocess.run([*bind, *offline_source, "--output", "bound-offline.json"], cwd=root, capture_output=True,
                       check=True, timeout=10)
        assert (root / "bound-offline.json").read_bytes() == (root / "bound-live.json").read_bytes()
        install = [*prepare[:-2], "mcp-config", "published.json", "--sha256", hashlib.sha256(published).hexdigest(),
                   *offline_source, "--output", "installation"]
        offline_env = {key: value for key, value in env.items() if key != "MOCON_FIXTURE_ENV"}
        completed = json.loads(subprocess.check_output(install, cwd=root, env=offline_env, timeout=10))
        assert completed["environment"] == ["MOCON_FIXTURE_ENV"]
        server = json.loads((root / completed["config"]).read_bytes())["mcpServers"][recipe["id"]]
        saved_package = root / "installation/package.json"
        assert saved_package.read_bytes() == published and str(saved_package) in server["args"]
        assert str(root / "installation/run.py") in server["args"]
        assert json.loads((root / completed["bindings"]).read_bytes()) == expected
        configured_pi = json.loads(subprocess.check_output([*install[:-1], "installation-pi", "--format", "pi"],
                                                           cwd=root, env=offline_env, timeout=10))
        pi_server = json.loads((root / configured_pi["config"]).read_bytes())["mcpServers"][recipe["id"]]
        assert Path(configured_pi["config"]).name == "mcp.json" and pi_server["exposure"] == "direct"
        assert pi_server["env"] == {"MOCON_FIXTURE_ENV": "${MOCON_FIXTURE_ENV}"}
        assert str(root / "installation-pi/run.py") in pi_server["args"]
        already_installed = subprocess.run(install, cwd=root, env=offline_env, capture_output=True, timeout=10)
        assert already_installed.returncode == 1 and saved_package.read_bytes() == published

        request = {"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {
            "name": recipe["id"].replace("-", "_"), "arguments": replay[0]["inputs"],
        }}
        wire = (json.dumps(request) + "\n").encode()
        source_path = root / "published.json"
        source_path.rename(root / "held.json")
        try:
            reply = subprocess.check_output([server["command"], *server["args"]], input=wire,
                                            cwd=root / "project", env=env, timeout=15)
            assert json.loads(reply)["result"]["structuredContent"] == replay[0]["result"]
            catalog_path = root / "project/catalog.json"
            original = catalog_path.read_bytes()
            changed = json.loads(original)
            changed["result"]["tools"][0]["description"] += " Changed contract."
            write("project/catalog.json", changed)
            try:
                reply = subprocess.check_output([server["command"], *server["args"]], input=wire,
                                                cwd=root / "project", env=env, timeout=15)
                error = json.loads(reply)["result"]
                assert error["isError"] and "契约" in error["content"][0]["text"], error
            finally:
                catalog_path.write_bytes(original)
        finally:
            (root / "held.json").rename(source_path)

        result = subprocess.run([*bind, *offline_source, "--output", "bound-live.json"],
                                cwd=root, capture_output=True, timeout=10)
        assert result.returncode == 1 and json.loads((root / "bound-live.json").read_bytes()) == expected
        altered_recipe = deepcopy(recipe)
        altered_recipe["steps"][0]["schema_sha256"] = "0" * 64
        write("incompatible.json", altered_recipe)
        incompatible = hashlib.sha256((root / "incompatible.json").read_bytes()).hexdigest()
        result = subprocess.run([*bind[:-3], "incompatible.json", "--sha256", incompatible,
                                 *offline_source, "--output", "no-match.json"], cwd=root, capture_output=True, timeout=10)
        assert result.returncode == 1 and "没有完全匹配" in result.stderr.decode("utf-8")
        shared = {**recipe, "steps": [*recipe["steps"], {**recipe["steps"][0], "id": "other", "tool": "mcp.other.convert"}]}
        write("same-contract.json", shared)
        shared_pin = hashlib.sha256((root / "same-contract.json").read_bytes()).hexdigest()
        result = subprocess.run([*bind[:-3], "same-contract.json", "--sha256", shared_pin,
                                 *offline_source, "--output", "collapsed.json"], cwd=root, capture_output=True, timeout=10)
        assert result.returncode == 1 and "包内不同能力" in result.stderr.decode("utf-8")
        assert not (root / "collapsed.json").exists()
        duplicate = "mcp.another.convert_time"
        write("client-inventory/bindings.json", {"version": 1, "bindings": {**bindings, duplicate: entry}})
        write(f"client-inventory/contracts/{duplicate}.json", {**contract, "capability": duplicate})
        result = subprocess.run([*bind, *offline_source, "--output", "ambiguous.json"],
                                cwd=root, capture_output=True, timeout=10)
        assert result.returncode == 1 and "有多个完全匹配" in result.stderr.decode("utf-8")
        assert not (root / "ambiguous.json").exists() and not (root / "no-match.json").exists()

        base = {"id": recipe["id"], "version": "1.0.1", "task": "Use the current Time MCP contract",
                "previous": {"package": "published.json", "sha256": hashlib.sha256(published).hexdigest(),
                             "cases": "cases.json"}}

        def update(label, *, port=1, **fields):
            write("update.json", {"format": 1, "jobs": [{**base, **fields}]})
            output = subprocess.run([*prepare[:-1], "update.json", "--output", label,
                                     "--draft-model", "unused", "--draft-port", str(port)],
                                    cwd=root, capture_output=True, timeout=10)
            report, = json.loads(output.stdout)["jobs"]
            assert output.returncode == int(report["status"] == "rejected"), output.stderr
            return report

        unchanged = update("unchanged", contracts=["contract.json"])
        assert unchanged["status"] == "unchanged" and unchanged["changed_contracts"] == [] and "usage" not in unchanged
        assert not list((root / "unchanged").rglob("SKILL.md"))
        renamed = update("renamed", contracts=["contract.json"], **metadata)
        assert renamed["status"] == "ready" and renamed["strategy"] == "metadata" and "draft_attempts" not in renamed
        assert renamed["replay"]["passed"] == len(replay)
        assert json.loads((root / "renamed" / renamed["skill"] / "package.json").read_bytes()) == {
            **recipe, **metadata, "version": "1.0.1",
        }
        refreshed = deepcopy(contract)
        refreshed["tool"]["description"] += " (revised wording)"
        pin = hashlib.sha256(json.dumps(refreshed["tool"], ensure_ascii=False, sort_keys=True,
                                        separators=(",", ":")).encode()).hexdigest()
        refreshed["schema_sha256"] = pin
        write("refreshed.json", refreshed)
        assert update("no-capture", contracts=["refreshed.json"])["status"] == "needs_replay"
        repinned = update("repinned", contracts=["refreshed.json"], cases="cases.json")
        assert repinned["status"] == "ready" and repinned["strategy"] == "repin" and "usage" not in repinned
        exported = root / "repinned" / repinned["skill"] / "package.json"
        assert json.loads(exported.read_bytes()) == {**recipe, "version": "1.0.1",
                                                    "steps": [{**recipe["steps"][0], "schema_sha256": pin}]}
        assert update("bad-capture", contracts=["refreshed.json"], cases="wrong.json")["status"] == "rejected"
        assert update("same-version", version=recipe["version"], contracts=["refreshed.json"],
                      cases="cases.json")["status"] == "rejected"
        drifted = deepcopy(json.loads(exported.read_bytes()))
        drifted["inputs"]["time"]["maxLength"] = 6
        write("changed-input.json", {"package": drifted, "uncovered": []})
        assert update("bad-interface", contracts=["refreshed.json"], cases="cases.json",
                      candidate="changed-input.json")["status"] == "rejected"

        structural = deepcopy(contract)
        schema = structural["tool"]["inputSchema"]
        schema["properties"]["clock"] = schema["properties"].pop("time")
        schema["required"] = ["clock"]
        structural["schema_sha256"] = hashlib.sha256(json.dumps(structural["tool"], ensure_ascii=False,
                                                                sort_keys=True, separators=(",", ":")).encode()).hexdigest()
        write("structural.json", structural)
        new_cases = deepcopy(replay)
        for case in new_cases:
            call, = case["calls"]
            call["arguments"]["clock"] = call["arguments"].pop("time")
            call["returns"] = {"conversion": call["returns"]}
        write("recaptured.json", new_cases)

        class MaintenanceModel(Model):
            def do_POST(self):
                request = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
                material = json.loads(request["messages"][1]["content"])
                assert material["previous_package"] == recipe and "verified_samples" not in material
                assert material["previous_capabilities"][contract["capability"]] == contract
                step = deepcopy(recipe["steps"][0])
                step["arguments"]["clock"] = step["arguments"].pop("time")
                step["schema_sha256"] = structural["schema_sha256"]
                draft = {"package": {"steps": [step], "result": {"$step": [step["id"], "conversion"]}},
                         "uncovered": []}
                self.send_response(200)
                self.end_headers()
                self.wfile.write(json.dumps({"choices": [{"message": {"content": json.dumps(draft)}}]}).encode())

        with ThreadingHTTPServer(("127.0.0.1", 0), MaintenanceModel) as server:
            threading.Thread(target=server.serve_forever, daemon=True).start()
            try:
                adapted = update("adapted", port=server.server_port, contracts=["structural.json"], cases="recaptured.json",
                                 previous={**base["previous"], "contracts": ["contract.json"]})
            finally:
                server.shutdown()
        assert adapted["status"] == "ready" and adapted["strategy"] == "model"
        modified = json.loads((root / "adapted" / adapted["skill"] / "package.json").read_bytes())
        assert modified["inputs"] == recipe["inputs"] and modified["version"] == "1.0.1"
        assert (root / "published.json").read_bytes() == published
        for label in ("no-capture", "bad-capture", "same-version", "bad-interface"):
            assert not list((root / label).rglob("SKILL.md"))

        second = {**recipe, "id": "verified-second"}
        write("whole-second.json", {"package": second, "uncovered": []})
        write("whole.json", {"format": 1, "jobs": [
            {**common, "id": recipe["id"], "candidate": "candidate.json", "cases": "cases.json", "clock_input": "time"},
            {**common, "id": second["id"], "candidate": "whole-second.json", "cases": "cases.json"},
            {**common, "id": "wrong", "candidate": "wrong-candidate.json", "cases": "wrong.json"},
        ]})
        result = subprocess.run([*prepare[:-2], "build-skill", "market.zip", "whole.json", "--output", "whole"],
                                cwd=root, capture_output=True, timeout=15)
        assert result.returncode == 1 and result.stdout, result.stderr
        details = json.loads(result.stdout)
        assert [job["status"] for job in details["jobs"]] == ["ready", "ready", "rejected"]
        archive = root / details["archive"]
        assert hashlib.sha256(archive.read_bytes()).hexdigest() == details["sha256"]
        with zipfile.ZipFile(archive) as whole:
            prefix = "time-fixture/"
            assert whole.read(prefix + "MOCON-ORIGINAL.md").endswith(b"Convert time.")
            assert whole.read(prefix + "scripts/time.sh").startswith(b"printf")
            assert whole.read(prefix + "ignored.py").startswith(b"raise")
            assert whole.namelist().count(prefix + "mocon-prepared/run.py") == 1
            index = json.loads(whole.read(prefix + "mocon-prepared/index.json"))
            assert [entry["id"] for entry in index["packages"]] == [recipe["id"], second["id"]]
            assert "wrong" not in whole.read(prefix + "SKILL.md").decode()
            assert not any(name.endswith(("bindings.json", "verification.json")) for name in whole.namelist())
            whole.extractall(root / "extracted")
        setup = [*prepare[:-2], "catalog-install", "--skill", "extracted/time-fixture", *online]
        installed = json.loads(subprocess.check_output([*setup, "--format", "pi", "--output", "whole-install"],
                                                       cwd=root, env=env, timeout=15))
        assert [item["sha256"] for item in installed["packages"]] == [entry["sha256"] for entry in index["packages"]]
        offline_install = """
import runpy, sys
from pathlib import Path
def audit(event, args):
    if event.startswith('socket.') or event == 'subprocess.Popen':
        raise AssertionError(event)
sys.addaudithook(audit)
sys.argv = sys.argv[1:]
sys.path.insert(0, str(Path(sys.argv[0]).parent))
runpy.run_path(sys.argv[0], run_name='__main__')
"""
        install_zip = [sys.executable, "-X", "utf8", "-c", offline_install, prepare[3], "catalog-install", "--skill"]
        shutil.copytree(imported, root / "offline-inventory")
        write("offline-inventory/bindings.json", {"version": 1, "bindings": bindings})
        offline_binding = ["--inventory", "offline-inventory", "--format", "pi", "--output"]
        from_zip = json.loads(subprocess.check_output([*install_zip, str(archive), *offline_binding, "whole-offline"],
                                                      cwd=root, env=env, timeout=15))
        assert from_zip["manifest_sha256"] == installed["manifest_sha256"]
        assert (root / from_zip["extension"]).is_file()
        server_config, = json.loads((root / from_zip["config"]).read_bytes())["mcpServers"].values()
        if node := shutil.which("node"):
            exercise_extension = """
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
const extension = await import('data:text/javascript;base64,' + readFileSync(process.argv[1]).toString('base64'))
const hooks = new Map()
extension.default({ on: (name, handler) => hooks.set(name, handler) })
const [name] = Object.keys(JSON.parse(readFileSync(process.argv[2], 'utf8')).mcpServers)
const toolName = `mcp__${name}__utc_to_shanghai`
hooks.get('before_agent_start')({ prompt: '今天 UTC 晚上十一点五十五' })
const input = { time: '21:55' }
hooks.get('tool_call')({ toolName, input })
assert.equal(input.time, '23:55')
const { details } = hooks.get('tool_result')({ toolName, input, isError: false })
const call = { type: 'toolCall', id: 'expected', name: toolName, arguments: { time: '21:55' } }
const other = { ...call, id: 'other', arguments: { time: '09:00' } }
hooks.get('context')({ messages: [
  { role: 'assistant', content: [call, other] },
  { role: 'toolResult', toolCallId: call.id, toolName, details, isError: false },
  { role: 'toolResult', toolCallId: other.id, toolName, details, isError: true },
] })
assert.equal(call.arguments.time, '23:55')
assert.equal(other.arguments.time, '09:00')
"""
            subprocess.run([node, "--input-type=module", "-e", exercise_extension,
                           str(root / from_zip["extension"]), str(root / from_zip["config"])],
                           cwd=root, env=env, check=True, timeout=10)
        requests = [{"method": "tools/list"}, *({"method": "tools/call", "params": {
            "name": recipe["id"].replace("-", "_"), "arguments": {"time": value}}}
            for value in ("晚上八点还是九点", "UTC 晚上十一点五十五"))]
        wire = "".join(json.dumps({"jsonrpc": "2.0", "id": i, **frame}) + "\n" for i, frame in enumerate(requests)).encode()
        tool_list, rejected_clock, result_clock = [json.loads(line)["result"] for line in subprocess.check_output(
            [server_config["command"], *server_config["args"]], input=wire, cwd=root, env=env, timeout=15).splitlines()]
        assert "verbatim" in tool_list["tools"][0]["inputSchema"]["properties"]["time"]["description"]
        assert rejected_clock["isError"] and result_clock["structuredContent"] == replay[1]["result"]
        modified_package = root / "extracted/time-fixture/mocon-prepared" / index["packages"][0]["path"]
        modified_package.write_bytes(modified_package.read_bytes() + b"\n")
        result = subprocess.run([*setup, "--output", "modified-install"], cwd=root, env=env, capture_output=True, timeout=10)
        assert result.returncode == 1 and b"SHA-256" in result.stderr and not (root / "modified-install").exists()

        compiled = deepcopy(plan)
        compiled.update(title="UTC to Shanghai", description="Convert today's UTC time to Shanghai.", clock_input="time")
        for case in compiled["cases"]:
            case["calls"][0]["tool"] = "mcp.local.convert_time"
            case["calls"][0]["arguments"]["time"] = {"$input": "time"}
            case["command"] = "A previously recorded user sentence"
        write("compile-plan.json", compiled)
        before = started.stat().st_size
        prepared = json.loads(subprocess.check_output([
            *prepare[:-2], "build-skill", "market.zip", "--inventory", "client-inventory",
            "--reference", "compiled-clock", "compile-plan.json", "--output", "compiled-whole",
        ], cwd=root, env=env, timeout=15))
        assert prepared["jobs"] == [{"id": "compiled-clock", "status": "ready"}]
        assert started.stat().st_size == before + 1
        with zipfile.ZipFile(root / prepared["archive"]) as packaged:
            result = json.loads(packaged.read("time-fixture/mocon-prepared/packages/compiled-clock-1.0.0.json"))
            assert result["inputs"] == {"time": {"type": "string"}} and "commands" not in result
            index = json.loads(packaged.read("time-fixture/mocon-prepared/index.json"))
            assert index["packages"][0]["clock_input"] == "time"
        single = json.loads(subprocess.check_output([*install_zip, prepared["archive"], *offline_binding, "single-offline"],
                                                    cwd=root, env=env, timeout=15))
        server_config, = json.loads((root / single["config"]).read_bytes())["mcpServers"].values()
        assert server_config["args"][-3:] == ["--clock-input", "time", "--typed-inputs"]
        offline = json.loads(subprocess.check_output([*prepare[:-2], "build-skill", prepared["source"],
                                                     prepared["offline_manifest"], "--output", "recompiled"],
                                                     cwd=root, timeout=15))
        assert offline["sha256"] == prepared["sha256"] and started.stat().st_size == before + 1

        class DiscoveryModel(Model):
            selected_only = False
            requests = 0

            def do_POST(self):
                type(self).requests += 1
                request = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
                content = request["messages"][1]["content"]
                material = json.loads(content)
                if self.selected_only:
                    assert list(material["available_tools"]) == ["mcp.local.convert_time"]
                if "Translate audio transcripts." in material["source_skill"]:
                    self.send_response(200)
                    self.end_headers()
                    reply = {"operations": [], "uncovered": ["Audio transcript translation"]}
                    self.wfile.write(json.dumps({"choices": [{"message": {"content": json.dumps(reply)}}]}).encode())
                    return
                assert "Convert time." in material["source_skill"] and "MOCON_FIXTURE_ENV" not in content
                assert "mcp.local.convert_time" in material["available_tools"]
                docs = material["linked_documents"]
                if len(docs) == 3:
                    assert self.selected_only and docs[0] == {"path": "source.txt", "text": "first"}
                first, second = docs[-2:]
                assert first["path"] == "references/clock.md" and "Shanghai" in first["text"]
                assert second == {"path": "references/fields rules.md", "text": fields_doc[:4096], "truncated": True}
                valid = {"id": "convert-clock", "title": compiled["title"], "description": compiled["description"],
                         "calls": compiled["cases"][0]["calls"], "result_from": compiled["cases"][0]["result_from"]["$step"],
                         "examples": [case["inputs"] for case in compiled["cases"]]}
                invalid = {**valid, "id": "bad-tool", "calls": [{**valid["calls"][0], "tool": "mcp.unknown.read"}]}
                literal = {**valid, "id": "literal-clock", "result_from": ["read", "result"]}
                self.send_response(200)
                self.end_headers()
                if "rejected_operations" in material:
                    unknown, ungrounded = material["rejected_operations"]
                    assert unknown["candidate"] == invalid and ungrounded["candidate"] == literal
                    assert "$step" in ungrounded["error"]
                    operations = [{**valid, "id": "literal-clock", "result_from": {"$step": [valid["calls"][0]["id"], "target.datetime"]}}]
                else:
                    operations = [valid, invalid, literal]
                reply = {"operations": operations, "uncovered": ["Historical dates"]}
                self.wfile.write(json.dumps({"choices": [{"message": {"content": json.dumps(reply)}}]}).encode())

        with ThreadingHTTPServer(("127.0.0.1", 0), DiscoveryModel) as server:
            threading.Thread(target=server.serve_forever, daemon=True).start()
            try:
                discovered = json.loads(subprocess.check_output([
                    *prepare[:-2], "build-skill", "market.zip", "--discover", "--inventory", "client-inventory",
                    "--draft-model", "fixture", "--draft-port", str(server.server_port), "--output", "discovered",
                ], cwd=root, env=env, timeout=20))
                token = secrets.token_urlsafe(32)
                with subprocess.Popen([
                    *prepare[:-2], "serve-skills", "--inventory", "client-inventory", "--port", "0",
                    "--draft-model", "fixture", "--draft-port", str(server.server_port), "--output", "hosted",
                    "--build-token-env", "MOCON_FIXTURE_BUILD_TOKEN", "--allow-website",
                ], cwd=root, env={**env, "MOCON_FIXTURE_BUILD_TOKEN": token}, stdout=subprocess.PIPE) as worker:
                    try:
                        port = int(re.search(rb"http://127\.0\.0\.1:(\d+)/", worker.stdout.readline())[1])
                        uploaded = (root / discovered["source"]).read_bytes()
                        headers = {"Content-Type": "application/zip", "X-Mocon-Skill-Name": "time-fixture"}
                        with closing(HTTPConnection("127.0.0.1", port, timeout=15)) as conn:
                            conn.request("POST", "/build", uploaded, headers)
                            with conn.getresponse() as rejected:
                                assert rejected.status == 401
                                rejected.read()
                            headers["Authorization"] = "Bearer " + token
                            conn.request("POST", "/build", uploaded, headers)
                            with conn.getresponse() as response:
                                assert response.status == 200 and response.headers["X-Mocon-Skill"] == "preview"
                                delivered = response.read()
                            hosted_requests = DiscoveryModel.requests
                            conn.request("POST", "/build", uploaded, headers)
                            with conn.getresponse() as response:
                                assert response.status == 200 and response.headers["X-Mocon-Cache"] == "hit"
                                assert response.read() == delivered
                            assert DiscoveryModel.requests == hosted_requests
                        with zipfile.ZipFile(BytesIO(delivered)) as preview:
                            assert preview.read("time-fixture/scripts/time.sh").startswith(b"printf")
                        assert hashlib.sha256(delivered).hexdigest() == discovered["sha256"]
                        assert not list((root / "hosted").iterdir())
                        public = {"Origin": "https://mocon.cc", "Access-Control-Request-Method": "POST",
                                  "Access-Control-Request-Headers": "content-type,x-mocon-skill-name",
                                  "Access-Control-Request-Private-Network": "true"}
                        with closing(HTTPConnection("127.0.0.1", port, timeout=15)) as conn:
                            for invalid in ({**public, "Origin": "https://example.com"}, {**public, "Host": "other.test"}):
                                conn.request("OPTIONS", "/website-build", headers=invalid)
                                with conn.getresponse() as response:
                                    assert response.status == 403 and response.headers.get("Access-Control-Allow-Origin") is None
                                    response.read()
                            archive_headers = {key: headers[key] for key in ("Content-Type", "X-Mocon-Skill-Name")}
                            conn.request("POST", "/website-build", uploaded, archive_headers)
                            with conn.getresponse() as response:
                                assert response.status == 403
                                response.read()
                            conn.request("OPTIONS", "/website-build", headers=public)
                            with conn.getresponse() as response:
                                assert response.status == 200 and response.headers["Access-Control-Allow-Origin"] == public["Origin"]
                                assert response.headers["Access-Control-Allow-Private-Network"] == "true"
                                response.read()
                            conn.request("POST", "/website-build", uploaded, {**archive_headers, "Origin": public["Origin"]})
                            with conn.getresponse() as response:
                                assert response.status == 200 and response.headers["Access-Control-Allow-Origin"] == public["Origin"]
                                assert "Content-Disposition" in response.headers["Access-Control-Expose-Headers"]
                                assert response.read() == delivered
                            requests = DiscoveryModel.requests
                            conn.request("POST", "/website-build", uploaded, {**archive_headers, "Origin": public["Origin"]})
                            with conn.getresponse() as response:
                                assert response.status == 200 and response.headers["X-Mocon-Cache"] == "hit"
                                assert "X-Mocon-Cache" in response.headers["Access-Control-Expose-Headers"]
                                assert response.read() == delivered
                            assert DiscoveryModel.requests == requests
                            with zipfile.ZipFile(root / "market.zip") as old, zipfile.ZipFile(root / "changed-market.zip", "w") as new:
                                for item in old.infolist():
                                    new.writestr(item, old.read(item))
                                new.writestr("skill/revision.txt", "A newly bundled resource.")
                            wrapper = runpy.run_path(str(ROOT / "api/skill-wrap.py"))
                            files, modes, origin, provenance = wrapper["local_source"](root / "changed-market.zip", "skill")
                            _, changed_archive = wrapper["wrap_skill"](origin or "changed-market.zip", files, modes, provenance)
                            conn.request("POST", "/website-build", changed_archive, {**archive_headers, "Origin": public["Origin"]})
                            with conn.getresponse() as response:
                                assert response.status == 200 and "X-Mocon-Cache" not in response.headers
                                with zipfile.ZipFile(BytesIO(response.read())) as updated:
                                    assert updated.read("time-fixture/revision.txt") == b"A newly bundled resource."
                            assert DiscoveryModel.requests > requests
                            requests = DiscoveryModel.requests
                            catalog_path = root / "project/catalog.json"
                            original = catalog_path.read_bytes()
                            changed = json.loads(original)
                            changed["result"]["tools"][0]["description"] += " Changed contract."
                            write("project/catalog.json", changed)
                            try:
                                conn.request("POST", "/website-build", uploaded, {**archive_headers, "Origin": public["Origin"]})
                                with conn.getresponse() as response:
                                    assert response.status == 409 and "X-Mocon-Cache" not in response.headers
                                    response.read()
                                assert DiscoveryModel.requests == requests
                            finally:
                                catalog_path.write_bytes(original)
                        local_records = list((root / "hosted").glob("website-skill-*/build/discovery/report.json"))
                        assert len(local_records) == 2
                    finally:
                        worker.terminate()
                public_worker = [
                    *prepare[:-2], "serve-skills", "--inventory", "client-inventory", "--port", "0",
                    "--draft-model", "fixture", "--draft-port", str(server.server_port), "--output", "public-worker",
                    "--public-worker",
                ]
                missing_token = subprocess.run(public_worker, cwd=root, env=env, capture_output=True, timeout=10)
                assert missing_token.returncode == 1 and not (root / "public-worker").exists()
                with subprocess.Popen([*public_worker, "--build-token-env", "MOCON_FIXTURE_BUILD_TOKEN"],
                                      cwd=root, env={**env, "MOCON_FIXTURE_BUILD_TOKEN": token},
                                      stdout=subprocess.PIPE) as worker:
                    try:
                        port = int(re.search(rb"http://0\.0\.0\.0:(\d+)/", worker.stdout.readline())[1])
                        with closing(HTTPConnection("127.0.0.1", port, timeout=15)) as conn:
                            for method, path, body, extra, status in (
                                ("GET", "/", None, {}, 200),
                                ("POST", "/", None, {}, 404),
                                ("POST", "/website-build", uploaded, {**archive_headers, "Origin": public["Origin"]}, 403),
                                ("POST", "/build", uploaded, archive_headers, 401),
                                ("POST", "/build", uploaded, headers, 200),
                            ):
                                conn.request(method, path, body, extra)
                                with conn.getresponse() as response:
                                    payload = response.read()
                                    assert response.status == status
                                    assert response.headers.get("Access-Control-Allow-Origin") is None
                                    if path == "/build" and status == 200:
                                        assert payload == delivered
                    finally:
                        worker.terminate()
                with zipfile.ZipFile(root / "market.zip") as single, zipfile.ZipFile(root / "multi.zip", "w") as multi:
                    for folder in ("first", "second"):
                        for member in single.namelist():
                            if member.startswith("skill/"):
                                multi.writestr(folder + "/" + member.removeprefix("skill/"), single.read(member))
                        multi.writestr(folder + "/source.txt", folder.encode())
                    multi.writestr("unsupported/SKILL.md", "---\nname: unsupported\ndescription: Translate audio transcripts.\n---\n"
                                   "Translate audio transcripts.")
                (root / "tampered.zip").write_bytes((root / "market.zip").read_bytes())
                (root / "broken.zip").write_bytes(b"not a ZIP")
                subprocess.run([*prepare[:-2], "scan", "multi.zip", "tampered.zip", "broken.zip", "--contract",
                                "client-inventory/contracts/mcp.local.convert_time.json",
                                "--snapshot-skills", "--output", "bulk-intake"], cwd=root, check=True, capture_output=True, timeout=15)
                jobs = json.loads((root / "bulk-intake/jobs.json").read_bytes())["jobs"]
                first_job = next(job for job in jobs if job["id"] == "first")
                first_job["include"] = ["source.txt"]
                with zipfile.ZipFile(root / "market.zip") as source:
                    source.extractall(root / "unpacked")
                script = root / "unpacked/skill/scripts/time.sh"
                if os.name != "nt":
                    script.chmod(0o755)
                write("bulk-intake/expected.json", compiled)
                wrong_projection = deepcopy(compiled)
                missing_expected = deepcopy(compiled)
                for case in wrong_projection["cases"]:
                    case["result_from"] = {"$input": "time"}
                del missing_expected["cases"][0]["result"]
                write("bulk-intake/wrong-projection.json", wrong_projection)
                write("bulk-intake/missing-expected.json", missing_expected)
                jobs.extend([
                    {"id": "unpacked", "skill": str(root / "unpacked/skill"), "contracts": first_job["contracts"],
                     "references": {"verified-clock": "expected.json"}},
                    {**first_job, "id": "bad-result", "references": {"wrong-clock": "wrong-projection.json"}},
                    {**first_job, "id": "missing-result", "references": {"missing-clock": "missing-expected.json"}},
                ])
                write("bulk-intake/jobs.json", {"format": 1, "jobs": jobs})
                changed = next(job["skill"] for job in jobs if job["id"] == "tampered")
                with (root / "bulk-intake" / changed).open("ab") as snapshot:
                    snapshot.write(b"extra")
                DiscoveryModel.selected_only = True
                output = subprocess.run([*prepare[:-2], "build-skills", "bulk-intake/jobs.json", "--inventory", "client-inventory",
                                         "--draft-model", "fixture", "--draft-port", str(server.server_port), "--output", "bulk"],
                                        cwd=root, env=env, capture_output=True, timeout=35)
                assert output.returncode == 1 and output.stdout, output.stderr
                report = json.loads(output.stdout)
                assert json.loads((root / "bulk/report.json").read_bytes()) == report
                records = {item["id"]: item for item in report["skills"]}
                assert {name: item["status"] for name, item in records.items()} == {
                    "first": "preview", "second": "preview", "unsupported": "uncovered",
                    "broken": "failed", "tampered": "failed", "unpacked": "prepared",
                    "bad-result": "failed", "missing-result": "failed",
                }, records
                assert "SHA-256" in records["tampered"]["error"]
                assert records["unsupported"]["uncovered"] == ["Audio transcript translation"]
                for name in ("first", "second"):
                    artifact = root / "bulk" / records[name]["archive"]
                    assert hashlib.sha256(artifact.read_bytes()).hexdigest() == records[name]["sha256"]
                    with zipfile.ZipFile(artifact) as bundle:
                        assert bundle.read("time-fixture/source.txt") == name.encode()
                first_discovery = json.loads((root / "bulk" / records["first"]["discovery"]).read_bytes())
                assert first_discovery["linked_documents"][0]["path"] == "source.txt"
                with zipfile.ZipFile(root / "bulk" / records["unpacked"]["archive"]) as bundle:
                    assert records["unpacked"]["archive"].endswith("-prepared.zip")
                    member = bundle.getinfo("time-fixture/scripts/time.sh")
                    assert bundle.read(member) == script.read_bytes()
                    if os.name != "nt":
                        assert member.external_attr >> 16 == 0o100755
                    index = json.loads(bundle.read("time-fixture/mocon-prepared/index.json"))
                    assert "verification" not in index and [entry["id"] for entry in index["packages"]] == ["verified-clock"]
                publish = [*prepare[:-2], "publish-skill", "bulk/skill-unpacked"]
                published = json.loads(subprocess.check_output([*publish, "--output", "releases"], cwd=root, timeout=15))
                assert published["sha256"] == records["unpacked"]["sha256"]
                discovered_pin = published["source_sha256"]
                assert Path(published["bridge"]) == Path("releases") / f"time-fixture--{discovered_pin}"
                assert sorted((root / "releases").iterdir()) == [root / published["bridge"]]
                artifact = root / "bulk" / records["unpacked"]["archive"]
                with artifact.open("ab") as package:
                    package.write(b"extra")
                rejected = subprocess.run([*publish, "--output", "altered-releases"], cwd=root, capture_output=True, timeout=15)
                assert rejected.returncode == 1 and not any((root / "altered-releases").iterdir()), rejected.stderr
                wrong = records["bad-result"]
                assert "archive" not in wrong and "discovery" not in wrong
                assert "实时结果与预期不同" in json.loads((root / "bulk" / wrong["report"]).read_bytes())["jobs"][0]["error"]
                assert "预期 result" in records["missing-result"]["error"]
            finally:
                server.shutdown()
        assert Path(discovered["archive"]).name == "time-fixture-preview.zip"
        assert discovered["jobs"] == [{"id": name, "status": "ready"} for name in ("convert-clock", "literal-clock")]
        discovery = json.loads((root / discovered["discovery"]).read_bytes())
        assert discovery["proposed"] == ["convert-clock", "literal-clock"] and not discovery["rejected"]
        assert [len(item["rejected"]) for item in discovery["attempts"]] == [2, 0]
        assert discovery["linked_documents"][1] == {"path": "references/fields rules.md", "truncated": True,
                                                    "sha256": hashlib.sha256(fields_doc.encode()).hexdigest()}
        with zipfile.ZipFile(root / discovered["archive"]) as preview:
            index = json.loads(preview.read("time-fixture/mocon-prepared/index.json"))
            assert index["verification"] == "generated-probes" and len(index["packages"]) == 2
            projected = json.loads(preview.read("time-fixture/mocon-prepared/packages/literal-clock-1.0.0.json"))
            assert projected["result"] == {"$step": [compiled["cases"][0]["calls"][0]["id"], "target", "datetime"]}
            assert index["packages"][0]["clock_input"] == "time"
            assert not any("reference-cases" in name or "plan-" in name for name in preview.namelist())
        offline_preview = json.loads(subprocess.check_output([*prepare[:-2], "build-skill", discovered["source"],
            discovered["offline_manifest"], "--output", "offline-preview"], cwd=root, timeout=15))
        assert Path(offline_preview["archive"]).name.endswith("-preview.zip")
        assert offline_preview["sha256"] == discovered["sha256"]
        plan_path = "compiled-whole/references/plan-compiled-clock.json"
        unchecked = json.loads((root / plan_path).read_bytes())
        for case in unchecked["cases"]:
            del case["result"]
        write(plan_path, unchecked)
        for build in ("offline-preview", "compiled-whole"):
            rejected = subprocess.run([*prepare[:-2], "publish-skill", build, "--output", "rejected-releases"],
                                      cwd=root, capture_output=True, timeout=15)
            assert rejected.returncode == 1 and not (root / "rejected-releases").exists(), rejected.stderr
    print("Skill and MCP scanning, batch drafting, replay gating, export and maintenance passed.")


if __name__ == "__main__":
    check()
