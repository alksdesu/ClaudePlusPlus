"""Exercise prompt blocking through a local API and isolated session files."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import tempfile

import test_claude_prompt_guard as probe


PATTERNS = {
    "llm_rnd": "included measures to limit advances",
    "fable_identity": "This iteration of Claude is Claude Fable 5.2",
    "original_games": "Do build original games",
    "security_policy": "Assist with authorized security testing",
}


def digest(path):
    value = hashlib.sha256()
    with path.open("rb") as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            value.update(block)
    return value.hexdigest()


def session_rows(profile):
    rows = []
    for path in profile.rglob("*.jsonl"):
        rows.extend(json.loads(line) for line in path.read_text(encoding="utf-8").splitlines())
    return rows


def messages(rows):
    return {row["uuid"]: row for row in rows if row.get("type") in ("user", "assistant")}


def snapshots(rows):
    return [row["attachment"] for row in rows if row.get("type") == "attachment"
            and row.get("attachment", {}).get("type") in ("prompt_snapshot", "cpp_snapshot_v1")]


def main():
    parser = argparse.ArgumentParser(description="在隔离目录和本机模拟接口验收提示词屏蔽")
    parser.add_argument("--original", required=True, type=Path)
    parser.add_argument("--patched", required=True, type=Path)
    parser.add_argument("--snapshot-type", default="cpp_snapshot_v1")
    parser.add_argument("--snapshot-stamp")
    parser.add_argument("--report", type=Path)
    options = parser.parse_args()
    original = options.original.resolve(strict=True)
    patched = options.patched.resolve(strict=True)
    assert original != patched
    before = {path: digest(path) for path in (original, patched)}
    results = []
    checks = []
    # Windows 会话路径还会包含工作目录的编码，长前缀可能触及 MAX_PATH。
    prefix = "cpp-" if os.name == "nt" else "claudepp-promptblock-test-"
    with tempfile.TemporaryDirectory(prefix=prefix) as temporary:
        probe.ROOT = Path(temporary)

        def run(binary, label, source, blocked, **kwargs):
            result = probe.run(binary, label, source, model="claude-fable-5-2",
                               entrypoint="claude-desktop-3p", system_patterns=PATTERNS, **kwargs)
            probe.check(result, not blocked)
            assert all(all(present == (not blocked) for present in request["patterns"].values())
                       for request in result["requests"]), result
            results.append(result)
            return result

        for source in ("client_data", "growthbook"):
            run(original, "original-" + source, source, False)
            run(patched, "patched-" + source, source, True)
        for shape, value in (("string", probe.MARKER), ("model-effort", {"*": {"*": probe.MARKER}})):
            for label, binary, blocked in (("original", original, False), ("patched", patched, True)):
                run(binary, label + "-brook-" + shape, "client_data", blocked,
                    remote_key="tengu_brook_heron", remote_value=value)
        for label, binary in (("original", original), ("patched", patched)):
            result = probe.run(binary, label + "-haiku", "none", model="claude-haiku-5-5",
                               entrypoint="claude-desktop-3p")
            probe.check(result, False, guidance=True)
            results.append(result)
        profile = "resume"
        profile_path = probe.ROOT / ("profile-" + profile)
        first = run(original, "original-persist", "client_data", False, profile=profile, persist=True)
        assert first["session_id"]
        rows = session_rows(profile_path)
        prior_messages = messages(rows)
        old_snapshots = snapshots(rows)
        assert prior_messages and old_snapshots
        snapshot_counts = [len(old_snapshots)]
        for attempt in range(2):
            run(patched, "patched-resume-" + str(attempt), "client_data", True,
                profile=profile, persist=True, resume=first["session_id"])
            rows = session_rows(profile_path)
            current_messages = messages(rows)
            assert all(current_messages.get(key) == value for key, value in prior_messages.items())
            current_snapshots = snapshots(rows)
            assert current_snapshots[:len(old_snapshots)] == old_snapshots
            assert current_snapshots[-1]["type"] == options.snapshot_type
            if options.snapshot_stamp:
                assert current_snapshots[-1].get(options.snapshot_stamp) == 1
            if options.snapshot_type == "cpp_snapshot_v1":
                assert len(current_snapshots) > snapshot_counts[-1]
            snapshot_counts.append(len(current_snapshots))
            prior_messages = current_messages
        if options.snapshot_type == "cpp_snapshot_v1":
            checks.append({"check": "aot_snapshot_rebuilt_on_each_resume",
                           "snapshot_counts": snapshot_counts, "passed": True})
        checks.append({"check": "snapshots_refreshed_and_messages_preserved", "passed": True})
        run(original, "original-restored-resume", "client_data", bool(options.snapshot_stamp),
            profile=profile, persist=True, resume=first["session_id"])
        assert all(messages(session_rows(profile_path)).get(key) == value
                   for key, value in prior_messages.items())
    assert all(digest(path) == value for path, value in before.items())
    checks.append({"check": "input_binaries_unchanged", "passed": True})
    report = {"requests": results, "checks": checks, "passed": True}
    if options.report:
        options.report.write_text(json.dumps(report, ensure_ascii=False, indent=2), encoding="utf-8")
    print(f"PASS: {len(results)} runtime cases, {len(checks)} integrity checks")


if __name__ == "__main__":
    main()
