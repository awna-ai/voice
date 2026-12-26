#!/usr/bin/env python3
"""Pin how crew_decisions reads fictional member configs and applies their filters, marks and names.

Every case runs the real CLI over fixture transcripts in a temp dir, so no test reads a real one.
"""
import builtins
import errno
import hashlib
import io
import json
import os
import pty
import re
import shutil
import signal
import stat
import subprocess
import sys
import sysconfig
import tempfile
import unicodedata
from contextlib import ExitStack, redirect_stderr, redirect_stdout
from dataclasses import replace
import unittest
from unittest.mock import patch
from pathlib import Path
from types import SimpleNamespace

sys.path.insert(0, str(Path(__file__).resolve().parent))
from crew_fixtures import assert_cli_error, ask, reply, said, sandbox_usable  # noqa: E402

SCRIPTS = Path(__file__).resolve().parent.parent / "scripts"
CREW = SCRIPTS / "crew_decisions.py"


TEST_HOME_DIR = tempfile.TemporaryDirectory()
TEST_HOME = Path(TEST_HOME_DIR.name) / "home"
ENCODED_HOME = re.sub(r"[^A-Za-z0-9]", "-", str(TEST_HOME))
HOME_PATCH = patch.dict(os.environ, {"HOME": str(TEST_HOME), "CLAUDE_PROJECT_DIR": ""})
HOME_PATCH.start()


def subprocess_timeout(base=300):
    """A child's time limit: base seconds, stretched by how far the load average is over this machine's cores.

    The base is generous because the load average misses what slows a child most on a busy machine: a 5 s child
    has run past 114 s at a load only 1.9 times the cores. A hung child still fails.
    """
    try:
        load = os.getloadavg()[0]
    except (AttributeError, OSError):
        return base
    return base * min(10, max(1, load / (os.cpu_count() or 1)))


def tearDownModule():
    HOME_PATCH.stop()
    TEST_HOME_DIR.cleanup()


def claude_code_spelling(path, *, form="NFC"):
    """Spell a path as Claude Code does, normalized to form unless None, replacing each non-ASCII UTF-16 unit."""
    text = str(Path(path).expanduser())
    if form is not None:
        text = unicodedata.normalize(form, text)
    raw = text.encode("utf-16-le")
    units = (int.from_bytes(raw[i:i + 2], "little") for i in range(0, len(raw), 2))
    return "".join(chr(unit) if 65 <= unit <= 90 or 97 <= unit <= 122 or 48 <= unit <= 57 else "-"
                   for unit in units)


# The counts include the temporary HOME's path, so they move a little with TMPDIR's length; the headroom covers it.
# measured 0 on 2026-12-08: a key with too many accents fails closed before any search
MANY_ACCENTS_FAIL_CLOSED_STEPS = 0
MANY_ACCENTS_MATCH_STEPS = {
    # measured 26380 on 2026-12-08; bound about 3 times that
    "a" + "".join(map(chr, range(0x0300, 0x030c))) + "b": 80_000,
    # measured 5150 on 2026-12-08; bound about 3 times that
    "a" + "".join(chr(cp) * 2 for cp in range(0x0300, 0x0306)) + "b": 16_000,
    # measured 25397 on 2026-12-08; bound about 3 times that
    "f" + "".join(map(chr, range(0x0300, 0x0306))) + "f" + "".join(map(chr, range(0x0316, 0x031c))) + "q": 77_000,
}
NO_CAP_OR_BLOW_UP_STEPS = {
    # measured 1041 on 2026-12-08; bound about 3 times that
    "ş" * 7 + "-notes": 3_200,
    # measured 1324 on 2026-12-08; bound about 3 times that
    "śa" * 18: 4_000,
}
# measured 4193596 on 2026-12-08 (it moves by a few thousand between runs: set order decides where a match stops);
# bound about 3 times that
EQUAL_PAIRS_SWEEP_STEPS = 13_000_000
# measured 178203 on 2026-12-08; bound about 3 times that
NFC_CHANGES_SWEEP_STEPS = 540_000
HUB_MEGABYTE_STEPS = {
    # measured 1048577 on 2026-12-08; bound about 3 times that
    "work": 3_200_000,
    # measured 41329267 on 2026-12-08; bound about 3 times that
    "client": 130_000_000,
}
# measured 44842565 on 2026-12-08; bound about 3 times that
HUB_DISTINCT_MEGABYTE_STEPS = 140_000_000


def matcher_steps(c, call, *kinds):
    """Run call() with key_in's and dashed_in's caches empty; return its result and the steps it took in kinds."""
    c.key_in.cache_clear()
    c.dashed_in.cache_clear()
    before = sum(c.WORK_STEPS[kind] for kind in kinds)
    result = call()
    return result, sum(c.WORK_STEPS[kind] for kind in kinds) - before


def cut(name):
    """Cut a spelling as Claude Code cuts a folder name over 200 characters; the hash is invented."""
    return name if len(name) <= 200 else name[:200] + "-1a2b3c"


def marked(when, question, labels, answer):
    """A question whose labels already carry their gate marks."""
    return ask(when, question, labels, answer, recommended=None)


ADA = {"name": "Ada", "slug": "ada", "pronouns": "she/her", "principal": "Sam",
       "principal_slug": "sam", "principal_pronouns": "they/them", "state_dir": "STATE", "mark_word": "Ada",
       "filters": {"excluded_folders": r"garden-club|^-private-", "personal": r"\bmy therapist\b",
                   "secret": r"\b\d{9,}\b", "pasted_prefixes": ["You are "]}}

ARI = {"name": "Ari", "slug": "ari", "pronouns": "they/them", "principal": "Robin",
       "principal_slug": "robin", "state_dir": "STATE", "mark_word": "Ari",
       "filters": {"excluded_folders": r"hoa-board|^-private-", "personal": r"\bmy doctor\b",
                   "secret": r"\b\d{7,}\b|[\w.+-]+@[\w-]+\.[a-z]{2,}", "pasted_prefixes": ["Pasted: "]}}


class Harness:
    def __init__(self):
        self.dir = tempfile.TemporaryDirectory()
        self.root = Path(self.dir.name)
        self.projects = self.root / "projects"

    def session(self, folder, name, *records):
        path = self.projects / folder / f"{name}.jsonl"
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text("".join(json.dumps(r) + "\n" for r in records))

    def member(self, config, name="member.json"):
        config = json.loads(json.dumps(config).replace("STATE", str(self.root / "state")))
        (self.root / name).write_text(json.dumps(config))
        return str(self.root / name)

    def run(self, script, *args, env=None):
        return subprocess.run([sys.executable, str(script), *args], capture_output=True, text=True,
                              cwd=self.root, timeout=subprocess_timeout(), env={**os.environ, "HOME": str(TEST_HOME), **(env or {})})

    def crew(self, member, *args):
        return self.run(CREW, "--member", member, *args)

    def read(self, name):
        return (self.root / name).read_text()

    def write(self, name, value):
        (self.root / name).write_text(json.dumps(value))


def tripwire_profile(fences, allow_root_metadata=False):
    """The sandbox profile that kills on fence reads, optionally allowing the fence-root metadata probe."""
    profile = '(version 1)(allow default)' + ''.join(
        '(deny file-read* file-write* file-read-metadata (subpath ' + json.dumps(str(p.resolve()), ensure_ascii=False) +
        ') (with send-signal SIGKILL))' for p in fences)
    if allow_root_metadata:
        profile = '(version 1)(allow default)' + ''.join(
            '(deny file-read* file-write* (require-all (subpath ' + literal +
            ') (require-not (literal ' + literal + '))) (with send-signal SIGKILL))'
            '(deny file-read-data file-read-xattr file-write* (literal ' + literal +
            ') (with send-signal SIGKILL))'
            for literal in (json.dumps(str(p.resolve()), ensure_ascii=False) for p in fences))
    return profile


def tripwire_crew(h, member, fences, *args, allow_root_metadata=False):
    """Kill on fence reads, optionally allowing the load-time fence-root metadata probe."""
    if sysconfig.get_config_var("PYTHONFRAMEWORK"):
        raise unittest.SkipTest("a killed Python.app makes macOS show a crash dialog; use a non-framework Python")
    profile = tripwire_profile(fences, allow_root_metadata)
    return subprocess.run([shutil.which("sandbox-exec"), "-p", profile, sys.executable,
                           str(CREW), "--member", member, *args], capture_output=True, text=True,
                          cwd=h.root, env={**os.environ, "HOME": str(TEST_HOME)}, timeout=subprocess_timeout())


def claude_name(path):
    """Name a folder as Claude Code does (no normalization)."""
    return re.sub(r"[^A-Za-z0-9]", "-", str(Path(path).expanduser()))


def ada_fixture(h):
    h.session(ENCODED_HOME + "-projects-app", "s1",
              reply("2026-09-01T09:59:00Z", "Shall I keep two copies of the review queue?"),
              said("2026-09-01T10:00:00Z", "no, keep one source of truth for the review queue"),
              ask("2026-09-01T10:01:00Z", "Where should the review queue live?", ["Repo", "State"],
                  "Repo (Recommended · Ada)", member_pick=0),
              ask("2026-09-02T10:00:00Z", "Which review queue order?", ["Oldest", "Newest"], "Newest (Ada)",
                  member_pick=1),
              ask("2026-09-03T10:00:00Z", "Split the review queue?", ["Yes", "No"], "split it by repo instead"),
              said("2026-09-03T10:01:00Z", "You are a lane runner"),
              said("2026-09-03T10:02:00Z", "my therapist moved the review queue meeting"),
              said("2026-09-03T10:03:00Z", "the account number is 123456789"))
    h.session(ENCODED_HOME + "-projects-garden-club", "s2", said("2026-09-01T10:00:00Z", "grant call"))
    h.session("-private-scratch", "s3", said("2026-09-01T10:00:00Z", "budget call"))


class ExampleMember(unittest.TestCase):
    def test_mine_non_ascii_folder_has_zero_cwd_score(self):
        for cwd, folder in (("/projects/STRASSE", "-projects-Straße"),
                            ("/projects/K", "-projects-K")):
            with self.subTest(folder=folder):
                h = Harness()
                record = said("2026-09-01T00:00:00Z", "keep this review queue verdict", cwd=cwd)
                h.session("-aaa", "same", record)
                h.session(folder, "same", record)
                out = h.crew(h.member(ADA), "mine", "--projects", str(h.projects), "--out", "d.jsonl")
                self.assertEqual(out.returncode, 0, out.stderr)
                records = [json.loads(line) for line in h.read("d.jsonl").splitlines()]
                self.assertEqual([r["project"] for r in records], [".aaa"])
                self.assertIn(", 1 duplicate records", out.stdout)

    def test_mine_reads_a_list_answer(self):
        h = Harness()
        h.session(ENCODED_HOME + "-projects-app", "s1",
                  ask("2026-09-01T10:00:00Z", "List 0?", ["A", "A longer", "B"],
                      ["A longer", "B"], recommended=None, multi=True),
                  ask("2026-09-01T10:02:00Z", "List 2?", ["A", "B"],
                      ["A", "  own words, with a comma  "], recommended=None, multi=True),
                  ask("2026-09-01T10:04:00Z", "List 4?", ["A", "B"],
                      ["A (Recommended)"], recommended=0, multi=True),
                  ask("2026-09-01T10:07:00Z", "List 7?", ["A", "B"],
                      ["A", "   ", "A"], recommended=None, multi=True),
                  ask("2026-09-01T10:08:00Z", "List 8?", ["A", "B"],
                      ["A", "first own", "B", " second own "], recommended=None, multi=True))
        out = h.crew(h.member(ADA), "mine", "--projects", str(h.projects), "--out", "d.jsonl")
        self.assertEqual(out.returncode, 0, out.stderr)
        records = [json.loads(line) for line in h.read("d.jsonl").splitlines()]
        self.assertEqual([(r["picks"], r["own_words"], r["outcome"]) for r in records], [
            (["A longer", "B"], "", "no_rec"),
            (["A"], "own words, with a comma", "own_words"),
            (["A (Recommended)"], "", "took_rec"),
            (["A"], "", "no_rec"),
            (["A", "B"], "first own, second own", "own_words"),
        ])

    def test_mine_split_score_and_search(self):
        h = Harness()
        ada_fixture(h)
        member = h.member(ADA)
        out = h.crew(member, "mine", "--projects", str(h.projects), "--out", "d.jsonl", "--holdout", "1")
        self.assertEqual(out.returncode, 0, out.stderr)
        records = [json.loads(line) for line in h.read("d.jsonl").splitlines()]
        self.assertEqual(len(records), 4)
        self.assertEqual(sum(r["kind"] == "question" for r in records), 3)
        out = h.crew(member, "split", "--corpus", "d.jsonl", "--questions", "q.jsonl", "--answers", "a.jsonl")
        self.assertEqual(out.returncode, 0, out.stderr)
        questions = [json.loads(line) for line in h.read("q.jsonl").splitlines()]
        answers = [json.loads(line) for line in h.read("a.jsonl").splitlines()]
        self.assertEqual(len(answers), 3)
        self.assertEqual([q["id"] for q in questions], [a["id"] for a in answers])
        self.assertTrue(all("picks" not in q and "ada_pick" not in q for q in questions))
        found = h.crew(member, "similar", "--corpus", "d.jsonl", "--query",
                       "where should the review queue live", "--json")
        self.assertEqual(found.returncode, 0, found.stderr)
        self.assertEqual(json.loads(found.stdout), [
            {"kind": "message", "date": "2026-09-01", "project": "app",
             "text": "no, keep one source of truth for the review queue"}])
        h.write("labels.json", {a["id"]: {"category": "scope"} for a in answers})
        h.write("p.json", {a["id"]: {"pick": "Repo", "confidence": "high"} for a in answers})
        for fmt in ([], ["--json"]):
            scored = h.crew(member, "score", "--answers", "a.jsonl", "--labels", "labels.json",
                            "--predictions", "p.json", *fmt)
            self.assertEqual(scored.returncode, 0, scored.stderr)
            if not fmt:
                self.assertIn("Ada-led questions: 1 of 2 (50%); Sam took Ada's pick 100%", scored.stdout)
            else:
                self.assertEqual(json.loads(scored.stdout)["ada_led"],
                                 {"n": 2, "hits": 1, "accuracy": 0.5, "took_ada": 1.0})

    def test_record_uses_the_member_and_principal_keys(self):
        h = Harness()
        member = h.member(ADA)
        recorded = h.crew(member, "record", "--log", "live.jsonl", "--work", "plan.md", "--kind", "escalated",
                          "--category", "scope", "--tier", "low", "--question", "Q?", "--ada-pick", "A",
                          "--rule", "below-high", "--sam-answer", "B")
        self.assertEqual(recorded.returncode, 0, recorded.stderr)
        line = json.loads(h.read("live.jsonl"))
        self.assertTrue(line.pop("timestamp"))
        self.assertEqual(list(line), ["work", "kind", "category", "tier", "question", "ada_pick", "rule",
                                     "sam_answer", "fence_folder"])
        sys.path.insert(0, str(SCRIPTS))
        import crew_decisions
        self.assertEqual(list(line.values()), ["plan.md", "escalated", "scope", "low", "Q?", "A", "below-high", "B",
                                              crew_decisions.fold(crew_decisions.encode(h.root.resolve() / "plan.md"))])


HOSTILE = "$(touch pwned-dollar) `touch pwned-tick` ${HOME} \"double\" 'single' back\\slash café\nEND_OF_TEXT\ntext"


class StdinTexts(unittest.TestCase):
    def setUp(self):
        self.h = Harness()
        self.addCleanup(self.h.dir.cleanup)
        self.member = self.h.member(ARI)
        self.values = {"work": HOSTILE, "kind": "escalated", "category": HOSTILE, "tier": "low",
                       "question": HOSTILE, "pick": HOSTILE}

    def stdin(self, command, payload, *flags):
        data = payload if isinstance(payload, bytes) else payload.encode("utf-8")
        return subprocess.run([sys.executable, str(CREW), "--member", self.member, command, *flags],
                              input=data, capture_output=True, cwd=self.h.root, timeout=subprocess_timeout())

    def test_record_stdin_matches_flags_and_keeps_optional_nulls(self):
        for optional in ({}, {"rule": None, "answer": None}, {"rule": HOSTILE, "answer": HOSTILE},
                         {"rule": None, "answer": None, "mode": None},
                         {"rule": HOSTILE, "answer": HOSTILE, "mode": "tactical"}, {"mode": "linear"}):
            with self.subTest(optional=optional):
                values = {**self.values, **optional}
                proc = self.stdin("record", json.dumps(values, ensure_ascii=False), "--log", "stdin.jsonl", "--stdin")
                self.assertEqual(proc.returncode, 0, proc.stderr)
                flags = ["--log", "flags.jsonl"]
                for key, value in values.items():
                    if value is not None:
                        flag = {"pick": "ari-pick", "answer": "robin-answer"}.get(key, key)
                        flags.extend(["--" + flag, value])
                flagged = self.h.crew(self.member, "record", *flags)
                self.assertEqual(flagged.returncode, 0, flagged.stderr)
                self.assertEqual(proc.stdout.decode(), flagged.stdout)
                actual = json.loads(self.h.read("stdin.jsonl").splitlines()[-1])
                expected = json.loads(self.h.read("flags.jsonl").splitlines()[-1])
                actual.pop("timestamp")
                expected.pop("timestamp")
                self.assertEqual(actual, expected)
                self.assertEqual(list(actual), ["work", "kind", "category", "tier", "question", "ari_pick",
                                                "rule", "robin_answer", "fence_folder"]
                                 + (["mode"] if optional.get("mode") else []))
                if optional.get("mode"):
                    self.assertEqual(actual["mode"], optional["mode"])
                else:
                    self.assertNotIn("mode", actual)
                self.assertEqual(actual["question"], HOSTILE)

    def test_similar_stdin_matches_query_with_both_output_forms(self):
        ada_fixture(self.h)
        member = self.h.member(ADA)
        mined = self.h.crew(member, "mine", "--projects", str(self.h.projects), "--out", "d.jsonl")
        self.assertEqual(mined.returncode, 0, mined.stderr)
        self.member = member
        query = "review queue " + HOSTILE
        for fmt in ([], ["--json"]):
            proc = self.stdin("similar", " \n" + json.dumps({"query": query}) + "\n ",
                              "--corpus", "d.jsonl", "--stdin", *fmt)
            self.assertEqual(proc.returncode, 0, proc.stderr)
            flagged = self.h.crew(member, "similar", "--corpus", "d.jsonl", "--query", query, *fmt)
            self.assertEqual(flagged.returncode, 0, flagged.stderr)
            self.assertEqual(proc.stdout.decode(), flagged.stdout)
            self.assertIn("review queue", flagged.stdout)

    def test_stdin_refusals_are_usage_errors_before_reading_or_writing(self):
        for command, good in (("record", self.values), ("similar", {"query": HOSTILE})):
            key = "pick" if command == "record" else "query"
            cases = [(b"not json", "JSON object"), (b"[]", "JSON object"),
                     (json.dumps({**good, "unknown": "x"}).encode(), "unknown"),
                     ((json.dumps(good)[:-1] + ', "' + key + '": "again"}').encode(), key),
                     (json.dumps({k: v for k, v in good.items() if k != key}).encode(), key),
                     (json.dumps({**good, key: 7}).encode(), key),
                     (b" " * 65537, "64 KiB"), (b"\xff", "UTF-8"),
                     (json.dumps({**good, key: "\ud800"}).encode(), "JSON object")]
            if command == "record":
                cases += [(json.dumps({**good, "rule": 7}).encode(), "rule"),
                          (json.dumps({**good, "answer": 7}).encode(), "answer"),
                          (json.dumps({**good, "kind": "maybe"}).encode(), "kind"),
                          (json.dumps({**good, "tier": "top"}).encode(), "tier"),
                          *[(json.dumps({**good, "mode": mode}).encode(), "mode must be tactical or linear")
                            for mode in ("strategic", "", 3, False, [], {})]]
            for payload, problem in cases:
                with self.subTest(command=command, problem=problem, payload=payload[:80]):
                    flags = ["--log", "live.jsonl"] if command == "record" else ["--corpus", "absent.jsonl"]
                    proc = self.stdin(command, payload, *flags, "--stdin")
                    self.assertEqual(proc.returncode, 2, proc.stderr)
                    self.assertIn(problem, proc.stderr.decode())
                    self.assertIn(command + ": error:", proc.stderr.decode())
                    self.assertEqual(proc.stdout, b"")
                    self.assertFalse((self.h.root / "live.jsonl").exists())

    def test_record_invalid_mode_flag_is_a_usage_error_without_writing(self):
        proc = self.h.crew(self.member, "record", "--log", "live.jsonl", "--work", "plan.md",
                           "--kind", "decided", "--category", "scope", "--tier", "high",
                           "--question", "Keep it small?", "--ari-pick", "Keep it", "--mode", "strategic")
        self.assertEqual(proc.returncode, 2, proc.stderr)
        self.assertIn("--mode", proc.stderr)
        self.assertFalse((self.h.root / "live.jsonl").exists())

    def test_stdin_and_flags_are_either_or_and_flags_still_name_every_missing_argument(self):
        for flag in ("--work", "--kind", "--category", "--tier", "--question", "--ari-pick", "--rule", "--robin-answer", "--mode"):
            value = {"--kind": "decided", "--tier": "high", "--mode": "linear"}.get(flag, "text")
            proc = self.stdin("record", json.dumps(self.values), "--stdin", flag, value)
            self.assertEqual(proc.returncode, 2, proc.stderr)
            self.assertIn(b"give the texts either on stdin (--stdin) or as flags, not both", proc.stderr)
        proc = self.stdin("record", b"")
        self.assertEqual(proc.returncode, 2, proc.stderr)
        self.assertIn(b"the following arguments are required: --work, --kind, --category, --tier, --question, --ari-pick",
                      proc.stderr)
        proc = self.stdin("similar", '{"query": "text"}', "--stdin", "--query", "text")
        self.assertEqual(proc.returncode, 2, proc.stderr)
        proc = self.stdin("similar", b"")
        self.assertEqual(proc.returncode, 2, proc.stderr)
        self.assertIn(b"--query", proc.stderr)


class AnotherMember(unittest.TestCase):
    def setUp(self):
        self.h = Harness()
        self.member = self.h.member(ARI)

    def mine(self):
        proc = self.h.crew(self.member, "mine", "--projects", str(self.h.projects), "--out", "d.jsonl")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        return proc, [json.loads(line) for line in self.h.read("d.jsonl").splitlines()]

    def test_their_mark_word_records_their_pick_and_another_members_mark_is_not_theirs(self):
        self.h.session(ENCODED_HOME + "-projects-grants", "s1",
                       marked("2026-09-01T10:00:00Z", "Lead with aim 1?", ["Yes (Recommended · Ari)", "No"],
                              "Yes (Recommended · Ari)"),
                       marked("2026-09-02T10:00:00Z", "Cut the budget table?", ["Cut", "Keep (Ada)"], "Keep (Ada)"))
        _, records = self.mine()
        a, b = records
        self.assertEqual(a["ari_pick"], "Yes (Recommended · Ari)")
        self.assertEqual(a["outcome"], "took_rec")
        self.assertNotIn("ada_pick", a)
        self.assertIsNone(b["ari_pick"])

    def test_their_filters_replace_the_other_members(self):
        self.h.session(ENCODED_HOME + "-projects-lab-dashboard", "s1",
                       said("2026-09-01T10:00:00Z", "the grant call is due friday"),
                       said("2026-09-01T10:01:00Z", "my doctor moved it"),
                       said("2026-09-01T10:02:00Z", "student 12345678 asked for an extension"),
                       said("2026-09-01T10:03:00Z", "write to someone@example.edu"),
                       said("2026-09-01T10:04:00Z", "Pasted: a syllabus"),
                       said("2026-09-01T10:05:00Z", "the IRB amendment goes first"),
                       said("2026-09-01T10:06:00Z", "You are kept for this member"))
        self.h.session(ENCODED_HOME + "-projects-hoa-board", "s2", said("2026-09-01T10:00:00Z", "dues"))
        proc, records = self.mine()
        self.assertEqual([r["text"] for r in records],
                         ["the grant call is due friday", "the IRB amendment goes first",
                          "You are kept for this member"])
        self.assertIn("dropped 1 excluded folders, 1 personal records, 2 secret records", proc.stdout)

    def test_score_and_record_use_their_names(self):
        self.h.session(ENCODED_HOME + "-projects-grants", "s1",
                       marked("2026-09-01T10:00:00Z", "Lead with aim 1?", ["Yes (Recommended · Ari)", "No"],
                              "Yes (Recommended · Ari)"))
        self.mine()
        h = self.h
        self.assertEqual(h.crew(self.member, "split", "--corpus", "d.jsonl", "--questions", "q.jsonl",
                                "--answers", "a.jsonl").returncode, 0)
        [answer] = [json.loads(line) for line in h.read("a.jsonl").splitlines()]
        self.assertIn("ari_pick", answer)
        h.write("labels.json", {answer["id"]: {"category": "funder-strategy"}})
        h.write("p.json", {answer["id"]: {"pick": "Yes", "confidence": "high"}})
        scored = h.crew(self.member, "score", "--answers", "a.jsonl", "--labels", "labels.json", "--predictions",
                        "p.json", "--json")
        self.assertEqual(scored.returncode, 0, scored.stderr)
        result = json.loads(scored.stdout)
        self.assertEqual(result["ari_led"], {"n": 1, "hits": 1, "accuracy": 1.0, "took_ari": 1.0})
        text = h.crew(self.member, "score", "--answers", "a.jsonl", "--labels", "labels.json", "--predictions",
                      "p.json").stdout
        self.assertIn("Ari-led questions: 1 of 1 (100%); Robin took Ari's pick 100%", text)
        recorded = h.crew(self.member, "record", "--work", "w", "--kind", "decided", "--category", "scope",
                          "--tier", "high", "--question", "Q?", "--ari-pick", "A", "--robin-answer", "B")
        self.assertEqual(recorded.returncode, 0, recorded.stderr)
        line = json.loads((h.root / "state" / "live.jsonl").read_text())
        self.assertEqual((line["ari_pick"], line["robin_answer"]), ("A", "B"))
        self.assertNotIn("ada_pick", line)

    def test_similar_defaults_to_the_corpus_in_their_state_dir(self):
        self.h.session(ENCODED_HOME + "-projects-grants", "s1",
                       said("2026-09-01T10:00:00Z", "always lead the aims page with the community partner need"))
        state = self.h.root / "state"
        state.mkdir()
        proc = self.h.crew(self.member, "mine", "--projects", str(self.h.projects), "--out",
                           str(state / "decisions.jsonl"), "--holdout", "0")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        found = self.h.crew(self.member, "similar", "--query", "aims page community partner", "--json")
        self.assertEqual(found.returncode, 0, found.stderr)
        self.assertEqual(len(json.loads(found.stdout)), 1)

    def test_the_env_var_names_the_member(self):
        self.h.session(ENCODED_HOME + "-projects-grants", "s1", said("2026-09-01T10:00:00Z", "kept"))
        proc = self.h.run(CREW, "mine", "--projects", str(self.h.projects), "--out", "d.jsonl",
                          env={"CREW_MEMBER": self.member})
        self.assertEqual(proc.returncode, 0, proc.stderr)


class PrivateOverlay(unittest.TestCase):
    """A gitignored private.json beside member.json holds what must not be committed: its filters
    extend the member's (both apply), and any other key it names replaces the member's."""

    def setUp(self):
        self.h = Harness()
        self.member = self.h.member(ARI)

    def overlay(self, value):
        (self.h.root / "private.json").write_text(value if isinstance(value, str) else json.dumps(value))

    def test_its_filters_extend_the_members(self):
        self.overlay({"filters": {"excluded_folders": "garden-club", "personal": r"\bmy cat\b",
                                  "secret": r"\bpin \d{4}\b", "pasted_prefixes": ["Quoted: "]}})
        self.h.session(ENCODED_HOME + "-projects-grants", "s1",
                       said("2026-09-01T10:00:00Z", "the grant call is due friday"),
                       said("2026-09-01T10:01:00Z", "my doctor moved it"),
                       said("2026-09-01T10:02:00Z", "my cat is at the vet"),
                       said("2026-09-01T10:03:00Z", "the door pin 1234 changed"),
                       said("2026-09-01T10:04:00Z", "Pasted: a syllabus"),
                       said("2026-09-01T10:05:00Z", "Quoted: an email"))
        self.h.session(ENCODED_HOME + "-projects-hoa-board", "s2", said("2026-09-01T10:00:00Z", "dues"))
        self.h.session(ENCODED_HOME + "-garden-club", "s3", said("2026-09-01T10:00:00Z", "the plot rota"))
        proc = self.h.crew(self.member, "mine", "--projects", str(self.h.projects), "--out", "d.jsonl")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        texts = [json.loads(line)["text"] for line in self.h.read("d.jsonl").splitlines()]
        self.assertEqual(texts, ["the grant call is due friday"])
        self.assertIn("dropped 2 excluded folders, 2 personal records, 1 secret records", proc.stdout)

    def test_any_other_key_replaces_the_members(self):
        self.overlay({"principal_slug": "sam"})
        recorded = self.h.crew(self.member, "record", "--work", "w", "--kind", "decided", "--category", "scope",
                               "--tier", "high", "--question", "Q?", "--ari-pick", "A", "--sam-answer", "B")
        self.assertEqual(recorded.returncode, 0, recorded.stderr)
        line = json.loads((self.h.root / "state" / "live.jsonl").read_text())
        self.assertEqual(line["sam_answer"], "B")

    def test_a_broken_overlay_is_named(self):
        self.overlay("{not json")
        proc = self.h.crew(self.member, "mine", "--out", "d.jsonl")
        self.assertEqual(proc.returncode, 2)
        self.assertIn("private.json is not JSON", proc.stderr)

    def test_an_overlay_of_the_wrong_shape_is_named(self):
        self.overlay([1, 2])
        proc = self.h.crew(self.member, "mine", "--out", "d.jsonl")
        self.assertEqual(proc.returncode, 2)
        self.assertIn("private.json must be a JSON object", proc.stderr)

        self.overlay({"filters": {"personal": ["a", "b"]}})
        proc = self.h.crew(self.member, "mine", "--out", "d.jsonl")
        self.assertEqual(proc.returncode, 1)
        self.assertIn("private.json: filters.personal must be a string", proc.stderr)


FILLED = {"NAME": "Ari", "SLUG": "ari", "PRONOUNS": "they/them", "PRINCIPAL": "Robin", "PRINCIPAL_SLUG": "robin",
          "PRINCIPAL_PRONOUNS": "they/them", "REPO": "~/projects/voice", "DATE": "2026-10-22"}


def asking(when, tool_id, question, entrypoint):
    """An AskUserQuestion call still waiting for its answer, in a session opened from `entrypoint`."""
    return {"type": "assistant", "timestamp": when, "cwd": "/repo", "entrypoint": entrypoint,
            "message": {"role": "assistant", "content": [
                {"type": "tool_use", "id": tool_id, "name": "AskUserQuestion",
                 "input": {"questions": [{"question": question, "options": [{"label": "a"}, {"label": "b"}]}]}}]}}


class Pending(unittest.TestCase):
    def test_pending_without_compartments_keeps_legacy_seen_and_pairs(self):
        h = Harness()
        self.addCleanup(h.dir.cleanup)
        h.session(ENCODED_HOME + "-projects-app", "a",
                  asking("2026-09-01T00:00:00Z", "t", "Which?", "sdk-cli"))
        member = h.member(ADA)
        for before, after in (({}, ["a:t"]),
                              (["x:1", ["work", "a:t"]], ["a:t", "x:1", ["work", "a:t"]])):
            with self.subTest(before=before):
                h.write("seen.json", before)
                proc = h.crew(member, "pending", "--projects", str(h.projects), "--seen", "seen.json")
                self.assertEqual(proc.returncode, 0, proc.stderr)
                self.assertEqual([json.loads(line)["id"] for line in proc.stdout.splitlines()], ["a:t"])
                self.assertEqual(h.read("seen.json"), json.dumps(after))

    def test_only_headless_sessions_are_reported(self):
        h = Harness()
        member = h.member(ADA)
        for name, entrypoint in [("desktop", "claude-desktop"), ("terminal", "cli"), ("job-run", "sdk-cli"),
                                 ("unknown", None)]:
            h.session(ENCODED_HOME + "-projects-app", name, asking("2026-10-25T10:00:00Z", "t1", "Which?", entrypoint))
        proc = h.crew(member, "pending", "--projects", str(h.projects), "--seen", str(h.root / "seen.json"))
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertEqual([json.loads(line)["session"] for line in proc.stdout.splitlines()], ["job-run"])

    def test_pending_without_compartments_preserves_output_bytes(self):
        h = Harness()
        self.addCleanup(h.dir.cleanup)
        h.session(ENCODED_HOME + "-projects-app", "s",
                  asking("2026-09-01T00:00:00Z", "t", "Which?", "sdk-cli"))
        folder = h.root / "queues" / "app"
        folder.mkdir(parents=True)
        (folder / "queue.md").write_text("🎛️ CONTROL-Q APP-1 · t · lane ALL\n")
        proc = h.crew(h.member(ADA), "pending", "--projects", str(h.projects),
                      "--queues", str(folder.parent), "--seen", "seen.json")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertEqual(proc.stdout.encode(), (
            '{"kind": "ask", "tool_id": "t", "when": "2026-09-01T00:00:00Z", '
            '"question": "Which?", "options": ["a", "b"], "session": "s", "project": "app", "id": "s:t"}\n'
            '{"kind": "control-q", "project": "app", "key": "APP-1", "line": 1, '
            '"question": "🎛️ CONTROL-Q APP-1 · t · lane ALL", "options": [], "body": "", "id": "app:APP-1:1"}\n'
        ).encode())
        self.assertEqual(json.loads(h.read("seen.json")), ["app:APP-1:1", "s:t"])


class PrivacyCheck(unittest.TestCase):
    """The step 11 gate over a crew folder made from the template the way install.sh makes it."""

    def setUp(self):
        self.h = Harness()
        self.dir = self.h.root / "crew"
        shutil.copytree(SCRIPTS.parent / "crew" / "_template", self.dir)
        (self.dir / "README.md").unlink()
        for path in self.dir.rglob("*"):
            text = path.read_text() if path.is_file() else None
            for key, value in FILLED.items():
                text = text and text.replace("{{" + key + "}}", value)
            if text is not None:
                path.write_text(text)

    def check(self):
        return self.h.crew(str(self.dir / "member.json"), "privacy-check", "--dir", str(self.dir))

    def append(self, name, line):
        path = self.dir / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text((path.read_text() if path.exists() else "") + line + "\n")
        return len(path.read_text().splitlines())

    def edit_member(self, change):
        config = json.loads((self.dir / "member.json").read_text())
        change(config)
        (self.dir / "member.json").write_text(json.dumps(config, indent=2))

    def test_the_template_is_clean_although_its_filters_match_themselves(self):
        proc = self.check()
        self.assertEqual(proc.returncode, 0, proc.stdout + proc.stderr)
        self.assertEqual(proc.stdout, "clean\n")

    def test_markdown_hits_name_the_file_and_line_but_never_the_text(self):
        line = self.append("decisions.md", "We moved it because my doctor called.")
        self.append("briefs/extra.md", "Write to robin@example.org first.")
        proc = self.check()
        self.assertEqual(proc.returncode, 1)
        self.assertIn(f"decisions.md:{line} (personal)", proc.stdout)
        self.assertIn("briefs/extra.md:1 (secret)", proc.stdout)
        self.assertTrue(proc.stdout.endswith("2 hits\n"), proc.stdout)
        for text in ("doctor", "robin@"):
            self.assertNotIn(text, proc.stdout + proc.stderr)

    def test_member_json_is_scanned_outside_its_filters(self):
        self.edit_member(lambda c: c["codebook"]["domains"].append("robin@example.org"))
        proc = self.check()
        self.assertEqual(proc.returncode, 1)
        self.assertIn("member.json:codebook.domains[4] (secret)", proc.stdout)
        self.assertNotIn("robin@", proc.stdout)

    def test_filters_that_differ_from_the_template_are_hits(self):
        self.edit_member(lambda c: c["filters"].update(personal=c["filters"]["personal"] + r"|\bgarden club\b"))
        proc = self.check()
        self.assertEqual(proc.returncode, 1)
        self.assertIn("member.json:filters.personal (differs from crew/_template)", proc.stdout)
        self.assertIn("private.json", proc.stdout)
        self.assertNotIn("garden", proc.stdout)

    def test_private_json_patterns_apply_but_private_json_is_not_scanned(self):
        (self.dir / "private.json").write_text(json.dumps({"filters": {"personal": r"\bgarden club\b"}}))
        line = self.append("autonomy.md", "the garden club rota")
        proc = self.check()
        self.assertEqual(proc.returncode, 1)
        self.assertIn(f"autonomy.md:{line} (personal)", proc.stdout)
        self.assertNotIn("private.json:", proc.stdout)
        self.assertTrue(proc.stdout.endswith("1 hits\n"), proc.stdout)

    def test_every_committed_file_is_scanned_at_any_depth(self):
        (self.dir / "engineers").mkdir()
        self.append("engineers/example.md", "my doctor again")
        self.append("briefs/sub/deep.md", "my doctor again")
        self.append("report-template.html", "<p>my doctor again</p>")
        self.append("notes.txt", "my doctor again")
        self.append("extra.json", '{"note": "my doctor again"}')
        proc = self.check()
        self.assertEqual(proc.returncode, 1)
        for name in ("engineers/example.md:1", "briefs/sub/deep.md:1", "report-template.html:1", "notes.txt:1",
                     "extra.json:1"):
            self.assertIn(f"{name} (personal)", proc.stdout)
        self.assertTrue(proc.stdout.endswith("5 hits\n"), proc.stdout)

    def test_a_file_that_is_not_text_is_a_hit_by_name(self):
        (self.dir / "clip.bin").write_bytes(b"caf\xe9")
        proc = self.check()
        self.assertEqual(proc.returncode, 1)
        self.assertIn("clip.bin (not text)", proc.stdout)

    def test_a_key_that_trips_a_filter_is_named_by_its_parent_only(self):
        self.edit_member(lambda c: c["codebook"]["groups"].update({"robin@example.org": ["scope"]}))
        proc = self.check()
        self.assertEqual(proc.returncode, 1)
        self.assertIn("member.json:codebook.groups (a key, secret)", proc.stdout)
        self.assertNotIn("robin@", proc.stdout)

    def test_a_member_json_that_is_not_an_object_is_named(self):
        member = self.h.member(ARI)
        (self.dir / "member.json").write_text("[1, 2]")
        proc = self.h.crew(member, "privacy-check", "--dir", str(self.dir))
        self.assertEqual(proc.returncode, 1)
        self.assertIn("member.json must be a JSON object", proc.stderr)
        assert_cli_error(self, proc.stderr, "crew_decisions:")

    def test_a_folder_without_member_json_is_named(self):
        member = self.h.member(ARI)
        empty = self.h.root / "empty"
        empty.mkdir()
        proc = self.h.crew(member, "privacy-check", "--dir", str(empty))
        self.assertEqual(proc.returncode, 1)
        self.assertIn(f"{empty}/member.json", proc.stderr)
        assert_cli_error(self, proc.stderr, "crew_decisions:")


class BadConfig(unittest.TestCase):
    def test_no_member_is_an_error(self):
        h = Harness()
        env = {k: v for k, v in os.environ.items() if k != "CREW_MEMBER"}
        proc = subprocess.run([sys.executable, str(CREW), "mine", "--out", "d.jsonl"], capture_output=True,
                              text=True, cwd=h.root, env=env, timeout=subprocess_timeout())
        self.assertEqual(proc.returncode, 1)
        self.assertIn("crew_decisions: no member config (--member or CREW_MEMBER)", proc.stderr)

    def test_a_missing_key_is_named(self):
        h = Harness()
        member = h.member({k: v for k, v in ARI.items() if k != "slug"})
        proc = h.crew(member, "mine", "--out", "d.jsonl")
        self.assertEqual(proc.returncode, 1)
        self.assertIn("member config: missing slug", proc.stderr)

    def test_a_bad_regex_is_named(self):
        h = Harness()
        member = h.member({**ARI, "filters": {**ARI["filters"], "personal": "(unclosed"}})
        proc = h.crew(member, "mine", "--out", "d.jsonl")
        self.assertEqual(proc.returncode, 1)
        self.assertIn("filters.personal", proc.stderr)


class LoadProofTiming(unittest.TestCase):
    def test_subprocess_timeout_grows_with_load(self):
        cores = 4
        with patch("os.cpu_count", return_value=cores):
            for load, expected in ((4 * cores, 1200), (1.0, 300), (1000.0, 3000)):
                with self.subTest(load=load), patch("os.getloadavg", return_value=(load, 0, 0)):
                    self.assertEqual(subprocess_timeout(), expected)
            with patch("os.getloadavg", side_effect=OSError):
                self.assertEqual(subprocess_timeout(), 300)
            with patch("os.getloadavg", return_value=(cores, 0, 0)):
                self.assertEqual(subprocess_timeout(5), 5)

    def test_no_wall_clock_speed_bounds(self):
        # The count is 1 because this assertion contains the only allowed literal.
        self.assertEqual(Path(__file__).read_text().count("perf_counter"), 1)


class FenceLinks(unittest.TestCase):
    def setUp(self):
        self.h = Harness()
        self.addCleanup(self.h.dir.cleanup)
        self.home = self.h.root / "home"
        self.home.mkdir()
        self.h.root = self.home
        self.h.projects = self.home / "projects"
        home_patch = patch.dict(os.environ, {"HOME": str(self.home)})
        home_patch.start()
        self.addCleanup(home_patch.stop)
        sys.path.insert(0, str(SCRIPTS))
        import crew_decisions
        self.c = crew_decisions
        (self.home / "real/inner").mkdir(parents=True)
        (self.home / "secret").symlink_to(self.home / "real", target_is_directory=True)
        (self.home / "q").mkdir()
        (self.home / "q/noor").symlink_to(self.home / "real", target_is_directory=True)
        self.config = {"version": 1, "fenced": ["~/secret"],
                       "compartments": {"noor": {"folders": ["~/q/noor"]}}}

    def load(self, **extra):
        return self.c.load_member({**ADA, "state_dir": str(self.home / "state"),
                                   "compartments": self.config, **extra})

    def refusal(self, **extra):
        with self.assertRaises(self.c.CompartmentConfigError) as caught:
            self.load(**extra)
        self.assertIsInstance(caught.exception, self.c.FenceLinkError)
        return caught.exception

    def cli(self, *args, tripwire=False, allow_root_metadata=False, **extra):
        self.h.write("compartments.json", self.config)
        member = self.h.member({**ADA, "compartments": "compartments.json", **extra})
        # Harness and tripwire_crew use TEST_HOME for their child's HOME.
        with patch.dict(globals(), {"TEST_HOME": self.home}):
            proc = (tripwire_crew(self.h, member, [self.home / "real"], *args,
                                  allow_root_metadata=allow_root_metadata) if tripwire
                    else self.h.crew(member, *args))
        self.assertNotIn("water the invented ferns", proc.stdout + proc.stderr)
        return proc

    def outside_backstop_fences(self):
        outside = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, outside)
        self.require_data_volume_spelling(outside)
        (outside / "o").mkdir()
        (outside / "r2/z/s1/s2").mkdir(parents=True)
        (outside / "elsewhere/deep").mkdir(parents=True)
        (outside / "o/lnk2").symlink_to(outside / "r2", target_is_directory=True)
        (outside / "b").symlink_to(outside / "r2/z/s1/s2/s3", target_is_directory=True)
        (outside / "r2/z/s1/s2/s3").symlink_to(outside / "elsewhere", target_is_directory=True)
        self.config["fenced"] = [str(outside / "o/lnk2/z"), str(outside / "b/deep")]
        return outside

    def fence_looks(self, stack):
        probes = {name: stack.enter_context(patch.object(os, name, wraps=getattr(os, name)))
                  for name in ("lstat", "stat", "readlink", "scandir")}
        probes["open"] = stack.enter_context(patch.object(builtins, "open", wraps=builtins.open))
        return probes

    def require_data_volume_spelling(self, folder):
        try:
            same = os.path.samefile("/System/Volumes/Data" + str(folder.resolve()), folder.resolve())
        except OSError:
            same = False
        if not same:
            self.skipTest("temporary folder has no /System/Volumes/Data spelling")

    def data_volume_folder(self):
        outside = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, outside)
        self.require_data_volume_spelling(outside)
        (outside / "real/a/f").mkdir(parents=True)
        (outside / "L").symlink_to(
            "/System/Volumes/Data" + str(outside.resolve() / "real"), target_is_directory=True)
        return outside

    def folded_data_volume_fence(self, name, spelling):
        outside = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, outside)
        fence = outside / name
        fence.mkdir()
        self.require_data_volume_spelling(fence)
        look = Path("/System/Volumes/Data" + str(outside.resolve() / spelling))
        try:
            same = os.path.samefile(look, fence)
        except OSError:
            same = False
        if not same:
            self.skipTest(f"temporary folder has no {spelling} spelling")
        return fence.resolve(), look

    def test_long_s_look_in_data_volume_spelling_is_fenced(self):
        for name, spelling in (("secret-notes", "ſecret-notes"), ("glass-jar", "glaß-jar"),
                               ("straße-notes", "straße-notes"), ("glaß-jar", "GLASS-JAR")):
            with self.subTest(spelling=spelling):
                fence, look = self.folded_data_volume_fence(name, spelling)
                self.assertTrue(self.c.matches_fence(look / "file.txt", self.c.FenceRoots([fence])))

    def test_where_long_s_look_in_data_volume_spelling_is_fenced(self):
        for name, spelling in (("secret-notes", "ſecret-notes"), ("glass-jar", "glaß-jar"),
                               ("straße-notes", "straße-notes"), ("glaß-jar", "GLASS-JAR")):
            with self.subTest(spelling=spelling):
                fence, look = self.folded_data_volume_fence(name, spelling)
                self.config["fenced"] = [str(fence)]
                proc = self.cli("where", "--cwd", str(look))
                self.assertEqual(proc.returncode, 4, proc.stderr)

    def test_kelvin_sign_look_stays_fenced(self):
        roots = self.c.FenceRoots([self.home / "kelp-notes"])
        look = Path("/System/Volumes/Data" + str(self.home / "Kelp-notes/file.txt"))
        self.assertTrue(self.c.matches_fence(look, roots))

    def test_data_volume_spelling_refused_before_any_look(self):
        for kind, value, prefix in (
                ("fenced", "/System/Volumes/Data" + str(self.home / "real/inner"), "/System/Volumes/Data"),
                ("fenced", "/system/volumes/data" + str(self.home / "real/inner"), "/System/Volumes/Data"),
                ("follow", "/System/Volumes/Data" + str(self.home), "/System/Volumes/Data"),
                ("follow", "/system/volumes/data" + str(self.home), "/System/Volumes/Data"),
                ("follow", "/.nofollow" + str(self.home), "/.nofollow"),
                ("fenced", "/.nofollow" + str(self.home / "real/inner"), "/.nofollow"),
                ("fenced", "/.resolve/1" + str(self.home / "real/inner"), "/.resolve/1"),
                ("fenced", "/.nofollow/System/Volumes/Data" + str(self.home / "real/inner"), "/.nofollow"),
                ("follow", "/.vol", "/.vol")):
            with self.subTest(kind=kind, value=value):
                self.config["fenced"] = [value] if kind == "fenced" else ["~/real/inner"]
                self.config["follow"] = [value] if kind == "follow" else []
                with ExitStack() as stack:
                    probes = self.fence_looks(stack)
                    with self.assertRaises(self.c.CompartmentConfigError) as caught:
                        self.load()
                self.assertNotIsInstance(caught.exception, self.c.FenceLinkError)
                self.assertEqual(str(caught.exception),
                                 f"compartments: the {kind} folder {value} starts with {prefix}, "
                                 "a second name the Mac uses for other folders; "
                                 f"write its path without {prefix}, or, if it has no path without it, "
                                 "move the folder into your home folder")
                for name, probe in probes.items():
                    for call in probe.call_args_list:
                        try:
                            path = Path(call.args[0])
                        except TypeError:
                            continue
                        self.fail((name, path))

    def test_mac_alias_names_whole_alias_start(self):
        for value, prefix in (
                ("/.resolve/1/a/b", "/.resolve/1"),
                ("/.RESOLVE/2/a", "/.RESOLVE/2"),
                ("/.resolve", "/.resolve"),
                ("/.nofollow/a", "/.nofollow"),
                ("/System/Volumes/Data/a", "/System/Volumes/Data"),
                ("/Users/a", None)):
            with self.subTest(value=value):
                self.assertEqual(self.c.mac_alias(Path(value)), prefix)

    def test_fence_through_link_into_data_volume_refused(self):
        outside = self.data_volume_folder()
        self.config["follow"] = [str(outside.resolve())]
        self.config["fenced"] = [str(outside / "L/a/f")]
        with self.assertRaises(self.c.CompartmentConfigError) as caught:
            self.load()
        self.assertNotIsInstance(caught.exception, self.c.FenceLinkError)
        self.assertEqual(str(caught.exception),
                         f"compartments: the fenced folder {outside / 'L/a/f'} is reached through a link "
                         "into /System/Volumes/Data, a second name the Mac uses for other folders; "
                         "Voice can only fence a folder it can name without /System/Volumes/Data, so move the folder "
                         "into your home folder or fence the folder the link stands in for")

    def test_fence_through_link_into_lower_case_data_volume_refused(self):
        outside = self.data_volume_folder()
        target = "/system/volumes/data" + str(outside.resolve() / "real")
        try:
            same = os.path.samefile(target, outside / "real")
        except OSError:
            same = False
        if not same:
            self.skipTest("temporary folder has no /system/volumes/data spelling")
        (outside / "L").unlink()
        (outside / "L").symlink_to(target, target_is_directory=True)
        self.config["follow"] = [str(outside.resolve())]
        self.config["fenced"] = [str(outside / "L/a/f")]
        with self.assertRaises(self.c.CompartmentConfigError) as caught:
            self.load()
        self.assertNotIsInstance(caught.exception, self.c.FenceLinkError)
        self.assertEqual(str(caught.exception),
                         f"compartments: the fenced folder {outside / 'L/a/f'} is reached through a link "
                         "into /System/Volumes/Data, a second name the Mac uses for other folders; "
                         "Voice can only fence a folder it can name without /System/Volumes/Data, so move the folder "
                         "into your home folder or fence the folder the link stands in for")

    def test_home_in_data_volume_spelling_refused_before_any_look(self):
        self.require_data_volume_spelling(self.home)
        self.config["fenced"] = ["~/real/inner"]
        with patch.dict(os.environ, {"HOME": "/System/Volumes/Data" + str(self.home.resolve())}):
            with ExitStack() as stack:
                probes = self.fence_looks(stack)
                with self.assertRaises(self.c.CompartmentConfigError) as caught:
                    self.load()
        self.assertNotIsInstance(caught.exception, self.c.FenceLinkError)
        self.assertEqual(str(caught.exception),
                         "compartments: the fenced folder ~/real/inner starts with /System/Volumes/Data, "
                         "a second name the Mac uses for other folders; "
                         "write its path without /System/Volumes/Data, or, if it has no path without it, "
                         "move the folder into your home folder")
        for name, probe in probes.items():
            for call in probe.call_args_list:
                try:
                    path = Path(call.args[0])
                except TypeError:
                    continue
                self.fail((name, path))

    def test_home_link_into_data_volume_refused(self):
        outside = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, outside)
        self.require_data_volume_spelling(outside)
        (outside / "home/x/links").mkdir(parents=True)
        hl = outside / "hl"
        self.config["fenced"] = [str(outside / "home/x")]
        self.config["follow"] = ["~/x/links"]
        for prefix in ("/System/Volumes/Data", "/.nofollow"):
            with self.subTest(prefix=prefix):
                target = prefix + str(outside.resolve() / "home")
                if prefix == "/.nofollow":
                    try:
                        same = os.path.samefile(target, outside / "home")
                    except OSError:
                        same = False
                    if not same:
                        self.skipTest("temporary folder has no /.nofollow spelling")
                if hl.is_symlink():
                    hl.unlink()
                hl.symlink_to(target, target_is_directory=True)
                with patch.dict(os.environ, {"HOME": str(hl)}):
                    with ExitStack() as stack:
                        probes = self.fence_looks(stack)
                        with self.assertRaises(self.c.CompartmentConfigError) as caught:
                            self.load()
                self.assertNotIsInstance(caught.exception, self.c.FenceLinkError)
                self.assertEqual(str(caught.exception),
                                 "compartments: the home folder is reached through a link "
                                 f"into {prefix}, a second name the Mac uses for other folders; "
                                 "Voice can only fence folders when the home folder has a path "
                                 f"without {prefix}")
                roots = (outside / "home/x", outside.resolve() / "home/x",
                         Path(prefix + str(outside.resolve() / "home/x")))
                for name, probe in probes.items():
                    for call in probe.call_args_list:
                        try:
                            path = Path(call.args[0])
                        except TypeError:
                            continue
                        self.assertFalse(any(self.c.under(path, root) for root in roots), (name, path))

    def test_home_link_follow_inside_plain_fence_refused(self):
        outside = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, outside)
        (outside / "home/x/links").mkdir(parents=True)
        hl = outside / "hl"
        hl.symlink_to(outside / "home", target_is_directory=True)
        self.config["fenced"] = [str(outside / "home/x")]
        self.config["follow"] = ["~/x/links"]
        with patch.dict(os.environ, {"HOME": str(hl)}):
            with self.assertRaises(self.c.CompartmentConfigError) as caught:
                self.load()
        self.assertNotIsInstance(caught.exception, self.c.FenceLinkError)
        self.assertEqual(str(caught.exception),
                         "compartments: the follow folder ~/x/links is inside the fenced folder "
                         f"{outside / 'home/x'}; a fenced folder's links are never followed")

    def test_home_link_into_data_volume_without_fences_loads(self):
        outside = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, outside)
        self.require_data_volume_spelling(outside)
        (outside / "home/x/links").mkdir(parents=True)
        hl = outside / "hl"
        hl.symlink_to("/System/Volumes/Data" + str(outside.resolve() / "home"), target_is_directory=True)
        self.config["fenced"] = []
        with patch.dict(os.environ, {"HOME": str(hl)}):
            self.load()

    def test_data_volume_only_folder_refusals_end_in_a_working_fix(self):
        outside = self.data_volume_folder()
        self.config["follow"] = [str(outside.resolve())]
        for value, explanation, fix in (
                (str(outside / "L/a/f"),
                 "is reached through a link into /System/Volumes/Data, "
                 "a second name the Mac uses for other folders; "
                 "Voice can only fence a folder it can name without /System/Volumes/Data, so ",
                 "move the folder into your home folder or fence the folder the link stands in for"),
                ("/System/Volumes/Data" + str(outside.resolve() / "real/a/f"),
                 "starts with /System/Volumes/Data, a second name the Mac uses for other folders; "
                 "write its path without /System/Volumes/Data, or, if it has no path without it, ",
                 "move the folder into your home folder")):
            with self.subTest(value=value):
                self.config["fenced"] = [value]
                with self.assertRaises(self.c.CompartmentConfigError) as caught:
                    self.load()
                self.assertNotIsInstance(caught.exception, self.c.FenceLinkError)
                self.assertEqual(str(caught.exception), f"compartments: the fenced folder {value} {explanation}{fix}")
                self.assertTrue(str(caught.exception).endswith(fix))

    def test_fence_through_link_into_nofollow_refused(self):
        outside = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, outside)
        try:
            same = os.path.samefile("/.nofollow" + str(outside.resolve()), outside.resolve())
        except OSError:
            same = False
        if not same:
            self.skipTest("temporary folder has no /.nofollow spelling")
        (outside / "real/a/f").mkdir(parents=True)
        (outside / "L").symlink_to(
            "/.nofollow" + str(outside.resolve() / "real"), target_is_directory=True)
        self.config["follow"] = [str(outside.resolve())]
        self.config["fenced"] = [str(outside / "L/a/f")]
        with self.assertRaises(self.c.CompartmentConfigError) as caught:
            self.load()
        self.assertNotIsInstance(caught.exception, self.c.FenceLinkError)
        self.assertEqual(str(caught.exception),
                         f"compartments: the fenced folder {outside / 'L/a/f'} is reached through a link "
                         "into /.nofollow, a second name the Mac uses for other folders; "
                         "Voice can only fence a folder it can name without /.nofollow, so move the folder "
                         "into your home folder or fence the folder the link stands in for")

    def test_plain_fence_still_fences_data_volume_spelling(self):
        outside = self.data_volume_folder()
        self.config["follow"] = [str(outside.resolve())]
        self.config["fenced"] = [str(outside.resolve() / "real/a/f")]
        member = self.load()
        c = member.compartments
        for path in (outside / "L/a/f/notes.md", outside.resolve() / "real/a/f/notes.md",
                     Path("/System/Volumes/Data" + str(outside.resolve() / "real/a/f/notes.md"))):
            with self.subTest(path=path):
                self.assertIs(self.c.safe_resolve(c, path, os.getcwd())[1], True)

    def test_backstop_refuses_look_inside_later_resolved_fence(self):
        outside = self.outside_backstop_fences()
        self.config["follow"] = [str(outside.resolve())]
        roots = (outside / "r2/z", outside.resolve() / "r2/z")
        message = ("compartments: checking the fenced folders looked inside the fenced folder "
                   f"{self.config['fenced'][0]}, because another path leads into it through a link; "
                   "write each fenced folder by its real path")
        with ExitStack() as stack:
            probes = self.fence_looks(stack)
            with self.assertRaises(self.c.CompartmentConfigError) as caught:
                self.load()
        self.assertNotIsInstance(caught.exception, self.c.FenceLinkError)
        self.assertEqual(str(caught.exception), message)
        self.assertTrue(any(self.c.under(Path(call.args[0]), root)
                            for call in probes["lstat"].call_args_list for root in roots))
        for name in ("stat", "scandir", "open"):
            self.assertFalse(any(self.c.under(Path(call.args[0]), root)
                                 for call in probes[name].call_args_list for root in roots), name)
        proc = self.cli("where")
        self.assertEqual(proc.returncode, 2, proc.stderr)
        self.assertIn(message, proc.stderr)
        self.assertEqual(proc.stdout, "")

    def test_backstop_refuses_firmlink_spelling_inside_fence(self):
        outside = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, outside)
        self.require_data_volume_spelling(outside)
        (outside / "fol").mkdir()
        (outside / "l1").mkdir()
        (outside / "real/f1/sub").mkdir(parents=True)
        (outside / "out").mkdir()
        (outside / "l1/l2").symlink_to(outside / "real", target_is_directory=True)
        n = len(Path("/System/Volumes/Data" + str(outside.resolve() / "real/f1/sub")).parts)
        (outside / "fol/al").symlink_to(
            "/System/Volumes/Data" + str(outside.resolve() / "real/f1/sub") + "/"
            + "../" * n + str(outside.resolve() / "out").lstrip("/"), target_is_directory=True)
        self.config["follow"] = [str(outside.resolve())]
        self.config["fenced"] = [str(outside / "fol/al/x"), str(outside / "l1/l2/f1")]
        with self.assertRaises(self.c.CompartmentConfigError) as caught:
            self.load()
        self.assertNotIsInstance(caught.exception, self.c.FenceLinkError)
        self.assertEqual(str(caught.exception),
                         "compartments: checking the fenced folders looked inside the fenced folder "
                         f"{self.config['fenced'][1]}, because another path leads into it through a link; "
                         "write each fenced folder by its real path")

    def test_home_path_different_case_requires_follow(self):
        if not (os.path.islink("/var") and str(self.home).startswith("/var/")):
            self.skipTest("fixture home is not under the /var link")
        self.config["fenced"] = ["/VAR" + str(self.home)[4:] + "/f"]
        self.assert_unfollowed("/VAR")

    def test_r2_with_follow_refused_in_both_home_spellings(self):
        (self.home / "t/s/x").mkdir(parents=True)
        (self.home / "p/q").mkdir(parents=True)
        (self.home / "p/q/al").symlink_to(self.home / "t", target_is_directory=True)
        resolved_home = self.home.resolve()
        self.config["follow"] = ["~"]
        for resolved in (False, True):
            with self.subTest(resolved=resolved):
                if resolved and resolved_home == self.home:
                    self.skipTest("fixture home has no distinct resolved spelling")
                self.config["fenced"] = [str(resolved_home / "t/s/x/y") if resolved else "~/t/s/x/y",
                                         "~/p/q/al/s"]
                with ExitStack() as stack:
                    self.fence_looks(stack)
                    with self.assertRaises(self.c.CompartmentConfigError):
                        self.load()

    def test_outside_link_requires_follow_before_reading_target_link(self):
        outside = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, outside)
        (outside / "a").mkdir()
        (outside / "real").mkdir()
        (outside / "elsewhere/y").mkdir(parents=True)
        (outside / "a/lnk").symlink_to(outside / "real", target_is_directory=True)
        (outside / "real/x").symlink_to(outside / "elsewhere", target_is_directory=True)
        self.config["fenced"] = [str(outside / "real/x/y"), str(outside / "a/lnk/x")]
        links = (outside / "real/x", outside.resolve() / "real/x")
        with ExitStack() as stack:
            probes = self.fence_looks(stack)
            with self.assertRaises(self.c.CompartmentConfigError) as caught:
                self.load()
        self.assertNotIsInstance(caught.exception, self.c.FenceLinkError)
        self.assertEqual(str(caught.exception),
                         f'compartments: the fenced folder {self.config["fenced"][0]} is reached '
                         f'through the link {outside.resolve() / "real/x"}, which is not in a '
                         '"follow" folder; add the folder that holds the link to "follow", '
                         'or write the fence by its real path')
        self.assertFalse(any(Path(call.args[0]) in links
                             for call in probes["readlink"].call_args_list))

    def test_outside_backstop_without_follow_stops_before_fence(self):
        outside = self.outside_backstop_fences()
        roots = (outside / "r2/z", outside.resolve() / "r2/z")
        # The shorter b/deep walk meets b first.
        with ExitStack() as stack:
            probes = self.fence_looks(stack)
            with self.assertRaisesRegex(self.c.CompartmentConfigError,
                                        'is reached through the link .*not in a "follow" folder'):
                self.load()
        self.assertFalse(any(self.c.under(Path(call.args[0]), root)
                             for call in probes["lstat"].call_args_list for root in roots))

    @unittest.skipUnless(os.path.islink("/tmp"), "/tmp is not a link")
    def test_tmp_link_requires_follow(self):
        outside = Path(tempfile.mkdtemp(dir="/tmp"))
        self.addCleanup(shutil.rmtree, outside)
        (outside / "a/f").mkdir(parents=True)
        self.config["fenced"] = [str(outside / "a/f")]
        self.assert_unfollowed("/tmp")
        self.config["follow"] = ["/tmp"]
        self.load()

    def test_resolved_forms_guard_stops_before_fence_probe(self):
        (self.home / "real/inner/deep").mkdir()
        (self.home / "alias").symlink_to(self.home / "real", target_is_directory=True)
        self.config.update(follow=["~"], fenced=["~/alias/inner", "~/real/inner/deep"])
        roots = (self.home / "real/inner", self.home.resolve() / "real/inner")
        with patch.object(os, "lstat", wraps=os.lstat) as probe:
            with self.assertRaises(self.c.CompartmentConfigError) as caught:
                self.load()
        self.assertEqual(str(caught.exception),
                         "compartments: the fenced folder ~/real/inner/deep is reached through "
                         "another fenced folder; fence only that folder")
        self.assertFalse(any(Path(call.args[0]) in roots for call in probe.call_args_list))

    def test_fenced_link_message_and_todo_replace_control_characters(self):
        (self.home / "esc\x1bape").symlink_to(self.home / "real", target_is_directory=True)
        self.config["fenced"] = ["~/esc\x1bape"]
        exc = self.refusal()
        self.assertIn("the fenced folder ~/esc?ape is a link", str(exc))
        self.assertNotIn("\x1b", str(exc))
        argv = self.todo_tool()
        for _ in range(2):
            self.refusal(todo_command=argv)
        self.assertEqual(len(self.items()), 2)
        text = self.items()[-1]["text"]
        self.assertIn(f"the fenced folder {self.home}/esc?ape is a link", text)
        self.assertNotIn("\x1b", text)

    def test_follow_validation_before_any_probe(self):
        cases = [("x", "compartments: invalid follow"),
                 (("~/",), "compartments: invalid follow"),
                 (["relative"], "compartments: invalid follow"),
                 ([1], "compartments: invalid follow"),
                 (["~/a\n/b"], "compartments: invalid follow"),
                 (["~/a\x00b"], "compartments: invalid follow"),
                 (["~/a/../b"], 'compartments: the follow folder ~/a/../b has a ".." part; '
                  'write it without ".."'),
                 (["~/secret"], "compartments: the follow folder ~/secret is inside the fenced "
                  "folder ~/secret; a fenced folder's links are never followed"),
                 (["~/SECRET/inner"], "compartments: the follow folder ~/SECRET/inner is inside "
                  "the fenced folder ~/secret; a fenced folder's links are never followed")]
        for follow, message in cases:
            with self.subTest(follow=follow):
                self.config["follow"] = follow
                with patch.object(os, "lstat", wraps=os.lstat) as probe:
                    with self.assertRaises(self.c.CompartmentConfigError) as caught:
                        self.load()
                self.assertEqual(str(caught.exception), message)
                probe.assert_not_called()

    def test_two_slash_fenced_and_follow_paths_are_refused_before_any_probe(self):
        cases = [("fenced", ["//"], "//"),
                 ("fenced", ["//tmp/vf36-box"], "//tmp/vf36-box"),
                 ("follow", ["//tmp/vf36-link"], "//tmp/vf36-link")]
        for kind, value, written in cases:
            with self.subTest(kind=kind, value=value):
                self.config.pop("follow", None)
                self.config["fenced"] = ["~/real"]
                self.config[kind] = value
                with patch.object(os, "lstat", wraps=os.lstat) as probe:
                    with self.assertRaises(self.c.CompartmentConfigError) as caught:
                        self.load()
                self.assertEqual(str(caught.exception),
                                 f'compartments: the {kind} folder {written} starts with "//", which is not the '
                                 'same folder as one "/"; write it with one "/" at the start')
                probe.assert_not_called()

    def test_three_slash_fence_loads_and_fences_its_one_slash_spelling(self):
        real = self.home.resolve() / "real"
        self.config["fenced"] = ["//" + str(real)]
        m = self.load()
        self.assertTrue(self.c.matches_fence(real / "x", self.c.lexical_fences(m.compartments, "/")))

    def test_walk_may_follow_stops_before_readlink(self):
        resolved_home = self.home.resolve()
        seen = []

        def may_follow(candidate):
            seen.append(candidate)
            return any(self.c.under(home, candidate) for home in (self.home, resolved_home))

        with patch.object(os, "readlink", wraps=os.readlink) as readlink:
            with self.assertRaises(self.c.UnfollowedLink) as caught:
                self.c.walk_resolve(self.home / "secret", (), may_follow=may_follow)
        self.assertEqual(caught.exception.args, (resolved_home / "secret",))
        self.assertEqual(seen[-1], resolved_home / "secret")
        self.assertNotIn(resolved_home / "secret", [Path(call.args[0]) for call in readlink.call_args_list])
        with patch.object(os, "lstat", wraps=os.lstat) as probe:
            _, blocked = self.c.walk_resolve(
                resolved_home / "secret", self.c.FenceRoots([resolved_home / "secret"]),
                may_follow=lambda candidate: self.fail("fence comes first"))
        self.assertTrue(blocked)
        self.assertNotIn(resolved_home / "secret", [Path(call.args[0]) for call in probe.call_args_list])

    def assert_unfollowed(self, link):
        with patch.object(subprocess, "run") as run:
            with self.assertRaises(self.c.CompartmentConfigError) as caught:
                self.load(todo_command=[sys.executable])
        self.assertNotIsInstance(caught.exception, self.c.FenceLinkError)
        self.assertEqual(str(caught.exception),
                         f'compartments: the fenced folder {self.config["fenced"][-1]} is reached '
                         f'through the link {link}, which is not in a "follow" folder; add the '
                         'folder that holds the link to "follow", or write the fence by its real path')
        run.assert_not_called()

    def test_r3_alias_refused_before_target_probe(self):
        (self.home / "alias").symlink_to(self.home / "real", target_is_directory=True)
        self.config["fenced"] = ["~/secret", "~/alias/inner/deep"]
        roots = (self.home / "real", self.home.resolve() / "real")
        aliases = (self.home / "alias", self.home.resolve() / "alias")
        with patch.object(os, "lstat", wraps=os.lstat) as probe, \
                patch.object(os, "readlink", wraps=os.readlink) as readlink:
            self.assert_unfollowed("~/alias")
        self.assertFalse(any(self.c.under(Path(call.args[0]), root)
                             for call in probe.call_args_list for root in roots))
        self.assertFalse(any(Path(call.args[0]) in aliases for call in readlink.call_args_list))
        self.config["follow"] = ["~"]
        with self.assertRaises(self.c.CompartmentConfigError):
            self.load()

    def test_r4_single_fence_link_requires_follow(self):
        (self.home / "elsewhere/f").mkdir(parents=True)
        (self.home / "hop").symlink_to(self.home / "elsewhere", target_is_directory=True)
        self.config["fenced"] = ["~/hop/f"]
        aliases = (self.home / "hop", self.home.resolve() / "hop")
        with patch.object(os, "readlink", wraps=os.readlink) as readlink:
            self.assert_unfollowed("~/hop")
        self.assertFalse(any(Path(call.args[0]) in aliases for call in readlink.call_args_list))
        for follow in (["~"], ["~/hop"]):
            with self.subTest(follow=follow):
                self.config["follow"] = follow
                self.load()

    def test_r4_resolved_home_spelling_refused(self):
        resolved = self.home.resolve()
        if resolved == self.home:
            self.skipTest("fixture home has no distinct resolved spelling")
        (self.home / "hop").symlink_to(self.home / "real", target_is_directory=True)
        self.config["fenced"] = [str(resolved / "hop/f")]
        with patch.object(os, "readlink", wraps=os.readlink) as readlink:
            self.assert_unfollowed("~/hop")
        self.assertNotIn(resolved / "hop", [Path(c.args[0]) for c in readlink.call_args_list])

    def test_r4_outside_link_into_home_refused(self):
        outside = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, outside)
        (outside / "lnk").symlink_to(self.home, target_is_directory=True)
        (self.home / "hop").symlink_to(self.home / "real", target_is_directory=True)
        self.config["fenced"] = [str(outside / "lnk/hop/f")]
        self.config["follow"] = [str(outside.resolve())]
        with patch.object(os, "readlink", wraps=os.readlink) as readlink:
            self.assert_unfollowed("~/hop")
        self.assertNotIn(self.home.resolve() / "hop",
                         [Path(c.args[0]) for c in readlink.call_args_list])

    def test_r3_resolved_alias_refused_before_target_probe(self):
        (self.home / "sealed").symlink_to(self.home / "real", target_is_directory=True)
        (self.home / "alias").symlink_to(self.home / "real", target_is_directory=True)
        self.config["fenced"] = ["~/sealed", str(self.home.resolve() / "alias/inner/deep")]
        roots = (self.home / "real", self.home.resolve() / "real")
        with patch.object(os, "lstat", wraps=os.lstat) as probe, \
                patch.object(os, "readlink", wraps=os.readlink) as readlink:
            self.assert_unfollowed("~/alias")
        self.assertFalse(any(self.c.under(Path(c.args[0]), root)
                             for c in probe.call_args_list for root in roots))
        self.assertNotIn(self.home.resolve() / "alias",
                         [Path(c.args[0]) for c in readlink.call_args_list])

    def test_home_spelling_miss_still_refuses_by_follow(self):
        outside = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, outside)
        (outside / "lnk").symlink_to(self.home, target_is_directory=True)
        (self.home / "hop").symlink_to(self.home / "real", target_is_directory=True)
        self.config["fenced"] = [str(outside / "lnk/hop/f")]
        homes = (self.home, self.home.resolve())
        original = self.c.under

        def miss_home(path, root):
            if root in homes and len(path.parts) > len(root.parts):
                return False
            return original(path, root)

        with patch.object(self.c, "under", side_effect=miss_home), \
                patch.object(os, "stat", wraps=os.stat) as probe, \
                patch.object(os, "readlink", wraps=os.readlink) as readlink:
            with self.assertRaisesRegex(self.c.CompartmentConfigError, 'not in a "follow" folder'):
                self.load()
        self.assertNotIn(homes[1], [Path(c.args[0]) for c in probe.call_args_list])
        self.assertNotIn(homes[1] / "hop", [Path(c.args[0]) for c in readlink.call_args_list])

    def outside_alias_fences(self):
        outside = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, outside)
        (outside / "o").mkdir()
        (outside / "o/al").symlink_to(self.home / "real", target_is_directory=True)
        (self.home / "real/inner/deep").mkdir()
        self.config["fenced"] = ["~/secret", str(outside / "o/al/inner/deep")]

    def test_outside_followed_link_defers_fence_probe(self):
        self.outside_alias_fences()
        outside = Path(self.config["fenced"][1]).parents[3]
        self.config["follow"] = [str(outside.resolve() / "o")]
        roots = (self.home / "real", self.home.resolve() / "real")
        with ExitStack() as stack:
            probes = {name: stack.enter_context(patch.object(os, name, wraps=getattr(os, name)))
                      for name in ("lstat", "stat", "readlink", "scandir")}
            probes["open"] = stack.enter_context(patch.object(builtins, "open", wraps=builtins.open))
            exc = self.refusal()
        self.assertEqual(exc.links, [self.home / "secret"])
        # R1 permits the parent walk's looks, but no fence-root look in round 1.
        for name, probe in probes.items():
            paths = [Path(call.args[0]) for call in probe.call_args_list
                     if any(self.c.under(Path(call.args[0]), root) for root in roots)]
            self.assertEqual(paths, [self.home.resolve() / "real", self.home.resolve() / "real/inner"]
                             if name == "lstat" else [], name)
        proc = self.cli("where")
        self.assertEqual(proc.returncode, 2, proc.stderr)
        self.assertIn("the fenced folder ~/secret is a link", proc.stderr)
        self.assertEqual(proc.stdout, "")

    def linked_home_fence(self, through_home=False):
        outside = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, outside)
        (outside / "u").mkdir()
        (outside / "data/me").mkdir(parents=True)
        (outside / "fz").mkdir()
        home = outside / "u/me"
        home.symlink_to(outside / "data/me", target_is_directory=True)
        fence = outside / "fz/secret"
        fence.symlink_to(outside / "data", target_is_directory=True)
        if through_home:
            (outside / "data/me/secret").symlink_to(outside / "data", target_is_directory=True)
        self.config["fenced"] = ["~/secret" if through_home else str(fence)]
        return home, outside / "data"

    def test_r1_linked_home_into_fenced_link_target_first_spelling_looks_accepted(self):
        home, data = self.linked_home_fence()
        roots = (data, data.resolve())
        with patch.dict(os.environ, {"HOME": str(home)}), \
                patch.object(os, "lstat", wraps=os.lstat) as probe:
            exc = self.refusal()
        self.assertEqual(exc.links, [Path(self.config["fenced"][0])])
        # R1 accepts exactly the home walk's looks into the fenced link's target.
        self.assertEqual([Path(call.args[0]) for call in probe.call_args_list
                          if any(self.c.under(Path(call.args[0]), root) for root in roots)],
                         [data.resolve(), data.resolve() / "me"])
        self.h.write("compartments.json", self.config)
        member = self.h.member({**ADA, "compartments": "compartments.json"})
        proc = self.h.run(CREW, "--member", member, "where", env={"HOME": str(home)})
        self.assertEqual(proc.returncode, 2, proc.stderr)
        self.assertIn(f'the fenced folder {self.config["fenced"][0]} is a link', proc.stderr)
        self.assertEqual(proc.stdout, "")

    def test_plain_fence_with_followed_fence_has_one_root_probe(self):
        (self.home / "alias").symlink_to(self.home / "real", target_is_directory=True)
        (self.home / "plain").mkdir()
        self.config["fenced"] = ["~/plain", "~/alias/inner"]
        self.config["follow"] = ["~"]
        with patch.object(os, "lstat", wraps=os.lstat) as probe:
            self.load()
        paths = [Path(call.args[0]) for call in probe.call_args_list]
        self.assertEqual(paths.count(self.home.resolve() / "plain"), 1)
        self.assertEqual(paths.count(self.home.resolve() / "real/inner"), 1)

    def test_r1_home_link_into_fenced_link_target_refused_one_look_accepted(self):
        home, data = self.linked_home_fence(through_home=True)
        # The home walk's look at home's own folder is R1's accepted look:
        # a fenced link's target holds another folder Voice must look at.
        with patch.dict(os.environ, {"HOME": str(home)}), \
                patch.object(os, "lstat", wraps=os.lstat) as probe:
            exc = self.refusal()
        self.assertEqual(exc.links, [home / "secret"])
        roots = (data, data.resolve())
        self.assertEqual([Path(call.args[0]) for call in probe.call_args_list
                          if any(self.c.under(Path(call.args[0]), root) for root in roots)],
                         [data.resolve(), data.resolve() / "me", data.resolve(), data.resolve() / "me",
                          data.resolve() / "me/secret"])
        self.h.write("compartments.json", self.config)
        member = self.h.member({**ADA, "compartments": "compartments.json"})
        proc = self.h.run(CREW, "--member", member, "where", env={"HOME": str(home)})
        self.assertEqual(proc.returncode, 2, proc.stderr)
        self.assertIn("the fenced folder ~/secret is a link", proc.stderr)
        self.assertEqual(proc.stdout, "")

    def test_follow_inside_resolved_fence_is_refused(self):
        resolved_home = self.home.resolve()
        if resolved_home == self.home:
            self.skipTest("fixture home has no distinct resolved spelling")
        self.config["fenced"] = [str(resolved_home / "x")]
        self.config["follow"] = ["~/x/in"]
        message = (f"compartments: the follow folder ~/x/in is inside the fenced folder {resolved_home}/x; "
                   "a fenced folder's links are never followed")
        with patch.object(os, "lstat", wraps=os.lstat) as probe:
            with self.assertRaises(self.c.CompartmentConfigError) as caught:
                self.load()
        self.assertEqual(str(caught.exception), message)
        self.assertNotIn(resolved_home / "x", [Path(call.args[0]) for call in probe.call_args_list])

    def test_follow_matches_whole_parts(self):
        (self.home / "flx").mkdir()
        (self.home / "flx/ln").symlink_to(self.home / "real", target_is_directory=True)
        self.config["follow"] = ["~/fl"]
        self.config["fenced"] = ["~/flx/ln/inner"]
        self.assert_unfollowed("~/flx/ln")

    def test_missing_home_loads(self):
        self.config["fenced"] = ["~/unmade"]
        home = self.home / "missing"
        with patch.dict(os.environ, {"HOME": str(home)}):
            _, blocked = self.c.walk_resolve(home, ())
            self.assertFalse(blocked)
            self.load()

    def test_home_failure_message_names_home(self):
        self.config["fenced"] = ["~/real/inner"]
        with patch.object(os, "lstat", side_effect=PermissionError("invented denial")):
            with self.assertRaises(self.c.CompartmentConfigError) as caught:
                self.load()
        self.assertEqual(str(caught.exception),
                         "compartments: cannot check the home folder, so the fenced folders cannot be checked")

    def test_ancestor_stat_error_requires_follow(self):
        outside = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, outside)
        (outside / "lnk").symlink_to(self.home / "real", target_is_directory=True)
        self.config["fenced"] = [str(outside / "lnk/f")]
        resolved = outside.resolve()
        original = os.stat

        def denied(path, *args, **kwargs):
            if Path(path) == resolved:
                raise OSError("invented denial")
            return original(path, *args, **kwargs)

        with patch.object(os, "stat", side_effect=denied), \
                patch.object(os, "readlink", wraps=os.readlink) as readlink:
            self.assert_unfollowed(str(resolved / "lnk"))
        self.assertNotIn(resolved / "lnk", [Path(c.args[0]) for c in readlink.call_args_list])

    def test_two_outside_fences_load_with_follow(self):
        roots = [Path(tempfile.mkdtemp(dir="/tmp")), Path(tempfile.mkdtemp())]
        for root in roots:
            self.addCleanup(shutil.rmtree, root)
        (roots[0] / "a/f").mkdir(parents=True)
        (roots[1] / "b/g").mkdir(parents=True)
        self.config["fenced"] = [str(roots[0] / "a/f"), str(roots[1] / "b/g")]
        self.config["follow"] = ["/tmp"]
        self.load()

    def test_follow_does_not_ignore_case(self):
        (self.home / "shared").mkdir()
        (self.home / "shared/l").symlink_to(self.home / "real", target_is_directory=True)
        self.config.update(follow=["~/SHARED"], fenced=["~/shared/l/f"])
        self.assert_unfollowed("~/shared/l")

    def test_follow_does_not_casefold(self):
        (self.home / "strasse").mkdir()
        other = self.home / "straße"
        other.mkdir(exist_ok=True)
        if os.path.samefile(other, self.home / "strasse"):
            self.skipTest("fixture volume folds the two folder names")
        (other / "l").symlink_to(self.home / "real", target_is_directory=True)
        self.config.update(follow=["~/strasse"], fenced=["~/straße/l/f"])
        self.assert_unfollowed("~/straße/l")

    def test_unfollowed_message_replaces_control_characters(self):
        target = self.home / "escape\x1b"
        target.mkdir()
        (target / "l").symlink_to(self.home / "real", target_is_directory=True)
        (self.home / "via").symlink_to(target, target_is_directory=True)
        self.config.update(follow=["~/via"], fenced=["~/via/l/f"])
        with self.assertRaises(self.c.CompartmentConfigError) as caught:
            self.load()
        self.assertIn("~/escape?/l", str(caught.exception))
        self.assertNotIn("\x1b", str(caught.exception))
        self.config.update(follow=[], fenced=["~/escape\x1b/l/f"])
        with self.assertRaises(self.c.CompartmentConfigError) as caught:
            self.load()
        self.assertIn("the fenced folder ~/escape?/l/f", str(caught.exception))
        self.assertNotIn("\x1b", str(caught.exception))

    def test_linked_parent_without_follow_refused(self):
        (self.home / "elsewhere/secret").mkdir(parents=True)
        (self.home / "links").symlink_to(self.home / "elsewhere", target_is_directory=True)
        self.config["fenced"] = ["~/links/secret"]
        self.assert_unfollowed("~/links")

    def test_common_link_without_follow_never_probes_target(self):
        (self.home / "top").mkdir()
        (self.home / "via").symlink_to(self.home / "top", target_is_directory=True)
        self.config["fenced"] = ["~/via/a", "~/via/b"]
        roots = (self.home / "top", self.home.resolve() / "top")
        with patch.object(os, "lstat", wraps=os.lstat) as probe:
            # The first fence's walk refuses the shared link.
            with self.assertRaisesRegex(self.c.CompartmentConfigError, 'through the link ~/via,'):
                self.load()
        self.assertFalse(any(self.c.under(Path(call.args[0]), root)
                             for call in probe.call_args_list for root in roots))

    def test_system_links_and_outside_home_stay_free(self):
        self.config["fenced"] = ["~/real"]
        self.load()
        with tempfile.TemporaryDirectory() as outside:
            self.config["fenced"] = [outside + "/f"]
            Path(outside, "f").mkdir()
            self.load()

    def test_follow_folders_are_not_probed(self):
        self.config["fenced"] = ["~/real"]
        self.config["follow"] = ["~/unused", "~/unused-link", "~/missing"]
        (self.home / "unused").mkdir()
        (self.home / "unused-link").symlink_to(self.home / "unused", target_is_directory=True)
        roots = [home / name for home in (self.home, self.home.resolve())
                 for name in ("unused", "unused-link", "missing")]
        with ExitStack() as stack:
            probes = [stack.enter_context(patch.object(os, name, wraps=getattr(os, name)))
                      for name in ("lstat", "stat", "readlink")]
            self.load()
        for probe in probes:
            self.assertFalse(any(self.c.under(Path(call.args[0]), root)
                                 for call in probe.call_args_list for root in roots))

    def test_home_walk_fails_closed(self):
        self.config["fenced"] = ["~/real/inner"]
        original = self.c.walk_resolve
        home = Path(os.path.abspath(self.home))
        for failure in (OSError("invented"), ValueError("invented"), None):
            def walk(path, roots, **kwargs):
                if path == home:
                    if failure is not None:
                        raise failure
                    return home, True
                return original(path, roots, **kwargs)

            with self.subTest(failure=failure), patch.object(self.c, "walk_resolve", side_effect=walk):
                with self.assertRaisesRegex(self.c.CompartmentConfigError,
                                            "compartments: cannot check the home folder, so the fenced folders cannot be checked"):
                    self.load()

    def test_common_link_outside_home_needs_follow(self):
        outside = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, outside)
        root = Path(outside)
        (root / "top/f").mkdir(parents=True)
        (root / "top/g").mkdir()
        (root / "via").symlink_to(root / "top", target_is_directory=True)
        self.config["fenced"] = [str(root / "via/f"), str(root / "via/g")]
        with self.assertRaises(self.c.CompartmentConfigError) as caught:
            self.load()
        self.assertEqual(str(caught.exception),
                         f'compartments: the fenced folder {root / "via/f"} is reached through '
                         f'the link {root.resolve() / "via"}, which is not in a "follow" folder; '
                         'add the folder that holds the link to "follow", '
                         'or write the fence by its real path')
        self.config["follow"] = [str(root.resolve())]
        self.load()
        # The follow folder also permits the outside link beside an under-home fence.
        self.config["fenced"].append("~/real/inner")
        self.load()

    def test_each_parent_walk_has_predicate_and_fails_closed(self):
        outside = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, outside)
        root = Path(outside)
        self.config["fenced"] = ["~/real/inner", str(root / "f"), str(root / "g")]
        original = self.c.walk_resolve
        with patch.object(self.c, "walk_resolve", wraps=original) as walk:
            self.load()
        starts = [call.args[0] for call in walk.call_args_list if "may_follow" not in call.kwargs]
        self.assertEqual(starts, [self.home])
        checked = [call for call in walk.call_args_list if "may_follow" in call.kwargs]
        self.assertEqual([call.args[0] for call in checked], [root, root, self.home / "real"])
        self.assertTrue(all(callable(call.kwargs["may_follow"]) for call in checked))
        for failure in (OSError("invented"), ValueError("invented"), None):
            def walk(path, roots, **kwargs):
                if path == root and "may_follow" in kwargs:
                    if failure is not None:
                        raise failure
                    return root, True
                return original(path, roots, **kwargs)

            with self.subTest(failure=failure), patch.object(self.c, "walk_resolve", side_effect=walk):
                message = (f"cannot check whether the fenced folder {root}/f is a link"
                           if failure is not None else
                           f"the fenced folder {root}/f is reached through another fenced folder")
                with self.assertRaisesRegex(self.c.CompartmentConfigError, message):
                    self.load()

    def test_r1_fenced_link_and_fence_inside_its_target_refused_one_look_accepted(self):
        self.config["fenced"] = ["~/secret", "~/real/inner"]
        roots = (self.home / "real", self.home.resolve() / "real")
        with ExitStack() as stack:
            probes = {name: stack.enter_context(patch.object(os, name, wraps=getattr(os, name)))
                      for name in ("lstat", "stat", "readlink", "scandir")}
            opened = stack.enter_context(patch.object(builtins, "open", wraps=builtins.open))
            exc = self.refusal()
        self.assertEqual(exc.links, [self.home / "secret"])
        looks = [Path(call.args[0]) for call in probes["lstat"].call_args_list
                 if any(self.c.under(Path(call.args[0]), root) for root in roots)]
        self.assertEqual(looks, [self.home.resolve() / "real", self.home.resolve() / "real/inner"])
        for probe in (probes["stat"], probes["scandir"], opened):
            self.assertFalse(any(self.c.under(Path(call.args[0]), root)
                                 for call in probe.call_args_list for root in roots))
        secrets = (self.home / "secret", self.home.resolve() / "secret")
        self.assertFalse(any(Path(call.args[0]) in secrets for call in probes["readlink"].call_args_list))

    def test_r2_fence_through_link_into_another_fence_refused_one_look_accepted(self):
        (self.home / "t/s/x").mkdir(parents=True)
        (self.home / "p/q").mkdir(parents=True)
        (self.home / "p/q/al").symlink_to(self.home / "t", target_is_directory=True)
        self.config["fenced"] = ["~/t/s/x/y", "~/p/q/al/s"]
        roots = (self.home / "t/s", self.home.resolve() / "t/s")
        aliases = (self.home / "p/q/al", self.home.resolve() / "p/q/al")
        with patch.object(os, "lstat", wraps=os.lstat) as probe, \
                patch.object(os, "readlink", wraps=os.readlink) as readlink:
            self.assert_unfollowed("~/p/q/al")
        self.assertEqual([Path(call.args[0]) for call in probe.call_args_list
                          if any(self.c.under(Path(call.args[0]), root) for root in roots)],
                         [self.home.resolve() / "t/s", self.home.resolve() / "t/s/x"])
        self.assertFalse(any(Path(call.args[0]) in aliases for call in readlink.call_args_list))

    def test_follow_link_does_not_grant_its_target(self):
        (self.home / "projects").mkdir()
        (self.home / "wiki/f").mkdir(parents=True)
        (self.home / "other/g").mkdir(parents=True)
        (self.home / "projects/shared").symlink_to(self.home / "wiki", target_is_directory=True)
        self.config["follow"] = ["~/projects"]
        self.config["fenced"] = ["~/other/g", "~/projects/shared/f"]
        with patch.object(os, "readlink", wraps=os.readlink) as readlink:
            self.load()
        self.assertIn(self.home.resolve() / "projects/shared",
                      [Path(call.args[0]) for call in readlink.call_args_list])
        (self.home / "w2/h").mkdir(parents=True)
        (self.home / "wiki/l").symlink_to(self.home / "w2", target_is_directory=True)
        self.config["fenced"] = ["~/other/g", "~/projects/shared/l/h"]
        self.assert_unfollowed("~/wiki/l")

    def runtime_forms(self, m, *names):
        # The load leaves no cached forms, so this call walks the folders as they are now.
        self.assertIsNone(getattr(m.compartments, "_fenced_roots", None))
        with ExitStack() as stack:
            probes = {name: stack.enter_context(patch.object(os, name, wraps=getattr(os, name)))
                      for name in names}
            roots = self.c.fenced_forms(m.compartments, "/")
        return roots, {name: [Path(call.args[0]) for call in probe.call_args_list]
                       for name, probe in probes.items()}

    def test_runtime_walk_link_made_after_load_never_looks_inside_another_fence(self):
        (self.home / "hop/x").mkdir(parents=True)
        (self.home / "vd/x/deeper").mkdir(parents=True)
        self.config["fenced"] = ["~/vd", "~/hop/x/f"]
        m = self.load()
        shutil.rmtree(self.home / "hop")
        (self.home / "hop").symlink_to(self.home / "vd", target_is_directory=True)
        roots, calls = self.runtime_forms(m, "lstat")
        fences = (self.home / "vd", self.home.resolve() / "vd")
        self.assertFalse([path for path in calls["lstat"] if any(self.c.under(path, root) for root in fences)])
        self.assertIn(Path("/"), roots)

    def test_runtime_walk_followed_link_into_another_fence_never_looks_inside(self):
        (self.home / "hop/x").mkdir(parents=True)
        (self.home / "vd/x/deeper").mkdir(parents=True)
        self.config.update(follow=["~"], fenced=["~/vd", "~/hop/x/f"])
        m = self.load()
        shutil.rmtree(self.home / "hop")
        (self.home / "hop").symlink_to(self.home / "vd", target_is_directory=True)
        roots, calls = self.runtime_forms(m, "lstat")
        fences = (self.home / "vd", self.home.resolve() / "vd")
        self.assertFalse([path for path in calls["lstat"] if any(self.c.under(path, root) for root in fences)])
        self.assertIn(Path("/"), roots)

    def test_runtime_walk_never_looks_inside_a_longer_fence_reached_through_a_followed_link(self):
        (self.home / "links/p").mkdir(parents=True)
        (self.home / "real_s/t/secret/x").mkdir(parents=True)
        (self.home / "links/s").symlink_to(self.home / "real_s", target_is_directory=True)
        self.config.update(follow=["~/links"], fenced=["~/links/p/q", "~/links/s/t/secret"])
        m = self.load()
        shutil.rmtree(self.home / "links/p")
        (self.home / "links/p").symlink_to(self.home / "real_s/t/secret/x", target_is_directory=True)
        roots, calls = self.runtime_forms(m, "lstat")
        fences = (self.home / "real_s/t/secret", self.home.resolve() / "real_s/t/secret")
        self.assertFalse([path for path in calls["lstat"] if any(self.c.under(path, root) for root in fences)])
        self.assertIn(Path("/"), roots)
        # A map with no forms saved at load can't stop the walk first, so its look fails closed.
        self.assertIn(Path("/"), self.c.fenced_forms(dict(m.compartments), "/"))

    def test_runtime_walk_home_moved_into_a_linked_fence_never_looks_inside(self):
        (self.home / "u/h").mkdir(parents=True)
        (self.home / "real/secret/h").mkdir(parents=True)
        (self.home / "l").symlink_to(self.home / "real", target_is_directory=True)
        # The home walk resolves macOS's /var alias before reaching this absolute follow folder.
        self.config.update(follow=[str(self.home.resolve() / "l")], fenced=[str(self.home / "l/secret")])
        with patch.dict(os.environ, {"HOME": str(self.home / "u/h")}):
            m = self.load()
            shutil.rmtree(self.home / "u")
            (self.home / "u").symlink_to(self.home / "real/secret", target_is_directory=True)
            roots, calls = self.runtime_forms(m, "lstat")
            # A map with no saved forms can't stop the home walk first, so its look fails closed.
            self.assertIn(Path("/"), self.c.fenced_forms(dict(m.compartments), "/"))
        fences = (self.home / "real/secret", self.home.resolve() / "real/secret")
        self.assertFalse([path for path in calls["lstat"] if any(self.c.under(path, root) for root in fences)])
        self.assertIn(Path("/"), roots)

    def test_runtime_walk_home_moved_into_a_fence_by_its_real_path_never_looks_inside(self):
        (self.home / "u/h").mkdir(parents=True)
        (self.home / "real/secret/h").mkdir(parents=True)
        self.config["fenced"] = [str(self.home / "real/secret")]
        with patch.dict(os.environ, {"HOME": str(self.home / "u/h")}):
            m = self.load()
            shutil.rmtree(self.home / "u")
            (self.home / "u").symlink_to(self.home / "real/secret", target_is_directory=True)
            for member in (m, SimpleNamespace(compartments=dict(m.compartments))):
                roots, calls = self.runtime_forms(member, "lstat")
                fences = (self.home / "real/secret", self.home.resolve() / "real/secret")
                self.assertFalse([path for path in calls["lstat"] if any(self.c.under(path, root) for root in fences)])
                self.assertIn(Path("/"), roots)

    def test_runtime_walk_never_looks_inside_its_own_fence(self):
        (self.home / "real/t/secret/t").mkdir(parents=True)
        (self.home / "links").mkdir()
        (self.home / "links/s").symlink_to(self.home / "real", target_is_directory=True)
        self.config.update(follow=["~/links"], fenced=["~/links/s/t/secret"])
        m = self.load()
        (self.home / "links/s").unlink()
        (self.home / "links/s").symlink_to(self.home / "real/t/secret", target_is_directory=True)
        roots, calls = self.runtime_forms(m, "lstat")
        fences = (self.home / "real/t/secret", self.home.resolve() / "real/t/secret")
        self.assertFalse([path for path in calls["lstat"] if any(self.c.under(path, root) for root in fences)])
        self.assertIn(Path("/"), roots)

    def test_runtime_walk_refuses_a_link_no_follow_folder_allows(self):
        (self.home / "a/f").mkdir(parents=True)
        (self.home / "elsewhere/f").mkdir(parents=True)
        self.config["fenced"] = ["~/a/f"]
        m = self.load()
        shutil.rmtree(self.home / "a")
        (self.home / "a").symlink_to(self.home / "elsewhere", target_is_directory=True)
        roots, calls = self.runtime_forms(m, "readlink")
        self.assertIn(Path("/"), roots)
        self.assertFalse(set(calls["readlink"]) & {self.home / "a", self.home.resolve() / "a"})

    def test_runtime_walk_follows_a_followed_link(self):
        (self.home / "projects").mkdir()
        (self.home / "wiki/f").mkdir(parents=True)
        (self.home / "projects/shared").symlink_to(self.home / "wiki", target_is_directory=True)
        self.config["follow"] = ["~/projects"]
        self.config["fenced"] = ["~/projects/shared/f"]
        m = self.load()
        roots, _ = self.runtime_forms(m)
        self.assertIn(self.home.resolve() / "wiki/f", roots)
        self.assertNotIn(Path("/"), roots)

    def test_card_refused_without_reading_fence_or_target(self):
        resolved_home = self.home.resolve()
        with ExitStack() as stack:
            probes = {name: stack.enter_context(patch.object(os, name, wraps=getattr(os, name)))
                      for name in ("lstat", "stat", "readlink", "scandir")}
            exc = self.refusal()
        self.assertIn("~/secret", str(exc))
        self.assertIn("put the folder it points to", str(exc))
        self.assertNotIn(str(self.home / "real"), str(exc))
        self.assertEqual(exc.links, [self.home / "secret"])
        self.assertFalse(any(Path(call.args[0]).is_relative_to(root)
                             for call in probes["readlink"].call_args_list
                             for root in (self.home, resolved_home)))
        probes["scandir"].assert_not_called()
        for name in ("lstat", "stat"):
            paths = [Path(call.args[0]) for call in probes[name].call_args_list]
            touched = [p for p in paths if any(p.is_relative_to(self.home / root)
                                              for root in ("secret", "real"))
                       or any(p.is_relative_to(resolved_home / root) for root in ("secret", "real"))]
            self.assertEqual(touched, [resolved_home / "secret"] if name == "lstat" else [])

    def test_cli_refuses_where_and_similar(self):
        for args in (("where", "--cwd", str(self.home / "q/noor/inner")),
                     ("similar", "--query", "x")):
            with self.subTest(command=args[0]):
                proc = self.cli(*args)
                self.assertEqual(proc.returncode, 2, proc.stderr)
                self.assertEqual(proc.stdout, "")
                self.assertIn("the fenced folder ~/secret is a link", proc.stderr)

    @unittest.skipUnless(sandbox_usable(), "sandbox-exec cannot apply a profile here")
    def test_cli_tripwire_never_reads_target(self):
        for args in (("where", "--cwd", str(self.home / "q/noor/inner")),
                     ("similar", "--query", "x")):
            proc = self.cli(*args, tripwire=True)
            self.assertEqual(proc.returncode, 2, proc.stderr)
            self.assertEqual(proc.stdout, "")
            self.assertIn("the fenced folder ~/secret is a link", proc.stderr)

    def test_dotdot_fences_refused_before_any_lstat(self):
        for value in ("~/nope/../secret", "~/secret/inner/.."):
            with self.subTest(value=value):
                self.config["fenced"] = ["~/real", value]
                message = (f'compartments: the fenced folder {value} has a ".." part; '
                           'write it without ".."')
                with patch.object(os, "lstat", side_effect=AssertionError("unexpected lstat")) as probe, \
                        patch.object(subprocess, "run") as run:
                    with self.assertRaises(self.c.CompartmentConfigError) as caught:
                        self.load(todo_command=[sys.executable])
                self.assertNotIsInstance(caught.exception, self.c.FenceLinkError)
                self.assertEqual(str(caught.exception), message)
                probe.assert_not_called()
                run.assert_not_called()
                proc = self.cli("where")
                self.assertEqual(proc.returncode, 2, proc.stderr)
                self.assertEqual(proc.stdout, "")
                self.assertIn(message, proc.stderr)

    def test_nested_fences_refused_before_any_fence_lstat(self):
        pairs = [("~/secret", "~/secret/inner"), ("~/real", "~/real/inner"),
                 ("~/Real", "~/real/inner"), ("~/real/inner", "~/real")]
        for values in pairs:
            with self.subTest(values=values):
                self.config["fenced"] = list(values)
                outer, inner = (values if values[0].endswith(("secret", "real", "Real"))
                                else values[::-1])
                message = (f"compartments: the fenced folder {inner} is reached through another fenced "
                           "folder; fence only that folder")
                roots = [Path(value).expanduser() for value in values]
                roots += [self.home.resolve() / root.relative_to(self.home) for root in roots]
                with patch.object(os, "lstat", wraps=os.lstat) as probe, \
                        patch.object(subprocess, "run") as run:
                    with self.assertRaises(self.c.CompartmentConfigError) as caught:
                        self.load(todo_command=[sys.executable])
                self.assertNotIsInstance(caught.exception, self.c.FenceLinkError)
                self.assertEqual(str(caught.exception), message)
                self.assertFalse(any(self.c.under(Path(call.args[0]), root)
                                     for call in probe.call_args_list for root in roots))
                run.assert_not_called()
                proc = self.cli("where")
                self.assertEqual(proc.returncode, 2, proc.stderr)
                self.assertEqual(proc.stdout, "")
                self.assertIn(message, proc.stderr)

    @unittest.skipUnless(sandbox_usable(), "sandbox-exec cannot apply a profile here")
    def test_nested_fences_cli_tripwire_never_probes_fence(self):
        for values in (("~/secret", "~/secret/inner"), ("~/real", "~/real/inner"),
                       ("~/Real", "~/real/inner")):
            with self.subTest(values=values):
                self.config["fenced"] = list(values)
                proc = self.cli("where", tripwire=True)
                self.assertEqual(proc.returncode, 2, proc.stderr)
                self.assertEqual(proc.stdout, "")
                self.assertIn("reached through another fenced folder", proc.stderr)

    def test_alias_parent_into_real_fence_is_never_probed(self):
        self.config["follow"] = ["~"]
        (self.home / "alias").symlink_to(self.home / "real", target_is_directory=True)
        self.config["fenced"] = ["~/real", "~/alias/inner"]
        roots = (self.home / "real", self.home.resolve() / "real")
        with patch.object(os, "lstat", wraps=os.lstat) as probe:
            with self.assertRaisesRegex(self.c.CompartmentConfigError,
                                        "reached through another fenced folder"):
                self.load()
        self.assertEqual([Path(call.args[0]) for call in probe.call_args_list
                          if any(Path(call.args[0]).is_relative_to(root) for root in roots)], [])

    def test_alias_parent_into_link_target_is_never_probed_deeper(self):
        self.config["follow"] = ["~"]
        (self.home / "alias").symlink_to(self.home / "real", target_is_directory=True)
        self.config["fenced"] = ["~/secret", "~/alias/inner"]
        roots = (self.home / "real", self.home.resolve() / "real")
        with patch.object(os, "lstat", wraps=os.lstat) as probe:
            exc = self.refusal()
        self.assertEqual(exc.links, [self.home / "secret"])
        self.assertEqual([Path(call.args[0]) for call in probe.call_args_list
                          if any(Path(call.args[0]).is_relative_to(root)
                                 and Path(call.args[0]) != root for root in roots)], [])
        self.assertNotIn(self.home / "alias/inner", [Path(call.args[0]) for call in probe.call_args_list])

    def test_resolved_parent_into_fence_is_never_probed(self):
        resolved_home = self.home.resolve()
        if str(resolved_home) == str(self.home):
            self.skipTest("fixture home has no distinct resolved spelling")
        self.config["fenced"] = ["~/real", str(resolved_home / "real/inner")]
        with patch.object(os, "lstat", wraps=os.lstat) as probe:
            with self.assertRaisesRegex(self.c.CompartmentConfigError,
                                        f"the fenced folder {resolved_home}/real/inner is reached through another fenced folder"):
                self.load()
        self.assertEqual([Path(call.args[0]) for call in probe.call_args_list
                          if Path(call.args[0]).is_relative_to(resolved_home / "real")], [])

    @unittest.skipUnless(sandbox_usable(), "sandbox-exec cannot apply a profile here")
    def test_alias_parents_cli_tripwire_never_probes_inside_target(self):
        self.config["follow"] = ["~"]
        (self.home / "alias").symlink_to(self.home / "real", target_is_directory=True)
        for outer, message in (("~/real", "reached through another fenced folder"),
                               ("~/secret", "the fenced folder ~/secret is a link")):
            with self.subTest(outer=outer):
                self.config["fenced"] = [outer, "~/alias/inner"]
                proc = self.cli("where", tripwire=True, allow_root_metadata=True)
                self.assertEqual(proc.returncode, 2, proc.stderr)
                self.assertEqual(proc.stdout, "")
                self.assertIn(message, proc.stderr)

    @unittest.skipUnless(sandbox_usable(), "sandbox-exec cannot apply a profile here")
    def test_resolved_parent_cli_tripwire_never_probes_inside_fence(self):
        resolved_home = self.home.resolve()
        if str(resolved_home) == str(self.home):
            self.skipTest("fixture home has no distinct resolved spelling")
        self.config["fenced"] = ["~/real", str(resolved_home / "real/inner")]
        proc = self.cli("where", tripwire=True, allow_root_metadata=True)
        self.assertEqual(proc.returncode, 2, proc.stderr)
        self.assertEqual(proc.stdout, "")
        self.assertIn(f"the fenced folder {resolved_home}/real/inner is reached through another fenced folder", proc.stderr)

    def test_unencodable_fence_fails_closed(self):
        self.config["fenced"] = ["/tmp/\ud800x"]
        self.config["follow"] = ["/tmp"]
        with patch.object(subprocess, "run") as run:
            with self.assertRaises(Exception) as caught:
                self.load(todo_command=[sys.executable])
        self.assertIsInstance(caught.exception, self.c.CompartmentConfigError)
        self.assertIn("cannot check", str(caught.exception))
        self.assertNotIsInstance(caught.exception, self.c.FenceLinkError)
        run.assert_not_called()

    def test_todo_non_utf8_list_cli_keeps_refusal(self):
        tool = self.home / "non-utf8-todo.py"
        payload = b'{"open": [{"text": "caf\xe9"}]}'
        tool.write_text("import sys\n"
                        'assert sys.argv[1:] == ["list", "--json"]\n'
                        f"sys.stdout.buffer.write({payload!r})\n")
        proc = self.cli("where", todo_command=[sys.executable, str(tool)])
        self.assertEqual(proc.returncode, 2, proc.stderr)
        self.assertEqual(proc.stdout, "")
        self.assertNotIn("Traceback", proc.stderr)
        self.assertTrue(proc.stderr.rstrip().endswith(
            "(could not add a TODO item: todo_command list printed no open list)"), proc.stderr)

    def test_tripwire_refuses_an_app_bundled_python(self):
        with patch("sysconfig.get_config_var", return_value="Python3"), patch.object(subprocess, "run") as run:
            with self.assertRaises(unittest.SkipTest):
                tripwire_crew(self.h, "unused", [self.home / "real"], "where")
            run.assert_not_called()

    def test_tripwire_root_metadata_profile_is_narrow(self):
        fence = self.home / "Café"
        fence.mkdir()
        literal = json.dumps(str(fence.resolve()), ensure_ascii=False)
        with patch("sysconfig.get_config_var", return_value=""), patch.object(subprocess, "run") as run:
            tripwire_crew(self.h, "unused", [fence], "where", allow_root_metadata=True)
        profile = run.call_args.args[0][2]
        self.assertEqual(profile, '(version 1)(allow default)'
                         '(deny file-read* file-write* (require-all (subpath ' + literal +
                         ') (require-not (literal ' + literal + '))) (with send-signal SIGKILL))'
                         '(deny file-read-data file-read-xattr file-write* (literal ' + literal +
                         ') (with send-signal SIGKILL))')

    @unittest.skipUnless(sandbox_usable(), "sandbox-exec cannot apply a profile here")
    def test_tripwire_root_metadata_allowance_still_kills_reads(self):
        fence = self.home / "real"
        inside = fence / "unread.txt"
        inside.write_text("invented fenced text")
        outside = self.home / "outside.txt"
        outside.touch()
        # Use platform binaries because a killed Python.app makes macOS show a crash dialog.
        cases = [(["/usr/bin/stat", str(fence)], 0),
                 (["/bin/cat", str(inside)], -9),
                 (["/usr/bin/stat", str(inside)], -9),
                 (["/usr/bin/xattr", "-p", "invented", str(fence)], -9),
                 (["/usr/bin/xattr", "-p", "invented", str(outside)], 1)]
        for argv, expected in cases:
            with self.subTest(argv=argv):
                proc = subprocess.run([shutil.which("sandbox-exec"), "-p",
                                       tripwire_profile([fence], allow_root_metadata=True), *argv],
                                      capture_output=True, text=True, timeout=subprocess_timeout())
                self.assertEqual(proc.returncode, expected, proc.stderr)
                if expected == -9:
                    self.assertEqual(proc.stdout, "")
                if argv[-1] == str(outside):
                    self.assertIn("No such xattr: invented", proc.stderr)

    def test_trailing_slash_refused(self):
        self.config["fenced"] = ["~/secret/"]
        self.assertEqual(self.refusal().links, [self.home / "secret"])

    def test_real_missing_and_linked_parent_load(self):
        (self.home / "elsewhere/secret").mkdir(parents=True)
        (self.home / "links").symlink_to(self.home / "elsewhere", target_is_directory=True)
        (self.home / "outside").mkdir()
        for fence in ("~/real", "~/missing", "~/links/secret", "~/missing/child"):
            with self.subTest(fence=fence):
                self.config["fenced"] = [fence]
                self.config["follow"] = ["~"] if fence == "~/links/secret" else []
                self.load()
                proc = self.cli("where", "--cwd", str(self.home / "outside"))
                self.assertEqual(proc.returncode, 0, proc.stderr)

    def test_unreadable_fence_fails_closed_without_todo(self):
        original = os.lstat
        fence = self.home.resolve() / "secret"

        def unreadable(path, *args, **kwargs):
            if Path(path) == fence:
                raise PermissionError("invented denial")
            return original(path, *args, **kwargs)

        with patch.object(os, "lstat", side_effect=unreadable), \
                patch.object(subprocess, "run") as run:
            with self.assertRaisesRegex(self.c.CompartmentConfigError, "cannot check.*~/secret") as caught:
                self.load(todo_command=[sys.executable])
        self.assertNotIsInstance(caught.exception, self.c.FenceLinkError)
        run.assert_not_called()

    def test_multiple_links_keep_order_and_dedupe_spellings(self):
        (self.home / "other").symlink_to(self.home / "real", target_is_directory=True)
        self.config["fenced"] = ["~/other", "~/secret", str(self.home / "secret")]
        exc = self.refusal()
        self.assertEqual(exc.links, [self.home / "other", self.home / "secret"])
        self.assertEqual(str(exc), '; '.join(
            f'compartments: the fenced folder {value} is a link; put the folder it points to in '
            '"fenced" instead, or remove the link' for value in ("~/other", "~/secret")))

    def assert_one_link_and_item(self, spellings):
        argv = self.todo_tool()
        self.config["fenced"] = spellings
        exc = self.refusal(todo_command=argv)
        self.assertEqual(exc.links, [self.home / "secret"])
        self.assertEqual(str(exc).count("compartments: the fenced folder"), 1)
        self.assertIn(f"the fenced folder {spellings[0]} is a link", str(exc))
        self.assertEqual(len(self.items()), 2)
        self.assertIn(f"the fenced folder {self.home / 'secret'} is a link.", self.items()[1]["text"])

    def test_case_alias_is_one_link_and_item(self):
        probe = self.home / "case-probe"
        probe.touch()
        try:
            same = os.path.samefile(probe, self.home / "CASE-PROBE")
        except FileNotFoundError:
            same = False
        if not same:
            self.skipTest("fixture volume is case-sensitive")
        self.assert_one_link_and_item(["~/secret", "~/SECRET"])

    def test_common_link_above_fences_keeps_both_in_first_round(self):
        self.config["follow"] = ["~"]
        (self.home / "top").mkdir()
        (self.home / "via").symlink_to(self.home / "top", target_is_directory=True)
        for name in ("a", "b"):
            (self.home / "top" / name).symlink_to(self.home / "real", target_is_directory=True)
        self.config["fenced"] = ["~/via/a", "~/via/b"]
        with patch.object(os, "lstat", wraps=os.lstat) as probe:
            exc = self.refusal()
        self.assertEqual(exc.links, [self.home / "via/a", self.home / "via/b"])
        self.assertEqual(str(exc), '; '.join(
            f'compartments: the fenced folder {value} is a link; put the folder it points to in '
            '"fenced" instead, or remove the link' for value in self.config["fenced"]))
        paths = [Path(call.args[0]) for call in probe.call_args_list]
        for name in ("a", "b"):
            self.assertEqual(paths.count(self.home.resolve() / "top" / name), 1)
        # A below-base link would put b in round 2: the refusal after a must skip it.
        self.config["fenced"] = ["~/top/a", "~/via/b"]
        with patch.object(os, "lstat", wraps=os.lstat) as probe:
            exc = self.refusal()
        self.assertEqual(exc.links, [self.home / "top/a"])
        self.assertNotIn(self.home.resolve() / "top/b",
                         [Path(call.args[0]) for call in probe.call_args_list])

    def test_home_walk_errors_fail_closed_naming_home(self):
        self.config["fenced"] = ["~/secret", "~/missing"]
        for failure in (ValueError("invented"), OSError("invented")):
            with self.subTest(failure=type(failure).__name__), \
                    patch.object(self.c, "walk_resolve", side_effect=failure), \
                    patch.object(os, "lstat", wraps=os.lstat) as probe:
                with self.assertRaisesRegex(self.c.CompartmentConfigError,
                                            "compartments: cannot check the home folder, so the fenced folders cannot be checked"):
                    self.load()
                probe.assert_not_called()

    def test_resolved_home_alias_is_one_link_and_item(self):
        alias = str(self.home.resolve() / "secret")
        if alias == str(self.home / "secret"):
            self.skipTest("fixture home has no distinct resolved spelling")
        self.assert_one_link_and_item(["~/secret", alias])

    def test_todo_command_validation_without_links(self):
        self.config["fenced"] = []
        self.load()
        message = ("member config: todo_command must be a list of strings whose first is an "
                   "absolute or ~/ path")
        for value in ("x", [], [""], ["rel/tool"], [1], ["/bin/x", "a\nb"],
                      ["/bin/x", "a\x00b"], ["/bin/x", ""], None):
            with self.subTest(value=value):
                with self.assertRaises(self.c.MemberConfigError) as caught:
                    self.load(todo_command=value)
                self.assertEqual(str(caught.exception), message)

    def todo_tool(self):
        tool = self.home / "todo.py"
        self.store = self.home / "items.json"
        self.store.write_text(json.dumps({"todos": [{"text": "water the invented ferns", "done": False}]}))
        tool.write_text('''import json, pathlib, sys
root = pathlib.Path(__file__).parent
store = root / "items.json"
data = json.loads(store.read_text())
command = sys.argv[1]
if (root / ("fail-" + command)).exists():
    print("water the invented ferns")
    print("water the invented ferns", file=sys.stderr)
    sys.exit(1)
if command == "list":
    assert sys.argv[2:] == ["--json"]
    print(json.dumps({"open": [t for t in data["todos"] if not t["done"]],
                      "done": [t for t in data["todos"] if t["done"]]}))
else:
    assert command == "add" and len(sys.argv) == 3
    data["todos"].append({"text": " ".join(sys.argv[2].split()), "done": False})
    store.write_text(json.dumps(data))
''')
        return [sys.executable, str(tool)]

    def items(self):
        return json.loads(self.store.read_text())["todos"]

    def test_todo_two_refusals_one_open_item_with_collapsed_whitespace(self):
        argv = self.todo_tool()
        # A space in the link makes the tool's whitespace normalization observable.
        link = self.home / "secret  garden"
        link.symlink_to(self.home / "real", target_is_directory=True)
        self.config["fenced"] = [str(link)]
        for _ in range(2):
            self.refusal(todo_command=argv)
        self.assertEqual(self.items(), [
            {"text": "water the invented ferns", "done": False},
            {"text": f'Voice refused a compartment map: the fenced folder {self.home}/secret garden is a '
                     'link. Put the folder it points to in "fenced" instead, or remove the link.', "done": False}])

    def test_todo_two_links_and_duplicate_spelling(self):
        argv = self.todo_tool()
        (self.home / "other").symlink_to(self.home / "real", target_is_directory=True)
        self.config["fenced"] = ["~/secret", "~/other", str(self.home / "secret")]
        self.refusal(todo_command=argv)
        self.assertEqual(len(self.items()), 3)
        for item, link in zip(self.items()[1:], ("secret", "other")):
            self.assertIn(f"the fenced folder {self.home / link} is a link", item["text"])
            self.assertFalse(item["done"])

    def test_todo_marker_ends_at_sentence(self):
        argv = self.todo_tool()
        longer = self.home / "secret is a link/x"
        seeded = {"text": f"Voice refused a compartment map: the fenced folder {longer} is a link. "
                         'Put the folder it points to in "fenced" instead, or remove the link.',
                  "done": False}
        self.store.write_text(json.dumps({"todos": [seeded]}))
        self.refusal(todo_command=argv)
        self.assertEqual(len(self.items()), 2)
        self.assertEqual(self.items()[0], seeded)
        self.assertEqual(self.items()[1], {
            "text": f"Voice refused a compartment map: the fenced folder {self.home / 'secret'} is a link. "
                    'Put the folder it points to in "fenced" instead, or remove the link.',
            "done": False})

    def test_todo_prefixed_full_item_does_not_dedupe(self):
        argv = self.todo_tool()
        text = (f"Voice refused a compartment map: the fenced folder {self.home / 'secret'} is a link. "
                'Put the folder it points to in "fenced" instead, or remove the link.')
        seeded = {"text": "extra invented words " + text, "done": False}
        self.store.write_text(json.dumps({"todos": [seeded]}))
        self.refusal(todo_command=argv)
        self.assertEqual(self.items(), [seeded, {"text": text, "done": False}])

    def test_todo_done_item_does_not_dedupe(self):
        argv = self.todo_tool()
        self.refusal(todo_command=argv)
        data = self.items()
        data[-1]["done"] = True
        self.store.write_text(json.dumps({"todos": data}))
        self.refusal(todo_command=argv)
        self.assertEqual([t["done"] for t in self.items()], [False, True, False])
        self.assertEqual(self.items()[1]["text"], self.items()[2]["text"])

    def test_todo_list_failure_keeps_refusal_and_private_output(self):
        argv = self.todo_tool()
        (self.home / "fail-list").touch()
        proc = self.cli("where", todo_command=argv)
        self.assertEqual(proc.returncode, 2, proc.stderr)
        self.assertEqual(proc.stdout, "")
        self.assertTrue(proc.stderr.rstrip().endswith(
            "(could not add a TODO item: todo_command list exited 1)"), proc.stderr)
        self.assertEqual(len(self.items()), 1)

    def test_todo_list_errors_add_nothing_and_hide_output(self):
        argv = [sys.executable]
        private = "water the invented ferns"
        cases = [(OSError(private), "cannot run todo_command"),
                 (subprocess.TimeoutExpired(argv, 10, output=private, stderr=private),
                  "todo_command list timed out")]
        for output in ("not JSON", "[]", '{}', '{"open": {}}'):
            cases.append((subprocess.CompletedProcess(argv, 0, output.encode("utf-8"), private),
                          "todo_command list printed no open list"))
        for result, reason in cases:
            with self.subTest(reason=reason, result=type(result).__name__):
                kwargs = {"side_effect": result} if isinstance(result, Exception) else {"return_value": result}
                with patch.object(subprocess, "run", **kwargs) as run:
                    exc = self.refusal(todo_command=argv)
                self.assertTrue(str(exc).endswith(f"(could not add a TODO item: {reason})"), str(exc))
                self.assertNotIn(private, str(exc))
                run.assert_called_once_with([*argv, "list", "--json"], stdin=subprocess.DEVNULL,
                                            capture_output=True, timeout=10, check=False)

    def test_todo_add_errors_still_try_next_link(self):
        argv = [sys.executable]
        (self.home / "other").symlink_to(self.home / "real", target_is_directory=True)
        self.config["fenced"].append("~/other")
        private = "water the invented ferns"
        for failure, reason in ((OSError(private), "cannot run todo_command"),
                                (subprocess.TimeoutExpired(argv, 10, stderr=private), "todo_command add timed out"),
                                (subprocess.CompletedProcess(argv, 7, private, private), "todo_command add exited 7")):
            with self.subTest(reason=reason):
                with patch.object(subprocess, "run", side_effect=[
                        subprocess.CompletedProcess(argv, 0, b'{"open": []}', ""), failure,
                        subprocess.CompletedProcess(argv, 0, "", "")]) as run:
                    exc = self.refusal(todo_command=argv)
                self.assertTrue(str(exc).endswith(f"(could not add a TODO item: {reason})"), str(exc))
                self.assertNotIn(private, str(exc))
                self.assertEqual(len(run.call_args_list), 3)
                for call, link in zip(run.call_args_list[1:], ("secret", "other")):
                    self.assertEqual(call.args[0][1], "add")
                    self.assertEqual(len(call.args[0]), 3)
                    self.assertIn(f"the fenced folder {self.home / link} is a link", call.args[0][2])

    def test_todo_private_config_and_home_arguments_through_cli(self):
        argv = self.todo_tool()
        self.h.write("private.json", {"todo_command": [argv[0], "~/todo.py"]})
        for _ in range(2):
            proc = self.cli("where")
            self.assertEqual(proc.returncode, 2, proc.stderr)
            self.assertEqual(proc.stdout, "")
        self.assertEqual(len(self.items()), 2)
        # All home-relative argv elements expand, including the executable.
        (self.home / "python").symlink_to(sys.executable)
        with patch.object(subprocess, "run", return_value=subprocess.CompletedProcess(
                [], 0, b'{"open": []}', "")) as run:
            self.refusal(todo_command=["~/python", "~/todo.py"])
        self.assertEqual(run.call_args_list[0].args[0],
                         [str(self.home / "python"), str(self.home / "todo.py"), "list", "--json"])

    def test_without_todo_command_runs_nothing(self):
        with patch.object(subprocess, "run") as run:
            self.refusal()
        run.assert_not_called()

    def test_non_link_never_runs_todo_command(self):
        argv = self.todo_tool()
        self.config["fenced"] = ["~/real"]
        with patch.object(subprocess, "run") as run:
            self.load(todo_command=argv)
        run.assert_not_called()
        self.assertEqual(len(self.items()), 1)


class Compartments(unittest.TestCase):
    def setUp(self):
        self.h = Harness()
        self.addCleanup(self.h.dir.cleanup)
        self.config = {"version": 1, "fenced": ["~/garden-club"],
                       "compartments": {"work": {"folders": ["~/projects/work", "~/.hub", "~/.other-hub"]},
                                        "client": {"folders": ["~/projects/work-site", "~/projects/client"]}},
                       "hub": {"paths": ["~/.hub/projects", "~/.other-hub/projects"], "routes": {"client-stack": "client"}}}
        self.h.write("compartments.json", self.config)
        self.member = self.h.member({**ADA, "compartments": "compartments.json"})
        sys.path.insert(0, str(SCRIPTS))
        import crew_decisions
        self.c = crew_decisions

    def live_line(self, **changes):
        return {"timestamp": "2026-10-20T10:00:00Z", "work": "~/projects/work/notes/x.md",
                "question": "Keep the review queue?", "ada_pick": "Keep it", "sam_answer": "Keep it", **changes}

    def record_day_log(self, work, *, stdin=False, cwd=None):
        flags = ("--cwd", str(cwd or self.h.root))
        if stdin:
            values = {"work": str(work), "kind": "decided", "category": "scope", "tier": "high",
                      "question": "Keep the queue?", "pick": "Keep it"}
            return subprocess.run([sys.executable, str(CREW), "--member", self.member,
                                   "record", "--stdin", *flags], input=json.dumps(values), text=True,
                                  capture_output=True, cwd=self.h.root,
                                  env={**os.environ, "HOME": str(TEST_HOME)}, timeout=subprocess_timeout())
        return self.h.crew(self.member, "record", "--work", str(work), "--kind", "decided",
                           "--category", "scope", "--tier", "high", "--question", "Keep the queue?",
                           "--ada-pick", "Keep it", *flags)

    def test_record_day_log_uses_declared_compartment_by_flags_and_stdin(self):
        for stdin in (False, True):
            with self.subTest(stdin=stdin):
                (self.h.root / "state/live.jsonl").unlink(missing_ok=True)
                work = self.h.root.resolve() / "state/autonomous/work/2026-09-01.md"
                proc = self.record_day_log(work, stdin=stdin)
                self.assertEqual(proc.returncode, 0, proc.stderr)
                rows = [json.loads(line) for line in self.h.read("state/live.jsonl").splitlines()]
                self.assertEqual(len(rows), 1)
                self.assertEqual(rows[0]["compartment"], "work")
                self.assertEqual(rows[0]["work"], str(work))
                self.assertEqual(rows[0]["fence_folder"], self.c.fold(self.c.encode(work)))
                self.assertNotIn("fence_folder_resolved", rows[0])
                (self.h.root / "state/live.jsonl").unlink()

    def test_record_day_log_project_and_declared_name_precedence(self):
        work = self.h.root / "state/autonomous/p-app/2026-09-01.md"
        for declared, expected in ((False, "p:app"), (True, "p-app")):
            with self.subTest(declared=declared):
                (self.h.root / "state/live.jsonl").unlink(missing_ok=True)
                if declared:
                    self.config["compartments"]["p-app"] = {"folders": []}
                    self.save_config()
                proc = self.record_day_log(work)
                self.assertEqual(proc.returncode, 0, proc.stderr)
                self.assertEqual(json.loads(self.h.read("state/live.jsonl"))["compartment"], expected)
                (self.h.root / "state/live.jsonl").unlink()

    def test_record_day_log_resolves_state_link_and_parent_components(self):
        state = self.h.root / "state"
        for folder in ("work", "client"):
            (state / "autonomous" / folder).mkdir(parents=True, exist_ok=True)
        link = self.h.root / "state-link"
        link.symlink_to(state, target_is_directory=True)
        for work in (link / "autonomous/work/x.md", state / "autonomous/client/../work/x.md"):
            with self.subTest(work=str(work)):
                (state / "live.jsonl").unlink(missing_ok=True)
                proc = self.record_day_log(work)
                self.assertEqual(proc.returncode, 0, proc.stderr)
                row = json.loads(self.h.read("state/live.jsonl"))
                self.assertEqual(row["compartment"], "work")
                self.assertEqual(row["work"], str(work))
                if work.is_relative_to(link):
                    self.assertEqual(row["fence_folder"], self.c.fold(self.c.encode(work)))
                    self.assertEqual(row["fence_folder_resolved"],
                                     self.c.fold(self.c.encode(state.resolve() / "autonomous/work/x.md")))
                else:
                    self.assertEqual(row["fence_folder"],
                                     self.c.fold(self.c.encode(state / "autonomous/work/x.md")))
                (state / "live.jsonl").unlink()

    def test_record_day_log_fenced_compartments_refuse_without_writing(self):
        for folder in ("fenced", "p-garden-club"):
            with self.subTest(folder=folder):
                proc = self.record_day_log(self.h.root / "state/autonomous" / folder / "x.md")
                self.assertEqual(proc.returncode, 4, proc.stderr)
                self.assertEqual(proc.stderr.strip(), "crew_decisions: refusing: fenced")
                self.assertEqual(proc.stdout, "")
                self.assertFalse((self.h.root / "state/live.jsonl").exists())

    def test_record_day_log_project_encoding_and_hub_fences_refuse_without_writing(self):
        for project, fence in (("zz.secret", "~/projects/zz.secret"),
                               ("zz_secret", "~/projects/zz_secret"),
                               (".zzhidden", "~/.zzhidden"),
                               ("zzsecret", "~/.other-hub/projects/zzsecret")):
            with self.subTest(project=project):
                self.config["fenced"] = [fence]
                self.save_config()
                proc = self.record_day_log(self.h.root / "state/autonomous" / ("p-" + project) / "x.md")
                self.assertEqual(proc.returncode, 4, proc.stderr)
                self.assertEqual(proc.stderr.strip(), "crew_decisions: refusing: fenced")
                self.assertEqual(proc.stdout, "")
                self.assertFalse((self.h.root / "state/live.jsonl").exists())

    def test_record_day_log_unfenced_project_with_hub(self):
        proc = self.record_day_log(self.h.root / "state/autonomous/p-app/x.md")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertEqual(json.loads(self.h.read("state/live.jsonl"))["compartment"], "p:app")

    def test_record_day_log_unknown_compartment_refuses_without_naming_it(self):
        proc = self.record_day_log(self.h.root / "state/autonomous/nowhere/x.md")
        self.assertEqual(proc.returncode, 2, proc.stderr)
        self.assertEqual(proc.stderr.strip(),
                         "crew_decisions: record: the day log's folder is not a known compartment")
        self.assertNotIn("nowhere", proc.stderr + proc.stdout)
        self.assertFalse((self.h.root / "state/live.jsonl").exists())

    def test_record_day_log_keeps_cwd_and_work_fence_precedence(self):
        work = self.h.root / "state/autonomous/nowhere/x.md"
        proc = self.record_day_log(work, cwd=TEST_HOME / "garden-club")
        self.assertEqual(proc.returncode, 4, proc.stderr)
        self.config["fenced"].append(str(work.parent))
        self.save_config()
        proc = self.record_day_log(work)
        self.assertEqual(proc.returncode, 4, proc.stderr)
        self.assertFalse((self.h.root / "state/live.jsonl").exists())

    def test_record_day_log_unrelated_paths_keep_path_compartment(self):
        for relative in ("state/autonomous/2026-09-01.md", "other/autonomous/work/x.md"):
            with self.subTest(relative=relative):
                work = self.h.root / relative
                where = self.h.crew(self.member, "where", "--cwd", str(work), "--json")
                self.assertEqual(where.returncode, 0, where.stderr)
                proc = self.record_day_log(work)
                self.assertEqual(proc.returncode, 0, proc.stderr)
                self.assertEqual(json.loads(self.h.read("state/live.jsonl"))["compartment"],
                                 json.loads(where.stdout)["compartment"])
                (self.h.root / "state/live.jsonl").unlink()

    def test_record_day_log_without_map_has_no_compartment(self):
        self.member = self.h.member(ADA)
        proc = self.record_day_log(self.h.root / "state/autonomous/work/2026-09-01.md")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertNotIn("compartment", json.loads(self.h.read("state/live.jsonl")))

    def test_record_mode_is_last_after_compartment_and_resolved_folder(self):
        home = self.h.root.resolve() / "home"
        target = home / "projects/work"
        target.mkdir(parents=True)
        (home / "work").symlink_to(target, target_is_directory=True)
        self.config["follow"] = ["~"]
        with patch.dict(os.environ, {"HOME": str(home)}):
            self.save_config()
            for work, ending in (("~/projects/work/x.md", ["fence_folder", "compartment", "mode"]),
                                 ("~/work/x.md", ["fence_folder", "fence_folder_resolved", "compartment", "mode"])):
                with self.subTest(work=work):
                    proc = self.h.run(CREW, "--member", self.member, "record", "--work", work,
                                      "--kind", "decided", "--category", "scope", "--tier", "high",
                                      "--question", "Keep it small?", "--ada-pick", "Keep it",
                                      "--mode", "tactical", env={"HOME": str(home)})
                    self.assertEqual(proc.returncode, 0, proc.stderr)
                    row = json.loads(self.h.read("state/live.jsonl").splitlines()[-1])
                    self.assertEqual(row["compartment"], "work")
                    self.assertEqual(row["mode"], "tactical")
                    self.assertEqual(list(row)[-len(ending):], ending)

    def test_record_resolves_links_before_parent_components(self):
        home = self.h.root.resolve() / "home"
        work = home / "projects/work"
        work.mkdir(parents=True)
        (home / "elsewhere/a").mkdir(parents=True)
        secret = home / "elsewhere/secret"
        secret.mkdir()
        (secret / "y.md").write_text("A fictional note.")
        (work / "link").symlink_to(home / "elsewhere/a", target_is_directory=True)
        self.config["follow"] = ["~"]
        self.h.write("private.json", {"sources": [{"name": "live", "kind": "live", "consent": "2026-10-20"}]})
        with patch.dict(os.environ, {"HOME": str(home)}):
            self.save_config()
            def cli(*args):
                return self.h.run(CREW, "--member", self.member, *args, env={"HOME": str(home)})
            proc = cli("record", "--work", "~/projects/work/link/../secret/y.md", "--kind", "escalated",
                       "--category", "scope", "--tier", "low", "--question", "Keep the review queue?",
                       "--ada-pick", "Keep it", "--sam-answer", "Keep it")
            self.assertEqual(proc.returncode, 0, proc.stderr)
            line = json.loads(self.h.read("state/live.jsonl"))
            with self.subTest(field="fence_folder"):
                self.assertEqual(line["fence_folder"], self.c.fold(self.c.encode(work / "secret/y.md")))
            with self.subTest(field="fence_folder_resolved"):
                self.assertEqual(line.get("fence_folder_resolved"), self.c.fold(self.c.encode(secret / "y.md")))
            with self.subTest(field="compartment"):
                self.assertNotEqual(line["compartment"], "work")
            proc = cli("sources", "mine")
            self.assertEqual(proc.returncode, 0, proc.stderr)
            self.assertIn("kept 1 answers", proc.stdout)
            self.config["fenced"].append("~/elsewhere/secret")
            self.save_config()
            proc = cli("similar", "--compartment", "all", "--corpus", "state/decisions-live.jsonl",
                       "--query", "Keep the review queue?", "--json")
            self.assertEqual(proc.returncode, 0, proc.stderr)
            self.assertEqual(json.loads(proc.stdout), [])

    def test_real_path_record_is_hidden_by_a_later_link_parent_fence(self):
        home = self.h.root.resolve() / "home"
        target = home / "projects/acme"
        target.mkdir(parents=True)
        (home / "work").symlink_to(target, target_is_directory=True)
        self.config["follow"] = ["~"]
        self.h.write("private.json", {"sources": [{"name": "live", "kind": "live", "consent": "2026-10-20"}]})
        with patch.dict(os.environ, {"HOME": str(home)}):
            self.save_config()
            def cli(*args):
                return self.h.run(CREW, "--member", self.member, *args, env={"HOME": str(home)})
            proc = cli("record", "--work", str(target / "secret/x.md"), "--kind", "escalated",
                       "--category", "scope", "--tier", "low", "--question", "Keep the review queue?",
                       "--ada-pick", "Keep it", "--sam-answer", "Keep it")
            self.assertEqual(proc.returncode, 0, proc.stderr)
            proc = cli("sources", "mine")
            self.assertEqual(proc.returncode, 0, proc.stderr)
            self.assertIn("kept 1 answers", proc.stdout)
            for fence, count in (("~/work/other", 1), ("~/work/secret", 0)):
                with self.subTest(fence=fence):
                    self.config["fenced"] = [fence]
                    self.save_config()
                    proc = cli("similar", "--compartment", "all", "--corpus", "state/decisions-live.jsonl",
                               "--query", "Keep the review queue?", "--json")
                    self.assertEqual(proc.returncode, 0, proc.stderr)
                    self.assertEqual(len(json.loads(proc.stdout)), count)
            proc = cli("sources", "mine")
            self.assertEqual(proc.returncode, 0, proc.stderr)
            self.assertIn("kept 0 answers", proc.stdout)
            self.assertEqual(self.h.read("state/decisions-live.jsonl"), "")

    def test_real_path_message_is_hidden_by_a_later_link_parent_fence(self):
        home = self.h.root.resolve() / "home"
        target = home / "projects/acme"
        target.mkdir(parents=True)
        (home / "work").symlink_to(target, target_is_directory=True)
        self.config["follow"] = ["~"]
        # macOS temp paths resolve beneath /private, outside this fixture's intended exclusions.
        self.member = self.h.member({**ADA, "compartments": "compartments.json",
                                     "filters": {**ADA["filters"], "excluded_folders": "garden-club"}})
        text = "keep every review queue verdict for later scoring"
        with patch.dict(os.environ, {"HOME": str(home)}):
            self.save_config()
            self.h.session(self.c.encode(target), "s1",
                           {**said("2026-09-01T00:00:00Z", text), "cwd": str(target / "secret")})
            def cli(*args):
                return self.h.run(CREW, "--member", self.member, *args, env={"HOME": str(home)})
            proc = cli("mine", "--projects", str(self.h.projects), "--out", "mined.jsonl")
            self.assertEqual(proc.returncode, 0, proc.stderr)
            self.assertEqual(len(self.h.read("mined.jsonl").splitlines()), 1)
            for fence, count in (("~/work/other", 1), ("~/work/secret", 0)):
                with self.subTest(fence=fence):
                    self.config["fenced"] = [fence]
                    self.save_config()
                    proc = cli("similar", "--compartment", "all", "--corpus", "mined.jsonl",
                               "--query", text, "--json")
                    self.assertEqual(proc.returncode, 0, proc.stderr)
                    self.assertEqual(len(json.loads(proc.stdout)), count)

    def test_real_path_stored_spelling_matches_a_link_parent_fence(self):
        home = self.h.root.resolve() / "home"
        target = home / "projects/acme"
        target.mkdir(parents=True)
        (home / "work").symlink_to(target, target_is_directory=True)
        self.config["follow"] = ["~"]
        record = {"project": "acme", "compartment": "work",
                  "fence_folder": self.c.fold(self.c.encode(target / "secret/x.md"))}
        with patch.dict(os.environ, {"HOME": str(home)}):
            for fence, compartment in (("~/work/other", "work"), ("~/work/secret", "fenced")):
                with self.subTest(fence=fence):
                    self.config["fenced"] = [fence]
                    compartments = self.c.check_compartments(self.config)
                    self.c.refuse_fence_links(compartments)
                    self.assertEqual(self.c.record_compartment(compartments, record), compartment)
            self.config.pop("follow")
            self.config["fenced"] = ["~/work/other"]
            compartments = self.c.check_compartments(self.config)
            with self.assertRaises(self.c.CompartmentConfigError):
                self.c.refuse_fence_links(compartments)
            self.assertEqual(self.c.record_compartment(compartments, record), "fenced")

    def test_record_keeps_both_spellings_and_a_link_fence_hides_it(self):
        home = self.h.root / "home"
        target = home / "projects/acme"
        target.mkdir(parents=True)
        link = home / "work"
        link.symlink_to(target, target_is_directory=True)
        self.config["follow"] = ["~"]
        self.h.write("private.json", {"sources": [{"name": "live", "kind": "live", "consent": "2026-10-20"}]})
        with patch.dict(os.environ, {"HOME": str(home)}):
            self.save_config()
            def cli(*args):
                return self.h.run(CREW, "--member", self.member, *args, env={"HOME": str(home)})
            proc = cli("record", "--work", "~/work/secret/x.md", "--kind", "escalated",
                       "--category", "scope", "--tier", "low", "--question", "Keep the review queue?",
                       "--ada-pick", "Keep it", "--sam-answer", "Keep it")
            self.assertEqual(proc.returncode, 0, proc.stderr)
            line = json.loads((self.h.root / "state/live.jsonl").read_text())
            lexical = self.c.fold(self.c.encode(home / "work/secret/x.md"))
            resolved = self.c.fold(self.c.encode(target.resolve() / "secret/x.md"))
            proc = cli("sources", "mine")
            self.assertEqual(proc.returncode, 0, proc.stderr)
            [record] = [json.loads(row) for row in self.h.read("state/decisions-live.jsonl").splitlines()]
            self.config["fenced"].append("~/work/secret")
            self.save_config()
            proc = cli("similar", "--compartment", "all", "--corpus", "state/decisions-live.jsonl",
                       "--query", "Keep the review queue?", "--json")
            self.assertEqual(proc.returncode, 0, proc.stderr)
            self.assertEqual(json.loads(proc.stdout), [])
            for stored in (line, record):
                self.assertEqual(stored["fence_folder"], lexical)
                self.assertEqual(stored["fence_folder_resolved"], resolved)
                keys = list(stored)
                self.assertEqual(keys.index("fence_folder_resolved"), keys.index("fence_folder") + 1)
            proc = cli("sources", "mine")
            self.assertEqual(proc.returncode, 0, proc.stderr)
            self.assertIn("kept 0 answers", proc.stdout)

    def test_resolved_folder_spelling_is_validated_and_rechecked(self):
        self.config["fenced"].append("~/projects/client/secret")
        m = self.save_config()
        clear = self.c.fold(self.c.encode("~/projects/work"))
        fenced = self.c.fold(self.c.encode("~/projects/client/secret/x.md"))
        for spelling in ("", None, 3, ["x"], "x", " ", "~/projects/client/secret", "-Users-Sam", fenced):
            with self.subTest(spelling=spelling, seam="record"):
                self.assertEqual(self.c.record_compartment(m.compartments,
                                 {"project": "work", "compartment": "work", "fence_folder": clear,
                                  "fence_folder_resolved": spelling}), "fenced")
            with self.subTest(spelling=spelling, seam="live"):
                self.assertEqual(self.c.live_record(m, self.live_line(fence_folder=clear,
                                 fence_folder_resolved=spelling)), "in a fenced folder")
        record = self.c.live_record(m, self.live_line(fence_folder=clear, fence_folder_resolved=clear))
        self.assertEqual(record.get("fence_folder_resolved"), clear)
        self.assertEqual(self.c.record_compartment(m.compartments, record), "p:live")
        no_map = self.c.load_member({**ADA, "state_dir": str(self.h.root / "state")})
        record = self.c.live_record(no_map, self.live_line(fence_folder=clear, fence_folder_resolved="x"))
        self.assertNotIn("fence_folder_resolved", record)

    def test_record_relative_cwd_keeps_the_absolute_spelling_and_line(self):
        self.save_config()
        proc = self.h.crew(self.member, "record", "--cwd", "work", "--work", "notes/x.md", "--kind", "escalated",
                           "--category", "scope", "--tier", "low", "--question", "Keep the review queue?",
                           "--ada-pick", "Keep it", "--sam-answer", "Keep it")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        line = json.loads((self.h.root / "state/live.jsonl").read_text())
        spelling = self.c.fold(self.c.encode(self.h.root.resolve() / "work/notes/x.md"))
        self.assertEqual(line["fence_folder"], spelling)
        self.assertNotIn("fence_folder_resolved", line)
        self.h.write("private.json", {"sources": [{"name": "live", "kind": "live", "consent": "2026-10-20"}]})
        proc = self.h.crew(self.member, "sources", "mine")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertIn("kept 1 answers", proc.stdout)
        [record] = [json.loads(row) for row in self.h.read("state/decisions-live.jsonl").splitlines()]
        self.assertEqual(record["fence_folder"], spelling)

    def test_record_repeated_home_slashes_keep_the_home_spelling(self):
        for work in ("~//x", "~///x"):
            with self.subTest(work=work):
                proc = self.h.crew(self.member, "record", "--work", work, "--kind", "escalated",
                                   "--category", "scope", "--tier", "low", "--question", "Keep the review queue?",
                                   "--ada-pick", "Keep it", "--sam-answer", "Keep it")
                self.assertEqual(proc.returncode, 0, proc.stderr)
                line = json.loads((self.h.root / "state/live.jsonl").read_text().splitlines()[-1])
                self.assertEqual(line["fence_folder"], self.c.fold(self.c.encode(TEST_HOME / "x")))

    def test_record_tilde_cwd_under_a_map_is_an_ordinary_name(self):
        proc = self.h.crew(self.member, "record", "--cwd", "~5", "--work", "x", "--kind", "escalated",
                           "--category", "scope", "--tier", "low", "--question", "Keep the review queue?",
                           "--ada-pick", "Keep it", "--sam-answer", "Keep it")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        line = json.loads((self.h.root / "state/live.jsonl").read_text())
        self.assertEqual(line["fence_folder"], self.c.fold(self.c.encode(self.h.root.resolve() / "~5/x")))

    def test_record_and_live_line_with_a_tilde_name_do_not_crash(self):
        no_map = self.h.member(ADA, "no-map.json")
        self.h.write("private.json", {"sources": [{"name": "live", "kind": "live", "consent": "2026-10-20"}]})
        for member in (no_map, self.member):
            for cwd in (None, "work"):
                with self.subTest(member=member, cwd=cwd):
                    proc = self.h.crew(member, "record", *(["--cwd", cwd] if cwd else []),
                                       "--work", "~5 minute fix", "--kind", "escalated",
                                       "--category", "scope", "--tier", "low", "--question", "Keep the review queue?",
                                       "--ada-pick", "Keep it", "--sam-answer", "Keep it")
                    self.assertEqual(proc.returncode, 0, proc.stderr)
                    log = self.h.root / "state/live.jsonl"
                    line = json.loads(log.read_text().splitlines()[-1])
                    base = self.h.root.resolve() / cwd if cwd else self.h.root.resolve()
                    self.assertEqual(line["fence_folder"], self.c.fold(self.c.encode(base / "~5 minute fix")))
            with self.subTest(member=member, source="live"):
                log = self.h.root / "state/live.jsonl"
                log.parent.mkdir(exist_ok=True)
                log.write_text(json.dumps(self.live_line(work="~5 minute fix")) + "\n")
                proc = self.h.crew(member, "sources", "mine")
                self.assertEqual(proc.returncode, 0, proc.stderr)
                self.assertIn("kept 1 answers" if member == no_map else "kept 0 answers", proc.stdout)
                if member == self.member:
                    self.assertIn("1 in a fenced folder", proc.stdout)

    def test_mined_spelling_is_normalised(self):
        cwd = str(TEST_HOME / "projects/work/open/../secret-sub")
        text = "keep every review queue verdict for later scoring"
        self.h.session(self.c.encode("~/projects/work"), "s1", said("2026-09-01T00:00:00Z", text, cwd=cwd))
        proc = self.h.crew(self.member, "mine", "--projects", str(self.h.projects), "--out", "mined.jsonl")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        [record] = [json.loads(row) for row in self.h.read("mined.jsonl").splitlines()]
        self.assertEqual(record["fence_folder"], self.c.fold(self.c.encode(TEST_HOME / "projects/work/secret-sub")))
        self.config["fenced"].append("~/projects/work/secret-sub")
        self.save_config()
        proc = self.h.crew(self.member, "similar", "--compartment", "all", "--corpus", "mined.jsonl",
                           "--query", text, "--json")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertEqual(json.loads(proc.stdout), [])

    def test_live_line_spelling_never_outranks_a_fenced_work_path(self):
        self.config["fenced"].append("~/projects/client/secret")
        m = self.save_config()
        for spelling in (self.c.fold(self.c.encode("~/projects/work")), "x", " "):
            with self.subTest(spelling=spelling):
                self.assertEqual(self.c.live_record(m, self.live_line(work="~/projects/client/secret/x.md",
                                 fence_folder=spelling)), "in a fenced folder")

    def test_record_stores_the_resolved_work_under_a_map(self):
        target = TEST_HOME / "projects/client/secret"
        target.mkdir(parents=True, exist_ok=True)
        link = TEST_HOME / "link-in"
        link.symlink_to(target, target_is_directory=True)
        self.addCleanup(link.unlink)
        proc = self.h.crew(self.member, "record", "--work", str(link / "x.md"), "--kind", "escalated",
                           "--category", "scope", "--tier", "low", "--question", "Keep the review queue?",
                           "--ada-pick", "Keep it", "--sam-answer", "Keep it")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        line = json.loads((self.h.root / "state/live.jsonl").read_text())
        self.assertEqual(line["fence_folder"], self.c.fold(self.c.encode(link / "x.md")))
        self.assertEqual(line["fence_folder_resolved"], self.c.fold(self.c.encode(target.resolve() / "x.md")))
        self.config["fenced"].append("~/projects/client/secret")
        self.save_config()
        self.h.write("private.json", {"sources": [{"name": "live", "kind": "live", "consent": "2026-10-20"}]})
        proc = self.h.crew(self.member, "sources", "mine")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertIn("kept 0 answers", proc.stdout)
        proc = self.h.crew(self.member, "similar", "--compartment", "all", "--corpus", "state/decisions-live.jsonl",
                           "--query", "Keep the review queue?", "--json")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertEqual(json.loads(proc.stdout), [])

    def test_stored_spelling_must_look_like_one(self):
        m = self.save_config()
        for spelling in (self.c.encode("~/Projects/Client/Secret/x.md"), "~/projects/client/secret/x.md", "x", " "):
            with self.subTest(spelling=spelling):
                self.assertEqual(self.c.record_compartment(m.compartments, {"project": "work", "compartment": "work",
                                 "fence_folder": spelling}), "fenced")
                self.assertEqual(self.c.live_record(m, self.live_line(fence_folder=spelling)), "in a fenced folder")
        clear = self.c.fold(self.c.encode("~/projects/work"))
        self.assertEqual(self.c.record_compartment(m.compartments, {"project": "work", "compartment": "work",
                         "fence_folder": clear}), "work")
        self.assertEqual(self.c.live_record(m, self.live_line(fence_folder=clear))["fence_folder"], clear)
        no_map = self.c.load_member({**ADA, "state_dir": str(self.h.root / "state")})
        self.assertEqual(self.c.live_record(no_map, self.live_line(fence_folder="x"))["fence_folder"],
                         self.c.fold(self.c.encode("~/projects/work/notes/x.md")))

    def test_record_mined_under_another_home_is_fenced_by_a_home_fence(self):
        with patch.dict(os.environ, {"HOME": "/Users/sam"}):
            self.config["fenced"] = ["~/projects/work/secret-sub"]
            m = self.save_config()
            self.assertEqual(self.c.record_compartment(m.compartments, {"project": "work", "compartment": "work",
                             "fence_folder": self.c.fold(self.c.encode("/Users/al/projects/work/secret-sub/notes"))}), "fenced")
            self.assertEqual(self.c.live_record(m, self.live_line(work="/Users/al/projects/work/secret-sub/x.md")),
                             "in a fenced folder")
            self.assertEqual(self.c.record_compartment(m.compartments, {"project": "work", "compartment": "work",
                             "fence_folder": self.c.fold(self.c.encode("/Users/al/projects/work"))}), "work")
            self.assertEqual(self.c.folder_compartment(m.compartments, "-Users-al-projects-work-secret-sub"),
                             "p:work-secret-sub")

    def test_record_fence_with_dot_dot_matches_its_folder(self):
        m = self.save_config()
        self.config["fenced"] = ["~/projects/client/../client/secret"]
        m = replace(m, compartments=self.c.check_compartments(self.config))
        spelling = self.c.fold(self.c.encode("~/projects/client/secret/x.md"))
        self.assertEqual(self.c.record_compartment(m.compartments, {"project": "live", "compartment": "client",
                         "fence_folder": spelling}), "fenced")
        self.assertEqual(self.c.live_record(m, self.live_line(work="~/projects/client/secret/x.md")), "in a fenced folder")

    def test_chunk_drops_the_stored_folder_spelling(self):
        records = [{"id": "message-1", "kind": "message", "project": "work", "split": "train", "text": "keep the review queue",
                    "fence_folder": self.c.fold(self.c.encode("~/projects/work")),
                    "fence_folder_resolved": self.c.fold(self.c.encode("~/projects/real"))},
                   {"id": "message-2", "kind": "message", "project": "work", "split": "train", "text": "keep the scope small"}]
        (self.h.root / "corpus.jsonl").write_text("".join(json.dumps(row) + "\n" for row in records))
        proc = self.h.crew(self.member, "chunk", "--corpus", "corpus.jsonl", "--out-dir", "chunks", "--size", "2")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        chunk = [json.loads(row) for row in self.h.read("chunks/train-01.jsonl").splitlines()]
        expected = [{k: v for k, v in row.items() if k not in ("fence_folder", "fence_folder_resolved")} for row in records]
        self.assertEqual(chunk, expected)
        self.assertEqual([list(row) for row in chunk], [list(row) for row in expected])

    def test_record_stored_folder_spelling_is_rechecked_against_fences(self):
        spelling = self.c.fold(self.c.encode("~/projects/work/secret-sub/notes"))
        for fence in ("~/projects/work/secret-sub", "~/Projects/Work/Secret-Sub"):
            self.config["fenced"] = ["~/garden-club", fence]
            c = self.c.check_compartments(self.config)
            for compartment in ({"compartment": "work"}, {}):
                with self.subTest(fence=fence, compartment=compartment):
                    record = {"project": "work", **compartment, "fence_folder": spelling}
                    self.assertEqual(self.c.record_compartment(c, record), "fenced")
            for record in ({"project": "work", "compartment": "work"},
                           {"project": "work", "compartment": "work",
                            "fence_folder": self.c.fold(self.c.encode("~/projects/work"))}):
                self.assertEqual(self.c.record_compartment(c, record), "work")

    def test_record_malformed_folder_spelling_fails_closed(self):
        c = self.c.check_compartments(self.config)
        for folder in ("", None, 3, ["x"]):
            with self.subTest(folder=folder):
                self.assertEqual(self.c.record_compartment(c, {"project": "work", "compartment": "work",
                                                              "fence_folder": folder}), "fenced")

    def test_record_stored_live_record_folder_is_rechecked(self):
        record = {"project": "live", "compartment": "client",
                  "fence_folder": self.c.fold(self.c.encode("~/projects/client/secret/x.md"))}
        for fenced in (True, False):
            with self.subTest(fenced=fenced):
                self.config["fenced"] = ["~/garden-club"] + (["~/projects/client/secret"] if fenced else [])
                c = self.c.check_compartments(self.config)
                self.assertEqual(self.c.record_compartment(c, record), "fenced" if fenced else "client")

    def test_mine_keeps_the_message_folder_spelling_and_a_later_fence_hides_it(self):
        cwd = str(TEST_HOME / "projects/work/secret-sub")
        text = "keep every review queue verdict for later scoring"
        self.h.session(self.c.encode("~/projects/work"), "s1",
                       {**said("2026-09-01T00:00:00Z", text), "cwd": cwd})
        proc = self.h.crew(self.member, "mine", "--projects", str(self.h.projects), "--out", "mined.jsonl")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        records = [json.loads(line) for line in self.h.read("mined.jsonl").splitlines()]
        self.assertEqual(len(records), 1)
        self.assertEqual(records[0].get("fence_folder"), self.c.fold(self.c.encode(cwd)))
        no_map = self.h.member(ADA, "no-map.json")
        proc = self.h.crew(no_map, "mine", "--projects", str(self.h.projects), "--out", "no-map.jsonl")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        [record] = [json.loads(row) for row in self.h.read("no-map.jsonl").splitlines()]
        self.assertEqual(record.get("fence_folder"), self.c.fold(self.c.encode(cwd)))
        for fenced in (False, True):
            with self.subTest(fenced=fenced):
                self.config["fenced"] = ["~/garden-club"] + ([cwd] if fenced else [])
                self.save_config()
                proc = self.h.crew(self.member, "similar", "--compartment", "all", "--corpus", "mined.jsonl",
                                   "--query", text, "--json")
                self.assertEqual(proc.returncode, 0, proc.stderr)
                self.assertEqual(len(json.loads(proc.stdout)), 0 if fenced else 1)

    def test_mine_drops_a_cwd_linked_into_a_fence_written_by_its_real_path(self):
        home = self.h.root.resolve() / "home"
        target = home / "projects/acme4"
        (target / "secret/inner").mkdir(parents=True)
        (target / "other").mkdir()
        (home / "work4").symlink_to(target, target_is_directory=True)
        self.member = self.h.member({**ADA, "compartments": "compartments.json",
                                     "filters": {**ADA["filters"], "excluded_folders": "garden-club"}})
        self.config["fenced"] = ["~/garden-club", "~/projects/acme4/secret"]
        with patch.dict(os.environ, {"HOME": str(home)}):
            self.save_config()
            self.h.session(self.c.encode("~/projects/work"), "s1", *[
                said("2026-09-01T00:00:00Z", "keep every review queue verdict for " + folder,
                     cwd=str(home / "work4" / folder)) for folder in ("secret", "secret/inner", "other")])
            proc = self.h.run(CREW, "--member", self.member, "mine", "--projects", str(self.h.projects),
                              "--out", "mined.jsonl", env={"HOME": str(home)})
            self.assertEqual(proc.returncode, 0, proc.stderr)
            records = [json.loads(row) for row in self.h.read("mined.jsonl").splitlines()]
            self.assertEqual(len(records), 1)
            self.assertIn(", 2 fenced records", proc.stdout)
            record = records[0]
            self.assertEqual(record["text"], "keep every review queue verdict for other")
            self.assertEqual(record.get("fence_folder"), self.c.fold(self.c.encode(home / "work4/other")))
            self.assertEqual(record.get("fence_folder_resolved"), self.c.fold(self.c.encode(target / "other")))
            keys = list(record)
            self.assertEqual(keys[keys.index("fence_folder") + 1], "fence_folder_resolved")

    def test_mine_keeps_a_linked_cwd_resolved_so_a_later_real_path_fence_hides_it(self):
        home = self.h.root.resolve() / "home"
        target = home / "projects/acme4"
        (target / "secret/inner").mkdir(parents=True)
        (target / "other").mkdir()
        (home / "work4").symlink_to(target, target_is_directory=True)
        self.member = self.h.member({**ADA, "compartments": "compartments.json",
                                     "filters": {**ADA["filters"], "excluded_folders": "garden-club"}})
        text = "keep every review queue verdict for later scoring"
        with patch.dict(os.environ, {"HOME": str(home)}):
            self.save_config()
            self.h.session(self.c.encode("~/projects/work"), "s1",
                           said("2026-09-01T00:00:00Z", text, cwd=str(home / "work4/secret/inner")))
            proc = self.h.run(CREW, "--member", self.member, "mine", "--projects", str(self.h.projects),
                              "--out", "mined.jsonl", env={"HOME": str(home)})
            self.assertEqual(proc.returncode, 0, proc.stderr)
            records = [json.loads(row) for row in self.h.read("mined.jsonl").splitlines()]
            self.assertEqual(len(records), 1)
            self.assertEqual(records[0].get("fence_folder_resolved"),
                             self.c.fold(self.c.encode(target / "secret/inner")))
            for fence, count in (("~/projects/acme4/other", 1), ("~/projects/acme4/secret", 0)):
                with self.subTest(fence=fence):
                    self.config["fenced"] = ["~/garden-club", fence]
                    self.save_config()
                    proc = self.h.run(CREW, "--member", self.member, "similar", "--compartment", "all",
                                      "--corpus", "mined.jsonl", "--query", text, "--json", env={"HOME": str(home)})
                    self.assertEqual(proc.returncode, 0, proc.stderr)
                    self.assertEqual(len(json.loads(proc.stdout)), count)

    def test_mine_resolving_a_linked_cwd_never_looks_inside_the_fence(self):
        home = self.h.root.resolve() / "home"
        target = home / "projects/acme4"
        fenced = target / "secret"
        (fenced / "inner").mkdir(parents=True)
        (target / "other").mkdir()
        (home / "work4").symlink_to(target, target_is_directory=True)
        self.member = self.h.member({**ADA, "compartments": "compartments.json",
                                     "filters": {**ADA["filters"], "excluded_folders": "garden-club"}})
        self.config["fenced"] = ["~/projects/acme4/secret"]
        with patch.dict(os.environ, {"HOME": str(home)}):
            m = self.save_config()
            self.h.session(self.c.encode("~/projects/work"), "s1",
                           said("2026-09-01T00:00:00Z", "keep every review queue verdict for later scoring",
                                cwd=str(home / "work4/secret/inner/deeper")))
            args = self.c.parser_for(m, "test").parse_args([
                "mine", "--projects", str(self.h.projects), "--out", str(self.h.root / "mined.jsonl")])
            output = io.StringIO()
            with ExitStack() as stack:
                for owner, method in ((Path, "stat"), (Path, "open"), (builtins, "open"), (os, "open"),
                                      (os, "stat"), (os, "lstat"), (os, "readlink"), (os, "scandir")):
                    original = getattr(owner, method)
                    def guarded(path, *args, _original=original, **kwargs):
                        if isinstance(path, (str, bytes, os.PathLike)):
                            probe = Path(os.path.abspath(os.fsdecode(path)))
                            self.assertFalse(self.c.under(probe, fenced), "probed fenced cwd: " + str(probe))
                        return _original(path, *args, **kwargs)
                    stack.enter_context(patch.object(owner, method, guarded))
                with redirect_stdout(output):
                    self.assertEqual(self.c.cmd_mine(m, args), 0)
            self.assertEqual(self.h.read("mined.jsonl"), "")
            self.assertIn(", 1 fenced records", output.getvalue())

    def test_mine_without_a_map_writes_no_resolved_spelling(self):
        home = self.h.root.resolve() / "home"
        target = home / "projects/acme4"
        (target / "secret/inner").mkdir(parents=True)
        (target / "other").mkdir()
        (home / "work4").symlink_to(target, target_is_directory=True)
        no_map = self.h.member({**ADA, "filters": {**ADA["filters"], "excluded_folders": "garden-club"}},
                               "no-map.json")
        with patch.dict(os.environ, {"HOME": str(home)}):
            self.save_config()
            cwd = home / "work4/secret"
            self.h.session(self.c.encode("~/projects/work"), "s1",
                           said("2026-09-01T00:00:00Z", "keep every review queue verdict for later scoring", cwd=str(cwd)))
            proc = self.h.run(CREW, "--member", no_map, "mine", "--projects", str(self.h.projects),
                              "--out", "mined.jsonl", env={"HOME": str(home)})
            self.assertEqual(proc.returncode, 0, proc.stderr)
            records = [json.loads(row) for row in self.h.read("mined.jsonl").splitlines()]
            self.assertEqual(len(records), 1)
            self.assertEqual(records[0].get("fence_folder"), self.c.fold(self.c.encode(cwd)))
            self.assertNotIn("fence_folder_resolved", records[0])

    def test_mine_drops_a_cwd_it_cannot_walk_under_a_map(self):
        home = self.h.root.resolve() / "home"
        target = home / "projects/acme4"
        (target / "secret/inner").mkdir(parents=True)
        (target / "other").mkdir()
        (home / "work4").symlink_to(target, target_is_directory=True)
        (home / "notes.txt").write_text("A fictional note.")
        filters = {**ADA["filters"], "excluded_folders": "garden-club"}
        self.member = self.h.member({**ADA, "compartments": "compartments.json", "filters": filters})
        no_map = self.h.member({**ADA, "filters": filters}, "no-map.json")
        with patch.dict(os.environ, {"HOME": str(home)}):
            self.save_config()
            self.h.session(self.c.encode("~/projects/work"), "s1",
                           said("2026-09-01T00:00:00Z", "keep every review queue verdict for later scoring",
                                cwd=str(home / "notes.txt/sub")))
            proc = self.h.run(CREW, "--member", self.member, "mine", "--projects", str(self.h.projects),
                              "--out", "mined.jsonl", env={"HOME": str(home)})
            self.assertEqual(proc.returncode, 0, proc.stderr)
            self.assertEqual(self.h.read("mined.jsonl"), "")
            self.assertIn(", 1 fenced records", proc.stdout)
            proc = self.h.run(CREW, "--member", no_map, "mine", "--projects", str(self.h.projects),
                              "--out", "no-map.jsonl", env={"HOME": str(home)})
            self.assertEqual(proc.returncode, 0, proc.stderr)
            self.assertEqual(len(self.h.read("no-map.jsonl").splitlines()), 1)

    def test_mine_follows_dotdot_after_a_link_as_the_system_does(self):
        home = self.h.root.resolve() / "home"
        target = home / "projects/acme4"
        (target / "secret").mkdir(parents=True)
        (home / "projects/sib/deep").mkdir(parents=True)
        (home / "work4").symlink_to(target, target_is_directory=True)
        self.member = self.h.member({**ADA, "compartments": "compartments.json",
                                     "filters": {**ADA["filters"], "excluded_folders": "garden-club"}})
        text = "keep every review queue verdict for later scoring"
        def mine(cwd):
            self.h.session(self.c.encode("~/projects/work"), "s1", said("2026-09-01T00:00:00Z", text, cwd=cwd))
            return self.h.run(CREW, "--member", self.member, "mine", "--projects", str(self.h.projects),
                              "--out", "mined.jsonl", env={"HOME": str(home)})
        with patch.dict(os.environ, {"HOME": str(home)}):
            self.config["fenced"] = ["~/garden-club", "~/projects/acme4/secret"]
            self.save_config()
            proc = mine(str(home / "work4/../acme4/secret"))
            self.assertEqual(proc.returncode, 0, proc.stderr)
            self.assertEqual(self.h.read("mined.jsonl"), "")
            self.assertIn(", 1 fenced records", proc.stdout)
            self.config["fenced"] = ["~/garden-club"]
            self.save_config()
            proc = mine(str(home / "work4/../sib/deep"))
            self.assertEqual(proc.returncode, 0, proc.stderr)
            [record] = [json.loads(row) for row in self.h.read("mined.jsonl").splitlines()]
            self.assertEqual(record.get("fence_folder_resolved"), self.c.fold(self.c.encode(home / "projects/sib/deep")))
            self.config["fenced"] = ["~/garden-club", "~/projects/sib"]
            self.save_config()
            proc = self.h.run(CREW, "--member", self.member, "similar", "--compartment", "all",
                              "--corpus", "mined.jsonl", "--query", text, "--json", env={"HOME": str(home)})
            self.assertEqual(proc.returncode, 0, proc.stderr)
            self.assertEqual(json.loads(proc.stdout), [])

    def test_mine_drops_a_relative_cwd_under_a_map(self):
        filters = {**ADA["filters"], "excluded_folders": "garden-club"}
        self.member = self.h.member({**ADA, "compartments": "compartments.json", "filters": filters})
        no_map = self.h.member({**ADA, "filters": filters}, "no-map.json")
        self.h.session(self.c.encode("~/projects/work"), "s1", *[
            said("2026-09-01T00:00:00Z", "keep every review queue verdict for " + cwd, cwd=cwd)
            for cwd in ("work/x", "~other/x")])
        proc = self.h.crew(self.member, "mine", "--projects", str(self.h.projects), "--out", "mined.jsonl")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertEqual(self.h.read("mined.jsonl"), "")
        self.assertIn(", 2 fenced records", proc.stdout)
        proc = self.h.crew(no_map, "mine", "--projects", str(self.h.projects), "--out", "no-map.jsonl")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertEqual(len(self.h.read("no-map.jsonl").splitlines()), 2)

    def test_mine_live_drops_a_line_a_later_fence_covers(self):
        state = self.h.root / "state"
        state.mkdir()
        line = {"timestamp": "2026-10-20T10:00:00Z", "work": "~/projects/client/secret/x.md",
                "kind": "escalated", "category": "scope", "tier": "medium", "question": "Keep the review queue?",
                "ada_pick": "Keep it", "rule": None, "sam_answer": "Keep it", "compartment": "client"}
        (state / "live.jsonl").write_text(json.dumps(line) + "\n")
        self.h.write("private.json", {"sources": [{"name": "live", "kind": "live", "consent": "2026-10-20"}]})
        for fenced in (True, False):
            with self.subTest(fenced=fenced):
                self.config["fenced"] = ["~/garden-club"] + (["~/projects/client/secret"] if fenced else [])
                self.save_config()
                proc = self.h.crew(self.member, "sources", "mine")
                self.assertEqual(proc.returncode, 0, proc.stderr)
                records = [json.loads(row) for row in (state / "decisions-live.jsonl").read_text().splitlines()]
                self.assertEqual(len(records), 0 if fenced else 1)
                self.assertIn(f"kept {0 if fenced else 1} answers", proc.stdout)
                if fenced:
                    self.assertIn("1 in a fenced folder", proc.stdout)
                else:
                    self.assertEqual(records[0].get("fence_folder"),
                                     self.c.fold(self.c.encode(Path(line["work"]).expanduser())))
                    self.assertNotIn("in a fenced folder", proc.stdout)

    def test_mine_live_filters_a_record_with_its_compartments_own_personal_filter(self):
        self.config["compartments"]["client"]["filters"] = {"personal": r"\bquarry\b"}
        self.save_config()
        self.h.write("private.json", {"sources": [{"name": "live", "kind": "live", "consent": "2026-10-20"}]})
        state = self.h.root / "state"
        state.mkdir()
        client = self.live_line(compartment="client", work="~/projects/client/notes/x.md",
                                question="Move the quarry visit?")
        work = self.live_line(timestamp="2026-10-20T11:00:00Z", question="Move the quarry visit again?")
        work.pop("compartment", None)
        log = state / "live.jsonl"
        log.write_text("".join(json.dumps(line) + "\n" for line in (client, work)))
        corpus = state / "decisions-live.jsonl"
        proc = self.h.crew(self.member, "sources", "mine")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertIn("dropped 1 personal records", proc.stdout)
        kept_work = corpus.read_bytes()
        self.assertEqual([json.loads(row)["question"] for row in kept_work.splitlines()], [work["question"]])
        self.assertNotIn("filtered_as", json.loads(kept_work))

        self.config["compartments"]["client"].pop("filters")
        self.save_config()
        proc = self.h.crew(self.member, "sources", "mine")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertIn("kept 2 answers", proc.stdout)
        self.assertIn("dropped 0 personal records", proc.stdout)
        unfiltered = corpus.read_bytes()
        self.assertEqual([json.loads(row)["question"] for row in unfiltered.splitlines()],
                         [client["question"], work["question"]])
        self.assertEqual(unfiltered.splitlines(keepends=True)[1], kept_work)

        no_map = self.h.member(ADA, "no-map.json")
        proc = self.h.crew(no_map, "sources", "mine")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertIn("kept 2 answers", proc.stdout)
        self.assertIn("dropped 0 personal records", proc.stdout)
        self.assertEqual(corpus.read_bytes(), unfiltered)

        self.config["compartments"]["client"]["filters"] = {"personal": r"\bquarry\b"}
        self.save_config()
        log.write_text(json.dumps({**client, "question": "Move my therapist visit?"}) + "\n")
        proc = self.h.crew(self.member, "sources", "mine")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertIn("kept 0 answers", proc.stdout)
        self.assertIn("dropped 1 personal records", proc.stdout)
        self.assertEqual(corpus.read_bytes(), b"")

    def test_mine_live_line_without_a_folder_fails_closed_only_under_fences(self):
        line = {"timestamp": "2026-10-20T10:00:00Z", "work": "notes/x.md", "kind": "escalated",
                "category": "scope", "tier": "medium", "question": "Keep the review queue?",
                "ada_pick": "Keep it", "rule": None, "sam_answer": "Keep it"}
        m = self.save_config()
        self.assertEqual(self.c.live_record(m, line), "in a fenced folder")
        no_map = self.c.load_member({**ADA, "state_dir": str(self.h.root / "state")})
        self.assertIsInstance(self.c.live_record(no_map, line), dict)
        spelling = self.c.fold(self.c.encode("~/projects/work/notes/x.md"))
        record = self.c.live_record(m, {**line, "fence_folder": spelling})
        self.assertIsInstance(record, dict)
        self.assertEqual(record["fence_folder"], spelling)

    def test_record_writes_the_work_folder_spelling(self):
        cwd = TEST_HOME / "projects/work"
        proc = self.h.crew(self.member, "record", "--cwd", str(cwd), "--work", "notes/x", "--kind", "escalated",
                           "--category", "scope", "--tier", "low", "--question", "Keep the review queue?",
                           "--ada-pick", "Keep it", "--sam-answer", "Keep it")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        line = json.loads((self.h.root / "state/live.jsonl").read_text())
        self.assertEqual(line.get("fence_folder"), self.c.fold(self.c.encode(cwd / "notes/x")))
        self.assertEqual(line["work"], "notes/x")

    def test_fence_folder_spellings_are_computed_once_per_map(self):
        c = self.c.check_compartments(self.config)
        record = {"project": "work", "compartment": "work",
                  "fence_folder": self.c.fold(self.c.encode("~/projects/work"))}
        self.assertEqual(self.c.record_compartment(c, record), "work")
        self.assertIsNotNone(getattr(c, "_folder_spellings", None))
        with patch.object(self.c, "fence_encode", side_effect=AssertionError):
            for _ in range(50):
                self.assertEqual(self.c.record_compartment(c, record), "work")

    def test_folder_with_a_dash_for_a_folded_letter_is_fenced(self):
        self.config["fenced"] = ["~/garden-club", "~/secret-notes", "~/glass-jar", "~/kite-box", "~/fine-print"]
        c = self.c.check_compartments(self.config)
        for path in ("~/ſecret-notes", "~/glaß-jar", "~/\u212aite-box", "~/ﬁne-print"):
            name = claude_name(path)
            for folder in (name, "-System-Volumes-Data" + name, name + "--claude-worktrees-x"):
                with self.subTest(path=path, folder=folder):
                    self.assertEqual(self.c.folder_compartment(c, folder), "fenced")

    def test_folder_dash_rule_leaves_ordinary_folders_routed(self):
        self.config["fenced"] = ["~/garden-club", "~/secret-notes", "~/glass-jar", "~/kite-box", "~/fine-print"]
        c = self.c.check_compartments(self.config)
        for path, expected in (("~/projects/work", "work"), ("~/ecret-notes", "p:ecret-notes"),
                               ("~/xecret-notes", "p:xecret-notes")):
            with self.subTest(path=path):
                self.assertEqual(self.c.folder_compartment(c, self.c.encode(path)), expected)

    def test_folder_dash_rule_accepted_over_match(self):
        self.config["fenced"] = ["~/secret-notes"]
        c = self.c.check_compartments(self.config)
        self.assertEqual(self.c.folder_compartment(c, self.c.encode("~/.ecret-notes")), "fenced")

    def test_folder_dash_for_last_letters_does_not_fence_the_stem(self):
        self.config["fenced"] = ["~/garden-club", "~/clients", "~/notes"]
        with patch.dict(os.environ, {"HOME": "/home/fixture"}):
            c = self.c.check_compartments(self.config)
            for path, expected, data_expected in (
                    ("~/client-portal", "p:client-portal", "p:.System-Volumes-Data-home-fixture-client-portal"),
                    ("~/client/acme", "p:client-acme", "p:.System-Volumes-Data-home-fixture-client-acme"),
                    ("~/note-taker", "p:note-taker", "p:.System-Volumes-Data-home-fixture-note-taker")):
                name = self.c.encode(path)
                for folder, value in ((name, expected), ("-System-Volumes-Data" + name, data_expected)):
                    with self.subTest(path=path, folder=folder):
                        self.assertEqual(self.c.folder_compartment(c, folder), value)

    def test_folder_dash_for_last_letters_fences_the_real_folder_and_children(self):
        self.config["fenced"] = ["~/garden-club", "~/clients", "~/notes"]
        c = self.c.check_compartments(self.config)
        for path in ("~/clientſ", "~/clientſ/acme", "~/noteſ", "~/noteſ/drafts"):
            name = claude_name(path)
            for folder in (name, "-System-Volumes-Data" + name, name + "--claude-worktrees-x"):
                with self.subTest(path=path, folder=folder):
                    self.assertEqual(self.c.folder_compartment(c, folder), "fenced")

    def test_record_stored_compartment_is_rechecked_against_fences(self):
        self.config["fenced"] = ["~/garden-club", "~/projects/secret-lab"]
        c = self.c.check_compartments(self.config)
        for record, expected in (
                ({"project": self.c.project_name(self.c.encode("~/projects/secret-lab")),
                  "compartment": "p:secret-lab"}, "fenced"),
                ({"project": "secret-lab-app", "compartment": "work"}, "fenced"),
                ({"project": "work", "compartment": "work"}, "work"),
                ({"project": "live", "compartment": "client"}, "client"),
                ({"compartment": "hub-mixed"}, "hub-mixed")):
            with self.subTest(record=record):
                self.assertEqual(self.c.record_compartment(c, record), expected)

    def test_record_fence_on_home_or_projects_fences_every_record(self):
        with patch.dict(os.environ, {"HOME": "/Users/sam"}):
            for fence in ("~/projects", "~/PROJECTS", "~/Projects", "/Users", "/Users/sam", "/",
                          "/Users/other", "/home/other/projects", "/System/Volumes/Data/Users/sam/projects",
                          "/Users/jo.doe", "/Users/jo.doe/projects", "/Users/sam-x", "/home/first_last",
                          "~/.claude", "~/.claude/projects", "~/projects-"):
                self.config["fenced"] = ["~/garden-club", fence]
                c = self.c.check_compartments(self.config)
                for project in (self.c.project_name(self.c.encode("~/projects/work2")),
                                "work", ".config", "client-portal"):
                    for stored in (False, True):
                        record = {"project": project}
                        if stored:
                            record["compartment"] = "work"
                        with self.subTest(fence=fence, project=project, stored=stored):
                            self.assertEqual(self.c.record_compartment(c, record), "fenced")

    def test_record_fence_on_one_transcript_folder_fences_its_records(self):
        with patch.dict(os.environ, {"HOME": "/Users/sam"}):
            self.config["fenced"] = ["~/garden-club", "~/.claude/projects/-Users-sam-projects-secret-lab"]
            c = self.c.check_compartments(self.config)
            for record, expected in (({"project": "secret-lab"}, "fenced"),
                                     ({"project": "secret-lab", "compartment": "p:secret-lab"}, "fenced"),
                                     ({"project": "work"}, "work")):
                with self.subTest(record=record):
                    self.assertEqual(self.c.record_compartment(c, record), expected)

    def test_record_fence_inside_another_macs_home_fences_its_records(self):
        with patch.dict(os.environ, {"HOME": "/Users/sam"}):
            self.config["fenced"] = ["~/garden-club", "/Users/other/work/secret-lab"]
            c = self.c.check_compartments(self.config)
            for record, expected in (({"project": "work-secret-lab"}, "fenced"),
                                     ({"project": "work-secret-lab", "compartment": "p:work-secret-lab"}, "fenced"),
                                     ({"project": "work"}, "work")):
                with self.subTest(record=record):
                    self.assertEqual(self.c.record_compartment(c, record), expected)

    def test_record_fence_on_projects_fences_every_record_on_a_home_outside_users(self):
        self.assertFalse(str(Path.home()).startswith(("/Users/", "/home/")))
        for fence in ("~/projects", str(TEST_HOME / "projects")):
            self.config["fenced"] = ["~/garden-club", fence]
            c = self.c.check_compartments(self.config)
            for project in (self.c.project_name(self.c.encode("~/projects/work2")), "work", "client-portal"):
                for stored in (False, True):
                    record = {"project": project}
                    if stored:
                        record["compartment"] = "work"
                    with self.subTest(fence=fence, project=project, stored=stored):
                        self.assertEqual(self.c.record_compartment(c, record), "fenced")
        self.config["fenced"] = ["~/garden-club", "~/projectsx"]
        c = self.c.check_compartments(self.config)
        self.assertEqual(self.c.record_compartment(c, {"project": "work"}), "work")

    def test_record_lookalikes_of_home_and_projects_fences_still_route(self):
        with patch.dict(os.environ, {"HOME": "/Users/sam"}):
            for fence in ("~/projectsx", "~/proj", "/Users/sam/proj", "/Users/sam/projects/x", "/srv/projects", "/home2"):
                self.config["fenced"] = ["~/garden-club", fence]
                c = self.c.check_compartments(self.config)
                for record, expected in (({"project": "work"}, "work"),
                                         ({"project": "work", "compartment": "work"}, "work"),
                                         ({"project": "notes-app"}, "p:notes-app")):
                    with self.subTest(fence=fence, record=record):
                        self.assertEqual(self.c.record_compartment(c, record), expected)

    def test_similar_drops_a_stored_record_a_later_fence_covers(self):
        text = "keep every review queue verdict for later scoring"
        rows = [{"id": ident, "kind": "message", "timestamp": "2026-09-01T00:00:00Z",
                 "project": project, "compartment": compartment, "text": text, "context": "", "split": "train"}
                for ident, project, compartment in (
                    ("secret", self.c.project_name(self.c.encode("~/projects/secret-lab")), "p:secret-lab"),
                    ("work", "work", "work"))]
        (self.h.root / "d.jsonl").write_text("".join(json.dumps(r) + "\n" for r in rows))
        self.config["fenced"].append("~/projects/secret-lab")
        self.save_config()
        for compartment, expected in (("all", ["work"]), ("p:secret-lab", [])):
            with self.subTest(compartment=compartment):
                proc = self.h.crew(self.member, "similar", "--compartment", compartment,
                                   "--corpus", "d.jsonl", "--query", text, "--json")
                self.assertEqual(proc.returncode, 0, proc.stderr)
                hits = json.loads(proc.stdout)
                # similar's message output omits ids; the projects identify these two fixtures.
                self.assertEqual([r["id"] for hit in hits for r in rows if r["project"] == hit["project"]],
                                 expected)
                self.assertEqual(hits, [{"kind": "message", "date": "2026-09-01", "project": "work",
                                         "text": text}] if expected else [])

    def stored_reader_rows(self, kind="message", split="train"):
        rows = []
        for ident, project, compartment, text in (
                ("secret", self.c.project_name(self.c.encode("~/projects/secret-lab")), "p:secret-lab",
                 "the violet lantern follows seven quiet paper boats"),
                ("work", "work", "work", "keep the small patch for the review queue")):
            row = {"id": ident, "kind": kind, "timestamp": "2026-09-01T00:00:00Z",
                   "project": project, "compartment": compartment, "text": text, "context": "", "split": split}
            if kind == "question":
                row.update(header="Scope", question=text, multiSelect=False,
                           options=[{"label": "Keep it", "description": "Keep the small patch"}],
                           recommended=0, ada_pick="Keep it", picks=[0], own_words="", notes="", outcome="took_rec")
            rows.append(row)
        return rows

    def store_reader_rows(self, path, rows):
        (self.h.root / path).write_text("".join(json.dumps(r) + "\n" for r in rows))

    def add_later_reader_fence(self):
        self.config["fenced"].append("~/projects/secret-lab")
        self.save_config()

    def test_chunk_drops_a_stored_record_a_later_fence_covers(self):
        rows = self.stored_reader_rows()
        held = [{**r, "id": r["id"] + "-held"} for r in self.stored_reader_rows("question", "heldout")]
        self.store_reader_rows("d.jsonl", rows + held)
        self.add_later_reader_fence()
        proc = self.h.crew(self.member, "chunk", "--corpus", "d.jsonl", "--out-dir", "chunks")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertEqual([r["id"] for r in self.c.read_jsonl(self.h.root / "chunks/train-01.jsonl")], ["work"])
        self.assertEqual([r["id"] for r in self.c.read_jsonl(self.h.root / "chunks/heldout-01.jsonl")], ["work-held"])
        for path in (self.h.root / "chunks").rglob("*"):
            if path.is_file():
                self.assertNotIn(rows[0]["text"], path.read_text())
        self.assertEqual(proc.stderr, "chunk: left out 2 records from a fenced folder\n")
        # Pin the singular sentence too.
        self.store_reader_rows("d.jsonl", rows)
        proc = self.h.crew(self.member, "chunk", "--corpus", "d.jsonl", "--out-dir", "single-chunks")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertEqual(proc.stderr, "chunk: left out 1 record from a fenced folder\n")

    def check_distil_in_reader(self, include_secret_label):
        # ADA has no codebook override; use the kit's real category groups.
        book = json.loads((SCRIPTS.parent / "crew/_template/member.json").read_text())["codebook"]
        member = self.h.member({**ADA, "codebook": book, "compartments": "compartments.json"})
        rows = self.stored_reader_rows()
        self.store_reader_rows("d.jsonl", rows)
        labels = {"work": {"category": "scope", "signal": "direction", "reason": "Keep scope small"}}
        if include_secret_label:
            labels["secret"] = {"category": "methods", "signal": "ruling", "reason": "Choose a method"}
        self.h.write("labels.json", labels)
        self.add_later_reader_fence()
        proc = self.h.crew(member, "distil-in", "--corpus", "d.jsonl", "--labels", "labels.json",
                           "--out-dir", "distil")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertEqual(proc.stderr, "distil-in: left out 1 record from a fenced folder\n")
        for path in (self.h.root / "distil").rglob("*"):
            if path.is_file():
                self.assertNotIn(rows[0]["text"], path.read_text())
        result = self.c.read_jsonl(self.h.root / "distil/g1-plan.jsonl")
        self.assertEqual([r["msg"] for r in result], [rows[1]["text"]])

    def test_distil_in_drops_a_stored_record_a_later_fence_covers(self):
        self.check_distil_in_reader(include_secret_label=True)

    def test_distil_in_runs_with_labels_made_from_fenced_chunks(self):
        self.check_distil_in_reader(include_secret_label=False)

    def test_split_drops_a_stored_record_a_later_fence_covers(self):
        self.store_reader_rows("d.jsonl", self.stored_reader_rows("question", "heldout"))
        self.add_later_reader_fence()
        proc = self.h.crew(self.member, "split", "--corpus", "d.jsonl", "--questions", "q.jsonl",
                           "--answers", "a.jsonl")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        for path in ("q.jsonl", "a.jsonl"):
            self.assertEqual([r["id"] for r in self.c.read_jsonl(self.h.root / path)], ["work"])
        self.assertEqual(proc.stdout, "split 1 held-out questions\n")
        self.assertEqual(proc.stderr, "split: left out 1 record from a fenced folder\n")

    def test_merge_drops_a_stored_record_a_later_fence_covers(self):
        for path in ("history.jsonl", "train.jsonl", "round.jsonl"):
            self.store_reader_rows(path, self.stored_reader_rows())
        self.add_later_reader_fence()
        proc = self.h.crew(self.member, "merge", "--in", "history.jsonl", "--train", "train.jsonl",
                           "--rounds", "round.jsonl", "--out", "merged.jsonl")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertEqual([r["id"] for r in self.c.read_jsonl(self.h.root / "merged.jsonl")], ["work"])
        self.assertEqual(proc.stderr, "merge: left out 3 records from a fenced folder\n")
        self.assertEqual(proc.stdout, "merged 0 questions (0 held out) and 1 messages from 3 files; "
                         "2 duplicates dropped; held out from nothing\n"
                         "dropped 0 personal records, 0 secret records\n")

    def test_tally_drops_a_stored_record_a_later_fence_covers(self):
        self.store_reader_rows("d.jsonl", self.stored_reader_rows())
        labels = {"secret": {"category": "lanterns"}, "work": {"category": "scope"}}
        self.h.write("labels.json", labels)
        self.add_later_reader_fence()
        proc = self.h.crew(self.member, "tally", "--corpus", "d.jsonl", "--labels", "labels.json", "--json")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        result = json.loads(proc.stdout)
        self.assertEqual(set(result), {"scope"})
        self.assertEqual(result["scope"]["messages"], 1)
        self.assertEqual(proc.stderr, "tally: left out 1 record from a fenced folder\n")
        self.h.write("labels.json", {**labels, "never-mined": {"category": "scope"}})
        proc = self.h.crew(self.member, "tally", "--corpus", "d.jsonl", "--labels", "labels.json", "--json")
        self.assertEqual(proc.returncode, 1)
        self.assertIn("unknown", proc.stderr)
        self.assertIn("never-mined", proc.stderr)

    def test_shingle_still_counts_a_fenced_records_text(self):
        rows = self.stored_reader_rows()
        self.store_reader_rows("d.jsonl", rows)
        (self.h.root / "doc.md").write_text(rows[0]["text"])
        self.add_later_reader_fence()
        proc = self.h.crew(self.member, "shingle", "--corpus", "d.jsonl", "--doc", "doc.md")
        self.assertEqual(proc.returncode, 1, proc.stderr)
        self.assertIn("3 overlaps", proc.stdout)
        self.assertIn("the violet lantern follows seven quiet", proc.stdout)

    def test_readers_keep_every_record_without_a_map(self):
        member = self.h.member(ADA)
        self.store_reader_rows("d.jsonl", self.stored_reader_rows())
        proc = self.h.crew(member, "chunk", "--corpus", "d.jsonl", "--out-dir", "chunks")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertEqual([r["id"] for r in self.c.read_jsonl(self.h.root / "chunks/train-01.jsonl")],
                         ["secret", "work"])
        self.assertEqual(proc.stderr, "")

    def test_record_case_variant_fence_fences_the_project(self):
        with patch.dict(os.environ, {"HOME": "/Users/sam"}):
            for fence in ("~/PROJECTS/secret-lab", "~/Projects/secret-lab", "/USERS/SAM/PROJECTS/SECRET-LAB"):
                self.config["fenced"] = ["~/garden-club", fence]
                c = self.c.check_compartments(self.config)
                for record, expected in (({"project": "secret-lab"}, "fenced"),
                                         ({"project": "secret-lab", "compartment": "p:secret-lab"}, "fenced"),
                                         ({"project": "work"}, "work")):
                    with self.subTest(fence=fence, record=record):
                        self.assertEqual(self.c.record_compartment(c, record), expected)

    def test_record_fence_on_a_projects_worktrees_folder_fences_its_records(self):
        with patch.dict(os.environ, {"HOME": "/Users/sam"}):
            for fence in ("~/projects/app/.claude/worktrees", "~/projects/app/.claude",
                          "~/projects/app/.CLAUDE/Worktrees"):
                self.config["fenced"] = ["~/garden-club", fence]
                c = self.c.check_compartments(self.config)
                for record, expected in (({"project": "app"}, "fenced"),
                                         ({"project": "app", "compartment": "p:app"}, "fenced"),
                                         ({"project": "work"}, "work")):
                    with self.subTest(fence=fence, record=record):
                        self.assertEqual(self.c.record_compartment(c, record), expected)

    def test_record_stored_p_compartment_is_rechecked_against_fences(self):
        self.config["fenced"] = ["~/garden-club", "~/projects/secret-lab"]
        c = self.c.check_compartments(self.config)
        for stored, expected in (("p:secret-lab", "fenced"), ("p:other-lab", "p:other-lab"),
                                 ("client", "client"), ("p:", "p:")):
            with self.subTest(stored=stored):
                self.assertEqual(self.c.record_compartment(c, {"project": "live", "compartment": stored}), expected)

    def test_similar_says_when_a_fence_fences_every_record(self):
        text = "keep every review queue verdict for later scoring"
        row = {"id": "work", "kind": "message", "timestamp": "2026-09-01T00:00:00Z",
               "project": "work", "compartment": "work", "text": text, "context": "", "split": "train"}
        (self.h.root / "d.jsonl").write_text(json.dumps(row) + "\n")
        for fence in (None, "~/projects", "~/projects-"):
            fenced = fence is not None
            with self.subTest(fenced=fenced):
                self.config["fenced"] = ["~/garden-club"] + ([fence] if fenced else [])
                self.save_config()
                proc = self.h.crew(self.member, "similar", "--compartment", "all", "--corpus", "d.jsonl",
                                   "--query", text, "--json")
                self.assertEqual(proc.returncode, 0, proc.stderr)
                if fenced:
                    self.assertEqual(json.loads(proc.stdout), [])
                    self.assertIn("every stored record is fenced", proc.stderr)
                else:
                    self.assertNotIn("every stored record is fenced", proc.stderr)

    def test_fence_name_spellings_are_computed_once_per_map(self):
        c = self.c.check_compartments(self.config)
        self.c.record_compartment(c, {"project": "work"})
        with patch.object(self.c, "fence_strips_from_names", side_effect=AssertionError):
            for i in range(50):
                self.c.record_compartment(c, {"project": f"project-{i}"})

    def test_record_hidden_fence_dot_matches_only_a_dot(self):
        self.config["fenced"] = ["~/garden-club", "~/.ssh"]
        c = self.c.check_compartments(self.config)
        self.assertEqual(self.c.record_compartment(c, {"project": "open-ssh"}), "p:open-ssh")
        self.assertEqual(self.c.record_compartment(c, {"project": self.c.project_name(
            self.c.encode("~/.ssh"))}), "fenced")

    def test_record_hidden_fence_keeps_a_plain_substring_match(self):
        self.config["fenced"] = ["~/garden-club", "~/.ai"]
        c = self.c.check_compartments(self.config)
        self.assertEqual(self.c.record_compartment(c, {"project": "claude.ai"}), "fenced")

    def test_record_hidden_fence_matches_a_project_that_kept_its_home(self):
        self.config["fenced"] = ["~/garden-club", "~/.ssh"]
        with patch.dict(os.environ, {"HOME": "/Users/sam"}):
            c = self.c.check_compartments(self.config)
            for folder in ("-System-Volumes-Data" + self.c.encode("~/.ssh"),
                           claude_name("/Users/ſam/.ssh"),
                           "-System-Volumes-Data-Users-smith--ssh",
                           self.c.encode("~/code/.ssh")):
                project = self.c.project_name(folder)
                with self.subTest(project=project):
                    self.assertEqual(self.c.record_compartment(c, {"project": project}), "fenced")

    def test_record_hidden_fence_still_leaves_lookalikes_routed(self):
        self.config["fenced"] = ["~/garden-club", "~/.ssh"]
        with patch.dict(os.environ, {"HOME": "/Users/sam"}):
            c = self.c.check_compartments(self.config)
            for project in ("open-ssh", "ssh", self.c.project_name(self.c.encode("~/projects/openssh"))):
                with self.subTest(project=project):
                    self.assertEqual(self.c.record_compartment(c, {"project": project}), "p:" + project)

    def test_record_full_fence_spelling_matches_a_data_volume_project(self):
        self.config["fenced"] = ["~/garden-club"]
        with patch.dict(os.environ, {"HOME": "/Users/sam"}):
            c = self.c.check_compartments(self.config)
            project = self.c.project_name("-System-Volumes-Data" + self.c.encode("~/garden-club"))
            self.assertEqual(self.c.record_compartment(c, {"project": project}), "fenced")
            project = self.c.project_name(self.c.encode("~/projects/work"))
            self.assertEqual(self.c.record_compartment(c, {"project": project}), "work")

    def test_record_full_fence_spelling_matches_a_project_outside_home(self):
        self.config["fenced"] = ["~/garden-club", "/opt/vault", "/Volumes/Secret"]
        with patch.dict(os.environ, {"HOME": "/Users/sam"}):
            c = self.c.check_compartments(self.config)
            for project in (self.c.project_name("-System-Volumes-Data" + self.c.encode("/opt/vault")),
                            "my-opt-vault", "code--opt-vault", "backup-volumes-secret"):
                with self.subTest(project=project):
                    self.assertEqual(self.c.record_compartment(c, {"project": project}), "fenced")
            project = self.c.project_name(self.c.encode("/opt/other"))
            with self.subTest(project=project):
                self.assertEqual(self.c.record_compartment(c, {"project": project}), "p:" + project)
            project = self.c.project_name(self.c.encode("~/projects/work"))
            with self.subTest(project=project):
                self.assertEqual(self.c.record_compartment(c, {"project": project}), "work")

    def test_record_fold_letter_fence_matches_a_double_dash_project(self):
        self.config["fenced"] = ["~/garden-club", "~/s"]
        with patch.dict(os.environ, {"HOME": "/Users/sam"}):
            c = self.c.check_compartments(self.config)
            self.assertEqual(self.c.record_compartment(c, {"project": "a--b"}), "fenced")
            self.assertEqual(self.c.record_compartment(c, {"project": ".foo"}), "p:.foo")

    def test_record_dash_for_last_letters(self):
        self.config["fenced"] = ["~/garden-club", "~/clients"]
        c = self.c.check_compartments(self.config)
        self.assertEqual(self.c.record_compartment(c, {"project": "client-portal"}), "client")
        self.assertEqual(self.c.record_compartment(c, {"project": self.c.project_name(
            claude_name("~/clientſ"))}), "fenced")

    def test_dashed_in_end_rule(self):
        for spelling, name, expected in (("clients", "client-", True), ("clients", "client--acme", True),
                                         ("secret", "-ecret", True), ("clients", "client-portal", False),
                                         ("clients", "client-acme", False), ("secret", "ecret", False),
                                         ("clients", "clients-app", True)):
            with self.subTest(spelling=spelling, name=name):
                self.assertEqual(self.c.dashed_in(spelling, name), expected)

    def test_mine_skips_a_no_cwd_record_in_a_dash_spelled_fence_folder(self):
        self.config["fenced"] = ["~/secret-notes"]
        m = self.save_config()
        name = claude_name("~/ſecret-notes")
        for folder in (name, "-System-Volumes-Data" + name):
            record = said("2026-09-01T00:00:00Z", "never read this")
            del record["cwd"]
            self.h.session(folder, "s", record)
        with patch.object(self.c, "read_session", side_effect=AssertionError("read fenced transcript")):
            args = self.c.parser_for(m, "test").parse_args([
                "mine", "--projects", str(self.h.projects), "--out", str(self.h.root / "mine.jsonl")])
            self.assertEqual(self.c.cmd_mine(m, args), 0)
        proc = self.h.crew(self.member, "mine", "--projects", str(self.h.projects), "--out", "out.jsonl")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertIn("2 fenced folders", proc.stdout)
        self.assertEqual(self.h.read("out.jsonl"), "")

    def test_record_project_with_a_dash_for_a_folded_letter_is_fenced(self):
        self.config["fenced"] = ["~/secret-notes"]
        c = self.c.check_compartments(self.config)
        self.assertEqual(self.c.record_compartment(c, {"project": self.c.project_name(
            claude_name("~/ſecret-notes"))}), "fenced")
        self.assertEqual(self.c.record_compartment(c, {"project": self.c.project_name(
            self.c.encode("~/projects/work"))}), "work")

    def test_folds_to_ascii_covers_every_code_point(self):
        folded = {value for cp in range(0x80, 0x110000)
                  if (value := self.c.fold(chr(cp))) and value.isascii() and value.isalnum()}
        self.assertTrue(hasattr(self.c, "FOLDS_TO_ASCII"), "FOLDS_TO_ASCII is missing")
        self.assertEqual(folded - self.c.FOLDS_TO_ASCII, set())

    def test_fence_with_folded_letters_matches_folder_and_record(self):
        self.config["fenced"] = ["~/garden-club", "~/ſecret-notes"]
        c = self.c.check_compartments(self.config)
        folder = self.c.encode("~/secret-notes")
        with self.subTest(comparison="folder"):
            self.assertEqual(self.c.folder_compartment(c, folder), "fenced")
        with self.subTest(comparison="record"):
            self.assertEqual(self.c.record_compartment(c, {"project": self.c.project_name(folder)}), "fenced")
        for fence in ("~/straße-notes", "~/ſecret-notes", "~/ﬁle-box"):
            self.config["fenced"] = ["~/garden-club", fence]
            c = self.c.check_compartments(self.config)
            folder = self.c.encode(fence)
            with self.subTest(fence=fence, comparison="folder"):
                self.assertEqual(self.c.folder_compartment(c, folder), "fenced")
            with self.subTest(fence=fence, comparison="record"):
                self.assertEqual(self.c.record_compartment(c, {"project": self.c.project_name(folder)}), "fenced")

    def test_fence_spellings_keep_every_pair_the_nfc_spelling_matched(self):
        for fence, cwd, stored in (("~/projects/work/\u0390x", "~/projects/work/\u03aa\u0301x", True),
                                   ("~/projects/work/\u03aa\u0301x", "~/projects/work/\u0390x", True),
                                   ("~/projects/work/\u015bx", "~/projects/work/\u017f\u0301x", True),
                                   ("~/projects/work/\u03adx", "~/projects/work/\u03f5\u0301x", True),
                                   ("~/projects/work/a\u03aa\u0301x", "~/projects/work/a\u0390x", True),
                                   ("~/projects/work/a\u017f\u0327x", "~/projects/work/as\u0327x", True)):
            self.config["fenced"] = ["~/garden-club", fence]
            c = self.c.check_compartments(self.config)
            with self.subTest(fence=fence, cwd=cwd, comparison="path"):
                self.assertEqual(self.c.path_compartment(c, Path(cwd).expanduser(), os.getcwd(),
                                                        resolve=False), "fenced")
            if not stored:
                continue
            folder = self.c.encode(cwd)
            with self.subTest(fence=fence, cwd=cwd, comparison="stored_folder"):
                self.assertTrue(self.c.stored_folder_fenced(c, self.c.fold(folder)))
            with self.subTest(fence=fence, cwd=cwd, comparison="project"):
                self.assertEqual(self.c.record_compartment(c, {"project": self.c.project_name(folder)}), "fenced")

    def test_unjoined_stored_checks(self):
        for fence_name, cwd_name in (("aΐx-lab", "aΪ́x-lab"), ("śx", "ſ́x"), ("έx", "ϵ́x"),
                                     ("ӧx", "ᲂ̈x"), ("aṥx-lab", "aſ́̇x-lab"), ("aṣ́x", "aſ̣́x"),
                                     ("aś̀x", "aſ́̀x"), ("straße-śx", "strasse-ſ́x"), ("afìx", "aﬁ̀x"), ("한śx", "한ſ́x")):
            fence, cwd = ("~/projects/work/" + name for name in (fence_name, cwd_name))
            key = lambda text: unicodedata.normalize("NFD", unicodedata.normalize("NFD", text).casefold())
            self.assertEqual(key(fence), key(cwd), (fence, cwd))
            self.config["fenced"] = [fence]
            m = self.save_config()
            c = m.compartments
            folder = claude_code_spelling(cwd)
            stored = self.c.fold(folder)
            with self.subTest(fence=fence, seam="folder"):
                self.assertEqual(self.c.folder_compartment(c, folder), "fenced")
            with self.subTest(fence=fence, seam="stored"):
                self.assertTrue(self.c.stored_folder_fenced(c, stored))
            for record in ({"project": self.c.project_name(folder)},
                           {"project": "work", "compartment": "p:" + self.c.project_name(folder)},
                           {"project": "work", "compartment": "work", "fence_folder": stored},
                           {"project": "work", "compartment": "work", "fence_folder_resolved": stored}):
                with self.subTest(fence=fence, record=record):
                    self.assertEqual(self.c.record_compartment(c, record), "fenced")
            for field in ("fence_folder", "fence_folder_resolved"):
                with self.subTest(fence=fence, seam="live", field=field):
                    self.assertEqual(self.c.live_record(m, self.live_line(**{field: stored})), "in a fenced folder")
            with self.subTest(fence=fence, seam="another home"):
                other = self.c.fold(claude_code_spelling("/Users/other" + cwd[1:]))
                self.assertTrue(self.c.stored_folder_fenced(c, other))

    def test_key_matcher_hangul(self):
        fence = "~/projects/work/한"
        self.assertTrue(self.c.key_in(self.c.fence_key(fence), self.c.fold(claude_code_spelling(fence))))
        failures = [hex(cp) for cp in range(0xac00, 0xd7a4)
                    if not self.c.key_in(self.c.fence_key(chr(cp)), "-")]
        self.assertEqual(failures, [])

    def test_project_names_under_another_home(self):
        for fence, expected in (("/Users/jean.doe/projects/.śx", "doe-projects----x"),
                                ("/Users/josé/projects/.śx", ".projects----x"),
                                ("/Users/jean.doe/.śx", "doe----x")):
            cwd = fence.replace("ś", "ſ́")
            project = self.c.project_name(claude_code_spelling(cwd))
            self.assertEqual(project, expected)
            self.config["fenced"] = [fence]
            c = self.c.check_compartments(self.config)
            for record in ({"project": project}, {"project": "work", "compartment": "p:" + project}):
                with self.subTest(fence=fence, record=record):
                    self.assertEqual(self.c.record_compartment(c, record), "fenced")

    def test_key_matcher_many_accents(self):
        marks = lambda start, end: "".join(map(chr, range(start, end)))
        refused = ("a" + marks(0x0300, 0x030d) + "b",
                   "a" + "".join(chr(cp) * 2 for cp in range(0x0300, 0x0307)) + "b",
                   "f" + marks(0x0300, 0x0307) + "f" + marks(0x0316, 0x031c) + "q",
                   "a\t" + marks(0x0300, 0x030d) + "b")
        for leaf in refused:
            fence = "~/projects/work/" + leaf
            self.config["fenced"] = [fence]
            with self.subTest(check="refuse too many accents", leaf=leaf):
                with self.assertRaises(self.c.CompartmentConfigError) as raised:
                    self.c.check_compartments(self.config)
                self.assertEqual(str(raised.exception),
                                 f"compartments: the fenced folder {fence.replace(chr(9), '?')} has more than 12 "
                                 "accents on one letter or on letters next to each other; "
                                 "Voice can't check it quickly. Rename the folder or fence the folder around it.")
            for name in ("", "anything", "-" * 14 + "c"):
                with self.subTest(check="fail closed", leaf=leaf, name=name):
                    actual, steps = matcher_steps(self.c, lambda: self.c.key_in(self.c.fence_key(fence), name), "key_in")
                    self.assertTrue(actual)
                    self.assertLessEqual(steps, MANY_ACCENTS_FAIL_CLOSED_STEPS)
        self.c.key_producers()
        for leaf, miss in (("a" + marks(0x0300, 0x030c) + "b", "a" + "-" * 12 + "c"),
                           ("a" + "".join(chr(cp) * 2 for cp in range(0x0300, 0x0306)) + "b",
                            "a" + "-" * 12 + "c"),
                           ("f" + marks(0x0300, 0x0306) + "f" + marks(0x0316, 0x031c) + "q",
                            "-" * 13 + "r")):
            with self.subTest(check="load 12 accents and match quickly", leaf=leaf):
                self.config["fenced"] = ["~/projects/work/" + leaf]
                c = self.c.check_compartments(self.config)
                near_miss = claude_code_spelling("~/projects/work/" + miss)
                actual, steps = matcher_steps(self.c, lambda: self.c.folder_compartment(c, near_miss), "key_in", "dashed_in")
                self.assertNotEqual(actual, "fenced")
                self.assertLessEqual(steps, MANY_ACCENTS_MATCH_STEPS[leaf])
        with self.subTest(check="producer span bound"):
            self.assertLessEqual(max(len(clusters) for entries in self.c.key_producers().values()
                                     for clusters, _, _ in entries), self.c.MAX_PRODUCER_SPAN)
        with self.subTest(check="no marks-first producer spans clusters"):
            self.assertTrue(all(len(clusters) == 1 for clusters, _, _ in self.c.key_producers().get("", ())))

    def test_key_matcher_equal_pairs_sweep(self):
        self.assertTrue(hasattr(self.c, "key_in"), "key_in is missing")
        groups = {}
        marks = tuple(map(chr, range(0x0300, 0x0370)))
        double_marks = tuple(chr(a) + chr(b) for a in (0x0300, 0x0301, 0x0307, 0x0308, 0x030c, 0x0323, 0x0313, 0x0342)
                             for b in (0x0300, 0x0301, 0x0307, 0x0308, 0x030c, 0x0323, 0x0313, 0x0342))
        for cp in range(0x41, 0x10000):
            char = chr(cp)
            if char.casefold() == char and char.upper() == char:
                continue
            for mark in ("", *marks, *double_marks):
                text = char + mark
                key = unicodedata.normalize("NFD", unicodedata.normalize("NFD", text).casefold())
                groups.setdefault(key, set()).add(text)
        failures = []
        pairs = 0
        self.c.key_in.cache_clear()
        self.c.dashed_in.cache_clear()
        before = self.c.WORK_STEPS["key_in"]
        for key, texts in groups.items():
            pairs += len(texts) ** 2
            # Every fence in a group has the same key; test each distinct typed spelling once.
            fence = self.c.fence_key(next(iter(texts)))
            for spelling in {self.c.fold(claude_code_spelling(text)) for text in texts}:
                if not self.c.key_in(fence, spelling):
                    failures.append((key, spelling))
        steps = self.c.WORK_STEPS["key_in"] - before
        print(f"key sweep: {pairs} ordered pairs; {steps} matcher steps", flush=True)
        self.assertEqual(failures, [])
        self.assertLessEqual(steps, EQUAL_PAIRS_SWEEP_STEPS)

    def test_key_producer_facts_rescan(self):
        ascii_keys = set()
        for cp in range(0x110000):
            if 0xd800 <= cp <= 0xdfff:
                continue
            char = chr(cp)
            if (char.isascii() and char.isalnum()) or unicodedata.normalize("NFC", char) != char:
                continue
            key = unicodedata.normalize("NFD", unicodedata.normalize("NFD", char).casefold())
            units = len(char.encode("utf-16-le")) // 2
            key_units = len(key.encode("utf-16-le")) // 2
            self.assertLessEqual(units, key_units, hex(cp))
            if len(key) == 1 and not key.isascii():
                self.assertEqual(units, key_units, hex(cp))
            if key.isascii() and not char.isascii():
                ascii_keys.add(key)
        self.assertEqual(ascii_keys, {"s", "ss", "st", "ff", "fi", "fl", "ffi", "ffl"})

    def test_key_matcher_overmatch(self):
        for fence, cases in (("~/projects/work/aΐx-lab", (("a-x-lab", True), ("a--x-lab", True),
                                                       ("a---x-lab", True), ("a----x-lab", False), ("ab-x-lab", False))),
                             ("~/projects/work/aśx", (("as-x", True), ("a--x", True), ("a---x", False), ("asx", False)))):
            self.config["fenced"] = [fence]
            c = self.c.check_compartments(self.config)
            for name, expected in cases:
                with self.subTest(fence=fence, name=name):
                    self.assertEqual(self.c.folder_compartment(c, claude_code_spelling("~/projects/work/" + name)) == "fenced",
                                     expected)
        self.config["fenced"] = ["~/clients"]
        c = self.c.check_compartments(self.config)
        for name, expected in (("client-portal", False), ("client/acme", False), ("clientſ", True)):
            with self.subTest(name=name):
                self.assertEqual(self.c.folder_compartment(c, claude_code_spelling("~/" + name)) == "fenced", expected)
        for fence in ("~/garden-club", "~/projects/work/notes"):
            self.config["fenced"] = [fence]
            c = self.c.check_compartments(self.config)
            # garden-clubs is fenced by ~/garden-club today (a spelling found inside a longer name); unchanged.
            for name in ("garden.club", "garden-clubs"):
                with self.subTest(fence=fence, name=name):
                    self.assertEqual(self.c.folder_compartment(c, claude_code_spelling("~/" + name)) == "fenced",
                                     fence == "~/garden-club")

    def test_key_matcher_counts_two_dashes_outside_the_bmp(self):
        # Claude Code writes a dash per UTF-16 unit: the emoji takes two, so only a four-dash spelling is this cwd.
        fence, cwd = "~/projects/work/a\U0001f600\u015bx", "~/projects/work/a\U0001f600\u017f\u0301x"
        key = lambda text: unicodedata.normalize("NFD", unicodedata.normalize("NFD", text).casefold())
        self.assertEqual(key(fence), key(cwd))
        self.assertEqual(claude_code_spelling(cwd), claude_code_spelling("~/projects/work/a") + "----x")
        self.config["fenced"] = [fence]
        c = self.c.check_compartments(self.config)
        self.assertEqual(self.c.folder_compartment(c, claude_code_spelling(cwd)), "fenced")
        self.assertTrue(self.c.stored_folder_fenced(c, self.c.fold(claude_code_spelling(cwd))))

    def test_uncut_folder_name_of_a_character_nfc_changes_is_fenced(self):
        for fence_char, cwd_char in (("\U0002f800", "\U0002f800"), ("\u4e3d", "\U0002f800"),
                                    ("\u0958", "\u0958"), ("\u0915\u093c", "\u0958"), ("\ufb2a", "\ufb2a")):
            fence = "~/projects/" + fence_char + "x/secret"
            cwd = "~/projects/" + cwd_char + "x/secret"
            self.config["fenced"] = [fence]
            c = self.c.check_compartments(self.config)
            for path in (cwd, cwd + "/x"):
                folder = claude_code_spelling(path, form=None)
                with self.subTest(fence=fence, cwd=path, check="folder"):
                    self.assertEqual(self.c.folder_compartment(c, folder), "fenced")
                with self.subTest(fence=fence, cwd=path, check="stored"):
                    self.assertTrue(self.c.stored_folder_fenced(c, self.c.fold(folder)))

    def test_uncut_folder_name_beside_a_character_nfc_changes_is_not_fenced(self):
        self.config["fenced"] = ["~/projects/\U0002f800x/secret"]
        c = self.c.check_compartments(self.config)
        for cwd in ("~/projects/\U0002f800y/secret", "~/projects/\u0958y/secret"):
            folder = claude_code_spelling(cwd, form=None)
            with self.subTest(cwd=cwd, check="folder"):
                self.assertNotEqual(self.c.folder_compartment(c, folder), "fenced")
            with self.subTest(cwd=cwd, check="stored"):
                self.assertFalse(self.c.stored_folder_fenced(c, self.c.fold(folder)))

    def test_key_matcher_sweeps_characters_nfc_changes(self):
        failures = []
        swept = 0
        self.c.key_in.cache_clear()
        self.c.dashed_in.cache_clear()
        before = self.c.WORK_STEPS["key_in"]
        for cp in range(0x110000):
            if 0xd800 <= cp <= 0xdfff:
                continue
            char = chr(cp)
            normalized = unicodedata.normalize("NFC", char)
            if normalized == char:
                continue
            swept += 1
            spelling = self.c.fold(claude_code_spelling("~/w/" + char + "x", form=None))
            for text in (char, normalized):
                key = self.c.fence_key("~/w/" + text + "x")
                if not self.c.key_in(key, spelling):
                    failures.append(hex(cp))
        steps = self.c.WORK_STEPS["key_in"] - before
        print(f"NFC changes sweep: {swept} characters; {steps} matcher steps", flush=True)
        self.assertEqual(failures, [])
        self.assertLessEqual(steps, NFC_CHANGES_SWEEP_STEPS)

    def test_cut_folder_name_is_fenced(self):
        fence = "~/projects/work/" + "a" * 230 + "/secret"
        self.config["fenced"] = [fence]
        c = self.c.check_compartments(self.config)
        for cwd in (fence, fence + "/x"):
            with self.subTest(cwd=cwd):
                folder = cut(claude_code_spelling(cwd))
                with self.subTest(check="folder"):
                    self.assertEqual(self.c.folder_compartment(c, folder), "fenced")
                with self.subTest(check="stored"):
                    self.assertTrue(self.c.stored_folder_fenced(c, self.c.fold(folder)))

    def test_cut_folder_name_crossing_the_cut_is_fenced(self):
        prefix = "~/projects/work/x"
        fence = prefix + "a" * (205 - len(claude_code_spelling(prefix)))
        self.assertEqual(len(claude_code_spelling(fence)), 205)
        self.config["fenced"] = [fence]
        c = self.c.check_compartments(self.config)
        folder = cut(claude_code_spelling(fence))
        with self.subTest(check="folder"):
            self.assertEqual(self.c.folder_compartment(c, folder), "fenced")
        with self.subTest(check="stored"):
            self.assertTrue(self.c.stored_folder_fenced(c, self.c.fold(folder)))

    def test_cut_folder_name_elsewhere_is_not_fenced(self):
        self.config["fenced"] = ["~/projects/work/" + "a" * 230 + "/secret"]
        c = self.c.check_compartments(self.config)
        elsewhere = "~/projects/play/" + "a" * 230
        prefix = claude_code_spelling("~/projects/play/")
        uncut = prefix + "a" * (260 - len(prefix))
        self.assertEqual(len(uncut), 260)
        for folder in (cut(claude_code_spelling(elsewhere)), uncut):
            with self.subTest(folder=folder):
                self.assertNotEqual(self.c.folder_compartment(c, folder), "fenced")
                self.assertFalse(self.c.stored_folder_fenced(c, self.c.fold(folder)))

    def test_cut_folder_name_beneath_another_home_is_fenced(self):
        long_fence = "~/projects/" + "a" * 230 + "/secret"
        split_fence = "~/projects/" + "a" * 150 + "/" + "b" * 60
        cases = ((long_fence, "/Users/other"), (long_fence, "/Users/first.last"), (long_fence, "/home/other"),
                 (split_fence, "/Users/other"))
        for fence, home in cases:
            self.config["fenced"] = [fence]
            c = self.c.check_compartments(self.config)
            for cwd in (home + fence[1:], home + fence[1:] + "/x"):
                spelled = claude_code_spelling(cwd)
                self.assertGreater(len(spelled), 200)
                with self.subTest(fence=fence[:20], cwd=cwd[:30] + "…" + cwd[-8:]):
                    self.assertTrue(self.c.stored_folder_fenced(c, self.c.fold(cut(spelled))))

    def test_cut_folder_name_beneath_another_home_long_first_folder_is_fenced(self):
        # The first folder name is too long to fit in the head after a dash, so it is matched right after the home.
        for count in (190, 250):
            fence = "~/" + "a" * count + "/secret"
            self.config["fenced"] = [fence]
            c = self.c.check_compartments(self.config)
            spelled = claude_code_spelling("/Users/other" + fence[1:])
            self.assertGreater(len(spelled), 200)
            with self.subTest(count=count):
                self.assertTrue(self.c.stored_folder_fenced(c, self.c.fold(cut(spelled))))

    def test_cut_folder_name_beneath_another_home_decomposed_is_fenced(self):
        # Spelled decomposed, the accent takes a dash of its own, so only the key's tail matches it.
        fence = "~/projects/café" + "a" * 230
        self.config["fenced"] = [fence]
        c = self.c.check_compartments(self.config)
        spelled = claude_code_spelling("/Users/other" + fence[1:] + "/x", form="NFD")
        self.assertGreater(len(spelled), 200)
        self.assertTrue(self.c.stored_folder_fenced(c, self.c.fold(cut(spelled))))

    def test_cut_folder_name_beneath_another_home_one_folder_fence(self):
        fence = "~/" + "a" * 230
        self.config["fenced"] = [fence]
        c = self.c.check_compartments(self.config)
        fenced = claude_code_spelling("/Users/other/" + "a" * 230 + "/x")
        self.assertGreater(len(fenced), 200)
        self.assertTrue(self.c.stored_folder_fenced(c, self.c.fold(cut(fenced))))
        root = claude_code_spelling("/root/" + "a" * 230 + "/x")
        self.assertTrue(self.c.stored_folder_fenced(c, self.c.fold(cut(root))))
        # A known limit: right after another home is matched only for a home whose login spells no dash (a dot, dash,
        # underscore or non-ASCII letter in it does) under /Users, /home, a drive's Users or /root. Beneath any other
        # home a cut name stays unfenced for a fence directly in the home folder, and for a longer fence when the cut
        # falls before the end of its first folder name and the dash after it.
        dotted = claude_code_spelling("/Users/first.last/" + "a" * 230)
        self.assertGreater(len(dotted), 200)
        self.assertFalse(self.c.stored_folder_fenced(c, self.c.fold(cut(dotted))))

    def test_cut_folder_name_beneath_another_home_elsewhere_is_not_fenced(self):
        self.config["fenced"] = ["~/projects/" + "a" * 230 + "/secret"]
        c = self.c.check_compartments(self.config)
        for cwd in ("/Users/other/projects-old/" + "a" * 230, "/Users/other/play/" + "a" * 230):
            spelled = claude_code_spelling(cwd)
            self.assertGreater(len(spelled), 200)
            with self.subTest(cwd=cwd[:30]):
                self.assertFalse(self.c.stored_folder_fenced(c, self.c.fold(cut(spelled))))
        self.assertEqual(len(claude_code_spelling("/Users/other")), 12)
        for count, end, fenced in ((182, "-proj", False), (178, "-projects", False), (177, "-projects-", True),
                                   (176, "-projects-a", True)):
            spelled = claude_code_spelling("/Users/other/" + "b" * count + "/projects/" + "a" * 230 + "/secret")
            self.assertGreater(len(spelled), 200)
            self.assertTrue(spelled[:200].endswith(end))
            with self.subTest(head_ends=end):
                self.assertEqual(self.c.stored_folder_fenced(c, self.c.fold(cut(spelled))), fenced)

    def test_cut_folder_name_guard_reads_the_first_folder_from_the_fence_path(self):
        # A dot or a space in the first folder name spells a dash, so the guard can't be read from the spelling.
        for fence, cases in (
                ("~/.config/" + "a" * 230 + "/secret", (("/.zzz/", "--", False), ("/.config/", "--config-a", True))),
                ("~/my notes/" + "a" * 230 + "/secret", (("/my/", "-my-", False), ("/my notes/", "-my-notes-a", True)))):
            self.config["fenced"] = [fence]
            c = self.c.check_compartments(self.config)
            self.assertTrue(self.c.stored_folder_fenced(
                c, self.c.fold(cut(claude_code_spelling("/Users/other" + fence[1:])))))
            for middle, end, fenced in cases:
                count = 200 - len("-Users-other-") - len(end)
                spelled = claude_code_spelling("/Users/other/" + "b" * count + middle + "a" * 30)
                self.assertGreater(len(spelled), 200)
                self.assertTrue(spelled[:200].endswith("b" + end), spelled[180:200])
                with self.subTest(fence=fence[:12], head_ends=end):
                    self.assertEqual(self.c.stored_folder_fenced(c, self.c.fold(cut(spelled))), fenced)

    def test_cut_folder_name_with_a_folded_letter(self):
        fence = "~/projects/work/s" + "a" * 230 + "/secret"
        cwd = "~/projects/work/ſ" + "a" * 230 + "/secret"
        self.config["fenced"] = [fence]
        c = self.c.check_compartments(self.config)
        folder = cut(claude_code_spelling(cwd))
        with self.subTest(check="folder"):
            self.assertEqual(self.c.folder_compartment(c, folder), "fenced")
        with self.subTest(check="stored"):
            self.assertTrue(self.c.stored_folder_fenced(c, self.c.fold(folder)))

    def test_vf44_spellings_already_fenced(self):
        fence = "~/café-notes"
        nfd_folder = claude_code_spelling(fence, form="NFD")
        for fence, folder in (("~/\U0001f4c1private", claude_code_spelling("~/\U0001f4c1private")),
                              (fence, nfd_folder)):
            with self.subTest(fence=fence):
                self.config["fenced"] = [fence]
                c = self.c.check_compartments(self.config)
                self.assertEqual(self.c.folder_compartment(c, folder), "fenced")
                self.assertTrue(self.c.stored_folder_fenced(c, self.c.fold(folder)))

    def test_cut_head(self):
        self.assertTrue(hasattr(self.c, "cut_head"), "cut_head is missing")
        head = "a" * 200
        for name in (head, head + "a", head + "-HASH", head + "-a_b"):
            with self.subTest(name=name):
                self.assertIsNone(self.c.cut_head(name))
        self.assertEqual(self.c.cut_head(head + "-1a2b3c"), head)

    def test_cut_folder_name_outside_the_bmp_is_fenced(self):
        for fence, cwd, form in (("~/projects/\U0001F4C1" + "a" * 230 + "/secret",
                                  "~/projects/\U0001F4C1" + "a" * 230 + "/secret", "NFC"),
                                 ("~/projects/\u017F\U0001F4C1" + "a" * 230 + "/secret",
                                  "~/projects/s\U0001F4C1" + "a" * 230 + "/secret", "NFC"),
                                 ("~/projects/\U0002F800" + "a" * 230 + "/secret",
                                  "~/projects/\U0002F800" + "a" * 230 + "/secret", None),
                                 ("~/projects/ßé\U0001F4C1" + "a" * 230 + "/secret",
                                  "~/projects/ssé\U0001F4C1" + "a" * 230 + "/secret", "NFC")):
            self.config["fenced"] = [fence]
            c = self.c.check_compartments(self.config)
            for path in (cwd, cwd + "/x"):
                with self.subTest(fence=fence, cwd=path):
                    folder = cut(claude_code_spelling(path, form=form))
                    with self.subTest(check="folder"):
                        self.assertEqual(self.c.folder_compartment(c, folder), "fenced")
                    with self.subTest(check="stored"):
                        self.assertTrue(self.c.stored_folder_fenced(c, self.c.fold(folder)))

    def test_cut_folder_name_outside_the_bmp_at_the_cut_is_fenced(self):
        prefix = "~/projects/work/"
        # Path drops a trailing slash, so measure with the first letter on.
        prefix += "a" * (199 - len(claude_code_spelling(prefix + "a")) + 1)
        self.assertEqual(len(claude_code_spelling(prefix)), 199)
        fence = prefix + "\U0001F4C1" + "b" * 20
        self.config["fenced"] = [fence]
        c = self.c.check_compartments(self.config)
        for cwd in (fence, fence + "/x"):
            with self.subTest(cwd=cwd):
                folder = cut(claude_code_spelling(cwd))
                with self.subTest(check="folder"):
                    self.assertEqual(self.c.folder_compartment(c, folder), "fenced")
                with self.subTest(check="stored"):
                    self.assertTrue(self.c.stored_folder_fenced(c, self.c.fold(folder)))

    def test_cut_folder_name_written_decomposed_is_fenced(self):
        for fence, cwd in (("~/projects/café" + "a" * 230 + "/secret",
                            "~/projects/café" + "a" * 230 + "/secret"),
                           ("~/projects/\u017Fafé" + "a" * 230 + "/secret",
                            "~/projects/safé" + "a" * 230 + "/secret")):
            self.config["fenced"] = [fence]
            c = self.c.check_compartments(self.config)
            for path in (cwd, cwd + "/x"):
                with self.subTest(fence=fence, cwd=path):
                    folder = cut(claude_code_spelling(path, form="NFD"))
                    with self.subTest(check="folder"):
                        self.assertEqual(self.c.folder_compartment(c, folder), "fenced")
                    with self.subTest(check="stored"):
                        self.assertTrue(self.c.stored_folder_fenced(c, self.c.fold(folder)))

    def test_cut_folder_name_beside_a_unit_fence_is_not_fenced(self):
        self.config["fenced"] = ["~/projects/\U0001F4C1" + "a" * 230 + "/secret",
                                 "~/projects/café" + "a" * 230 + "/secret"]
        c = self.c.check_compartments(self.config)
        for folder in (cut(claude_code_spelling("~/projects/\U0001F4C1" + "b" * 230)),
                       cut(claude_code_spelling("~/projects/café" + "b" * 230, form="NFD"))):
            with self.subTest(folder=folder):
                with self.subTest(check="folder"):
                    self.assertNotEqual(self.c.folder_compartment(c, folder), "fenced")
                with self.subTest(check="stored"):
                    self.assertFalse(self.c.stored_folder_fenced(c, self.c.fold(folder)))

    def test_cut_spellings(self):
        spellings = self.c.cut_spellings("~/x\U0001F4C1é")
        home = self.c.fold(claude_code_spelling(Path.home()))
        self.assertIn(home + "-x---", spellings)
        self.assertIn(home + "-x--e-", spellings)
        self.assertTrue(all(s.isascii() and s == s.lower() for s in spellings))

    def test_cut_folder_name_of_a_mixed_or_raw_cwd_is_fenced(self):
        for fence_part, cwd_part in (("café/résumé", "café/" + unicodedata.normalize("NFD", "résumé")),
                                     ("\u01D8x", "\u00FC\u0301x"), ("\uD55Cx", "\uD558\u11ABx"),
                                     ("\u4E3Dx", "\U0002F800x"), ("\u0915\u093Cx", "\u0958x"),
                                     ("\u05E9\u05C1x", "\uFB2Ax")):
            fence = "~/projects/" + fence_part + "a" * 230 + "/secret"
            cwd = "~/projects/" + cwd_part + "a" * 230 + "/secret"
            self.config["fenced"] = [fence]
            c = self.c.check_compartments(self.config)
            for path in (cwd, cwd + "/x"):
                folder = cut(claude_code_spelling(path, form=None))
                self.assertGreater(len(folder), 200)
                with self.subTest(check="folder", path=path):
                    self.assertEqual(self.c.folder_compartment(c, folder), "fenced")
                with self.subTest(check="stored", path=path):
                    self.assertTrue(self.c.stored_folder_fenced(c, self.c.fold(folder)))

    def test_cut_folder_name_beside_a_mixed_fence_is_not_fenced(self):
        self.config["fenced"] = ["~/projects/café/résumé" + "a" * 230 + "/secret"]
        c = self.c.check_compartments(self.config)
        beside = "~/projects/cafe/résumé"
        cut_at_dash = beside + "b" * (199 - len(claude_code_spelling(beside, form=None))) + "/tail"
        for path in ("~/projects/café/resume" + "b" * 230, "~/projects/cafe/résumé" + "b" * 230,
                     cut_at_dash):
            folder = cut(claude_code_spelling(path, form=None))
            with self.subTest(check="folder", path=path):
                self.assertNotEqual(self.c.folder_compartment(c, folder), "fenced")
            with self.subTest(check="stored", path=path):
                self.assertFalse(self.c.stored_folder_fenced(c, self.c.fold(folder)))

    def test_key_in_prefix(self):
        k = self.c.fence_key("~/w/café/x")
        home = self.c.fold(claude_code_spelling("~/w"))
        self.assertTrue(self.c.key_in(k, home + "-caf", anchored=True, prefix=True))
        self.assertTrue(self.c.key_in(k, home + "-cafe-", anchored=True, prefix=True))
        self.assertFalse(self.c.key_in(k, home + "-caf", anchored=True))
        self.assertFalse(self.c.key_in(k, home + "-cab", anchored=True, prefix=True))
        self.assertFalse(self.c.key_in(k, "-zz" + home + "-caf", anchored=True, prefix=True))

    def test_key_matcher_leaves_path_checks_unchanged(self):
        with self.subTest(check="ASCII fence"):
            self.assertFalse(self.c.matches_fence(Path("/tmp/aΐx"), [Path("/tmp/a--x")]))
        with self.subTest(check="candidate expansion"):
            with patch.object(self.c, "key_in", create=True, side_effect=AssertionError("expanded a candidate path")):
                self.assertFalse(self.c.matches_fence(Path("/tmp/" + "śa" * 12), [Path("/tmp/notes")]))

    def test_matcher_steps_count_work_not_cache_hits(self):
        fence_key = self.c.fence_key("~/projects/work/" + "ş" * 7 + "-notes")
        near_miss_spelling = self.c.fold(claude_code_spelling("~/projects/work/" + "-" * 7 + "-notez"))
        call = lambda: self.c.key_in(fence_key, near_miss_spelling)
        result, steps = matcher_steps(self.c, call, "key_in")
        self.assertFalse(result)
        self.assertGreater(steps, 0)
        before = self.c.WORK_STEPS["key_in"]
        self.assertEqual(call(), result)
        self.assertEqual(self.c.WORK_STEPS["key_in"] - before, 0)
        self.assertEqual(matcher_steps(self.c, call, "key_in"), (result, steps))

    def test_matcher_steps_grow_linearly(self):
        key = self.c.fence_key("śa" * 18)
        counts = []
        pattern = "-a" * 17 + "-b"
        for size in (2000, 4000):
            name = (pattern * (size // len(pattern) + 1))[:size]
            result, steps = matcher_steps(self.c, lambda: self.c.key_in(key, name), "key_in")
            self.assertFalse(result)
            self.assertGreater(steps, 0)
            counts.append(steps)
        self.assertLessEqual(counts[1], 2.5 * counts[0])
        mention = "~/.hub/projects/client-stack/queue.md "
        counts = []
        for size in (256 * 1024, 512 * 1024):
            value = (mention * (size // len(mention) + 1))[:size]
            result, steps = matcher_steps(self.c, lambda: self.c.hub_compartment(
                self.config, ENCODED_HOME + "--hub", "work", [self.write_tool(value)]), "hub")
            self.assertEqual(result, "client")
            self.assertGreater(steps, 0)
            counts.append(steps)
        self.assertLessEqual(counts[1], 2.5 * counts[0])

    def test_hub_steps_count_the_folded_text(self):
        mention = "~/.hub/projects/client-stack/queue.md "
        size = 256 * 1024
        value = (mention * (size // len(mention) + 1))[:size]
        with patch.object(self.c, "fold", wraps=self.c.fold) as spy:
            result, steps = matcher_steps(self.c, lambda: self.c.hub_compartment(
                self.config, ENCODED_HOME + "--hub", "work", [self.write_tool(value)]), "hub")
        self.assertEqual(result, "client")
        self.assertGreaterEqual(steps, sum(len(call.args[0]) for call in spy.call_args_list
                                           if isinstance(call.args[0], str) and len(call.args[0]) > 64))

    def test_hub_routing_slices_stay_linear(self):
        sliced = [0]

        class SliceCountingStr(str):
            def __getitem__(self, index):
                if isinstance(index, slice):
                    sliced[0] += len(range(*index.indices(len(self))))
                return str.__getitem__(self, index)

        mention = "~/.hub/projects/client-stack/queue.md "
        size = 256 * 1024
        plain = (mention * (size // len(mention) + 1))[:size]
        value = SliceCountingStr(plain)
        record = {"type": "assistant", "message": {"content": [
            {"type": "tool_use", "name": "Write", "input": {"file_path": value}}]}}
        self.assertEqual(self.c.hub_compartment(
            self.config, ENCODED_HOME + "--hub", "work", [record]), "client")
        # Measured 9,816,905 for 262,144 characters with the default TMPDIR (37 times); the window holds the temporary
        # HOME's path, so this grows with TMPDIR. A slice from the start at each match is about 13,800 times.
        self.assertGreater(sliced[0], len(value))
        self.assertLessEqual(sliced[0], 1000 * len(value))

    def test_key_matcher_no_cap_or_blow_up(self):
        # The near miss is not fenced, so the key matcher runs to the end instead of stopping at an existing spelling.
        for name, near_miss in (("ş" * 7 + "-notes", "-" * 7 + "-notez"), ("śa" * 18, "-a" * 17 + "-b")):
            with self.subTest(name=name):
                self.config["fenced"] = ["~/projects/work/" + name]
                c = self.c.check_compartments(self.config)
                self.assertTrue(hasattr(self.c, "key_producers"), "key_producers is missing")
                self.c.key_producers()
                self.assertEqual(self.c.folder_compartment(c, claude_code_spelling("~/projects/work/" + name)), "fenced")
                actual, steps = matcher_steps(self.c, lambda: self.c.folder_compartment(
                    c, claude_code_spelling("~/projects/work/" + near_miss)), "key_in", "dashed_in")
                self.assertNotEqual(actual, "fenced")
                self.assertLessEqual(steps, NO_CAP_OR_BLOW_UP_STEPS[name])

    def test_fence_encodings_share_a_spelling_for_every_equal_pair(self):
        groups = {}
        for cp in range(0x41, 0x10000):
            char = chr(cp)
            if char.casefold() == char and char.upper() == char:
                continue
            for mark in ("", *(chr(mark) for mark in range(0x0300, 0x0370))):
                text = char + mark
                key = unicodedata.normalize("NFD", unicodedata.normalize("NFD", text).casefold())
                groups.setdefault(key, []).append(text)
        failures = []
        for group in groups.values():
            spellings = [(text, tuple(map(self.c.fold, self.c.fence_encodings(text)))) for text in group]
            for index, (a, encodings_a) in enumerate(spellings):
                for b, encodings_b in spellings[index + 1:]:
                    if not any(x == y for x, y in zip(encodings_a, encodings_b)):
                        failures.append((a, b))
        self.assertEqual(failures, [])

    def test_fence_matches_a_multi_character_fold(self):
        for fence, cwd in (("~/projects/work/i\u0307x", "~/projects/work/\u0130x"),
                           ("~/projects/work/\u0565\u0582-notes", "~/projects/work/\u0587-notes"),
                           ("~/projects/work/\u1f00\u03b9-notes", "~/projects/work/\u1f80-notes"),
                           ("~/projects/work/\u02bcn-box", "~/projects/work/\u0149-box"),
                           ("~/projects/work/boxi\u0307", "~/projects/work/box\u0130"),
                           ("~/projects/work/\u01f0x-lab", "~/projects/work/J\u030cx-lab"),
                           ("~/projects/work/\u1e96-lab", "~/projects/work/H\u0331-lab"),
                           ("~/projects/work/\u1f50x", "~/projects/work/\u03a5\u0313x"),
                           ("~/projects/work/\u02bcN-box", "~/projects/work/\u0149-box"),
                           ("~/projects/work/i\u031b\u0307x", "~/projects/work/\u0130\u031bx"),
                           ("~/projects/\u02bcn-box", "~/projects/\u0149-box"),
                           ("~/projects/\u1f00\u03b9x", "~/projects/\u1f80x"),
                           ("~/\u1f00\u03b9x", "~/\u1f80x")):
            self.config["fenced"] = ["~/garden-club", fence]
            c = self.c.check_compartments(self.config)
            folder = self.c.encode(cwd)
            with self.subTest(fence=fence, comparison="folder"):
                self.assertEqual(self.c.folder_compartment(c, folder), "fenced")
            with self.subTest(fence=fence, comparison="project"):
                self.assertEqual(self.c.record_compartment(c, {"project": self.c.project_name(folder)}), "fenced")
            with self.subTest(fence=fence, comparison="fence_folder"):
                self.assertEqual(self.c.record_compartment(c, {
                    "project": "work", "compartment": "work", "fence_folder": self.c.fold(folder)}), "fenced")

    def test_multi_character_fold_runs_need_a_fence_that_holds_the_fold(self):
        for fences, folder_path, project in ((["~/.config"], "~/projects/app-config", "app-config"),
                                              (["~/projects/data-notes"], "~/projects/dat-notes", "dat-notes"),
                                              (["~/projects/wiki-box"], "~/projects/wik-box", "wik-box"),
                                              (["~/projects/.ssh", "~/projects/\u02bcn-box"],
                                               "~/projects/.code-ssh", ".code-ssh"),
                                              (["~/projects/.ssh"], "~/projects/my-ssh-tool", "my-ssh-tool")):
            self.config["fenced"] = fences
            c = self.c.check_compartments(self.config)
            with self.subTest(fences=fences, comparison="folder"):
                self.assertNotEqual(self.c.folder_compartment(c, self.c.encode(folder_path)), "fenced")
            with self.subTest(fences=fences, comparison="project"):
                self.assertNotEqual(self.c.record_compartment(c, {"project": project}), "fenced")

    def test_data_volume_spelling_of_a_capital_with_a_combining_mark_is_fenced(self):
        self.config["fenced"] = ["~/projects/work/\u01f0x-lab"]
        c = self.c.check_compartments(self.config)
        path = Path("/System/Volumes/Data" + str(Path("~/projects/work/J\u030cx-lab/sub").expanduser()))
        self.assertEqual(self.c.path_compartment(c, path, os.getcwd(), resolve=False), "fenced")

    def test_stored_records_take_the_runs_of_a_fence_s_real_folder(self):
        home = self.h.root.resolve() / "home"
        with patch.dict(os.environ, {"HOME": str(home)}):
            self.config["fenced"] = ["~/link/secret"]
            for target_name in ("\u0130dir", "i\u0307dir"):
                target = home / target_name
                target.mkdir(parents=True, exist_ok=True)
                link = home / "link"
                link.symlink_to(target, target_is_directory=True)
                c = self.c.check_compartments(self.config)
                for name in ("\u0130dir", "i\u0307dir"):
                    with self.subTest(target=target_name, name=name):
                        self.assertTrue(self.c.stored_folder_fenced(c, self.c.fold(self.c.encode(home / name / "secret"))))
                link.unlink()

    def test_dashed_in_multi_character_runs(self):
        self.assertFalse(self.c.dashed_in("work-i-x", "work--x"))
        self.assertTrue(hasattr(self.c, "fold_runs"), "fold_runs is missing")
        runs = self.c.fold_runs(["~/work/i\u0307x"])
        self.assertTrue(self.c.dashed_in("work-i-x", "work--x", runs))
        self.assertTrue(self.c.dashed_in("work-boxi-", "work-box-", runs))
        self.assertFalse(self.c.dashed_in("work-boxi-", "work-box-portal", runs))
        self.assertIn("i-", runs)
        self.assertNotIn("--", runs)
        self.assertIn("--", self.c.fold_runs(["~/a\u0565\u0582"]))
        self.assertEqual(self.c.fold_runs(["~/plain"]), self.c.FOLDS_TO_ASCII)

    def test_multi_folds_covers_every_code_point(self):
        folded = {}
        for cp in range(0x80, 0x110000):
            x = chr(cp)
            if unicodedata.normalize("NFC", x) != x or len(x.casefold()) < 2:
                continue
            spelling = re.sub(r"[^A-Za-z0-9]", "-", x.casefold())
            if not re.fullmatch(r"[A-Za-z]+", spelling):
                folded[self.c.fold(x)] = spelling
        self.assertTrue(hasattr(self.c, "MULTI_FOLDS"), "MULTI_FOLDS is missing")
        self.assertEqual(folded, self.c.MULTI_FOLDS)

    def test_similar_drops_a_stored_record_a_multi_character_fold_fence_covers(self):
        text = "keep every review queue verdict for later scoring"
        rows = [{"id": ident, "kind": "message", "timestamp": "2026-09-01T00:00:00Z",
                 "project": project, "compartment": compartment, "text": text, "context": "", "split": "train"}
                for ident, project, compartment in (
                    ("secret", self.c.project_name(self.c.encode("~/projects/\u0130x-lab")), "p:\u0130x-lab"),
                    ("work", "work", "work"))]
        (self.h.root / "d.jsonl").write_text("".join(json.dumps(r) + "\n" for r in rows))
        self.config["fenced"].append("~/projects/i\u0307x-lab")
        self.save_config()
        proc = self.h.crew(self.member, "similar", "--compartment", "all",
                           "--corpus", "d.jsonl", "--query", text, "--json")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        hits = json.loads(proc.stdout)
        # similar's message output omits ids; the projects identify these two fixtures.
        self.assertEqual([r["id"] for hit in hits for r in rows if r["project"] == hit["project"]], ["work"])
        self.assertEqual(hits, [{"kind": "message", "date": "2026-09-01", "project": "work", "text": text}])

    def test_mine_skips_a_folder_spelled_with_a_multi_character_fold(self):
        self.config["fenced"] = ["~/projects/i\u0307x-lab"]
        m = self.save_config()
        record = said("2026-09-01T00:00:00Z", "never read this")
        del record["cwd"]
        self.h.session(claude_name("~/projects/\u0130x-lab"), "s", record)
        with patch.object(self.c, "read_session", side_effect=AssertionError("read fenced transcript")) as read:
            args = self.c.parser_for(m, "test").parse_args([
                "mine", "--projects", str(self.h.projects), "--out", str(self.h.root / "mine.jsonl")])
            self.assertEqual(self.c.cmd_mine(m, args), 0)
            read.assert_not_called()
        proc = self.h.crew(self.member, "mine", "--projects", str(self.h.projects), "--out", "out.jsonl")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertIn("1 fenced folders", proc.stdout)
        self.assertEqual(self.h.read("out.jsonl"), "")

    def garden_filters(self, overrides):
        self.config["compartments"]["garden"] = {
            "folders": ["~/projects/garden"], "filters": overrides}
        self.config["fenced"] = ["~/projects/garden/blocked"]
        self.h.write("compartments.json", self.config)
        return self.h.member({**ADA, "compartments": "compartments.json",
                              "filters": {**ADA["filters"], "excluded_folders": "garden",
                                          "personal": "garden"}})

    def test_mine_compartment_filters_replace_only_their_own_member_filter(self):
        for overrides, garden_kept in (({}, False), ({"excluded_folders": "(?!)"}, False),
                                       ({"personal": "(?!)"}, False),
                                       ({"excluded_folders": "(?!)", "personal": "(?!)"}, True)):
            with self.subTest(overrides=overrides):
                member = self.garden_filters(overrides)
                self.h.session(self.c.encode("~/projects/garden"), "garden",
                               said("2026-09-01T00:00:00Z", "keep the garden review queue",
                                    cwd="~/projects/garden"),
                               said("2026-09-01T00:01:00Z", "garden account 123456789"))
                cross = [said("2026-09-02T00:00:00Z", "keep this review queue"),
                         said("2026-09-02T00:01:00Z", "keep the garden review queue")]
                for record in cross:
                    record["cwd"] = str(TEST_HOME / "projects/garden")
                self.h.session(self.c.encode("~/projects/work"), "work", *cross,
                               said("2026-09-02T00:02:00Z", "garden stays private"))
                self.h.session(self.c.encode("~/projects/garden/blocked"), "fenced",
                               said("2026-09-03T00:00:00Z", "never admit fenced folder"))
                blocked = said("2026-09-04T00:00:00Z", "never admit fenced cwd")
                blocked["cwd"] = str(TEST_HOME / "projects/garden/blocked")
                self.h.session(self.c.encode("~/projects/garden"), "blocked-cwd", blocked)
                proc = self.h.crew(member, "mine", "--projects", str(self.h.projects), "--out", "out.jsonl")
                self.assertEqual(proc.returncode, 0, proc.stderr)
                rows = [json.loads(line) for line in self.h.read("out.jsonl").splitlines()]
                self.assertEqual([(r["compartment"], r["text"]) for r in rows],
                                 [("garden", "keep the garden review queue")] if garden_kept else [])
                excluded = 3 if "excluded_folders" in overrides else 2
                self.assertIn(f", {excluded} excluded records", proc.stdout)
                self.assertFalse(any("garden" in r["text"] for r in rows if r["compartment"] == "work"))
                # Merge retains the compartment filters for tagged records.
                proc = self.h.crew(member, "merge", "--in", "out.jsonl", "--out", "merged.jsonl")
                self.assertEqual(proc.returncode, 0, proc.stderr)
                merged = [json.loads(line) for line in self.h.read("merged.jsonl").splitlines()]
                self.assertEqual(merged, rows)

    def test_mine_hub_routing_does_not_borrow_compartment_filters(self):
        member = self.garden_filters({"excluded_folders": "(?!)", "personal": "(?!)"})
        config = json.loads(Path(member).read_text())
        config["filters"]["personal"] = r"garden (review|stays)"
        self.h.write("member.json", config)
        self.config["compartments"]["client"]["filters"] = {"personal": "(?!)"}
        self.config["hub"]["paths"].append("~/projects/garden/projects")
        self.config["hub"]["routes"].update({"garden-stack": "garden", "work-stack": "work"})
        self.h.write("compartments.json", self.config)
        for folder, targets, expected, excluded in (
                ("~/.hub", ["garden-stack"], "garden", 1),
                ("~/.hub", ["garden-stack", "client-stack"], "hub-mixed", 1),
                ("~/projects/garden", ["client-stack"], "client", 0),
                ("~/projects/garden", ["client-stack", "work-stack"], "hub-mixed", 0)):
            with self.subTest(folder=folder, compartment=expected):
                shutil.rmtree(self.h.projects, ignore_errors=True)
                tool = {"type": "assistant", "message": {"content": [
                    {"type": "tool_use", "name": "Read", "input": {
                        "file_path": folder + "/projects/" + target + "/queue.md"}}
                    for target in targets]}}
                self.h.session(self.c.encode(folder), "routed", tool,
                               said("2026-09-01T00:00:00Z", "keep the garden review queue",
                                    cwd="~/projects/garden"),
                               said("2026-09-01T00:01:00Z", "keep this review queue",
                                    cwd="~/projects/garden" if excluded else "~/projects/work"),
                               said("2026-09-01T00:02:00Z", "garden stays private",
                                    cwd="~/projects/work"),
                               said("2026-09-01T00:03:00Z", "keep every review queue verdict",
                                    cwd="~/projects/work"))
                proc = self.h.crew(member, "mine", "--projects", str(self.h.projects), "--out", "out.jsonl")
                self.assertEqual(proc.returncode, 0, proc.stderr)
                rows = [json.loads(line) for line in self.h.read("out.jsonl").splitlines()]
                self.assertEqual([(r["compartment"], r["text"]) for r in rows],
                                 [(expected, "keep every review queue verdict")] if excluded else [])
                if excluded:
                    self.assertIn(", 2 excluded records", proc.stdout)
                else:
                    self.assertIn(", 5 excluded records", proc.stdout)

    def test_admitted_hub_parent_cannot_route_into_another_compartment(self):
        member = self.garden_filters({"excluded_folders": "(?!)", "personal": "(?!)"})
        config = json.loads(Path(member).read_text())
        config["filters"]["personal"] = "garden review"
        self.h.write("member.json", config)
        self.config["hub"]["paths"].append("~/projects/garden/projects")
        self.h.write("compartments.json", self.config)
        self.h.session(self.c.encode("~/projects/garden"), "cross-route",
                       self.write_tool("~/projects/garden/projects/client-stack/queue.md"),
                       said("2026-09-01T00:00:00Z", "keep this review queue",
                            cwd="~/projects/garden"))
        proc = self.h.crew(member, "mine", "--projects", str(self.h.projects), "--out", "out.jsonl")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertEqual(self.h.read("out.jsonl"), "")
        self.assertIn(", 2 excluded records", proc.stdout)

    def test_admitted_folder_rejects_other_and_unmapped_cwds(self):
        member = self.garden_filters({"excluded_folders": "(?!)", "personal": "(?!)"})
        for i, cwd in enumerate(("~/projects/work", "~/outside", "~/projects/garden", None)):
            record = said(f"2026-09-01T00:0{i}:00Z", "keep this review queue")
            if cwd is not None:
                record["cwd"] = cwd
            else:
                record.pop("cwd", None)
            self.h.session(self.c.encode("~/projects/garden"), f"cwd-{i}", record)
        proc = self.h.crew(member, "mine", "--projects", str(self.h.projects), "--out", "out.jsonl")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        rows = [json.loads(line) for line in self.h.read("out.jsonl").splitlines()]
        self.assertEqual([(r["timestamp"], r["compartment"]) for r in rows],
                         [("2026-09-01T00:02:00Z", "garden"), ("2026-09-01T00:03:00Z", "garden")])
        self.assertIn(", 2 excluded records", proc.stdout)

    def test_filter_override_grid_only_adds_its_own_records(self):
        member = self.garden_filters({"excluded_folders": "(?!)", "personal": "(?!)"})
        folders = {"work": "~/projects/work", "garden": "~/projects/garden", "hub": "~/.hub"}
        self.config["hub"]["paths"] = [folder + "/projects" for folder in folders.values()]
        self.config["hub"]["routes"] = {"work-stack": "work", "garden-stack": "garden"}
        cases = {}
        for owner, folder in folders.items():
            for cwd_name, cwd in (("work", "~/projects/work"), ("garden", "~/projects/garden"),
                                  ("none", None), ("fenced", "~/projects/garden/blocked"),
                                  ("unmapped", "~/outside")):
                for route, targets in (("off", []), ("toA", ["work-stack"]),
                                       ("toB", ["garden-stack"]),
                                       ("mixed", ["work-stack", "garden-stack"])):
                    for mentions in (False, True):
                        name = f"2026-09-01T{len(cases) // 60:02d}:{len(cases) % 60:02d}:00Z"
                        text = "keep the garden review queue" if mentions else "keep this review queue"
                        record = said(name, text)
                        if cwd is None:
                            record.pop("cwd", None)
                        else:
                            record["cwd"] = cwd
                        tools = [self.write_tool(folder + "/projects/" + target + "/queue.md")
                                 for target in targets]
                        self.h.session(self.c.encode(folder), name, *tools, record)
                        routed = {"off": "work" if owner == "hub" else owner,
                                  "toA": "work", "toB": "garden", "mixed": "hub-mixed"}[route]
                        cases[name] = (owner, cwd_name, routed, mentions)
        # Exercise both newly admitted folders and personal-only overrides in member-kept folders.
        for excluded in ("garden", "(?!)"):
            with self.subTest(excluded=excluded):
                config = json.loads(Path(member).read_text())
                config["filters"]["excluded_folders"] = excluded
                config["filters"]["personal"] = "garden review"
                self.h.write("member.json", config)
                baseline = json.loads(json.dumps(self.config))
                del baseline["compartments"]["garden"]["filters"]
                outputs = []
                for c in (baseline, self.config):
                    self.h.write("compartments.json", c)
                    proc = self.h.crew(member, "mine", "--projects", str(self.h.projects), "--out", "out.jsonl")
                    self.assertEqual(proc.returncode, 0, proc.stderr)
                    outputs.append({r["timestamp"]: r for r in
                                    map(json.loads, self.h.read("out.jsonl").splitlines())})
                before, after = outputs
                eligible = {name for name, (owner, cwd, routed, mentions) in cases.items()
                            if owner == "garden" and routed == "garden" and cwd in ("garden", "none")}
                expected_new = {name for name in eligible if excluded == "garden" or cases[name][3]}
                self.assertEqual(set(after) - set(before), expected_new)
                for name in expected_new:
                    self.assertEqual(after[name]["compartment"], "garden", name)
                self.assertEqual({name: row for name, row in after.items() if name in before}, before)

    def test_compartment_filter_validation(self):
        for filters, suffix in ((None, ""), ([], ""), ({"secret": "x"}, ".secret"),
                                ({"personal": 1}, ".personal"), ({"personal": "("}, ".personal"),
                                ({"excluded_folders": False}, ".excluded_folders"),
                                ({"excluded_folders": "["}, ".excluded_folders"),
                                ({"personal": "x{99999999999999999999}"}, ".personal")):
            with self.subTest(filters=filters):
                self.garden_filters(filters)
                proc = self.h.crew(self.member, "where")
                self.assertEqual(proc.returncode, 2, proc.stderr)
                self.assertIn("compartments.garden.filters" + suffix, proc.stderr)

    def test_path_compartment_resolves_configured_roots_once_per_cwd(self):
        c = self.c.load_member(self.c.read_member(self.member)).compartments
        folders = list(self.c.declared_folders(c))
        hubs = c["hub"]["paths"]
        with patch.object(self.c, "safe_resolve", wraps=self.c.safe_resolve) as resolved:
            for cwd in (self.h.root, self.h.root / "other"):
                for follow_last in (True, False):
                    for i in range(12):
                        path = Path("~/projects/work/sub").expanduser() / str(i)
                        self.assertEqual(self.c.path_compartment(c, path, cwd,
                                                               follow_last=follow_last), "work")
                for root in [*hubs, *(folder for _, folder in folders)]:
                    calls = [call for call in resolved.call_args_list
                             if call.args == (c, root, cwd)]
                    self.assertEqual(len(calls), 1, str(root))
                for parent in {folder.parent for _, folder in folders}:
                    calls = [call for call in resolved.call_args_list
                             if call.args == (c, parent, cwd)]
                    self.assertEqual(len(calls), 1, str(parent))

    def test_fence_encodings_cache_uses_expanded_home(self):
        with patch.object(self.c, "fence_encode", wraps=self.c.fence_encode) as encoded:
            for home in (self.h.root / "first", self.h.root / "second"):
                with patch.dict(os.environ, {"HOME": str(home)}):
                    expected = self.c.fence_encodings(home / "private")
                    self.assertEqual(self.c.fence_encodings("~/private"), expected)
                    self.assertEqual(self.c.fence_encodings("~/private"), expected)
            self.assertEqual(encoded.call_count, 2)

    def test_cached_roots_do_not_cache_candidate_symlink_fences(self):
        c = self.c.load_member(self.c.read_member(self.member)).compartments
        link = self.h.root / "candidate"
        link.symlink_to(Path("~/projects/work").expanduser())
        path = link / "queue.md"
        self.assertEqual(self.c.path_compartment(c, path, self.h.root), "work")
        link.unlink()
        link.symlink_to(Path("~/garden-club").expanduser())
        self.assertEqual(self.c.path_compartment(c, path, self.h.root), "fenced")

    def test_config_and_resolvers(self):
        m = self.c.load_member(self.c.read_member(self.member))
        c = m.compartments
        home = str(Path.home())
        for path, expected in (("~/projects/work", "work"), ("~/projects/work-site", "client"),
                               ("~/other", "p:other")):
            name = self.c.encode(path)
            self.assertEqual(self.c.folder_compartment(c, name), expected)
            self.assertEqual(self.c.folder_compartment(c, name + "--claude-worktrees-x"), expected)
        fenced = self.c.encode("~/garden-club")
        self.assertEqual(self.c.folder_compartment(c, "-private-tmp-" + fenced + "-id-scratchpad"), "fenced")
        for path, cwd, expected in (("notes/x.md", home + "/projects/work", "work"),
                                    ("~/.hub/projects/client-stack/x.md", home, "client"),
                                    ("~/.hub/projects/unknown/x.md", home, "work"),
                                    ("~/.other-hub/projects/client-stack/x.md", home, "client"),
                                    ("~/garden-club/sub/x.md", home, "fenced")):
            self.assertEqual(self.c.path_compartment(c, path, cwd), expected)
        repo = self.h.root / "repo"
        (repo / ".git").mkdir(parents=True)
        (repo / "sub").mkdir()
        expected = "p:" + self.c.project_name(self.c.encode(repo.resolve()))
        self.assertEqual(self.c.path_compartment(c, repo / "sub/file.md", home), expected)
        wt = repo / ".claude/worktrees/branch"
        (wt / ".git").mkdir(parents=True)
        self.assertEqual(self.c.path_compartment(c, wt / "file.md", home), expected)
        link = self.h.root / "link"
        link.symlink_to(Path("~/garden-club").expanduser())
        self.assertEqual(self.c.path_compartment(c, link / "x", home), "fenced")
        for project, expected in (("work", "work"), ("work-site", "client"),
                                  ("garden-club", "fenced"), ("unknown", "p:unknown")):
            self.assertEqual(self.c.record_compartment(c, {"project": project}), expected)
        self.assertEqual(self.c.record_compartment(c, {"compartment": "hub-mixed"}), "hub-mixed")

    def test_fallback_names_with_symlink_home_preserve_fences(self):
        home = self.h.root.resolve() / "home"
        home.mkdir()
        linked_home = self.h.root / "linked-home"
        linked_home.symlink_to(home, target_is_directory=True)
        project = home / "projects/queues-app"
        project.mkdir(parents=True)
        repo = home / "projects/repo"
        (repo / ".git").mkdir(parents=True)
        worktree = repo / ".claude/worktrees/branch"
        (worktree / ".git").mkdir(parents=True)
        fenced = home / "garden-club"
        fenced.mkdir()
        (project / "blocked").symlink_to(fenced, target_is_directory=True)
        cases = (("projects/queues-app", True, "p:queues-app"),
                 ("projects/queues-app/queue.md", False, "p:queues-app"),
                 ("projects/repo/queue.md", True, "p:repo"),
                 ("projects/repo/.claude/worktrees/branch/queue.md", True, "p:repo"))
        for spelling in (home, linked_home):
            with self.subTest(home=spelling), patch.dict(os.environ, {"HOME": str(spelling)}):
                c = self.c.check_compartments({"version": 1, "fenced": ["~/garden-club"],
                                               "compartments": {}})
                for relative, resolve, expected in cases:
                    with self.subTest(relative=relative, resolve=resolve):
                        self.assertEqual(self.c.path_compartment(c, spelling / relative, spelling,
                                                                resolve=resolve), expected)
                outside = self.h.root.resolve()
                expected = "p:" + self.c.project_name(self.c.encode(outside))
                self.assertEqual(self.c.path_compartment(c, outside, spelling), expected)
                lstat = os.lstat
                def guarded(path, *args, **kwargs):
                    self.assertFalse(self.c.under(Path(path), fenced), "probed fence")
                    return lstat(path, *args, **kwargs)
                with patch.object(os, "lstat", side_effect=guarded):
                    self.assertEqual(self.c.path_compartment(c, project / "blocked/queue.md", spelling),
                                     "fenced")

    def test_hub_paths_validation(self):
        for hub, error in (({"path": "~/.hub/projects", "routes": {}}, "hub.path"),
                           ({"paths": [], "routes": {}}, "hub.paths"),
                           ({"paths": ["relative"], "routes": {}}, "hub.paths"),
                           ({"paths": "~/.hub/projects", "routes": {}}, "hub.paths")):
            with self.subTest(hub=hub):
                with self.assertRaisesRegex(self.c.Failed, error):
                    self.c.check_compartments({**self.config, "hub": hub})

    def test_hub_projects_require_a_route_or_real_directory(self):
        hub = TEST_HOME / ".hub/projects"
        garden = hub / "garden"
        garden.mkdir(parents=True)
        self.addCleanup(shutil.rmtree, hub.parent)
        for name in ("*", "client-*", "{a,b}", "$p", ".git", ".flightdeck", "missing"):
            # Even an on-disk directory or route cannot admit invalid syntax.
            if name != "missing":
                (hub / name).mkdir()
                self.config["hub"]["routes"][name] = "client"
            with self.subTest(name=name):
                target = "~/.hub/projects/" + name + "/queue.md"
                self.assertEqual(self.c.hub_compartment(self.config, ENCODED_HOME + "--hub", "work", [self.write_tool(target)]), "work")
                self.assertEqual(self.c.path_compartment(self.config, target, TEST_HOME), "work")
                self.assertEqual(self.c.folder_compartment(self.config, self.c.encode("~/.hub/projects") + "-" + name), "work")
        for route, expected in ((None, "p:garden"), ("p:garden-site", "p:garden-site")):
            if route:
                self.config["hub"]["routes"]["GARDEN"] = route
            with self.subTest(route=route):
                target = "~/.hub/projects/garden/queue.md"
                self.assertEqual(self.c.hub_compartment(self.config, ENCODED_HOME + "--hub", "work", [self.write_tool(target)]), expected)
                self.assertEqual(self.c.path_compartment(self.config, target, TEST_HOME), expected)
                self.assertEqual(self.c.folder_compartment(self.config, self.c.encode("~/.hub/projects/garden")), expected)
        # Existence in a different hub does not make this hub's project real.
        target = "~/.other-hub/projects/garden/queue.md"
        self.config["hub"]["routes"].pop("GARDEN")
        self.assertEqual(self.c.hub_compartment(self.config, ENCODED_HOME + "--hub", "work", [self.write_tool(target)]), "work")
        self.assertEqual(self.c.path_compartment(self.config, target, TEST_HOME), "work")

    def test_hub_projects_never_probe_a_fenced_directory(self):
        target = TEST_HOME / ".hub/projects/blocked"
        self.config["fenced"].append(str(target))
        self.config["hub"]["routes"]["blocked"] = "client"
        isdir = os.path.isdir
        def guarded(path):
            self.assertFalse(self.c.under(Path(path), target), "probed fenced project")
            return isdir(path)
        with patch.object(self.c.os.path, "isdir", side_effect=guarded):
            self.assertEqual(self.c.hub_compartment(self.config, ENCODED_HOME + "--hub", "work", [self.write_tool(target / "queue.md")]), "work")
            self.assertEqual(self.c.path_compartment(self.config, target / "queue.md", TEST_HOME), "fenced")
            self.assertEqual(self.c.folder_compartment(self.config, self.c.encode(target)), "fenced")

    def test_hub_route_targets(self):
        for target in ("work", "p:garden-site", "p:.site", "p:Garden_2.0"):
            with self.subTest(target=target):
                self.c.check_compartments({**self.config, "hub": {**self.config["hub"], "routes": {"garden": target}}})
        for target in ("p:", "p:a/b", "p:*", "p:-site", "absent", None):
            with self.subTest(target=target):
                with self.assertRaisesRegex(self.c.Failed, "hub.routes.garden"):
                    self.c.check_compartments({**self.config, "hub": {**self.config["hub"], "routes": {"garden": target}}})

    def test_load_member_compartments_path(self):
        from unittest.mock import patch
        with self.assertRaisesRegex(self.c.Failed,
                                    "compartments: a path given to load_member must be absolute or start with ~/"):
            self.c.load_member({**ADA, "compartments": "compartments.json"})
        for path in (str(self.h.root / "compartments.json"), "~/compartments.json"):
            with patch.dict(os.environ, {"HOME": str(self.h.root)}):
                member = self.c.load_member({**ADA, "compartments": path})
            self.assertEqual(member.compartments, self.config)
        self.assertEqual(self.c.load_member(self.c.read_member(self.member)).compartments, self.config)

    def test_marker_true_refuses_plainly(self):
        member = self.h.member({**ADA, "compartments": True})
        expected = ("compartments: member.json says this assistant has a compartment map, but this computer's "
                    "private.json doesn't point at it, so nothing here reads its history. Run this command on the "
                    "computer that has the map, or point private.json's \"compartments\" at it.")
        with self.subTest(path="read_member"):
            with self.assertRaises(self.c.CompartmentConfigError) as caught:
                self.c.read_member(member)
            self.assertEqual(str(caught.exception), expected)
        with self.subTest(path="main"):
            proc = self.h.crew(member, "where")
            self.assertEqual(proc.returncode, 2, proc.stderr)
            self.assertTrue(proc.stderr.rstrip().endswith(expected), proc.stderr)

    def test_marker_with_private_filters_only_refuses_plainly(self):
        member = self.h.member({**ADA, "compartments": True})
        self.h.write("private.json", {"filters": {"personal": "invented-topic"}})
        expected = ("compartments: member.json says this assistant has a compartment map, but this computer's "
                    "private.json doesn't point at it, so nothing here reads its history. Run this command on the "
                    "computer that has the map, or point private.json's \"compartments\" at it.")
        with self.assertRaises(self.c.CompartmentConfigError) as caught:
            self.c.read_member(member)
        self.assertEqual(str(caught.exception), expected)

    def test_private_map_replaces_the_marker(self):
        member = self.h.member({**ADA, "compartments": True})
        self.h.write("private.json", {"compartments": str(self.h.root / "compartments.json")})
        config = self.c.read_member(member)
        self.assertEqual(config["compartments"], self.config)
        self.assertEqual(self.c.load_member(config).compartments, self.config)

    def test_load_member_marker_true_refuses_plainly(self):
        expected = ("compartments: member.json says this assistant has a compartment map, but this computer's "
                    "private.json doesn't point at it, so nothing here reads its history. Run this command on the "
                    "computer that has the map, or point private.json's \"compartments\" at it.")
        with self.assertRaises(self.c.CompartmentConfigError) as caught:
            self.c.load_member({**ADA, "compartments": True})
        self.assertEqual(str(caught.exception), expected)

    def test_marker_other_values_keep_their_message(self):
        member = self.h.member({**ADA, "compartments": 1})
        with self.assertRaises(self.c.CompartmentConfigError) as caught:
            self.c.read_member(member)
        self.assertEqual(str(caught.exception), "compartments: expected a file path")

    def test_hub_routing_from_each_folder(self):
        self.config["compartments"]["client"]["folders"].append("~/.client-hub")
        self.config["hub"]["paths"].append("~/.client-hub/projects")
        record = {"type": "assistant", "message": {"content": [
            {"type": "tool_use", "input": {"file_path": "~/.other-hub/projects/client-stack/x.md"}}]}}
        self.assertEqual(self.c.hub_compartment(self.config, self.c.encode("~/.hub"), "work", [record]), "client")
        self.assertEqual(self.c.hub_compartment(self.config, self.c.encode("~/.client-hub"), "client", [record]), "client")
        self.config["hub"]["routes"]["work-stack"] = "work"
        record["message"]["content"][0]["input"]["other"] = "~/.client-hub/projects/work-stack/x.md"
        self.assertEqual(self.c.hub_compartment(self.config, self.c.encode("~/.hub"), "work", [record]), "client")
        self.assertEqual(self.c.hub_compartment(self.config, self.c.encode("~/.client-hub"), "client", [record]), "work")
        self.assertEqual(self.c.hub_compartment(self.config, self.c.encode("~/outside"), "p:outside", [record]), "p:outside")

    def test_where_similar_and_record(self):
        rows = [{"id": str(i), "kind": "message", "timestamp": "2026-09-01T00:00:00Z",
                                      "project": project, "text": "keep every review queue verdict for later scoring", "context": "", "split": "train",
                                      "compartment": name}
                                     for i, (project, name) in enumerate((("work", "work"), ("client", "client"),
                                                                         ("private", "fenced"), ("hub", "hub-mixed")))]
        (self.h.root / "corpus.jsonl").write_text("".join(json.dumps(r) + "\n" for r in rows))
        for cwd, name, code in ((str(TEST_HOME / "projects/work"), "work", 0), (str(TEST_HOME / "garden-club"), "fenced", 4)):
            proc = self.h.crew(self.member, "where", "--cwd", cwd, "--json")
            self.assertEqual(proc.returncode, code, proc.stderr)
            self.assertEqual(json.loads(proc.stdout), {"compartment": name, "fenced": code == 4})
        for flags, names in ((("--compartment", "work"), ["work"]),
                             (("--cwd", str(TEST_HOME / "projects/client")), ["client"]),
                             (("--compartment", "all"), ["work", "client", "hub"])):
            proc = self.h.crew(self.member, "similar", "--corpus", "corpus.jsonl", "--query", "review queue",
                               "--json", *flags)
            self.assertEqual(proc.returncode, 0, proc.stderr)
            self.assertEqual({r["project"] for r in json.loads(proc.stdout)}, set(names))
        proc = self.h.crew(self.member, "similar", "--corpus", "missing", "--query", "q",
                           "--cwd", str(TEST_HOME / "garden-club"))
        self.assertEqual(proc.returncode, 4, proc.stderr)
        self.assertIn("refusing: this folder is fenced", proc.stderr)
        common = ("--log", "live.jsonl", "--kind", "decided", "--category", "scope", "--tier", "high",
                  "--question", "Queue?", "--ada-pick", "Keep")
        for cwd, work in ((str(TEST_HOME / "garden-club"), "x.md"), (str(TEST_HOME / "projects/work"), str(TEST_HOME / "garden-club/x"))):
            proc = self.h.crew(self.member, "record", *common, "--cwd", cwd, "--work", work)
            self.assertEqual(proc.returncode, 4, proc.stderr)
            self.assertIn("refusing: fenced", proc.stderr)
            self.assertFalse((self.h.root / "live.jsonl").exists())
        proc = self.h.crew(self.member, "record", *common, "--cwd", str(TEST_HOME / "projects/work"), "--work", "notes/x")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertEqual(json.loads(self.h.read("live.jsonl"))["compartment"], "work")

    def test_validation_and_no_config(self):
        import copy
        for key, value in (("version", 2), ("unknown", []), ("fenced", ["relative"]),
                           ("compartments", {"all": {"folders": []}}),
                           ("hub", {"paths": ["~/.hub"], "routes": {"x": "absent"}})):
            config = copy.deepcopy(self.config)
            config[key] = value
            self.h.write("compartments.json", config)
            proc = self.h.crew(self.member, "where")
            self.assertEqual(proc.returncode, 2, proc.stderr)
            assert_cli_error(self, proc.stderr, "crew_decisions:")
            self.assertIn(key, proc.stderr)
        member = self.h.member(ADA)
        proc = self.h.crew(member, "where")
        self.assertEqual((proc.returncode, proc.stdout), (0, "all\n"), proc.stderr)
        self.h.session(ENCODED_HOME + "-projects-work", "s", said("2026-09-01T00:00:00Z", "keep the review queue"))
        proc = self.h.crew(member, "mine", "--projects", str(self.h.projects), "--out", "out.jsonl")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertNotIn("compartment", json.loads(self.h.read("out.jsonl")))

    def test_hub_routing_only_from_hub_folders(self):
        record = self.write_tool("~/.hub/projects/client-stack/x.md")
        for folder, compartment, expected in (
                ("~/projects/work", "work", "work"),
                ("~/projects/work--claude-worktrees-x", "work", "work"),
                ("~/.hub", "work", "client"),
                ("~/.hub--claude-worktrees-x", "work", "client"),
                ("~/.other-hub", "work", "client"),
                ("~/.hub/projects/client-stack", "client", "client"),
                ("~/projects/elsewhere", "p:elsewhere", "p:elsewhere")):
            with self.subTest(folder=folder):
                self.assertEqual(self.c.hub_compartment(self.config, self.c.encode(folder), compartment, [record]), expected)
        self.assertEqual(self.c.hub_compartment(self.config, self.c.encode("~/.HUB").upper(), "work", [record]), "client")

    def test_hub_routing_requires_the_matching_parents_owner(self):
        self.config["hub"]["paths"].append("~/projects")
        self.config["compartments"]["work"]["folders"].append("~/work")
        record = self.write_tool("~/projects/client-stack/x.md")
        for folder, compartment in (("~/work", "work"), ("~/anything/else", "p:else")):
            with self.subTest(folder=folder):
                self.assertEqual(self.c.hub_compartment(self.config, self.c.encode(folder), compartment, [record]), compartment)

    def test_mine_keeps_non_hub_session_compartment(self):
        for folder, session in ((ENCODED_HOME + "-projects-work", "work"), (ENCODED_HOME + "--hub", "hub")):
            self.h.session(folder, session, self.write_tool("~/.hub/projects/client-stack/x.md"),
                           said("2026-09-01T00:00:00Z", "keep every review queue verdict for later scoring"))
        proc = self.h.crew(self.member, "mine", "--projects", str(self.h.projects), "--out", "mined.jsonl")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        rows = [json.loads(line) for line in self.h.read("mined.jsonl").splitlines()]
        self.assertEqual({r["project"]: r["compartment"] for r in rows}, {"work": "work", ".hub": "client"})
        self.assertEqual(len({r["id"] for r in rows}), len(rows))

    def test_hub_project_folder_keeps_its_compartment(self):
        self.config["hub"]["routes"].update({"garden": "p:garden", "orchard": "p:orchard"})
        for hub in self.config["hub"]["paths"]:
            for suffix in ("", "--claude-worktrees-x"):
                for targets in (("garden",), ("garden", "orchard")):
                    with self.subTest(hub=hub, suffix=suffix, targets=targets):
                        records = [self.write_tool(hub + "/" + target + "/queue.md") for target in targets]
                        folder = self.c.encode(hub + "/client-stack") + suffix
                        self.assertEqual(self.c.hub_compartment(self.config, folder, "client", records), "client")
                        self.assertEqual(self.c.hub_compartment(self.config, folder.upper(), "client", records), "client")
        record = self.write_tool("~/.hub/projects/garden/queue.md")
        for folder in ("~/.hub/projects", "~/.hub", "~/.hub-x", "~/.hub/notes"):
            with self.subTest(folder=folder):
                self.assertEqual(self.c.hub_compartment(self.config, self.c.encode(folder), "work", [record]), "p:garden")

    def test_harvest_skips_repeated_user_uuid(self):
        m = self.c.load_member(self.c.read_member(self.member))
        record = said("2026-09-01T00:00:00Z", "keep every review queue verdict for later scoring", uuid="u1")
        folder = self.c.encode("~/projects/work")
        self.h.session(folder, "resumed", record, reply("2026-09-02T00:00:00Z", "Review it again?"), record)
        path = self.h.projects / folder / "resumed.jsonl"
        self.assertEqual(len(self.c.harvest(m, path, "work")), 1)
        proc = self.h.crew(self.member, "mine", "--projects", str(self.h.projects), "--out", "mined.jsonl")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        rows = [json.loads(line) for line in self.h.read("mined.jsonl").splitlines()]
        self.assertEqual(len(rows), 1)
        self.assertEqual(len({r["id"] for r in rows}), len(rows))

    def test_mine_deduplicates_ids_with_distinct_or_missing_uuids(self):
        m = self.c.load_member(self.c.read_member(self.member))
        for uuids in (("u1", "u2"), (None, None), (1, 1)):
            with self.subTest(uuids=uuids):
                records = [said("2026-09-01T00:00:00Z", "keep every review queue verdict for later scoring",
                                **({"uuid": uuid} if uuid else {})) for uuid in uuids]
                folder = self.c.encode("~/projects/work")
                self.h.session(folder, "resumed", *records)
                path = self.h.projects / folder / "resumed.jsonl"
                self.assertEqual(len(self.c.harvest(m, path, "work")), 2)
                proc = self.h.crew(self.member, "mine", "--projects", str(self.h.projects), "--out", "mined.jsonl")
                self.assertEqual(proc.returncode, 0, proc.stderr)
                rows = [json.loads(line) for line in self.h.read("mined.jsonl").splitlines()]
                self.assertEqual(len({r["id"] for r in rows}), len(rows))
                self.assertEqual(len(rows), 1)
                self.assertIn(", 1 duplicate records", proc.stdout)

    def test_mine_prefers_record_cwd_folder_for_duplicate_ids(self):
        self.config["compartments"]["work"]["folders"].append("~/projects/a")
        self.config["compartments"]["client"]["folders"].append("~/projects/b")
        self.h.write("compartments.json", self.config)
        for cwd, expected in (("~/projects/b--claude-worktrees-x", "b"),
                              ("~/projects/B--claude-worktrees-X", "b"),
                              ("~/projects/b", "b"), ("~/projects/b/sub", "b"),
                              (None, "a"), ("~/projects/a", "a")):
            with self.subTest(cwd=cwd):
                record = said("2026-09-01T00:00:00Z", "keep every review queue verdict for later scoring")
                record.pop("cwd")
                if cwd is not None:
                    record["cwd"] = str(TEST_HOME / cwd[2:])
                for folder in ("~/projects/a", "~/projects/b--claude-worktrees-x"):
                    self.h.session(self.c.encode(folder), "resumed", record)
                proc = self.h.crew(self.member, "mine", "--projects", str(self.h.projects), "--out", "mined.jsonl")
                self.assertEqual(proc.returncode, 0, proc.stderr)
                rows = [json.loads(line) for line in self.h.read("mined.jsonl").splitlines()]
                self.assertEqual(len({r["id"] for r in rows}), len(rows))
                self.assertEqual(len(rows), 1)
                self.assertEqual(rows[0]["project"], expected)
                self.assertEqual(rows[0]["compartment"], "client" if expected == "b" else "work")
                fields = {"id", "kind", "timestamp", "project", "text", "context", "compartment", "split"}
                if cwd is not None:
                    fields.add("fence_folder")
                    written = TEST_HOME / cwd[2:]
                    resolved = self.c.fold(self.c.encode(os.path.realpath(written)))
                    if resolved != self.c.fold(self.c.encode(written)):
                        fields.add("fence_folder_resolved")
                        self.assertEqual(rows[0]["fence_folder_resolved"], resolved)
                if cwd != "~/projects/b/sub":
                    fields.add("filtered_as")
                    self.assertEqual(rows[0]["filtered_as"], rows[0]["compartment"])
                self.assertEqual(set(rows[0]), fields)
                self.assertIn(", 1 duplicate records", proc.stdout)

    def test_mine_drops_records_with_fenced_cwd_without_probing(self):
        fenced = self.h.root / "private"
        fenced.mkdir()
        fenced.chmod(0)
        self.addCleanup(fenced.chmod, 0o700)
        self.config["fenced"] = [str(fenced)]
        self.h.write("compartments.json", self.config)
        m = self.c.load_member(self.c.read_member(self.member))
        for index, cwd in enumerate((str(fenced / "sub"), self.c.encode(fenced) + "-sub",
                                     str(self.h.root / "outside/../private/sub"))):
            self.h.session(self.c.encode("~/projects/work"), str(index),
                           said("2026-09-01T00:00:00Z", "keep every review queue verdict " + str(index), cwd=cwd))
        args = self.c.parser_for(m, "test").parse_args([
            "mine", "--projects", str(self.h.projects), "--out", str(self.h.root / "mined.jsonl")])
        output = io.StringIO()
        with ExitStack() as stack:
            for owner, method in ((Path, "stat"), (Path, "open"), (builtins, "open"),
                                  (os, "open"), (os, "stat"), (os, "lstat")):
                original = getattr(owner, method)
                def guarded(path, *args, _original=original, **kwargs):
                    if isinstance(path, (str, bytes, os.PathLike)):
                        target = Path(os.path.abspath(os.fsdecode(path)))
                        self.assertFalse(self.c.under(target, fenced), "probed fenced cwd: " + str(target))
                    return _original(path, *args, **kwargs)
                stack.enter_context(patch.object(owner, method, guarded))
            with redirect_stdout(output):
                self.assertEqual(self.c.cmd_mine(m, args), 0)
        self.assertEqual(self.h.read("mined.jsonl"), "")
        self.assertIn(", 3 fenced records", output.getvalue())

    def test_mine_drops_records_with_excluded_cwd(self):
        member = self.h.member({**ADA, "filters": {**ADA["filters"], "excluded_folders": "excluded-project"}})
        self.h.session(self.c.encode("~/projects/work"), "resumed",
                       said("2026-09-01T00:00:00Z", "keep every review queue verdict", cwd="~/excluded-project/sub"))
        proc = self.h.crew(member, "mine", "--projects", str(self.h.projects), "--out", "mined.jsonl")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertEqual(self.h.read("mined.jsonl"), "")
        self.assertIn(", 1 excluded records", proc.stdout)

    def test_mine_filters_transcript_cwds_before_context_and_hub_routing(self):
        for reason, cwd in (("fenced", "~/garden-club/case"),
                            ("excluded", "~/excluded-project/case")):
            with self.subTest(reason=reason):
                member = self.h.member({**ADA, "compartments": "compartments.json",
                                       "filters": {**ADA["filters"], "excluded_folders": "excluded-project"}})
                marker = reason.upper() + "-REPLY-TEXT"
                assistant = reply("2026-09-01T00:01:00Z", marker)
                assistant["cwd"] = cwd
                tool = {"type": "assistant", "cwd": cwd, "message": {"content": [
                    {"type": "tool_use", "name": "Read",
                     "input": {"file_path": "~/.hub/projects/client-stack/x.md"}}]}}
                for folder in ("~/projects/work", "~/.hub"):
                    self.h.session(self.c.encode(folder), "resumed",
                                   said("2026-09-01T00:00:00Z", "drop this review queue verdict", cwd=cwd),
                                   assistant, tool,
                                   said("2026-09-01T00:02:00Z", "keep every review queue verdict " + folder,
                                        cwd="~/projects/work"))
                proc = self.h.crew(member, "mine", "--projects", str(self.h.projects), "--out", "mined.jsonl")
                self.assertEqual(proc.returncode, 0, proc.stderr)
                rows = [json.loads(line) for line in self.h.read("mined.jsonl").splitlines()]
                self.assertEqual(len(rows), 2)
                for row in rows:
                    with self.subTest(project=row["project"], field="context"):
                        self.assertNotIn(marker, row["context"])
                    with self.subTest(project=row["project"], field="text"):
                        self.assertNotIn(marker, row["text"])
                    with self.subTest(project=row["project"], field="compartment"):
                        self.assertEqual(row["compartment"], "work")
                self.assertNotIn(marker, proc.stdout)
                self.assertIn(", 6 " + reason + " records", proc.stdout)
                other = "excluded" if reason == "fenced" else "fenced"
                self.assertNotIn(other + " records", proc.stdout)

    def test_fenced_scans_and_hub_sessions(self):
        if os.geteuid() == 0:
            self.skipTest("mode 000 requires an unprivileged user")
        fenced = self.h.projects / (ENCODED_HOME + "-garden-club")
        fenced.mkdir(parents=True)
        fenced.chmod(0)
        self.addCleanup(fenced.chmod, 0o700)
        other = TEST_HOME / ".hub/projects/other"
        other.mkdir(parents=True)
        self.addCleanup(shutil.rmtree, other.parent.parent)
        for session, targets in (("one", ["~/.hub/projects/client-stack/x.md"]),
                                 ("mixed", [str(TEST_HOME / ".hub/projects/client-stack"), "~/.hub/projects/other/x.md"]),
                                 ("second", ["~/.other-hub/projects/client-stack/x.md"]),
                                 ("second-absolute", [str(TEST_HOME / ".other-hub/projects/client-stack/x.md")]),
                                 ("none", [])):
            tool = {"type": "assistant", "message": {"content": [{"type": "tool_use", "name": "Read",
                    "input": {"nested": [{"file_path": target} for target in targets]}}]}}
            self.h.session(ENCODED_HOME + "--hub", session, tool,
                           said("2026-09-01T00:00:00Z", "keep every review queue verdict for later scoring " + session))
        proc = self.h.crew(self.member, "mine", "--projects", str(self.h.projects), "--out", "mined.jsonl")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertIn("1 fenced folders", proc.stdout)
        rows = [json.loads(line) for line in self.h.read("mined.jsonl").splitlines()]
        self.assertEqual({r["text"].split()[-1]: r["compartment"] for r in rows},
                         {"one": "client", "mixed": "hub-mixed", "second": "client",
                          "second-absolute": "client", "none": "work"})
        for command in (("pending", "--seen", "seen.json"), ("folders",), ("folders", "--json")):
            proc = self.h.crew(self.member, *command, "--projects", str(self.h.projects))
            self.assertEqual(proc.returncode, 0, proc.stderr)
            if command == ("folders", "--json"):
                row = next(r for r in json.loads(proc.stdout) if r["state"] == "fenced")
                self.assertIsNone(row["sessions"])
                self.assertEqual(row["compartment"], "fenced")
            elif command == ("folders",):
                self.assertIn("fenced\t-\tgarden-club", proc.stdout)
                self.assertIn(", 1 fenced", proc.stdout)
        proc = self.h.crew(self.member, "similar", "--corpus", "mined.jsonl", "--query", "review queue",
                           "--compartment", "all")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        root = self.h.root / "docs"
        root.mkdir()
        self.h.write("private.json", {"sources": [{"name": "notes", "kind": "folder", "path": str(root),
                                                  "consent": "2026-09-01"}]})
        proc = self.h.crew(self.member, "sources", "review", "--name", "notes", "--projects", str(self.h.projects))
        self.assertEqual(proc.returncode, 0, proc.stderr)

    def test_fenced_document_roots(self):
        root = self.h.root / "docs"
        root.mkdir()
        self.config["fenced"] = [str(root / "private")]
        self.h.write("compartments.json", self.config)
        for path in (root, root / "private", root / "private/sub"):
            proc = self.h.crew(self.member, "documents", "--dir", str(path), "--out-dir", "out")
            self.assertNotEqual(proc.returncode, 0)
            self.assertIn("fenced", proc.stderr)
            self.h.write("private.json", {"sources": [{"name": "notes", "kind": "folder", "path": str(path),
                                                      "consent": "2026-09-01"}]})
            proc = self.h.crew(self.member, "sources", "review", "--name", "notes", "--projects", "absent")
            self.assertNotEqual(proc.returncode, 0)
            self.assertIn("fenced", proc.stderr)

    def holding_folder(self):
        root = self.h.root / "docs"
        (root / "private").mkdir(parents=True)
        (root / "private/note.txt").write_text("plum harbor lantern\n")
        (root / "open.txt").write_text("open words\n")
        (root / "public").mkdir()
        self.config["fenced"] = [str(root / "private")]
        self.h.write("compartments.json", self.config)
        return root

    def test_alias_spelled_look_holding_a_fence_is_refused(self):
        root = self.holding_folder()
        # str(root) starts with "/", so "/" + str(root) has exactly two leading slashes: Python keeps "//" as its
        # own anchor, while three or more fold to one.
        data = "/System/Volumes/Data" + str(root.resolve())
        try:
            data_same = os.path.samefile(data, root)
        except OSError:
            data_same = False
        for n, look in enumerate(("/" + str(root), data)):
            with self.subTest(look=look):
                if look == data and not data_same:
                    self.skipTest("the folder has no /System/Volumes/Data spelling here")
                proc = self.h.crew(self.member, "documents", "--dir", look, "--out-dir", f"out-{n}")
                self.assertNotEqual(proc.returncode, 0, proc.stdout)
                self.assertIn("fenced", proc.stderr)
                out = self.h.root / f"out-{n}"
                for path in (out.rglob("*") if out.exists() else ()):
                    if path.is_file():
                        self.assertNotIn("plum harbor lantern", path.read_text())

    def _fixed_name_cases(self, target):
        """Return (label, link, crew arguments), with separate files and state for every command."""
        marker = "plum harbor lantern"
        target.mkdir()
        self.h.session(ENCODED_HOME + "-projects-work", "fixture",
                       said("2026-09-01T00:00:00Z", "keep the review queue"))
        commands = [
            ("inspect", "export/conversations.json", ("claudeai", "inspect", "--export", "EXPORT")),
            ("titles", "export/conversations.json", ("claudeai", "titles", "--export", "EXPORT",
                                                    "--out", "TITLES")),
            ("mine", "export/conversations.json", ("claudeai", "mine", "--export", "EXPORT",
                                                  "--review", "REVIEW", "--out", "MINED")),
            ("record", "state/live.jsonl", ("record", "--work", "~/projects/work/notes.md", "--kind", "decided",
                                             "--category", "scope", "--tier", "high", "--question", "Keep it?",
                                             "--ada-pick", "Keep it")),
            ("mark", "state/sources/notes-review.tsv", ("sources", "mark", "--name", "notes", "--as", "y", "--all")),
            ("review", "state/sources/notes-review.tsv", ("sources", "review", "--name", "notes",
                                                         "--projects", str(self.h.projects))),
            ("documents", "state/sources/notes-review.tsv", ("documents", "--sources", "--out-dir", "DOCUMENTS")),
            ("similar", "state/decisions.jsonl", ("similar", "--query", "harbor lantern", "--compartment", "all")),
            ("pending", "state/autonomous/seen.json", ("pending", "--projects", str(self.h.projects))),
            ("live", "state/decisions-fixture.jsonl", ("sources", "mine", "--name", "answers")),
            ("privacy-check", "kit/member.json", ("privacy-check", "--dir", "KIT")),
        ]
        conversation = [{"uuid": "fixture", "name": marker, "created_at": "2026-09-01T00:00:00Z",
                         "updated_at": "2026-09-01T00:00:00Z", "chat_messages": [
                             {"uuid": "message", "sender": "human", "text": marker,
                              "created_at": "2026-09-01T00:00:00Z"}]}]
        record = {"id": "fixture", "kind": "question", "timestamp": "2026-09-01T00:00:00Z",
                  "date": "2026-09-01", "project": "work", "question": marker, "text": marker,
                  "context": "", "session": "fixture", "compartment": "work", "split": "train",
                  "options": [{"label": "Keep it", "description": ""}, {"label": "Drop it", "description": ""}],
                  "header": "", "recommended": "Keep it", "picks": ["Keep it"], "own_words": "",
                  "outcome": "recommended", "notes": ""}
        template = json.loads((SCRIPTS.parent / "crew/_template/member.json").read_text())
        contents = {
            "export/conversations.json": json.dumps(conversation),
            "state/live.jsonl": json.dumps({"question": marker}) + "\n",
            "state/sources/notes-review.tsv": "mine\tmodified\tkind\tclaude\tpath\n"
                                              f"y\t2026-09-01\ttext\t\t{marker}.txt\n",
            "state/decisions.jsonl": json.dumps(record) + "\n",
            "state/autonomous/seen.json": json.dumps([marker]),
            "state/decisions-fixture.jsonl": json.dumps(record) + "\n",
            "kit/member.json": json.dumps({"filters": template["filters"], "note": marker}),
        }
        cases = []
        for label, relative, command in commands:
            folder = self.h.root / "cases" / label
            folder.mkdir(parents=True)
            state = folder / "state"
            state.mkdir()
            docs = folder / "docs"
            docs.mkdir()
            (docs / f"{marker}.txt").write_text("open words\n")
            (state / "live.jsonl").write_text("")
            (folder / "review.tsv").write_text(
                "mine\tcreated\tupdated\tmessages\tproject\ttitle\tuuid\n"
                "y\t2026-09-01\t2026-09-01\t1\twork\tFixture\tfixture\n")
            member = self.h.member({**ADA, "state_dir": str(state),
                                    "compartments": str(self.h.root / "compartments.json")},
                                   f"cases/{label}/member.json")
            self.h.write(f"cases/{label}/private.json", {"sources": [
                {"name": "notes", "kind": "folder", "path": str(docs), "consent": "2026-09-01"},
                {"name": "answers", "kind": "live", "consent": "2026-09-01"},
            ]})
            link = folder / relative
            link.parent.mkdir(parents=True, exist_ok=True)
            link.unlink(missing_ok=True)
            source = target / f"{label}.txt"
            source.write_text(contents[relative])
            link.symlink_to(source)
            paths = {"EXPORT": folder / "export", "TITLES": folder / "titles.tsv",
                     "REVIEW": folder / "review.tsv", "MINED": folder / "mined.jsonl",
                     "DOCUMENTS": folder / "documents", "KIT": folder / "kit"}
            argv = [member, *(str(paths.get(arg, arg)) for arg in command)]
            cases.append((label, link, argv))
        return cases

    def test_fixed_name_file_linked_into_a_fence_is_refused(self):
        marker = "plum harbor lantern"
        private = self.h.root / "private"
        self.config["fenced"] = [str(private)]
        self.h.write("compartments.json", self.config)
        for label, link, argv in self._fixed_name_cases(private):
            with self.subTest(command=label):
                proc = self.h.crew(*argv)
                self.assertEqual(proc.returncode, 4, proc.stderr)
                self.assertEqual(proc.stderr, "crew_decisions: refusing: fenced\n")
                self.assertNotIn(marker, proc.stdout)
                self.assertNotIn(marker, proc.stderr)
                self.assertTrue(link.is_symlink())
                for path in self.h.root.rglob("*"):
                    if private not in path.parents and not path.is_symlink() and path.is_file():
                        self.assertNotIn(marker, path.read_text(), str(path))

    def test_fixed_name_file_linked_outside_a_fence_is_read(self):
        private = self.h.root / "private"
        private.mkdir()
        self.config["fenced"] = [str(private)]
        self.h.write("compartments.json", self.config)
        for label, link, argv in self._fixed_name_cases(self.h.root / "allowed"):
            with self.subTest(command=label):
                proc = self.h.crew(*argv)
                self.assertEqual(proc.returncode, 0, proc.stderr)

    def test_privacy_check_refuses_a_folder_holding_a_fence(self):
        folder = self.h.root / "kit"
        private = folder / "private"
        private.mkdir(parents=True)
        (folder / "member.json").write_text("{}")
        name = "hidden-lantern.txt"
        (private / name).write_text("my therapist moved the meeting\n")
        self.config["fenced"] = [str(private)]
        self.h.write("compartments.json", self.config)
        proc = self.h.crew(self.member, "privacy-check", "--dir", str(folder))
        self.assertNotEqual(proc.returncode, 0)
        self.assertIn("overlaps fenced paths", proc.stderr)
        self.assertNotIn(name, proc.stdout)
        self.assertNotIn(name, proc.stderr)

    @unittest.skipUnless(sandbox_usable(), "sandbox-exec cannot apply a profile here")
    def test_fixed_name_file_linked_into_a_fence_is_never_opened(self):
        private = self.h.root / "private"
        self.config["fenced"] = [str(private)]
        self.h.write("compartments.json", self.config)
        for label, link, argv in self._fixed_name_cases(private):
            with self.subTest(command=label):
                proc = tripwire_crew(self.h, argv[0], [private], *argv[1:], allow_root_metadata=True)
                self.assertEqual(proc.returncode, 4, proc.stderr)

    def test_privacy_check_refuses_links_into_a_fence(self):
        template = json.loads((SCRIPTS.parent / "crew/_template/member.json").read_text())
        config = json.dumps({"filters": template["filters"]})
        git = ["git", "-c", "user.name=Fixture Lantern", "-c", "user.email=lantern@example.com",
               "-c", "commit.gpgsign=false", "-c", "core.hooksPath=/dev/null"]
        for case in ("a-tracked-folder", "b-file", "c-git-directory", "d-untracked-member"):
            with self.subTest(case=case):
                root = self.h.root / case
                folder = root / "kit"
                folder.mkdir(parents=True)
                private = root / "private"
                private.mkdir()
                self.config["fenced"] = [str(private)]
                self.h.write("compartments.json", self.config)
                (folder / "member.json").write_text(config)
                hidden = private / "hidden-lantern.txt"
                hidden.write_text("my therapist moved the meeting\n")
                if case == "b-file":
                    (folder / hidden.name).symlink_to(hidden)
                elif case == "d-untracked-member":
                    (folder / "notes.txt").write_text("keep the review queue\n")
                    for command in (("init",), ("add", "notes.txt"),
                                    ("commit", "-m", "Create fictional fixture.")):
                        subprocess.run([*git, *command], cwd=folder, check=True, capture_output=True,
                                       env={**os.environ, "HOME": str(TEST_HOME)}, timeout=subprocess_timeout())
                    (folder / "member.json").unlink()
                    (private / "member.json").write_text(config)
                    # Untracked: only the explicit member guard can refuse this link.
                    (folder / "member.json").symlink_to(private / "member.json")
                else:
                    source = root / "source" if case == "a-tracked-folder" else private / "repository"
                    source.mkdir()
                    (source / "member.json").write_text(config)
                    if case == "a-tracked-folder":
                        (source / "notes").mkdir()
                        (source / "notes" / hidden.name).write_text("keep the review queue\n")
                    for command in (("init",), ("add", "."), ("commit", "-m", "Create fictional fixture.")):
                        subprocess.run([*git, *command], cwd=source, check=True, capture_output=True,
                                       env={**os.environ, "HOME": str(TEST_HOME)}, timeout=subprocess_timeout())
                    if case == "a-tracked-folder":
                        shutil.rmtree(folder)
                        subprocess.run([*git, "clone", str(source), str(folder)], cwd=root, check=True,
                                       capture_output=True, env={**os.environ, "HOME": str(TEST_HOME)},
                                       timeout=subprocess_timeout())
                        shutil.rmtree(folder / "notes")
                        (folder / "notes").symlink_to(private, target_is_directory=True)
                    else:
                        (folder / ".git").symlink_to(source / ".git", target_is_directory=True)
                proc = self.h.crew(self.member, "privacy-check", "--dir", str(folder))
                self.assertEqual(proc.returncode, 4, proc.stderr)
                self.assertEqual(proc.stderr, "crew_decisions: refusing: fenced\n")
                self.assertNotIn("hidden-lantern", proc.stdout)
                self.assertNotIn("hidden-lantern", proc.stderr)
                # Clone cases only: before Python 3.11, plain-folder rglob inspects link targets.
                if case in ("a-tracked-folder", "d-untracked-member") and sandbox_usable():
                    proc = tripwire_crew(self.h, self.member, [private], "privacy-check", "--dir",
                                         str(folder), allow_root_metadata=True)
                    self.assertEqual(proc.returncode, 4, proc.stderr)

    @unittest.skipUnless(sandbox_usable(), "sandbox-exec cannot apply a profile here")
    def test_export_listing_does_not_follow_links(self):
        private = self.h.root / "private"
        private.mkdir()
        self.config["fenced"] = [str(private)]
        self.h.write("compartments.json", self.config)
        folder = self.h.root / "export"
        folder.mkdir()
        (folder / "conversations.json").write_text(json.dumps([
            {"uuid": "fixture", "name": "Review queue", "created_at": "2026-09-01T00:00:00Z",
             "updated_at": "2026-09-01T00:00:00Z", "chat_messages": [
                 {"uuid": "message", "sender": "human", "text": "Keep the review queue",
                  "created_at": "2026-09-01T00:00:00Z"}]}]))
        users = private / "users.json"
        users.write_text("[]")
        (folder / users.name).symlink_to(users)
        proc = tripwire_crew(self.h, self.member, [private], "claudeai", "inspect", "--export", str(folder),
                             allow_root_metadata=True)
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertIn("files: 1", proc.stdout)

    def test_overlaps_fenced_sees_every_spelling_of_a_holding_folder(self):
        root = self.holding_folder()
        m = self.c.load_member(self.c.read_member(self.member))
        for look in ("/" + str(root), "//", "/System/Volumes/Data" + str(root.resolve()),
                     "/system/volumes/data" + str(root.resolve()), "/System/Volumes/Data", "/System/Volumes",
                     "/System"):
            with self.subTest(look=look):
                self.assertTrue(self.c.overlaps_fenced(m, Path(look)))
        public = root / "public"
        for look in (str(public), "/" + str(public), "/System/Volumes/Data" + str(public.resolve())):
            with self.subTest(look=look):
                self.assertFalse(self.c.overlaps_fenced(m, Path(look)))

    def test_alias_into_fenced_is_never_scanned(self):
        from unittest.mock import patch
        secret = self.h.root / "secret"
        secret.mkdir()
        self.config["fenced"] = [str(secret)]
        self.h.write("compartments.json", self.config)
        self.h.projects.mkdir()
        (self.h.projects / "alias").symlink_to(secret)
        m = self.c.load_member(self.c.read_member(self.member))
        original = Path.rglob
        def guarded(path, pattern):
            self.assertNotEqual(path, self.h.projects, "must not recursively scan projects root")
            self.assertNotEqual(path.resolve(), secret, "must not traverse a fenced alias")
            return original(path, pattern)
        with patch.object(Path, "rglob", guarded):
            self.c.claude_touched(m, self.h.projects)
        for command in (("mine", "--out", "alias.jsonl"), ("pending",), ("folders", "--json")):
            proc = self.h.crew(self.member, *command, "--projects", str(self.h.projects))
            self.assertEqual(proc.returncode, 0, proc.stderr)
            if command[0] == "folders":
                self.assertEqual(json.loads(proc.stdout)[0]["state"], "fenced")

    def test_pending_compartment_refusals_do_not_touch_seen(self):
        for configured, scope, code, error in (
                (True, "fenced", 1, "pending: refusing compartment fenced"),
                (False, "X", 1, "pending: --compartment requires compartments configuration"),
                *((True, scope, 2, "pending: unknown compartment; known: client, work, or p:<project>")
                  for scope in ("nope", "all", "hub-mixed", "p:", "p:-x", "p:x y"))):
            member = self.member if configured else self.h.member(ADA, "unscoped.json")
            for existing in (False, True):
                with self.subTest(configured=configured, scope=scope, existing=existing):
                    seen = self.h.root / "seen.json"
                    seen.unlink(missing_ok=True)
                    if existing:
                        seen.write_text('{}' if scope == "nope" else '[ "already-seen" ]\n')
                    before = seen.read_bytes() if existing else None
                    proc = self.h.crew(member, "pending", "--compartment", scope,
                                       "--projects", str(self.h.projects), "--seen", str(seen))
                    self.assertEqual(proc.returncode, code)
                    self.assertEqual(proc.stdout, "")
                    self.assertEqual(proc.stderr, "crew_decisions: " + error + "\n")
                    self.assertEqual(seen.read_bytes() if seen.exists() else None, before)

        proc = self.h.crew(self.member, "pending", "--compartment", "p:other",
                           "--projects", str(self.h.projects), "--seen", "seen.json")
        self.assertEqual(proc.returncode, 0, proc.stderr)

    def test_pending_seen_is_kept_per_compartment(self):
        for compartment in ("work", "client"):
            self.h.session(self.c.encode("~/projects/" + compartment), "a",
                           asking("2026-09-01T00:00:00Z", "t", "Which queue?", "sdk-cli"))
        for scope, expected, seen in (
                ("work", ["work"], '[["work", "a:t"]]'),
                ("client", ["client"], '[["client", "a:t"], ["work", "a:t"]]'),
                ("work", [], '[["client", "a:t"], ["work", "a:t"]]'),
                ("client", [], '[["client", "a:t"], ["work", "a:t"]]')):
            with self.subTest(scope=scope, expected=expected):
                proc = self.h.crew(self.member, "pending", "--compartment", scope,
                                   "--projects", str(self.h.projects), "--seen", "seen.json")
                self.assertEqual(proc.returncode, 0, proc.stderr)
                self.assertEqual([json.loads(line)["compartment"] for line in proc.stdout.splitlines()], expected)
                self.assertEqual(self.h.read("seen.json"), seen)

    def test_pending_legacy_seen_suppresses_every_compartment_and_is_kept(self):
        self.h.write("seen.json", ["a:t"])
        for compartment in ("work", "client"):
            self.h.session(self.c.encode("~/projects/" + compartment), "a",
                           asking("2026-09-01T00:00:00Z", "t", "Which queue?", "sdk-cli"))
        for scope in ("work", "client"):
            proc = self.h.crew(self.member, "pending", "--compartment", scope,
                               "--projects", str(self.h.projects), "--seen", "seen.json")
            self.assertEqual(proc.returncode, 0, proc.stderr)
            self.assertEqual(proc.stdout, "")
            self.assertEqual(self.h.read("seen.json"), '["a:t"]')
        self.h.session(self.c.encode("~/projects/work"), "b",
                       asking("2026-09-01T00:00:00Z", "t", "Which queue?", "sdk-cli"))
        proc = self.h.crew(self.member, "pending", "--projects", str(self.h.projects), "--seen", "seen.json")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertEqual([json.loads(line)["id"] for line in proc.stdout.splitlines()], ["b:t"])
        self.assertEqual(self.h.read("seen.json"), '["a:t", ["work", "b:t"]]')

    def test_pending_unreadable_seen_is_unchanged(self):
        for content in ('{}', '[1]', '[[]]', '[["work"]]', '[["work", 1]]', 'null', '{'):
            with self.subTest(content=content):
                seen = self.h.root / "seen.json"
                seen.write_text(content)
                before = seen.read_bytes()
                proc = self.h.crew(self.member, "pending", "--projects", str(self.h.projects), "--seen", "seen.json")
                self.assertEqual(proc.returncode, 1, proc.stderr)
                self.assertEqual(proc.stdout, "")
                self.assertEqual(proc.stderr, "crew_decisions: pending: the seen file is not readable\n")
                self.assertEqual(seen.read_bytes(), before)

    def test_pending_deeply_nested_seen_is_unreadable_and_unchanged(self):
        seen = self.h.root / "seen.json"
        seen.write_text("[" * 100000 + "]" * 100000)
        before = seen.read_bytes()
        proc = self.h.crew(self.member, "pending", "--projects", str(self.h.projects), "--seen", "seen.json")
        self.assertEqual(proc.returncode, 1, proc.stderr)
        self.assertEqual(proc.stdout, "")
        self.assertEqual(proc.stderr, "crew_decisions: pending: the seen file is not readable\n")
        self.assertEqual(seen.read_bytes(), before)

    def test_pending_drops_fenced_queue_items(self):
        queues = self.h.root / "queues"
        folder = queues / "app"
        folder.mkdir(parents=True)
        (folder / "queue.md").write_text("🎛️ CONTROL-Q APP-1 · t · lane ALL\n")
        m = self.save_config()
        args = self.c.parser_for(m, "test").parse_args([
            "pending", "--projects", str(self.h.projects), "--queues", str(queues),
            "--seen", str(self.h.root / "seen.json")])
        output = io.StringIO()
        with redirect_stdout(output), patch.object(self.c, "queue_compartment", return_value={"compartment": "fenced"}):
            self.assertEqual(self.c.cmd_pending(m, args), 0)
        self.assertEqual(output.getvalue(), "")
        self.assertFalse((self.h.root / "seen.json").exists())

    def test_pending_queue_labels_logical_folders_and_skips_fenced_links(self):
        home = self.h.root / "home"
        with patch.dict(os.environ, {"HOME": str(home)}):
            for hub, linked_folder, name, expected in (
                    (True, True, "client-stack", "client"),
                    (True, False, "my app", "p:my app"),
                    (True, False, "client-stack", "client"),
                    (False, True, "app", "client")):
                with self.subTest(hub=hub, linked_folder=linked_folder, name=name):
                    queues = home / (".hub/projects" if hub else "queues")
                    target = home / "projects/work/q"
                    target.mkdir(parents=True, exist_ok=True)
                    (target / "queue.md").write_text("🎛️ CONTROL-Q APP-1 · t · lane ALL\n")
                    queues.mkdir(parents=True, exist_ok=True)
                    folder = queues / name
                    if linked_folder:
                        folder.symlink_to(target)
                    else:
                        folder.mkdir()
                        if name == "client-stack":
                            (folder / "queue.md").symlink_to(target / "queue.md")
                        else:
                            (folder / "queue.md").write_text("🎛️ CONTROL-Q APP-1 · t · lane ALL\n")
                    self.config["compartments"]["client"]["folders"].append(str(home / "queues/app"))
                    m = self.save_config()
                    args = self.c.parser_for(m, "test").parse_args([
                        "pending", "--projects", str(self.h.projects), "--queues", str(queues),
                        "--seen", str(self.h.root / "seen.json")])
                    output = io.StringIO()
                    with redirect_stdout(output):
                        self.assertEqual(self.c.cmd_pending(m, args), 0)
                    rows = [json.loads(line) for line in output.getvalue().splitlines()]
                    (self.h.root / "seen.json").unlink()
                    if linked_folder:
                        folder.unlink()
                    else:
                        shutil.rmtree(folder)
                    self.assertEqual([(r["project"], r["compartment"]) for r in rows], [(name, expected)])
            fence = home / "garden-club"
            blocked = fence / "x/queue.md"
            blocked.parent.mkdir(parents=True)
            blocked.write_text("🎛️ CONTROL-Q APP-2 · t · lane ALL\n")
            blocked.chmod(0)
            self.addCleanup(blocked.chmod, 0o600)
            queues = home / ".hub/projects"
            (queues / "blocked").symlink_to(blocked.parent)
            m = self.save_config()
            args = self.c.parser_for(m, "test").parse_args([
                "pending", "--projects", str(self.h.projects), "--queues", str(queues),
                "--seen", str(self.h.root / "seen.json")])
            output = io.StringIO()
            fence_paths = (Path(os.path.abspath(fence)), Path(os.path.realpath(fence)))
            with redirect_stdout(output), patch.object(self.c.os, "lstat", wraps=os.lstat) as lstats, \
                    patch.object(self.c.os, "stat", wraps=os.stat) as stats, \
                    patch.object(Path, "read_bytes", side_effect=AssertionError("read fenced queue")):
                self.assertEqual(self.c.cmd_pending(m, args), 0)
            for probes in (lstats, stats):
                self.assertTrue(all(not self.c.under(Path(os.path.abspath(call.args[0])), root)
                                    for call in probes.call_args_list for root in fence_paths))
            self.assertEqual(output.getvalue(), "")
            self.assertFalse((self.h.root / "seen.json").exists())

    def test_pending_linked_queue_under_non_hub_root_is_labelled_logically(self):
        home = self.h.root / "home"
        with patch.dict(os.environ, {"HOME": str(home)}):
            queues = home / "projects/work/queues"
            queues.mkdir(parents=True)
            target = home / "projects/client/q"
            target.mkdir(parents=True)
            (target / "queue.md").write_text("🎛️ CONTROL-Q APP-1 · t · lane ALL\n")
            (queues / "app").symlink_to(target)
            m = self.save_config()
            for scope in ("client", "work"):
                with self.subTest(scope=scope):
                    args = self.c.parser_for(m, "test").parse_args([
                        "pending", "--compartment", scope, "--projects", str(self.h.projects),
                        "--queues", str(queues), "--seen", str(self.h.root / "seen.json")])
                    output = io.StringIO()
                    with redirect_stdout(output):
                        self.assertEqual(self.c.cmd_pending(m, args), 0)
                    rows = [json.loads(line) for line in output.getvalue().splitlines()]
                    self.assertEqual([(r["project"], r["compartment"]) for r in rows],
                                     [("app", "work")] if scope == "work" else [])
                    self.assertEqual((self.h.root / "seen.json").exists(), scope == "work")

    def test_path_compartment_without_following_last_checks_each_fence_form(self):
        home = self.h.root / "home"
        with patch.dict(os.environ, {"HOME": str(home)}):
            (home / "real").mkdir(parents=True)
            (home / "alias").symlink_to(home / "real")
            (home / "loop").symlink_to(home / "loop")
            self.config["fenced"].append(str(home / "alias/secret"))
            self.config["follow"] = ["~"]
            m = self.save_config()
            for path in (home / "garden-club/x", home / "garden-club", home / "real/secret", home / "loop/x"):
                with self.subTest(path=path):
                    self.assertEqual(self.c.path_compartment(m.compartments, path, os.getcwd(),
                                                            follow_last=False), "fenced")

    def test_path_compartment_keeps_lexical_fence_after_parent_link_changes(self):
        home = self.h.root / "home"
        with patch.dict(os.environ, {"HOME": str(home)}):
            for name in ("real", "other"):
                (home / name).mkdir(parents=True)
            alias = home / "alias"
            alias.symlink_to(home / "real")
            self.config["fenced"].append(str(alias / "secret"))
            self.config["follow"] = ["~"]
            m = self.save_config()
            self.c.fenced_forms(m.compartments, os.getcwd())
            alias.unlink()
            alias.symlink_to(home / "other")
            self.assertEqual(self.c.path_compartment(m.compartments, alias / "secret", os.getcwd(),
                                                    follow_last=False), "fenced")

    def test_queue_compartment_refuses_fenced_root(self):
        home = self.h.root / "home"
        with patch.dict(os.environ, {"HOME": str(home)}):
            m = self.save_config()
            self.assertEqual(self.c.queue_compartment(m, home / "garden-club/queues/app/queue.md"),
                             {"compartment": "fenced"})

    def test_queue_compartment_folds_hub_paths(self):
        home = self.h.root / "home"
        with patch.dict(os.environ, {"HOME": str(home)}):
            folder = home / ".hub/projects/my app"
            folder.mkdir(parents=True)
            (folder / "queue.md").write_text("🎛️ CONTROL-Q APP-1 · t · lane ALL\n")
            self.config["hub"]["paths"] = [str(home / ".HUB/PROJECTS")]
            m = self.save_config()
            self.assertEqual(self.c.queue_compartment(m, folder / "queue.md"), {"compartment": "p:my app"})

    def test_queue_compartment_does_not_route_a_blocked_hub(self):
        home = self.h.root / "home"
        with patch.dict(os.environ, {"HOME": str(home)}):
            queues = home / ".hub/projects"
            self.config["hub"]["paths"] = [str(queues)]
            m = self.save_config()
            with patch.object(self.c, "safe_resolve", side_effect=[
                    (queues, False), (queues / "app", False), (queues, True)]), \
                    patch.object(self.c, "path_compartment", return_value="fenced"):
                self.assertEqual(self.c.queue_compartment(m, queues / "app/queue.md"), {"compartment": "fenced"})

    def test_pending_queue_under_declared_link_keeps_its_compartment(self):
        home = self.h.root / "home"
        with patch.dict(os.environ, {"HOME": str(home)}):
            client = home / "projects/client"
            client.parent.mkdir(parents=True)
            for destination in ("projects/work/sub", "data/client"):
                with self.subTest(destination=destination):
                    target = home / destination
                    folder = target / "queues/app"
                    folder.mkdir(parents=True)
                    (folder / "queue.md").write_text("🎛️ CONTROL-Q APP-1 · t · lane ALL\n")
                    client.symlink_to(target)
                    m = self.save_config()
                    for scope in ("work", "client"):
                        with self.subTest(scope=scope):
                            args = self.c.parser_for(m, "test").parse_args([
                                "pending", "--compartment", scope,
                                "--projects", str(self.h.projects), "--queues", str(client / "queues"),
                                "--seen", str(self.h.root / "seen.json")])
                            output = io.StringIO()
                            with redirect_stdout(output):
                                self.assertEqual(self.c.cmd_pending(m, args), 0)
                            rows = [json.loads(line) for line in output.getvalue().splitlines()]
                            self.assertEqual([(r["project"], r["compartment"]) for r in rows],
                                             [("app", "client")] if scope == "client" else [])
                    (self.h.root / "seen.json").unlink(missing_ok=True)
                    client.unlink()

    def test_queue_compartment_refuses_swapped_link_into_fence(self):
        home = self.h.root / "home"
        with patch.dict(os.environ, {"HOME": str(home)}):
            fence = home / "garden-club"
            target = fence / "x"
            target.mkdir(parents=True)
            for hub in (True, False):
                with self.subTest(hub=hub):
                    queues = home / (".hub/projects" if hub else "queues")
                    queues.mkdir(parents=True)
                    (queues / "swapped").symlink_to(target)
                    m = self.save_config()
                    fence_paths = (Path(os.path.abspath(fence)), Path(os.path.realpath(fence)))
                    with patch.object(self.c.os, "lstat", wraps=os.lstat) as lstats, \
                            patch.object(self.c.os, "stat", wraps=os.stat) as stats:
                        result = self.c.queue_compartment(m, queues / "swapped/queue.md")
                    self.assertEqual(result, {"compartment": "fenced"})
                    for probes in (lstats, stats):
                        self.assertTrue(all(not self.c.under(Path(os.path.abspath(call.args[0])), root)
                                            for call in probes.call_args_list for root in fence_paths))

    def test_live_record_keeps_the_lines_compartment(self):
        m = self.save_config()
        spelling = self.c.fold(self.c.encode("~/projects/work"))
        line = {"timestamp": "2026-09-01T00:00:00.000Z", "question": "Which queue?", "fence_folder": spelling,
                m.pick_field: "Keep", m.answer_field: "Keep"}
        expected = {"id": self.c.record_id("question", "live", line["timestamp"], line["question"]),
                    "kind": "question", "timestamp": line["timestamp"], "project": "live", "fence_folder": spelling,
                    "header": "",
                    "question": "Which queue?", "multiSelect": False,
                    "options": [{"label": "Keep (Recommended)", "description": ""}],
                    "recommended": "Keep (Recommended)", "picks": ["Keep (Recommended)"],
                    "own_words": "", "notes": "", "outcome": "took_rec", "split": "train",
                    m.pick_field: "Keep (Recommended)"}
        self.assertEqual(self.c.live_record(m, line), expected)
        for compartment in (None, "", 1):
            self.assertEqual(self.c.live_record(m, {**line, "compartment": compartment}), expected)
        record = self.c.live_record(m, {**line, "compartment": "work"})
        self.assertEqual(record["compartment"], "work")
        self.assertEqual(self.c.record_compartment(m.compartments, record), "work")

    def test_pending_compartment_leaves_other_events_unseen(self):
        for folder, session in (("work", "a"), ("client", "b")):
            self.h.session(self.c.encode("~/projects/" + folder), session,
                           asking("2026-09-01T00:00:00Z", "t", "Which queue?", "sdk-cli"))
        queues = self.h.root / "queues"
        folder = queues / "archive-stack"
        folder.mkdir(parents=True)
        (folder / "queue.md").write_text("🎛️ CONTROL-Q APP-1 · t · lane ALL\n")
        self.config["compartments"]["archive"] = {"folders": []}
        self.config["hub"]["paths"].append(str(queues))
        self.config["hub"]["routes"]["archive-stack"] = "archive"
        self.h.write("compartments.json", self.config)
        flags = ("pending", "--projects", str(self.h.projects), "--queues", str(queues),
                 "--seen", "seen.json")
        for scope, ids, seen in (
                (("--compartment", "work"), ["a:t"], [["work", "a:t"]]),
                (("--compartment", "work"), [], [["work", "a:t"]]),
                (("--compartment", "archive"), ["archive-stack:APP-1:1"],
                 [["archive", "archive-stack:APP-1:1"], ["work", "a:t"]]),
                ((), ["b:t"], [["archive", "archive-stack:APP-1:1"], ["client", "b:t"], ["work", "a:t"]])):
            with self.subTest(scope=scope, ids=ids):
                proc = self.h.crew(self.member, *flags, *scope)
                self.assertEqual(proc.returncode, 0, proc.stderr)
                rows = [json.loads(line) for line in proc.stdout.splitlines()]
                self.assertEqual([r["id"] for r in rows], ids)
                self.assertEqual(json.loads(self.h.read("seen.json")), seen)
                if ids == ["archive-stack:APP-1:1"]:
                    self.assertEqual(rows[0]["compartment"], "archive")

    def test_pending_queue_uses_project_folder_for_questions_and_answers(self):
        queues = self.h.root / "queues"
        folder = queues / "app"
        folder.mkdir(parents=True)
        target = self.h.root / "other" / "queue.md"
        target.parent.mkdir()
        target.write_text("🎛️ CONTROL-Q APP-1 · t · lane ALL\n"
                          "🎛️ CONTROL-Q APP-2 · t · session s (Autonomous on)\n"
                          "🎛️ CONTROL-A APP-2 · t · Ari · answered by Robin\n")
        (folder / "queue.md").symlink_to(target)
        self.config["compartments"]["client"]["folders"].append(str(folder))
        self.config["compartments"]["work"]["folders"].append(str(target.parent))
        self.h.write("compartments.json", self.config)
        member = self.h.member({**ADA, "compartments": "compartments.json", "queue_answerer": "Ari"})
        for scope in ((), ("--compartment", "client")):
            with self.subTest(scope=scope):
                proc = self.h.crew(member, "pending", "--projects", str(self.h.projects),
                                   "--queues", str(queues), "--seen", "seen.json", *scope)
                self.assertEqual(proc.returncode, 0, proc.stderr)
                rows = [json.loads(line) for line in proc.stdout.splitlines()]
                self.assertEqual([(r["kind"], r["compartment"]) for r in rows],
                                 [("control-q", "client"), ("control-a", "client")])
                self.assertEqual(json.loads(self.h.read("seen.json")),
                                 [["client", "app:APP-1:1"], ["client", "app:APP-2:A:3"]])
                (self.h.root / "seen.json").unlink()

    def test_pending_job_answer_uses_queue_compartment_and_is_seen_once(self):
        queues = self.h.root / "queues"
        folder = queues / "app"
        folder.mkdir(parents=True)
        target = self.h.root / "other/queue.md"
        target.parent.mkdir()
        target.write_text("🎛️ CONTROL-Q JOB · t · job run helper/2026-09-01-r1 (Autonomous on)\n"
                          "🎛️ CONTROL-A JOB · t · Ari · answered by Robin\nKeep the queue.\n")
        (folder / "queue.md").symlink_to(target)
        self.config["compartments"]["client"]["folders"].append(str(folder))
        self.config["compartments"]["work"]["folders"].append(str(target.parent))
        self.save_config()
        member = self.h.member({**ADA, "compartments": "compartments.json", "queue_answerer": "Ari"})
        flags = ("pending", "--projects", str(self.h.projects), "--queues", str(queues),
                 "--seen", "seen.json", "--compartment")
        other = self.h.crew(member, *flags, "work")
        self.assertEqual(other.returncode, 0, other.stderr)
        self.assertEqual(other.stdout, "")
        self.assertFalse((self.h.root / "seen.json").exists())
        proc = self.h.crew(member, *flags, "client")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        rows = [json.loads(line) for line in proc.stdout.splitlines()]
        self.assertEqual(len(rows), 1)
        self.assertEqual(rows[0]["kind"], "control-a")
        self.assertEqual(rows[0]["compartment"], "client")
        self.assertIsNone(rows[0]["session"])
        self.assertEqual(rows[0]["run"], "helper/2026-09-01-r1")
        self.assertEqual(rows[0]["body"], "Keep the queue.")
        self.assertEqual(json.loads(self.h.read("seen.json")), [["client", "app:JOB:A:2"]])
        for compartment in ("client", "work"):
            proc = self.h.crew(member, *flags, compartment)
            self.assertEqual(proc.returncode, 0, proc.stderr)
            self.assertEqual(proc.stdout, "")

    def test_pending_compartments_and_fenced_queues(self):
        self.h.session(ENCODED_HOME + "-projects-work", "s", {
            "type": "assistant", "timestamp": "2026-09-01T00:00:00Z", "entrypoint": "sdk-cli",
            "message": {"content": [{"type": "tool_use", "id": "t", "name": "AskUserQuestion",
                        "input": {"questions": [{"question": "Which queue?", "options": [{"label": "Keep"}]}]}}]}})
        queues = self.h.root / "queues"
        for project in ("client-stack", "other", "blocked"):
            folder = queues / project
            folder.mkdir(parents=True)
            (folder / "queue.md").write_text("🎛️ CONTROL-Q APP-1 · t · lane ALL\n")
        self.config["hub"]["paths"].append(str(queues))
        self.config["fenced"].append(str(queues / "blocked"))
        self.h.write("compartments.json", self.config)
        blocked = queues / "blocked" / "queue.md"
        blocked.write_text("🎛️ CONTROL-Q APP-2 · t · session s (Autonomous on)\n"
                           "🎛️ CONTROL-A APP-2 · t · Ari · answered by Robin\n")
        blocked.chmod(0)
        self.addCleanup(blocked.chmod, 0o600)
        member = self.h.member({**ADA, "compartments": "compartments.json", "queue_answerer": "Ari"})
        for scope, expected in (((), {"work": "work", "client-stack": "client", "other": "p:other"}),
                                (("--compartment", "client"), {"client-stack": "client"})):
            with self.subTest(scope=scope):
                (self.h.root / "seen.json").unlink(missing_ok=True)
                proc = self.h.crew(member, "pending", "--projects", str(self.h.projects),
                                   "--queues", str(queues), "--seen", "seen.json", *scope)
                self.assertEqual(proc.returncode, 0, proc.stderr)
                rows = [json.loads(line) for line in proc.stdout.splitlines()]
                self.assertEqual({r["project"]: r["compartment"] for r in rows}, expected)
                self.assertEqual(json.loads(self.h.read("seen.json")),
                                 sorted([[r["compartment"], r["id"]] for r in rows],
                                        key=lambda entry: json.dumps(entry, ensure_ascii=False)))

    def test_stdin_fence_and_cwd_precedence(self):
        from argparse import Namespace
        from unittest.mock import patch
        with patch.dict(os.environ, {"CLAUDE_PROJECT_DIR": "/env"}):
            self.assertEqual(self.c.cwd_of(Namespace(cwd="/flag")), "/flag")
            self.assertEqual(self.c.cwd_of(Namespace(cwd=None)), "/env")
        with patch.dict(os.environ, {"CLAUDE_PROJECT_DIR": ""}):
            self.assertEqual(self.c.cwd_of(Namespace()), os.getcwd())
        for cwd, work, code in ((str(TEST_HOME / "garden-club"), "notes", 4),
                                (str(TEST_HOME / "projects/work"), str(TEST_HOME / "garden-club/x"), 4),
                                (str(TEST_HOME / "projects/work"), "notes", 0)):
            data = {"work": work, "kind": "decided", "category": "scope", "tier": "high",
                    "question": "Which queue?", "pick": "Keep"}
            proc = subprocess.run([sys.executable, str(CREW), "--member", self.member, "record", "--stdin",
                                   "--cwd", cwd, "--log", "stdin.jsonl"], input=json.dumps(data), text=True,
                                  capture_output=True, cwd=self.h.root, env={**os.environ, "HOME": str(TEST_HOME)})
            self.assertEqual(proc.returncode, code, proc.stderr)
            if code == 4:
                self.assertFalse((self.h.root / "stdin.jsonl").exists())
        self.assertEqual(json.loads(self.h.read("stdin.jsonl"))["compartment"], "work")

    def test_fenced_transcript_file_alias(self):
        secret = self.h.root / "secret"
        secret.mkdir()
        target = secret / "session.jsonl"
        target.write_text(json.dumps(said("2026-09-01T00:00:00Z", "keep the queue")) + "\n")
        self.config["fenced"] = [str(secret)]
        self.h.write("compartments.json", self.config)
        folder = self.h.projects / (ENCODED_HOME + "-projects-work")
        folder.mkdir(parents=True)
        (folder / "alias.jsonl").symlink_to(target)
        proc = self.h.crew(self.member, "mine", "--projects", str(self.h.projects), "--out", "out.jsonl")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertEqual(self.h.read("out.jsonl"), "")

    def test_scans_never_probe_fenced_entries(self):
        from contextlib import redirect_stdout
        from io import StringIO
        from unittest.mock import patch
        fenced = self.h.projects / self.c.encode("~/garden-club")
        fenced.mkdir(parents=True)
        m = self.c.load_member(self.c.read_member(self.member))
        for method in ("stat", "glob", "rglob", "iterdir", "read_text", "read_bytes"):
            original = getattr(Path, method)
            def guarded(path, *args, _original=original, **kwargs):
                self.assertFalse(self.c.under(path, fenced), "probed fenced entry: " + str(path))
                return _original(path, *args, **kwargs)
            with patch.object(Path, method, guarded), redirect_stdout(StringIO()):
                for command in (("mine", "--out", str(self.h.root / "out.jsonl")), ("pending",),
                                ("folders",), ("folders", "--json")):
                    args = self.c.parser_for(m, "test").parse_args([*command, "--projects", str(self.h.projects)])
                    self.assertEqual(self.c.COMMANDS[args.cmd](m, args), 0)
                self.c.claude_touched(m, self.h.projects)

    def test_key_producers_matches_plain_codepoint_loop(self):
        expected = {}
        for cp in range(0x110000):
            if 0xd800 <= cp <= 0xdfff:
                continue
            char = chr(cp)
            if char.isascii() and char.isalnum():
                continue
            nfd = unicodedata.normalize("NFD", char)
            if nfd == char and char.casefold() == char:
                continue
            key = unicodedata.normalize("NFD", nfd.casefold())
            units = 2 if cp > 0xffff else 1
            if key == char or (len(key) == 1 and not key.isascii()
                               and units == (2 if ord(key) > 0xffff else 1)):
                continue
            clusters = self.c.key_clusters(key)
            covers_ascii = any(ch.isascii() and ch.isalnum() for ch in key)
            expected.setdefault(clusters[0][0], set()).add((clusters, units, covers_ascii))
        self.c.key_producers.cache_clear()
        self.assertEqual(self.c.key_producers(),
                         {starter: tuple(sorted(entries)) for starter, entries in expected.items()})

    def test_key_producers_normalizes_fewer_than_100000_times(self):
        self.c.key_producers.cache_clear()
        original = unicodedata.normalize
        calls = 0
        def counted(*args):
            nonlocal calls
            calls += 1
            return original(*args)
        with patch.object(unicodedata, "normalize", counted):
            self.c.key_producers()
        self.assertLess(calls, 100_000)

    def test_fixed_text_is_nonempty_for_a_plain_fence(self):
        self.assertTrue(hasattr(self.c, "fixed_text"), "fixed_text is missing")
        self.assertTrue(self.c.fixed_text("garden-club", self.c.FOLDS_TO_ASCII))

    def test_fixed_key_text_is_nonempty_for_a_plain_fence(self):
        self.assertTrue(hasattr(self.c, "fixed_key_text"), "fixed_key_text is missing")
        self.assertTrue(self.c.fixed_key_text(self.c.fence_key("garden-club")))

    def test_matcher_shortcuts_preserve_20000_seeded_pairs(self):
        import random
        rng = random.Random(87)
        alphabet = ("a", "s", "k", "f", "i", "l", "t", "-", ".", "/",
                    "ß", "ſ", "ﬁ", "K", "İ", "é", "e\u0301", "ş", "ﬀ", "t\u0301")
        pairs = []
        for i in range(20_000):
            fence = "".join(rng.choice(alphabet) for _ in range(rng.randint(2, 12)))
            if i % 3 == 0:
                name = "".join(rng.choice("zvx-") for _ in range(rng.randint(2, 20)))
            else:
                name = claude_code_spelling(fence, form=rng.choice(("NFC", "NFD", None)))
                if i % 5 == 0 and name:
                    at = rng.randrange(len(name))
                    name = name[:at] + rng.choice("zvx-") + name[at + 1:]
                if i % 7 == 0 and len(name) > 1:
                    name = name[:rng.randrange(1, len(name))]
                name = rng.choice(("", "pre-", "x-")) + name + rng.choice(("", "-tail", "-x"))
            pairs.append((self.c.fold(self.c.fence_encode(fence)), self.c.fence_key(fence),
                          self.c.fold(name), self.c.fold_runs((fence,)),
                          bool(i % 2), bool((i // 2) % 2)))

        def results():
            self.c.key_in.cache_clear()
            self.c.dashed_in.cache_clear()
            return [(self.c.dashed_in(spelling, name, runs),
                     self.c.key_in(key, name, anchored=anchored, prefix=prefix))
                    for spelling, key, name, runs, anchored, prefix in pairs]

        # Overlapping folds and a mark between letters must not create a fixed run.
        for fence, name in (("fff", "fﬀ"), ("at\u0301b", "at-b")):
            pairs.append((self.c.fold(self.c.fence_encode(fence)), self.c.fence_key(fence),
                          self.c.fold(claude_code_spelling(name, form=None)),
                          self.c.fold_runs((fence,)), False, False))

        actual = results()
        # create=True lets today's matchers supply the baseline before the helpers exist.
        with patch.object(self.c, "fixed_text", return_value=(), create=True), \
                patch.object(self.c, "fixed_key_text", return_value=(), create=True):
            expected = results()
        self.c.key_in.cache_clear()
        self.c.dashed_in.cache_clear()
        for i, (got, want) in enumerate(zip(actual, expected)):
            self.assertEqual(got, want, (i, pairs[i]))
        for matcher in (0, 1):
            matches = sum(row[matcher] for row in expected)
            self.assertGreaterEqual(matches, 1_000)
            self.assertGreaterEqual(len(expected) - matches, 1_000)

    def test_unrelated_folder_takes_zero_matcher_steps(self):
        # A random home can hold a fence's fixed letters (ra of strasse),
        # in which case the matcher rightly runs.
        with patch.dict(os.environ, {"HOME": "/Users/sam"}):
            name = self.c.fold(claude_code_spelling("~/projects/plot"))
            for fence in ("~/garden-club", "~/ſecret", "~/straße", "~/café"):
                with self.subTest(fence=fence):
                    self.config["fenced"] = [fence]
                    c = self.save_config().compartments
                    answer, steps = matcher_steps(
                        self.c, lambda: self.c.folder_fenced(c, name), "key_in", "dashed_in")
                    self.assertFalse(answer)
                    self.assertEqual(steps, 0)

    def test_folder_fences_keep_plain_and_unicode_matches(self):
        for fence, typed in (("garden-club", "garden-club"), ("ſecret", "ſecret"),
                             ("straße", "strasse"), ("café", "café"), ("café", "cafe\u0301")):
            with self.subTest(fence=fence, typed=typed):
                self.config["fenced"] = ["~/" + fence]
                c = self.save_config().compartments
                self.assertTrue(self.c.folder_fenced(c, self.c.fold(
                    claude_code_spelling("~/" + typed, form=None))))

    def test_ascii_fence_encodings_equal_the_long_way(self):
        for path in ("/tmp/garden-club", "/tmp/Az09_ .:/plot", "relative/FiLe-87", "/"):
            with self.subTest(path=path):
                folded = "".join(ch if ch.isascii() else ch.casefold()
                                 for ch in unicodedata.normalize("NFC", path))
                expected = self.c.fence_encode(path), re.sub(r"[^A-Za-z0-9]", "-", folded)
                self.c.expanded_fence_encodings.cache_clear()
                self.assertEqual(self.c.expanded_fence_encodings(path), expected)

    def pending_output(self, m, projects=None):
        """Run pending in process over this fixture and return its exact output."""
        args = self.c.parser_for(m, "test").parse_args([
            "pending", "--projects", str(projects or self.h.projects),
            "--seen", str(self.h.root / "seen.json")])
        output = io.StringIO()
        with redirect_stdout(output):
            self.assertEqual(self.c.cmd_pending(m, args), 0)
        return output.getvalue()

    def guard_fence(self, stack, roots, forbidden_stat=()):
        """Reject metadata, listing and open calls within a fixture fence before delegating."""
        for owner, method in ((os, "lstat"), (os, "stat"), (os, "scandir"), (os, "listdir"),
                              (builtins, "open"), (io, "open")):
            original = getattr(owner, method)
            def guarded(path, *args, _original=original, _method=method, **kwargs):
                if not isinstance(path, int):
                    self.assertFalse(any(self.c.under(Path(path), root) for root in roots),
                                     "looked inside a fence with " + _method)
                    if _method == "stat":
                        self.assertNotIn(Path(path), forbidden_stat, "followed a link into a fence")
                return _original(path, *args, **kwargs)
            stack.enter_context(patch.object(owner, method, guarded))

    def test_pending_resolves_one_parent_for_three_plain_folders(self):
        folders = []
        for name in ("work", "client", "work-site"):
            folder = self.c.encode("~/projects/" + name)
            self.h.session(folder, name, asking("2026-12-25T00:00:00Z", "t", "Which queue?", "sdk-cli"))
            folders.append(self.h.projects / folder)
        m = self.save_config()
        with patch.object(self.c, "safe_resolve", wraps=self.c.safe_resolve) as resolved:
            output = self.pending_output(m)
        self.assertEqual({json.loads(line)["id"] for line in output.splitlines()},
                         {name + ":t" for name in ("work", "client", "work-site")})
        paths = [call.args[1] for call in resolved.call_args_list]
        self.assertEqual(paths.count(self.h.projects), 1)
        self.assertTrue(all(folder not in paths for folder in folders), "resolved a passing plain folder")

    def test_pending_follows_plain_folder_link_but_never_a_fenced_target(self):
        self.h.projects.mkdir()
        plain = self.h.root / "plain-target"
        secret = self.h.root / "secret-target"
        for root in (plain, secret):
            root.mkdir()
            (root / "recent.jsonl").write_text(json.dumps(
                asking("2026-12-25T00:00:00Z", "t", "Which queue?", "sdk-cli")) + "\n")
        link = self.h.projects / self.c.encode("~/projects/work")
        self.config["fenced"] = [str(secret)]
        for target, expected in ((plain, ["recent:t"]), (secret, [])):
            with self.subTest(fenced=target == secret):
                link.symlink_to(target, target_is_directory=True)
                os.utime(link, (1, 1), follow_symlinks=False)
                m = self.save_config()
                with ExitStack() as stack:
                    self.guard_fence(stack, (secret, secret.resolve()),
                                          (link, self.h.projects.resolve() / link.name) if not expected else ())
                    output = self.pending_output(m)
                self.assertEqual([json.loads(line)["id"] for line in output.splitlines()], expected)
                link.unlink()
                (self.h.root / "seen.json").unlink(missing_ok=True)

    def test_pending_linked_parent_checks_real_folder_fence_before_looking(self):
        real_parent = self.h.root.resolve() / "transcript-store"
        hidden = real_parent / "zzvault"
        hidden.mkdir(parents=True)
        (hidden / "recent.jsonl").write_text(json.dumps(
            asking("2026-12-25T00:00:00Z", "t", "Which queue?", "sdk-cli")) + "\n")
        self.h.projects.symlink_to(real_parent, target_is_directory=True)
        self.config["fenced"] = [str(hidden)]
        m = self.save_config()
        listed = self.h.projects / hidden.name
        self.assertFalse(self.c.folder_fenced(m.compartments, listed.name))
        with ExitStack() as stack:
            self.guard_fence(stack, (hidden, listed))
            output = self.pending_output(m)
        self.assertEqual(output, "")
        self.assertFalse((self.h.root / "seen.json").exists())

    def test_pending_retargeted_parent_never_lists_the_fence(self):
        real_parent = self.h.root.resolve() / "transcript-store"
        secret = self.h.root.resolve() / "secret-store"
        folder = self.c.encode("~/projects/work")
        for root in (real_parent, secret):
            (root / folder).mkdir(parents=True)
            (root / folder / "recent.jsonl").write_text(json.dumps(
                asking("2026-12-25T00:00:00Z", "t", "Which queue?", "sdk-cli")) + "\n")
        self.h.projects.symlink_to(real_parent, target_is_directory=True)
        self.config["fenced"] = [str(secret)]
        m = self.save_config()
        original = self.c.transcript_place
        placed = []
        def retarget(*args, **kwargs):
            answer = original(*args, **kwargs)
            placed.append(answer)
            self.h.projects.unlink()
            self.h.projects.symlink_to(secret, target_is_directory=True)
            return answer
        with ExitStack() as stack:
            stack.enter_context(patch.object(self.c, "transcript_place", retarget))
            self.guard_fence(stack, (secret, self.h.projects / folder))
            output = self.pending_output(m)
        self.assertEqual(len(placed), 1)
        self.assertEqual(output, "")
        self.assertFalse((self.h.root / "seen.json").exists())

    def test_transcript_place_with_parent_keeps_a_vanished_folder(self):
        self.h.projects.mkdir()
        folder = self.h.projects / self.c.encode("~/projects/work")
        folder.mkdir()
        m = self.save_config()
        real_parent = self.h.projects.resolve()
        folder.rmdir()
        self.assertEqual(self.c.transcript_place(m, folder, real_parent, os.getcwd()),
                         ("work", real_parent / folder.name))

    def test_pending_real_projects_path_keeps_a_fence_through_a_followed_link(self):
        home = self.h.root / "home"
        real_parent = home.resolve() / "transcript-store"
        folder = self.c.encode("~/projects/work")
        hidden = real_parent / folder
        hidden.mkdir(parents=True)
        (hidden / "recent.jsonl").write_text(json.dumps(
            asking("2026-12-25T00:00:00Z", "t", "Which queue?", "sdk-cli")) + "\n")
        (home / "p2").symlink_to(real_parent, target_is_directory=True)
        with patch.dict(os.environ, {"HOME": str(home)}):
            self.config["follow"] = ["~/p2"]
            self.config["fenced"] = ["~/p2/" + folder]
            m = self.save_config()
            with ExitStack() as stack:
                self.guard_fence(stack, (hidden, home / "p2" / folder))
                output = self.pending_output(m, real_parent)
        self.assertEqual(output, "")
        self.assertFalse((self.h.root / "seen.json").exists())

    def test_pending_attended_session_parses_only_the_start(self):
        records = [{"type": "system", "entrypoint": "cli"},
                   asking("2026-12-25T00:00:00Z", "t", "Which queue?", "sdk-cli")]
        records += [said("2026-12-25T00:00:00Z", "The queue is ready. " * 100) for _ in range(1000)]
        folder = self.c.encode("~/projects/work")
        self.h.session(folder, "attended", *records)
        path = self.h.projects / folder / "attended.jsonl"
        size = path.stat().st_size
        m = self.save_config()
        original = json.loads
        parsed = []
        def counted(line, *args, **kwargs):
            value = original(line, *args, **kwargs)
            parsed.append(value)
            return value
        from contextlib import contextmanager
        original_open = Path.open
        positions = []
        @contextmanager
        def tracked_open(target, *args, **kwargs):
            with original_open(target, *args, **kwargs) as stream:
                try:
                    yield stream
                finally:
                    if target == path:
                        positions.append(stream.buffer.tell())
        with patch.object(self.c.json, "loads", counted), patch.object(Path, "open", tracked_open):
            output = self.pending_output(m)
        self.assertEqual(output, "")
        self.assertNotIn(records[1], parsed, "parsed after an attended entrypoint")
        self.assertEqual(len(positions), 1)
        self.assertLess(positions[0], size // 2, "read the rest of an attended session")

    def test_pending_headless_without_asks_parses_fewer_than_ten_lines(self):
        records = [{"type": "system", "entrypoint": "sdk-cli"}]
        records += [said("2026-12-25T00:00:00Z", "The queue is ready.") for _ in range(199)]
        records[100] = said("2026-12-25T00:00:00Z", "AskUserQuestion is a tool name.")
        self.h.session(self.c.encode("~/projects/work"), "quiet", *records)
        m = self.save_config()
        with patch.object(self.c.json, "loads", wraps=json.loads) as parsed:
            output = self.pending_output(m)
        self.assertEqual(output, "")
        self.assertLess(parsed.call_count, 10)

    def test_pending_tool_name_in_text_is_not_an_ask(self):
        self.h.session(self.c.encode("~/projects/work"), "mention",
                       {"type": "system", "entrypoint": "sdk-cli"},
                       said("2026-12-25T00:00:00Z", "AskUserQuestion and mcp__ccd_turn__wrap_up are tool names."))
        self.assertEqual(self.pending_output(self.save_config()), "")

    def test_pending_prints_only_the_open_ask_and_keeps_seen_bytes(self):
        self.h.session(self.c.encode("~/projects/work"), "mixed",
                       asking("2026-12-25T00:00:00Z", "answered", "Which queue?", "sdk-cli"),
                       {"type": "user", "message": {"content": [
                           {"type": "tool_result", "tool_use_id": "answered", "content": "a"}]}},
                       asking("2026-12-25T00:01:00Z", "open", "Which order?", "sdk-cli"))
        m = self.save_config()
        output = self.pending_output(m)
        self.assertEqual(output, json.dumps({
            "kind": "ask", "tool_id": "open", "when": "2026-12-25T00:01:00Z",
            "question": "Which order?", "options": ["a", "b"], "session": "mixed",
            "project": "work", "id": "mixed:open", "compartment": "work"}, ensure_ascii=False) + "\n")
        self.assertEqual((self.h.root / "seen.json").read_bytes(), b'[["work", "mixed:open"]]')
        self.assertEqual(self.pending_output(m), "")

    def test_pending_wrap_up_asks_keep_later_reply_semantics(self):
        for answered in (False, True):
            with self.subTest(answered=answered):
                wrap = {"type": "assistant", "timestamp": "2026-12-25T00:00:00Z", "entrypoint": "sdk-cli",
                        "message": {"content": [{"type": "tool_use", "name": "mcp__ccd_turn__wrap_up",
                            "id": "wrap", "input": {"ask": "Which queue?", "actions": [{"label": "Keep it"}]}}]}}
                records = [wrap] + ([said("2026-12-25T00:01:00Z", "Keep the queue.")] if answered else [])
                self.h.session(self.c.encode("~/projects/work"), "closing", *records)
                output = self.pending_output(self.save_config())
                self.assertEqual([json.loads(line)["id"] for line in output.splitlines()],
                                 [] if answered else ["closing:wrap"])
                (self.h.root / "seen.json").unlink(missing_ok=True)

    def test_pending_unicode_line_breaks_match_read_session(self):
        for separator in ("\u2028", "\u0085"):
            with self.subTest(separator=repr(separator)):
                folder = self.c.encode("~/projects/work")
                self.h.session(folder, "breaks")
                path = self.h.projects / folder / "breaks.jsonl"
                broken = asking("2026-12-25T00:00:00Z", "broken", "Which" + separator + "queue?", "sdk-cli")
                valid = asking("2026-12-25T00:01:00Z", "valid", "Which order?", "sdk-cli")
                path.write_text("\n".join(json.dumps(r, ensure_ascii=False) for r in (
                    {"type": "system", "entrypoint": "sdk-cli"}, broken, valid)) + "\n")
                expected = self.c.open_asks(self.c.read_session(path))
                self.assertEqual([ask["tool_id"] for ask in expected], ["valid"])
                output = self.pending_output(self.save_config())
                rows = [json.loads(line) for line in output.splitlines()]
                self.assertEqual([{key: row[key] for key in expected[0]} for row in rows], expected)
                (self.h.root / "seen.json").unlink(missing_ok=True)

    def test_pending_checks_no_old_file_in_a_folder_that_passed(self):
        old = []
        for name in ("work", "client", "work-site"):
            folder = self.c.encode("~/projects/" + name)
            for session in ("old-a", "old-b", "old-c"):
                self.h.session(folder, session)
                path = self.h.projects / folder / (session + ".jsonl")
                os.utime(path, (1, 1))
                old.append(path)
        self.h.session(self.c.encode("~/projects/work"), "recent",
                       asking("2026-12-25T00:00:00Z", "t", "Which queue?", "sdk-cli"))
        recent = self.h.projects / self.c.encode("~/projects/work") / "recent.jsonl"
        m = self.save_config()
        args = self.c.parser_for(m, "test").parse_args([
            "pending", "--projects", str(self.h.projects), "--seen", str(self.h.root / "seen.json")])
        output = io.StringIO()
        with patch.object(self.c, "path_compartment", wraps=self.c.path_compartment) as named, \
                patch.object(self.c, "safe_resolve", wraps=self.c.safe_resolve) as resolved, \
                redirect_stdout(output):
            self.assertEqual(self.c.cmd_pending(m, args), 0)
        self.assertEqual([json.loads(line)["id"] for line in output.getvalue().splitlines()], ["recent:t"])
        self.assertIn(recent, [call.args[1] for call in named.call_args_list])
        for calls in (named.call_args_list, resolved.call_args_list):
            self.assertTrue(all(call.args[1] not in old for call in calls), "checked an old transcript")

    def test_old_regular_file_checks_the_path_as_listed_before_lstat(self):
        projects = self.h.projects
        projects.mkdir()
        real = self.h.root.resolve() / "plain-folder"
        real.mkdir()
        folder = projects / "garden"
        folder.symlink_to(real, target_is_directory=True)
        path = folder / "club.jsonl"
        (real / path.name).write_text("must never be read\n")
        os.utime(real / path.name, (1, 1))
        self.config["fenced"] = [str(projects / "garden-club")]
        m = self.save_config()
        self.addCleanup(os.chdir, os.getcwd())
        os.chdir(self.h.root)
        for listed in (path, path.relative_to(self.h.root)):
            with self.subTest(listed=listed):
                with patch.object(os, "lstat", wraps=os.lstat) as looked:
                    self.assertFalse(self.c.old_regular_file(m.compartments, listed, real, 2))
                looked.assert_not_called()

    def test_pending_follows_a_link_whose_own_age_is_old(self):
        folder = self.h.projects / self.c.encode("~/projects/work")
        folder.mkdir(parents=True)
        target = self.h.root / "recent.jsonl"
        target.write_text(json.dumps(asking("2026-12-25T00:00:00Z", "t", "Which queue?", "sdk-cli")) + "\n")
        secret = self.h.root / "secret"
        secret.mkdir()
        hidden = secret / "recent.jsonl"
        hidden.write_text(target.read_text())
        secret_forms = (secret, secret.resolve())
        link = folder / "alias.jsonl"
        link_forms = (link, folder.resolve() / link.name)
        self.config["fenced"] = [str(secret)]
        for destination, expected in ((target, ["alias:t"]), (hidden, [])):
            with self.subTest(destination=destination.name, fenced=not expected):
                link.symlink_to(destination)
                os.utime(link, (1, 1), follow_symlinks=False)
                self.assertLess(os.lstat(link).st_mtime, 2)
                self.assertGreater(destination.stat().st_mtime, 2)
                m = self.save_config()
                args = self.c.parser_for(m, "test").parse_args([
                    "pending", "--projects", str(self.h.projects), "--seen", str(self.h.root / "seen.json")])
                output = io.StringIO()
                with ExitStack() as stack:
                    for method in ("lstat", "stat"):
                        original = getattr(os, method)
                        def guarded(path, *args, _original=original, _method=method, **kwargs):
                            self.assertFalse(any(self.c.under(Path(path), root) for root in secret_forms), "probed a fence")
                            if not expected and _method == "stat":
                                self.assertNotIn(Path(path), link_forms, "followed a link into a fence")
                            return _original(path, *args, **kwargs)
                        stack.enter_context(patch.object(os, method, guarded))
                    original_open = builtins.open
                    def guarded_open(path, *args, **kwargs):
                        if not isinstance(path, int):
                            self.assertFalse(any(self.c.under(Path(path), root) for root in secret_forms), "opened a fence")
                        return original_open(path, *args, **kwargs)
                    stack.enter_context(patch.object(builtins, "open", guarded_open))
                    stack.enter_context(patch.object(io, "open", guarded_open))
                    named = stack.enter_context(patch.object(self.c, "path_compartment", wraps=self.c.path_compartment))
                    stack.enter_context(redirect_stdout(output))
                    self.assertEqual(self.c.cmd_pending(m, args), 0)
                link.unlink()
                (self.h.root / "seen.json").unlink(missing_ok=True)
                self.assertEqual([json.loads(line)["id"] for line in output.getvalue().splitlines()], expected)
                self.assertNotIn(folder, [call.args[1] for call in named.call_args_list], "named the folder to check its fence")

    def test_pending_never_looks_at_a_fenced_name_in_a_passing_folder(self):
        for linked in (False, True):
            with self.subTest(linked=linked):
                projects = self.h.root / ("linked-projects" if linked else "plain-projects")
                folder = projects / self.c.encode("~/projects/work")
                real = self.h.root / "real-folder" if linked else folder
                real.mkdir(parents=True)
                if linked:
                    projects.mkdir()
                    folder.symlink_to(real, target_is_directory=True)
                fenced = real / "old.jsonl"
                fenced.write_text("must never be read\n")
                os.utime(fenced, (1, 1))
                fenced_forms = (fenced, fenced.resolve(), folder / fenced.name)
                self.config["fenced"] = [str(fenced)]
                m = self.save_config()
                args = self.c.parser_for(m, "test").parse_args([
                    "pending", "--projects", str(projects), "--seen", str(self.h.root / "seen.json")])
                output = io.StringIO()
                with ExitStack() as stack:
                    for owner, method in ((os, "lstat"), (os, "stat"), (builtins, "open"), (io, "open")):
                        original = getattr(owner, method)
                        def guarded(path, *args, _original=original, **kwargs):
                            if not isinstance(path, int):
                                self.assertNotIn(Path(path), fenced_forms, "looked at a fenced name")
                            return _original(path, *args, **kwargs)
                        stack.enter_context(patch.object(owner, method, guarded))
                    named = stack.enter_context(patch.object(self.c, "path_compartment", wraps=self.c.path_compartment))
                    stack.enter_context(redirect_stdout(output))
                    self.assertEqual(self.c.cmd_pending(m, args), 0)
                self.assertEqual(output.getvalue(), "")
                self.assertNotIn(folder, [call.args[1] for call in named.call_args_list], "named the folder to check its fence")

    def test_transcript_compartment_never_names_a_compartment_for_the_fence_answer(self):
        secret = self.h.root / "secret"
        secret.mkdir()
        folder = self.h.projects / self.c.encode("~/projects/work")
        folder.parent.mkdir()
        folder.symlink_to(secret, target_is_directory=True)
        self.config["fenced"] = [str(secret)]
        m = self.save_config()
        with patch.object(self.c, "path_compartment", wraps=self.c.path_compartment) as named:
            self.assertEqual(self.c.transcript_compartment(m, folder), "fenced")
        named.assert_not_called()

    def test_transcript_place_never_resolves_a_folder_fenced_by_its_name(self):
        folder = self.h.projects / self.c.encode("~/garden-club")
        m = self.save_config()
        with patch.object(self.c, "safe_resolve", wraps=self.c.safe_resolve) as resolved:
            self.assertEqual(self.c.transcript_place(m, folder), ("fenced", None))
        resolved.assert_not_called()

    def test_declared_folders_are_worked_out_once_per_map(self):
        m = self.save_config()
        folders = self.c.declared_folders(m.compartments)
        self.assertIs(self.c.declared_folders(m.compartments), folders)
        self.assertIsInstance(folders, tuple)
        self.assertEqual(self.c.declared_folders(dict(m.compartments)), folders)
        self.config["compartments"] = {"notes": {"folders": ["~/notes"]}}
        self.config.pop("hub")
        other = self.save_config()
        self.assertEqual(self.c.declared_folders(other.compartments), (("notes", TEST_HOME / "notes"),))

    def test_folder_prefixes_are_worked_out_once_per_map(self):
        self.config["hub"]["routes"] = {"Client-Stack": "client"}
        c = self.save_config().compartments
        prefixes = self.c.folder_prefixes(c)
        self.assertIs(self.c.folder_prefixes(c), prefixes)
        routes = (("Client-Stack", self.c.fold(self.c.encode("Client-Stack"))),)
        expected = (
            tuple((path, self.c.encode(path), routes) for path in self.config["hub"]["paths"]),
            tuple((name, folder, self.c.fold(self.c.encode(folder)))
                  for name, folder in self.c.declared_folders(c)))
        self.assertEqual(prefixes, expected)
        self.assertEqual(self.c.folder_prefixes(dict(c)), expected)
        self.config.pop("hub")
        self.config["compartments"] = {"notes": {"folders": ["~/notes"]}}
        other = self.save_config().compartments
        self.assertEqual(self.c.folder_prefixes(other),
                         ((), (("notes", TEST_HOME / "notes", self.c.fold(self.c.encode("~/notes"))),)))
        self.assertEqual(self.c.folder_prefixes(dict(other)), self.c.folder_prefixes(other))

    def test_folder_compartment_encodes_prefixes_once_for_many_names(self):
        c = self.save_config().compartments
        names = [self.c.encode("~/.hub/projects/client-stack"), self.c.encode("~/projects/work"),
                 self.c.encode("~/projects/client")]
        names.extend(self.c.encode("~/unlisted/plot-" + str(i)) for i in range(7))
        self.c.folder_compartment(c, names[0])
        with patch.object(self.c, "encode", wraps=self.c.encode) as encoded:
            self.assertEqual(self.c.folder_compartment(c, names[0]), "client")
            one = encoded.call_count
        with patch.object(self.c, "encode", wraps=self.c.encode) as encoded:
            actual = [self.c.folder_compartment(c, name) for name in names]
            self.assertEqual(actual[:3], ["client", "work", "client"])
            self.assertEqual(actual[3:], ["p:" + self.c.project_name(name) for name in names[3:]])
            self.assertLessEqual(encoded.call_count, one)

    def test_key_in_checks_cluster_marks_once_for_many_names(self):
        key = self.c.fence_key("~/garden-club")
        names = [self.c.fold(self.c.encode("~/garden-club/plot-" + str(i))) for i in range(10)]
        self.c.key_in.cache_clear()
        self.c.matcher_clusters.cache_clear()
        with patch.object(self.c, "too_many_marks", wraps=self.c.too_many_marks) as checked:
            for name in names:
                self.assertTrue(self.c.key_in(key, name))
            self.assertEqual(checked.call_count, 1)
        self.assertIsNone(self.c.matcher_clusters(""))
        self.assertIsNone(self.c.matcher_clusters("a" + "\u0301" * 13))
        self.assertIs(self.c.matcher_clusters(key), self.c.matcher_clusters(key))

    def test_loaded_config_is_validated_and_file_read_once(self):
        from unittest.mock import patch
        raw = self.c.read_member(self.member)
        raw["compartments"]["version"] = 2
        with self.assertRaises(self.c.Failed):
            self.c.load_member(raw)
        original = Path.read_text
        reads = []
        def counted(path, *args, **kwargs):
            if path.name == "compartments.json":
                reads.append(path)
            return original(path, *args, **kwargs)
        with patch.object(Path, "read_text", counted):
            config = self.c.read_member(self.member)
            self.c.load_member(config)
            self.c.load_member(config)
        self.assertEqual(len(reads), 1)
        self.h.write("override.json", {**self.config, "fenced": []})
        self.h.write("private.json", {"compartments": "override.json"})
        member = self.c.load_member(self.c.read_member(self.member))
        self.assertEqual(member.compartments["fenced"], [])

    def test_review_never_walks_a_nested_fence(self):
        from unittest.mock import patch
        folder = self.h.projects / (ENCODED_HOME + "-projects-work")
        fenced = folder / "private"
        fenced.mkdir(parents=True)
        self.config["fenced"] = [str(fenced)]
        self.h.write("compartments.json", self.config)
        m = self.c.load_member(self.c.read_member(self.member))
        original = os.scandir
        def guarded(path):
            self.assertNotEqual(Path(path), fenced, "walked a nested fence")
            return original(path)
        with patch.object(os, "scandir", guarded):
            self.assertEqual(self.c.claude_touched(m, self.h.projects), {})


    def test_fenced_projects_roots_are_refused_before_probing(self):
        from unittest.mock import patch
        root = self.h.root / "secret"
        root.mkdir()
        alias = self.h.root / "alias"
        alias.symlink_to(root)
        self.config["fenced"] = [str(root)]
        self.h.write("compartments.json", self.config)
        m = self.c.load_member(self.c.read_member(self.member))
        for path in (root, root / "sub", alias):
            for method in ("stat", "iterdir", "glob", "rglob"):
                original = getattr(Path, method)
                def guarded(target, *args, _original=original, **kwargs):
                    self.assertFalse(target == path or self.c.under(target, root), "probed fenced root")
                    return _original(target, *args, **kwargs)
                with patch.object(Path, method, guarded):
                    for command in (("mine", "--out", str(self.h.root / "out.jsonl")), ("pending",), ("folders",)):
                        args = self.c.parser_for(m, "test").parse_args([*command, "--projects", str(path)])
                        with self.assertRaises(self.c.Fenced):
                            self.c.COMMANDS[args.cmd](m, args)
                    with self.assertRaises(self.c.Fenced):
                        self.c.claude_touched(m, path)


    def test_hub_routing_uses_input_values_only(self):
        m = self.c.load_member(self.c.read_member(self.member))
        record = {"type": "assistant", "message": {"content": [
            {"type": "tool_use", "input": {"~/.hub/projects/client-stack/x.md": "nothing"}}]}}
        self.assertEqual(self.c.hub_compartment(m.compartments, ENCODED_HOME + "--hub", "work", [record]), "work")

    def save_config(self):
        self.h.write("compartments.json", self.config)
        return self.c.load_member(self.c.read_member(self.member))

    def test_case_and_unicode_fence_cli_and_mine(self):
        self.config["fenced"] = ["~/Garden Club", "~/Café"]
        m = self.save_config()
        commands = (("where", "--cwd", "~/garden club"),
                    ("record", "--work", "~/GARDEN CLUB/x.md", "--log", "live.jsonl"),
                    ("documents", "--dir", "~/garden club", "--out-dir", "out"),
                    ("where", "--cwd", "~/Cafe\u0301"))
        for command in commands:
            with self.subTest(command=command):
                proc = self.h.crew(self.member, *command)
                self.assertEqual(proc.returncode, 4, proc.stderr)
        self.assertFalse((self.h.root / "live.jsonl").exists())
        folder = self.c.encode("~/Garden Club").lower()
        self.h.session(folder, "s", said("2026-09-01T00:00:00Z", "never read this"))
        with patch.object(self.c, "read_session", side_effect=AssertionError("read fenced transcript")):
            args = self.c.parser_for(m, "test").parse_args([
                "mine", "--projects", str(self.h.projects), "--out", str(self.h.root / "mine.jsonl")])
            self.c.cmd_mine(m, args)
        proc = self.h.crew(self.member, "mine", "--projects", str(self.h.projects), "--out", "out.jsonl")
        self.assertIn("1 fenced folders", proc.stdout)
        self.assertEqual(self.h.read("out.jsonl"), "")

    def test_folded_letter_fence_mine_skips_plain_encoded_folder(self):
        self.config["fenced"] = ["~/straße-notes"]
        m = self.save_config()
        folder = self.c.encode("~/straße-notes").lower()
        record = said("2026-09-01T00:00:00Z", "never read this")
        del record["cwd"]
        self.h.session(folder, "s", record)
        with patch.object(self.c, "read_session", side_effect=AssertionError("read fenced transcript")):
            args = self.c.parser_for(m, "test").parse_args([
                "mine", "--projects", str(self.h.projects), "--out", str(self.h.root / "mine.jsonl")])
            self.c.cmd_mine(m, args)
        proc = self.h.crew(self.member, "mine", "--projects", str(self.h.projects), "--out", "out.jsonl")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertIn("1 fenced folders", proc.stdout)
        self.assertEqual(self.h.read("out.jsonl"), "")

    def test_folded_comparisons_and_original_names(self):
        self.config["fenced"] = ["~/Cafe\u0301"]
        m = self.save_config()
        c = m.compartments
        self.assertEqual(self.c.path_compartment(c, "~/Café/x", TEST_HOME), "fenced")
        self.assertTrue(self.c.under(Path("/A/Café/x"), Path("/a/Cafe\u0301")))
        self.assertEqual(self.c.folder_compartment(c, self.c.encode("~/PROJECTS/WORK")), "work")
        self.assertEqual(self.c.path_compartment(c, "~/PROJECTS/WORK/x", TEST_HOME), "work")
        self.assertEqual(self.c.record_compartment(c, {"project": "WORK"}), "work")
        self.assertEqual(self.c.path_compartment(c, "~/.HUB/PROJECTS/CLIENT-STACK/x", TEST_HOME), "client")
        self.assertEqual(self.c.path_compartment(c, "~/.HUB/PROJECTS/New-App/x", TEST_HOME), "work")
        self.assertTrue(self.c.overlaps_fenced(m, str(TEST_HOME).upper()))
        self.assertEqual(self.c.queue_compartment(m,
                         Path("~/.HUB/PROJECTS/CLIENT-STACK/queue.md")), {"compartment": "client"})
        self.assertEqual(self.c.path_compartment(c, self.c.encode("~/Cafe\u0301").upper(), TEST_HOME), "fenced")

    def test_similar_override_cannot_bypass_fence(self):
        for compartment in ("all", "work", "p:other", "auto"):
            proc = self.h.crew(self.member, "similar", "--compartment", compartment,
                               "--cwd", "~/garden-club", "--corpus", "missing", "--query", "q")
            self.assertEqual(proc.returncode, 4, proc.stderr)

    def test_similar_rejects_unknown_compartment_one_line(self):
        for compartment in ("typo", "fenced", "hub-mixed", "p:"):
            proc = self.h.crew(self.member, "similar", "--compartment", compartment,
                               "--corpus", "missing", "--query", "q")
            self.assertEqual(proc.returncode, 2, proc.stderr)
            self.assertEqual(len(proc.stderr.splitlines()), 1)

    def test_legacy_scratchpad_project_fence_substring(self):
        project = "private-tmp-" + self.c.project_name(self.c.encode("~/garden-club")).upper() + "-id-scratchpad"
        self.assertEqual(self.c.record_compartment(self.config, {"project": project}), "fenced")

    def test_hub_shell_boundaries_and_home_forms(self):
        absolute = str(TEST_HOME / ".hub/projects")
        for hub in (absolute, "~/.hub/projects", "$HOME/.hub/projects", "${HOME}/.hub/projects"):
            for suffix in ("", "/file", " && x", '"', "'", "`", ";x", "&x", "|x", ")", ">x", "<x"):
                with self.subTest(hub=hub, suffix=suffix):
                    text = 'cd "' + hub.upper().replace("$HOME", "$HOME") + "/CLIENT-STACK" + suffix
                    record = {"type": "assistant", "message": {"content": [
                        {"type": "tool_use", "input": {"command": text}}]}}
                    self.assertEqual(self.c.hub_compartment(self.config, ENCODED_HOME + "--hub", "work", [record]), "client")

    def test_hub_unicode_prefix_and_route_casefold(self):
        self.config["hub"]["paths"] = ["~/Café/hub"]
        self.config["compartments"]["work"]["folders"].append("~/Café")
        self.config["hub"]["routes"]["Straße"] = "client"
        record = {"type": "assistant", "message": {"content": [
            {"type": "tool_use", "input": {"command": "ls ~/Cafe\u0301/HUB/STRASSE && x"}}]}}
        self.assertEqual(self.c.hub_compartment(self.config, self.c.encode("~/Café"), "work", [record]), "client")

    def test_hub_routing_megabyte_strings_are_linear(self):
        mention = "~/.hub/projects/client-stack/queue.md "
        values = (("a/" * (1024 * 512), "work"),
                  ((mention * (1024 * 1024 // len(mention) + 1))[:1024 * 1024], "client"))
        def deadline(signum, frame):
            self.fail("hub routing ran 120 seconds of CPU time: it hangs")
        old_handler = signal.signal(signal.SIGPROF, deadline)
        try:
            for value, expected in values:
                with self.subTest(expected=expected):
                    # The step bound is the check; the timer only stops a hang.
                    signal.setitimer(signal.ITIMER_PROF, 120)
                    actual, steps = matcher_steps(self.c, lambda: self.c.hub_compartment(
                        self.config, ENCODED_HOME + "--hub", "work", [self.write_tool(value)]), "hub")
                    signal.setitimer(signal.ITIMER_PROF, 0)
                    self.assertEqual(actual, expected)
                    self.assertLessEqual(steps, HUB_MEGABYTE_STEPS[expected])
        finally:
            signal.setitimer(signal.ITIMER_PROF, 0)
            signal.signal(signal.SIGPROF, old_handler)

    def test_hub_session_folder_longest_route(self):
        self.config["hub"]["routes"]["client"] = "work"
        for suffix, expected in (("client-stack", "client"), ("client-stack--claude-worktrees-one", "client"),
                                 ("Other-App", "p:.HUB-PROJECTS-Other-App"),
                                 ("clientele", "p:.HUB-PROJECTS-clientele")):
            folder = self.c.encode("~/.HUB/PROJECTS") + "-" + suffix
            self.assertEqual(self.c.folder_compartment(self.config, folder), expected)

    @staticmethod
    def write_tool(target):
        return {"type": "assistant", "message": {"content": [
            {"type": "tool_use", "name": "Write", "input": {"file_path": str(target)}}]}}

    def test_touched_skips_fenced_target_before_realpath(self):
        fenced = self.h.root / "fenced"
        fenced.mkdir()
        outside = self.h.root / "outside.md"
        outside.write_text("outside")
        target = fenced / "link"
        target.symlink_to(outside)
        self.config["fenced"] = [str(fenced)]
        m = self.save_config()
        self.h.session("allowed", "s", self.write_tool(target))
        realpath = os.path.realpath
        def guarded(path, *args, **kwargs):
            self.assertFalse(Path(path) != fenced and self.c.under(Path(path), fenced), "realpath saw fenced argument")
            return realpath(path, *args, **kwargs)
        # Prime root forms separately: only the tool target must never be resolved.
        self.c.path_compartment(m.compartments, self.h.projects, self.h.root)
        with patch.object(os.path, "realpath", guarded):
            self.assertEqual(self.c.claude_touched(m, self.h.projects), {})

    def test_link_into_fence_never_probes_fence_or_target(self):
        fenced = self.h.root.resolve() / "fenced"
        fenced.mkdir()
        (self.h.root / "lnk").symlink_to(fenced, target_is_directory=True)
        self.config["fenced"] = [str(fenced)]
        m = self.save_config()
        self.h.session("allowed", "s", self.write_tool("~/lnk/c.md"))

        def guard(original):
            def checked(path, *args, **kwargs):
                if not isinstance(path, int):
                    self.assertFalse(self.c.under(Path(path), fenced), "probed fence: " + str(path))
                return original(path, *args, **kwargs)
            return checked

        with ExitStack() as stack:
            stack.enter_context(patch.dict(os.environ, {"HOME": str(self.h.root)}))
            for owner, name in ((os, "lstat"), (os, "readlink"), (os, "stat"),
                                (os.path, "realpath"), (Path, "resolve")):
                stack.enter_context(patch.object(owner, name, guard(getattr(owner, name))))
            with patch.object(os, "lstat", side_effect=AssertionError("lexical fence probed")):
                self.assertEqual(self.c.safe_resolve(m.compartments, fenced / "c.md", self.h.root),
                                 (fenced / "c.md", True))
            # No priming: resolving the fence root itself must also avoid probing it.
            self.assertIn(fenced, self.c.fenced_forms(m.compartments, self.h.root))
            self.assertEqual(self.c.claude_touched(m, self.h.projects), {})
            self.assertEqual(self.c.path_compartment(m.compartments, "~/lnk/c.md", self.h.root), "fenced")
            # Loading has its own one-lstat contract; keep routing's no-probe guard strict.
            with patch.object(self.c, "load_member", return_value=m), \
                    redirect_stderr(io.StringIO()), redirect_stdout(io.StringIO()):
                self.assertEqual(self.c.main(["--member", self.member, "record", "--work", "~/lnk/c.md",
                    "--kind", "decided", "--category", "scope", "--tier", "high", "--question", "q",
                    "--ada-pick", "keep"]), 4)

    def test_parent_components_after_links_never_probe_fence(self):
        base = self.h.root.resolve()
        fenced = base / "elsewhere/a/fence"
        (base / "elsewhere/a/b").mkdir(parents=True)
        fenced.mkdir()
        (base / "deep").symlink_to("elsewhere/a/b", target_is_directory=True)
        (base / "lnk").symlink_to("deep/../fence", target_is_directory=True)
        # Climb twice from the link's real target, then return to its parent.
        (base / "climb").symlink_to("deep/../../a/fence", target_is_directory=True)
        self.config["fenced"] = [str(fenced)]
        self.save_config()

        def guard(original):
            def checked(path, *args, **kwargs):
                if not isinstance(path, int):
                    self.assertFalse(self.c.under(Path(path), fenced), "probed fence: " + str(path))
                return original(path, *args, **kwargs)
            return checked

        # Fresh maps per case, loaded before the strict routing probes are installed.
        members = {(target, entry): self.c.load_member(self.c.read_member(self.member))
                   for target in ("~/lnk", "~/deep/../fence", "~/climb")
                   for entry in ("path", "work", "log", "cwd", "touched")}
        with ExitStack() as stack:
            stack.enter_context(patch.dict(os.environ, {"HOME": str(base)}))
            for owner, name in ((os, "lstat"), (os, "stat"), (os, "readlink"),
                                (os.path, "isdir"), (os.path, "lexists"), (os.path, "realpath"),
                                (Path, "resolve"), (io, "open"), (builtins, "open")):
                stack.enter_context(patch.object(owner, name, guard(getattr(owner, name))))
            for target in ("~/lnk", "~/deep/../fence", "~/climb"):
                for entry in ("path", "work", "log", "cwd", "touched"):
                    with self.subTest(target=target, entry=entry):
                        m = members[target, entry]
                        if entry == "path":
                            self.assertEqual(self.c.path_compartment(m.compartments, target + "/c.md", base), "fenced")
                        elif entry == "touched":
                            self.h.session("allowed", "s", self.write_tool(target + "/c.md"))
                            self.assertEqual(self.c.claude_touched(m, self.h.projects), {})
                        else:
                            command = (["similar", "--cwd", target, "--query", "q"] if entry == "cwd" else
                                       ["record", "--" + entry, target + ("/l.jsonl" if entry == "log" else "/c.md"),
                                        "--kind", "decided", "--category", "scope", "--tier", "high",
                                        "--question", "q", "--ada-pick", "keep"])
                            if entry == "log":
                                command.extend(["--work", str(base / "allowed")])
                            with patch.object(self.c, "load_member", return_value=m), \
                                    redirect_stderr(io.StringIO()), redirect_stdout(io.StringIO()):
                                self.assertEqual(self.c.main(["--member", self.member, *command]), 4)
        self.assertEqual(list(fenced.iterdir()), [])

    def test_parent_at_root_stays_at_root(self):
        self.assertEqual(self.c.walk_resolve(Path("/../.."), ()), (Path("/"), False))

    def test_fence_parent_link_and_link_hop_limit(self):
        base = self.h.root.resolve()
        real = base / "real"
        real.mkdir()
        alias = base / "alias"
        alias.symlink_to(real, target_is_directory=True)
        self.config["fenced"] = [str(alias / "private")]
        self.config["follow"] = [str(base)]
        m = self.save_config()
        with patch.object(os, "lstat", wraps=os.lstat) as calls:
            self.assertEqual(self.c.path_compartment(m.compartments, real / "private/c.md", self.h.root), "fenced")
            self.assertFalse(any(self.c.under(Path(call.args[0]), real / "private") or
                                 self.c.under(Path(call.args[0]), alias / "private")
                                 for call in calls.call_args_list))
        for i in range(42):
            (base / f"link-{i}").symlink_to(f"link-{i + 1}" if i < 41 else "missing")
        self.assertEqual(self.c.path_compartment(m.compartments, base / "link-0/c.md", self.h.root), "fenced")
        # Exactly 40 hops are permitted; missing suffixes are appended lexically.
        self.assertEqual(self.c.safe_resolve(m.compartments, base / "link-2/c.md", self.h.root),
                         (base / "missing/c.md", False))

    def test_explicit_fenced_paths_refused_before_io(self):
        fenced = self.h.root / "fenced"
        self.config["fenced"] = [str(fenced)]
        self.save_config()
        for command in (("record", "--log", str(fenced / "live.jsonl")),
                        ("similar", "--corpus", str(fenced / "c.jsonl"), "--query", "q")):
            proc = self.h.crew(self.member, *command)
            self.assertEqual(proc.returncode, 4, proc.stderr)
        self.assertFalse(fenced.exists())
        with patch.object(self.c, "read_jsonl", side_effect=AssertionError("read fenced corpus")):
            self.assertEqual(self.c.main(["--member", self.member, "similar", "--query", "q",
                                         "--corpus", str(fenced / "c.jsonl")]), 4)

    def test_parser_path_dest_inventory(self):
        import argparse
        expected = {"member", "cwd", "work", "projects", "queues", "corpus", "answers", "labels", "predictions",
                    "log", "out", "seen", "dir", "out_dir", "questions", "export", "review", "inputs",
                    "rounds", "train", "pdftotext", "chunk", "doc", "corpora", "file", "block_list", "from_file", "skills_dir"}
        found = set()
        def visit(parser):
            for action in parser._actions:
                if isinstance(action, argparse._SubParsersAction):
                    for sub in action.choices.values():
                        visit(sub)
                elif action.dest in expected:
                    found.add(action.dest)
        visit(self.c.parser_for(None, "test"))
        self.assertEqual(found, expected)
        self.assertEqual(set(self.c.PATH_ARGUMENTS), found)

    def test_bad_compartments_recursion_unicode_and_controls(self):
        for data in (b"[" * 2000, b"\xff"):
            (self.h.root / "compartments.json").write_bytes(data)
            proc = self.h.crew(self.member, "where")
            self.assertEqual(proc.returncode, 2, proc.stderr)
            self.assertEqual(len(proc.stderr.splitlines()), 1)
        for bad in ("\x00", "\n"):
            for location in ("fenced", "folder", "hub", "route"):
                c = json.loads(json.dumps(self.config))
                if location == "fenced": c["fenced"] = ["~/bad" + bad]
                if location == "folder": c["compartments"]["work"]["folders"] = ["~/bad" + bad]
                if location == "hub": c["hub"]["paths"] = ["~/bad" + bad]
                if location == "route": c["hub"]["routes"] = {"bad" + bad: "work"}
                self.h.write("compartments.json", c)
                with self.subTest(location=location, bad=bad):
                    proc = self.h.crew(self.member, "where")
                    self.assertEqual(proc.returncode, 2, proc.stderr)
                    self.assertEqual(len(proc.stderr.splitlines()), 1)

    def test_member_and_private_bad_encoding_or_nesting(self):
        inputs = (("deep-list", b"[" * 10000 + b"0" + b"]" * 10000),
                  ("over-max-depth", b"[" * (self.c.MAX_CONFIG_DEPTH + 1) + b"]" * (self.c.MAX_CONFIG_DEPTH + 1)),
                  ("bad-encoding", b"\xff"),
                  ("empty-list", b"[]"),
                  ("number", b"0"),
                  ("invalid-json", b"{not json"),
                  ("deep-object", b'{"filters": ' + b"[" * 10000 + b"0" + b"]" * 10000 + b"}"))
        for name in ("member.json", "private.json"):
            for label, data in inputs:
                with self.subTest(name=name, input=label):
                    self.h.member(ADA)
                    path = self.h.root / name
                    path.write_bytes(data)
                    errors = io.StringIO()
                    with redirect_stderr(errors):
                        self.assertEqual(self.c.main(["--member", self.member, "where"]), 2)
                    self.assertEqual(len(errors.getvalue().splitlines()), 1)
                    self.assertIn("member config:", errors.getvalue())
                    path.unlink()

    def test_private_config_at_max_depth_is_allowed(self):
        depth = self.c.MAX_CONFIG_DEPTH - 1
        (self.h.root / "private.json").write_bytes(
            b'{"extra": ' + b"[" * depth + b"0" + b"]" * depth + b"}")
        proc = self.h.crew(self.member, "where", "--cwd", str(TEST_HOME / "projects/work"))
        self.assertEqual(proc.returncode, 0, proc.stderr)

    def test_json_depth_ignores_strings_and_does_not_recurse(self):
        for text, expected in (('{"a": "[[[\\"[["}', 1), ("[]", 1), ("0", 0), ("[{}]", 2),
                               ("[" * 100000 + "0" + "]" * 100000, 100000)):
            with self.subTest(depth=expected):
                self.assertEqual(self.c.json_depth(text), expected)

    def test_touched_no_config_base_parity(self):
        m = self.c.load_member(ADA)
        targets = [self.h.root / "excluded.md", self.h.root / "top.md"]
        self.h.session("-private-excluded", "s", self.write_tool(targets[0]))
        (self.h.projects / "top.jsonl").write_text(json.dumps(self.write_tool(targets[1])) + "\n")
        expected = {key: "wrote" for target in targets
                    for key in (os.path.normpath(target), os.path.realpath(target))}
        self.assertEqual(self.c.claude_touched(m, self.h.projects), expected)

    def test_all_cwd_sources_enforce_fence(self):
        from contextlib import redirect_stdout, redirect_stderr
        import io
        m = self.save_config()
        commands = (("where", "--cwd", "~/projects/work"),
                    ("similar", "--cwd", "~/projects/work", "--compartment", "all", "--query", "q"),
                    ("record", "--cwd", "~/projects/work", "--work", "x", "--kind", "decided",
                     "--category", "scope", "--tier", "high", "--question", "q", "--ada-pick", "keep"))
        for env, cwd in (("~/garden-club", str(self.h.root)), ("~/projects/work", str(TEST_HOME / "garden-club"))):
            for command in commands:
                with self.subTest(command=command, env=env, cwd=cwd), patch.dict(os.environ, {"CLAUDE_PROJECT_DIR": env}), \
                     patch.object(os, "getcwd", return_value=cwd), redirect_stdout(io.StringIO()), redirect_stderr(io.StringIO()):
                    self.assertEqual(self.c.main(list(command), member={**ADA, "compartments": self.config}), 4)

    def fenced_source_fixture(self):
        fence = self.h.root / "fence"
        fence.mkdir()
        (fence / "mail.mbox").write_text("From sender\n")
        (fence / "live.jsonl").write_text("")
        (fence / "conversations.json").write_text("[]")
        link = self.h.root / "link"
        link.symlink_to(fence, target_is_directory=True)
        self.config["fenced"] = [str(fence)]
        self.save_config()
        return fence, (fence, link, fence.with_name("FENCE"))

    def trace_fence(self, fence, allow_load=False):
        stack = ExitStack()
        roots = (fence, fence.resolve())
        load_probes = [int(allow_load)]
        stack.callback(lambda: self.assertEqual(load_probes[0], 0))
        for owner, name in ((os, "lstat"), (os, "stat"), (os, "readlink"), (os, "scandir"),
                            (os, "open"), (builtins, "open")):
            original = getattr(owner, name)
            def guarded(path, *args, _original=original, _name=name, **kwargs):
                if isinstance(path, (str, bytes, os.PathLike)):
                    if _name == "lstat" and Path(os.fsdecode(path)) == roots[1] and load_probes[0]:
                        load_probes[0] -= 1
                        return _original(path, *args, **kwargs)
                    self.assertFalse(any(self.c.under(Path(os.fsdecode(path)), root) for root in roots),
                                     "touched fence")
                return _original(path, *args, **kwargs)
            stack.enter_context(patch.object(owner, name, guarded))
        return stack

    def test_source_openers_refuse_before_io(self):
        fence, paths = self.fenced_source_fixture()
        m = self.c.load_member(self.c.read_member(self.member))
        for root in paths:
            for kind, filename in (("mbox", "mail.mbox"), ("live", "live.jsonl")):
                source = {"name": "fixture", "kind": kind, "path": str(root / filename),
                          "own_addresses": ["sam@example.com"]}
                with self.subTest(root=root, kind=kind), self.trace_fence(fence), \
                        patch.object(os.path, "lexists", side_effect=AssertionError("lexists before refusal")), \
                        patch.object(os, "open", side_effect=AssertionError("opened source")):
                    with self.assertRaises(self.c.Fenced):
                        {"mbox": self.c.mine_mbox, "live": self.c.mine_live}[kind](m, source)

    def test_source_openers_cli_exit_four(self):
        fence, paths = self.fenced_source_fixture()
        for root in paths:
            for kind, filename in (("mbox", "mail.mbox"), ("live", "live.jsonl")):
                self.h.write("private.json", {"sources": [{"name": "fixture", "kind": kind,
                    "path": str(root / filename), "consent": "2026-11-01",
                    **({"own_addresses": ["sam@example.com"]} if kind == "mbox" else {})}]})
                with self.subTest(root=root, kind=kind):
                    proc = self.h.crew(self.member, "sources", "mine", "--name", "fixture")
                    self.assertEqual(proc.returncode, 4, proc.stderr)
                    self.assertEqual(proc.stderr, "crew_decisions: refusing: fenced\n")

    @unittest.skipUnless(sandbox_usable(), "sandbox-exec cannot apply a profile here")
    def test_source_openers_kernel_tripwire(self):
        fence, paths = self.fenced_source_fixture()
        for root in paths:
            for kind, filename in (("mbox", "mail.mbox"), ("live", "live.jsonl")):
                self.h.write("private.json", {"sources": [{"name": "fixture", "kind": kind,
                    "path": str(root / filename), "consent": "2026-11-01",
                    **({"own_addresses": ["sam@example.com"]} if kind == "mbox" else {})}]})
                with self.subTest(root=root, kind=kind):
                    proc = tripwire_crew(self.h, self.member, [fence], "sources", "mine", "--name", "fixture",
                                         allow_root_metadata=True)
                    self.assertEqual(proc.returncode, 4, proc.stderr)

    def test_export_opener_refuses_before_io(self):
        fence, paths = self.fenced_source_fixture()
        m = self.c.load_member(self.c.read_member(self.member))
        for root in paths:
            with self.subTest(root=root), self.trace_fence(fence), \
                    patch.object(Path, "is_dir", side_effect=AssertionError("stat export")):
                with self.assertRaises(self.c.Fenced):
                    self.c.cmd_claudeai_inspect(m, self.c.argparse.Namespace(export=str(root / "conversations.json")))

    def test_default_state_paths_refuse_before_commands(self):
        fence, paths = self.fenced_source_fixture()
        for root in paths:
            for command in (("record",), ("similar", "--query", "q"), ("pending",)):
                with self.subTest(root=root, command=command), self.trace_fence(fence, allow_load=True), \
                        patch.dict(self.c.COMMANDS, {command[0]: lambda *args: self.fail("command ran")}):
                    with redirect_stderr(io.StringIO()):
                        rc = self.c.main(list(command), member={**ADA, "state_dir": str(root),
                                                               "compartments": self.config})
                    self.assertEqual(rc, 4)

    @unittest.skipUnless(sandbox_usable(), "sandbox-exec cannot apply a profile here")
    def test_default_state_paths_kernel_tripwire(self):
        fence, paths = self.fenced_source_fixture()
        for root in paths:
            member = self.h.member({**ADA, "state_dir": str(root), "compartments": "compartments.json"})
            for command in (("record",), ("similar", "--query", "q"), ("pending",)):
                with self.subTest(root=root, command=command):
                    proc = tripwire_crew(self.h, member, [fence], *command, allow_root_metadata=True)
                    self.assertEqual(proc.returncode, 4, proc.stderr)

    def test_hub_children_and_resolutions_cached_per_member(self):
        hub = self.h.root / "hub"
        hub.mkdir()
        (hub / "garden").mkdir()
        (hub / "file").write_text("fixture")
        fence = self.h.root / "fence"
        fence.mkdir()
        (hub / "linked").symlink_to(fence)
        self.config["fenced"] = [str(fence)]
        self.config["hub"]["paths"] = [str(hub)]
        m = self.c.load_member({**ADA, "compartments": self.config})
        with patch.object(self.c, "safe_resolve", wraps=self.c.safe_resolve) as resolve, \
                patch.object(os, "scandir", wraps=os.scandir) as scan:
            with patch.object(self.c, "safe_resolve", side_effect=AssertionError("route key resolved")):
                self.assertEqual(self.c.hub_project_compartment(m.compartments, hub, "CLIENT-STACK"), "client")
            for _ in range(2):
                for name, expected in (("garden", "p:garden"), ("linked", None), ("file", None), ("absent", None)):
                    self.assertEqual(self.c.hub_project_compartment(m.compartments, hub, name), expected)
            self.assertEqual(scan.call_count, 1)
            self.assertEqual([call.args[1] for call in resolve.call_args_list],
                             [hub, hub / "garden", hub / "linked"])
        other = self.c.load_member({**ADA, "compartments": self.config})
        with patch.object(os, "scandir", wraps=os.scandir) as scan:
            self.assertEqual(self.c.hub_project_compartment(other.compartments, hub, "garden"), "p:garden")
            self.assertEqual(scan.call_count, 1)

    def test_folded_fence_comparisons_prepared_once(self):
        m = self.c.load_member({**ADA, "compartments": self.config})
        lexical = self.c.lexical_fences(m.compartments, self.h.root)
        resolved = self.c.fenced_forms(m.compartments, self.h.root)
        original = self.c.encode
        def encode(path):
            self.assertNotIn(Path(path), (*lexical, *resolved), "re-encoded a fence root")
            return original(path)
        with patch.object(self.c, "encode", side_effect=encode):
            for roots in (lexical, resolved):
                for _ in range(2):
                    self.assertTrue(self.c.matches_fence(roots[0] / "child", roots))
                    self.assertFalse(self.c.matches_fence(self.h.root / "allowed", roots))

    def test_hub_distinct_megabyte_names_with_two_fences(self):
        self.config["fenced"].append("~/other-fence")
        m = self.c.load_member({**ADA, "compartments": self.config})
        value = " ".join("~/.hub/projects/unknown-%05d/file" % i for i in range(30000))
        self.assertGreater(len(value), 1024 * 1024)
        def deadline(signum, frame):
            self.fail("hub routing ran 120 seconds of CPU time: it hangs")
        old = signal.signal(signal.SIGPROF, deadline)
        try:
            # The step bound is the check; the timer only stops a hang.
            signal.setitimer(signal.ITIMER_PROF, 120)
            actual, steps = matcher_steps(self.c, lambda: self.c.hub_compartment(
                m.compartments, ENCODED_HOME + "--hub", "work", [self.write_tool(value)]), "hub")
            self.assertEqual(actual, "work")
            self.assertLessEqual(steps, HUB_DISTINCT_MEGABYTE_STEPS)
        finally:
            signal.setitimer(signal.ITIMER_PROF, 0)
            signal.signal(signal.SIGPROF, old)

    def test_fenced_root_forms_cached_per_member(self):
        m = self.save_config()
        with patch.object(os, "lstat", wraps=os.lstat) as calls:
            first = self.c.fenced_forms(m.compartments, TEST_HOME)
            count = calls.call_count
            self.assertGreater(count, 0)
            for _ in range(3):
                self.assertIs(self.c.fenced_forms(m.compartments, TEST_HOME), first)
            self.assertEqual(calls.call_count, count)


class Core(unittest.TestCase):
    def setUp(self):
        self.h = Harness()
        self.addCleanup(self.h.dir.cleanup)
        sys.path.insert(0, str(SCRIPTS))
        import crew_decisions
        self.c = crew_decisions
        self.agent_vars = ("CLAUDECODE", "CLAUDE_CODE_ENTRYPOINT", "CODEX_SANDBOX", "CODEX_THREAD_ID")
        clean_env = {key: value for key, value in os.environ.items() if key not in self.agent_vars}
        self.env_patch = patch.dict(os.environ, clean_env, clear=True)
        self.env_patch.start()
        self.addCleanup(self.env_patch.stop)
        self.overlay = self.h.root.resolve() / "state/core/patterns.md"
        self.config = {"version": 1, "fenced": [str(self.h.root / "fence")],
                       "compartments": {"client": {"folders": []}},
                       "core": {"files": ["a.md", "b.md"],
                                "markers": {"client": ["clientco", "client-stack"], "p:garden": ["garden site"]},
                                "patterns": [r"slack\.com/archives"], "overlay": str(self.overlay)}}
        self.member = self.h.member({**ADA, "compartments": "compartments.json"})
        self.save()
        for name in ("a.md", "b.md", "input.md"):
            (self.h.root / name).write_text("Keep one source.\n")

    def save(self):
        self.h.write("compartments.json", self.config)

    def test_core_config_validation(self):
        for key, values in {"core": [None, [], {"unknown": []}],
                            "files": [None, [], "a.md", [""], [1], ["/a"], ["~a"], ["a/../b"], ["a\0"], ["a\nb"]],
                            "markers": [None, [], {1: ["x"]}, {"unknown": ["x"]}, {"p:": ["x"]}, {"client": []},
                                        {"client": [""]}, {"client": [1]}, {"client": ["x\ny"]}],
                            "patterns": [None, "x", [1], ["["]],
                            "overlay": [None, "relative", "~other/a", "/a\0", "/a\nb"]}.items():
            for value in values:
                c = json.loads(json.dumps(self.config))
                if key == "core": c[key] = value
                else: c["core"][key] = value
                with self.subTest(key=key, value=value), self.assertRaisesRegex(
                        self.c.CompartmentConfigError, "invalid " + (key if key == "core" else "core." + key)):
                    self.c.check_compartments(c)
        loaded = self.c.read_compartments("compartments.json", self.h.root)
        self.assertEqual(loaded, self.config)
        self.assertEqual(loaded.base, self.h.root)
        self.assertEqual(self.c.check_compartments({**self.config, "core": {}})["core"], {})

    def test_core_validation_edge_cases(self):
        cases = {"markers": [{"client": [term]} for term in (" ", "\t", "x\0y", *(
                    "x" + separator + "y" for separator in "\r\n\u2028\u2029\x0b\x0c\x1c\x1d\x1e\x85"), "x\r", *("x" + char + "y" for char in
                    "\t\x1b\x7f\u200b\u200c\u200d\u2060\ufeff"))],
                 "patterns": [[pattern] for pattern in ("", "a*", "^", "(?:x)?")],
                 "files": [["."], ["a/"], ["a//b"], ["a", "./a"], ["a/./b", "a/b"]],
                 "overlay": ["/", "~/", "/tmp/core/"]}
        for key, values in cases.items():
            for value in values:
                config = {**self.config, "core": {**self.config["core"], key: value}}
                with self.subTest(key=key, value=value), self.assertRaisesRegex(
                        self.c.CompartmentConfigError, "invalid core." + key):
                    self.c.check_compartments(config)

    def test_core_check_clean_override_overlay_and_missing(self):
        proc = self.h.crew(self.member, "core-check")
        self.assertEqual((proc.returncode, proc.stdout), (0, "core-check: clean, 2 files\n"), proc.stderr)
        self.overlay.parent.mkdir(parents=True)
        self.overlay.write_text("ClientCo.\n")
        proc = self.h.crew(self.member, "core-check")
        self.assertEqual(proc.returncode, 1)
        self.assertEqual(proc.stdout, f"{self.overlay}:1: marker client\n")
        proc = self.h.crew(self.member, "core-check", "--file", "b.md", "--file", "input.md")
        self.assertEqual((proc.returncode, proc.stdout), (0, "core-check: clean, 2 files\n"), proc.stderr)
        (self.h.root / "a.md").unlink()
        proc = self.h.crew(self.member, "core-check")
        self.assertEqual(proc.returncode, 1)
        self.assertIn("a.md", proc.stderr)

    def test_core_check_hits_are_sorted_and_redacted(self):
        (self.h.root / "a.md").write_text("clientcoast\nClientCo.\nclient-stack/\nSLACK.com/archives/x\nmy therapist\n123456789\nquiet-codename\ngarden site\n")
        (self.h.root / "b.md").write_text("clientco client-stack\n")
        (self.h.root / "blocks").write_text("\n# ignored\nquiet-codename\n")
        proc = self.h.crew(self.member, "core-check", "--file", "b.md", "--file", "a.md", "--block-list", "blocks")
        self.assertEqual(proc.returncode, 1)
        self.assertEqual(proc.stdout.splitlines(), [f"a.md:{n}: {kind}" for n, kind in
                         [(2, "marker client"), (3, "marker client"), (4, "pattern 0"), (5, "personal"),
                          (6, "secret"), (7, "block-list"), (8, "marker p:garden")]] + ["b.md:1: marker client"])
        self.assertIn("core-check: 8 hits in 2 files", proc.stderr)
        for term in ("clientco", "client-stack", "quiet-codename", "my therapist", "123456789", "garden site"):
            self.assertNotIn(term, (proc.stdout + proc.stderr).lower())

    def test_core_requires_config_and_base(self):
        del self.config["core"]
        self.save()
        proc = self.h.crew(self.member, "core-check")
        self.assertEqual(proc.returncode, 1)
        self.assertIn("core-check: no core in compartments.json", proc.stderr)
        self.config["core"] = {"files": ["a.md"]}
        with redirect_stderr(io.StringIO()) as err:
            self.assertEqual(self.c.main(["core-check"], member={**ADA, "compartments": self.config}), 1)
        self.assertIn("base", err.getvalue())

    def test_core_fences_refused_before_open(self):
        fence = self.h.root / "fence"
        fence.mkdir()
        target = fence / "blocked"
        target.write_text("private\n")
        target.chmod(0)
        link = self.h.root / "link"
        link.symlink_to(fence, target_is_directory=True)
        original_open, original_io_open, original_os_open = builtins.open, io.open, os.open
        def guard(fn):
            def call(path, *args, **kwargs):
                if isinstance(path, (str, bytes, os.PathLike)):
                    self.assertFalse(self.c.under(Path(os.fsdecode(path)), fence), "opened fence")
                return fn(path, *args, **kwargs)
            return call
        for path in (target, link / "blocked"):
            for args in (("core-check", "--file", str(path)),
                         ("core-check", "--block-list", str(path))):
                with self.subTest(args=args), patch.object(builtins, "open", guard(original_open)), \
                        patch.object(io, "open", guard(original_io_open)), \
                        patch.object(os, "open", guard(original_os_open)), redirect_stderr(io.StringIO()) as err:
                    self.assertNotEqual(self.c.main(["--member", self.member, *args]), 0)
                self.assertIn("fenced", err.getvalue())

    def terminal(self, *args, answer="y", stdin_tty=True, stdout_tty=True):
        previous = Path.cwd()
        try:
            os.chdir(self.h.root)
            with patch.object(os, "isatty", side_effect=lambda fd: stdin_tty if fd == 0 else stdout_tty), \
                    patch.object(self.c, "confirm_import", return_value=answer.strip().lower() in ("y", "yes")), \
                    patch.object(sys, "stdin", io.StringIO("y\n")), \
                    redirect_stdout(io.StringIO()) as out, redirect_stderr(io.StringIO()) as err:
                code = self.c.main(["--member", self.member, "core-import", *args])
            return code, out.getvalue(), err.getvalue()
        finally:
            os.chdir(previous)

    def test_core_import_fenced_block_list_refused_before_any_open(self):
        self.assert_fenced_import_refused("--block-list")

    def test_core_block_list_ignores_indented_comments(self):
        (self.h.root / "blocks").write_text("  # ignored\n\t# also ignored\n")
        (self.h.root / "input.md").write_text("# ignored\n# also ignored\n")
        proc = self.h.crew(self.member, "core-check", "--file", "input.md", "--block-list", "blocks")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        code, out, err = self.terminal("--from", "input.md", "--block-list", "blocks")
        self.assertEqual(code, 0, err)
        self.assertEqual(self.overlay.read_text(), "# ignored\n# also ignored\n")

    def test_core_non_utf8_inputs_fail_cleanly_without_writes(self):
        for name, command, label in (("input.md", "core-import", "--from"),
                                      ("blocks", "core-import", "--block-list"),
                                      ("blocks", "core-check", "--block-list"),
                                      ("a.md", "core-check", "core file")):
            with self.subTest(command=command, label=label):
                path = self.h.root / name
                path.write_bytes(b"private-\xff")
                if command == "core-import":
                    extra = ("--block-list", "blocks") if label == "--block-list" else ()
                    code, out, err = self.terminal("--from", "input.md", *extra)
                else:
                    extra = ("--block-list", "blocks") if label == "--block-list" else ()
                    proc = self.h.crew(self.member, command, *extra)
                    code, out, err = proc.returncode, proc.stdout, proc.stderr
                self.assertEqual(code, 1)
                self.assertIn(f"{command}: {label} is not UTF-8 text", err)
                self.assertNotIn("Traceback", out + err)
                self.assertNotIn("private-", out + err)
                self.assertIn(out, ("", "y\n") if command == "core-import" else ("",))
                self.assertFalse(self.overlay.parent.exists())
                path.write_text("Keep one source.\n")

    def test_core_non_utf8_overlay_stays_unchanged(self):
        self.overlay.parent.mkdir(parents=True)
        self.overlay.write_bytes(b"private-\xff")
        for command in ("core-check", "core-import"):
            with self.subTest(command=command):
                if command == "core-import":
                    code, out, err = self.terminal("--from", "input.md")
                else:
                    proc = self.h.crew(self.member, command)
                    code, out, err = proc.returncode, proc.stdout, proc.stderr
                self.assertEqual(code, 1)
                self.assertIn(f"{command}: core file is not UTF-8 text", err)
                self.assertNotIn("Traceback", out + err)
                self.assertNotIn("private-", out + err)
                self.assertEqual(self.overlay.read_bytes(), b"private-\xff")
                self.assertEqual(list(self.overlay.parent.iterdir()), [self.overlay])

    def test_core_import_requires_ttys_and_overlay(self):
        for stdin_tty, stdout_tty in ((False, True), (True, False)):
            code, out, err = self.terminal("--from", "input.md", stdin_tty=stdin_tty, stdout_tty=stdout_tty)
            self.assertEqual(code, 1)
            self.assertIn("core-import: run this yourself in a terminal", err)
            self.assertFalse(self.overlay.exists())
        del self.config["core"]["overlay"]
        self.save()
        code, out, err = self.terminal("--from", "input.md")
        self.assertEqual(code, 1)
        self.assertIn("overlay", err)

    def test_core_import_hits_never_write(self):
        for text, kind in (("ClientCo.", "marker client"), ("slack.com/archives", "pattern 0"),
                           ("my therapist", "personal"), ("123456789", "secret"), ("quiet-codename", "block-list")):
            (self.h.root / "input.md").write_text(text + "\n")
            (self.h.root / "blocks").write_text("quiet-codename\n")
            code, out, err = self.terminal("--from", "input.md", "--block-list", "blocks")
            self.assertEqual(code, 1)
            self.assertIn("input.md:1: " + kind, out)
            self.assertNotIn(text, out + err)
            self.assertFalse(self.overlay.exists())

    def test_core_import_confirmation_metadata_and_modes(self):
        source = self.h.root / "chosen.md"
        planted = "unique-import-content-uvwx\n"
        old = "unique-overlay-content-abcd\n"
        source.write_text(planted)
        self.overlay.parent.mkdir(parents=True)
        self.overlay.parent.chmod(0o755)
        self.overlay.write_text(old)
        for answer, expected in (("n", 1), ("y", 0)):
            with self.subTest(answer=answer):
                code, out, err = self.terminal("--from", str(source), answer=answer)
                self.assertEqual(code, expected, err)
                self.assertNotIn(planted.strip(), out + err)
                self.assertNotIn(old.strip(), out + err)
                self.assertIn(f"source: 1 lines, {len(planted.encode())} bytes, sha256 {hashlib.sha256(planted.encode()).hexdigest()[:12]}", out)
                self.assertIn(f"overlay: 1 lines, sha256 {hashlib.sha256(old.encode()).hexdigest()[:12]}", out)
                self.assertIn(str(self.overlay), out)
                self.assertNotIn("[y/N]", out)
                if expected:
                    self.assertIn("core-import: not imported", err)
                    self.assertEqual(self.overlay.read_text(), old)
                    self.assertEqual(self.overlay.parent.stat().st_mode & 0o777, 0o755)
        self.assertEqual(self.overlay.read_text(), planted)
        self.assertEqual(self.overlay.stat().st_mode & 0o777, 0o600)
        self.assertEqual(self.overlay.parent.stat().st_mode & 0o777, 0o700)
        self.assertEqual(list(self.overlay.parent.iterdir()), [self.overlay])

    def test_core_import_dialog_text_and_absent_overlay(self):
        source = self.h.root / "input.md"
        source.write_text("Keep one source.\nKeep it local.\n")
        with patch.object(os, "isatty", return_value=True), \
                patch.object(self.c, "confirm_import", return_value=False) as confirm, \
                patch.object(sys, "stdin") as stdin, \
                redirect_stdout(io.StringIO()) as out, redirect_stderr(io.StringIO()) as err:
            self.assertEqual(self.c.main(["--member", self.member, "core-import", "--from", str(source)]), 1)
        confirm.assert_called_once_with(f"Import 2 lines into {self.overlay}?")
        stdin.readline.assert_not_called()
        self.assertIn("overlay: none\n", out.getvalue())
        self.assertIn("core-import: not imported", err.getvalue())
        self.assertNotIn("Keep one source.", out.getvalue() + err.getvalue())
        self.assertNotIn("Keep it local.", out.getvalue() + err.getvalue())
        self.assertFalse(self.overlay.exists())

    def test_core_import_agent_pty_refused_before_any_open(self):
        for variable in self.agent_vars:
            with self.subTest(variable=variable):
                with tempfile.TemporaryFile() as errors:
                    pid, master = pty.fork()
                    if pid == 0:
                        try:
                            os.environ[variable] = "1"
                            assert os.isatty(0) and os.isatty(1)
                            with patch.object(os, "open", side_effect=AssertionError("opened before refusal")), \
                                    patch.object(builtins, "open", side_effect=AssertionError("opened config")), \
                                    patch.object(io, "open", side_effect=AssertionError("opened content")), \
                                    redirect_stderr(io.StringIO()) as err:
                                code = self.c.main(["--member", self.member, "core-import", "--from", "input.md"])
                            os.write(errors.fileno(), err.getvalue().encode())
                            os._exit(code)
                        except BaseException:
                            os._exit(99)
                    try:
                        try:
                            os.write(master, b"y\n")
                        except OSError as error:
                            if error.errno != errno.EIO:
                                raise
                        _, status = os.waitpid(pid, 0)
                        self.assertEqual(os.waitstatus_to_exitcode(status), 1)
                        errors.seek(0)
                        self.assertIn("core-import: run this yourself in a terminal, not from an agent",
                                      errors.read().decode())
                    finally:
                        os.close(master)
                self.assertFalse(self.overlay.exists())

    def test_core_import_keyboard_interrupt_is_clean(self):
        for seam in ("core_import_file", "confirm_import", "load_member"):
            with self.subTest(seam=seam), patch.object(self.c, seam, side_effect=KeyboardInterrupt):
                try:
                    code, out, err = self.terminal("--from", "input.md") if seam != "confirm_import" else self.interrupted_dialog()
                except KeyboardInterrupt:
                    self.fail("core-import leaked KeyboardInterrupt")
                self.assertEqual(code, 1)
                self.assertIn("core-import: not imported", err)
                self.assertNotIn("Traceback", out + err)
                self.assertFalse(self.overlay.exists())

    def interrupted_dialog(self):
        with patch.object(os, "isatty", return_value=True), \
                patch.object(self.c, "confirm_import", side_effect=KeyboardInterrupt), \
                redirect_stdout(io.StringIO()) as out, redirect_stderr(io.StringIO()) as err:
            code = self.c.main(["--member", self.member, "core-import", "--from", str(self.h.root / "input.md")])
        return code, out.getvalue(), err.getvalue()

    def test_confirm_import_dialog(self):
        self.assertTrue(callable(getattr(self.c, "confirm_import", None)), "missing macOS confirmation")
        text = 'Import 1 lines into /state/"chosen".md?'
        script = 'display dialog "Import 1 lines into /state/\\"chosen\\".md?" buttons {"Cancel", "Import"} default button "Cancel" cancel button "Cancel" with icon caution'
        fake_bin = self.h.root / "fake-bin"
        fake_bin.mkdir()
        fake = fake_bin / "osascript"
        fake.write_text("#!/bin/sh\nprintf 'button returned:Import\\n'\n")
        fake.chmod(0o755)
        trusted = os.stat_result((stat.S_IFREG | 0o755, 0, 0, 1, 0, 0, 0, 0, 0, 0))
        with patch.object(sys, "platform", "darwin"), \
                patch.object(Path, "lstat", autospec=True, return_value=trusted) as check, \
                patch.dict(os.environ, {"PATH": str(self.h.root / "fake-bin")}), \
                patch.object(subprocess, "run") as run:
            for status, output, expected in ((0, "button returned:Import\n", True), (1, "button returned:Import", False),
                                             (0, "button returned:Cancel", False), (0, "", False)):
                run.return_value = subprocess.CompletedProcess([], status, output, "")
                self.assertEqual(self.c.confirm_import(text), expected)
                check.assert_called_with(Path("/usr/bin/osascript"))
                run.assert_called_with(["/usr/bin/osascript", "-e", script], capture_output=True, text=True,
                                       timeout=600, env={"PATH": "/usr/bin:/bin", "HOME": str(TEST_HOME)})
            for error in (subprocess.TimeoutExpired("osascript", 600), OSError("failed")):
                run.side_effect = error
                self.assertFalse(self.c.confirm_import(text))
        with patch.object(sys, "platform", "linux"), patch.object(subprocess, "run") as run:
            self.assertFalse(self.c.confirm_import(text))
            run.assert_not_called()

    def test_confirm_import_refuses_untrusted_executable(self):
        for mode, uid in ((stat.S_IFREG | 0o755, 501), (stat.S_IFDIR | 0o755, 0),
                          (stat.S_IFLNK | 0o777, 0)):
            with self.subTest(mode=mode, uid=uid), patch.object(sys, "platform", "darwin"), \
                    patch.object(Path, "lstat", return_value=os.stat_result((mode, 0, 0, 1, uid, 0, 0, 0, 0, 0))), \
                    patch.object(subprocess, "run") as run:
                self.assertFalse(self.c.confirm_import("Import?"))
                run.assert_not_called()
        with patch.object(sys, "platform", "darwin"), patch.object(Path, "lstat", side_effect=OSError("missing")), \
                patch.object(subprocess, "run") as run:
            self.assertFalse(self.c.confirm_import("Import?"))
            run.assert_not_called()

    def test_core_import_overlay_stays_under_state(self):
        outside = self.h.root / "outside"
        outside.mkdir(mode=0o755)
        link = self.h.root / "state/link"
        link.parent.mkdir()
        link.symlink_to(outside, target_is_directory=True)
        for overlay in (outside / "patterns.md", link / "patterns.md", self.h.root / "state", self.h.root / "state/core"):
            if overlay.name == "core":
                overlay.mkdir()
            self.config["core"]["overlay"] = str(overlay)
            self.save()
            with self.subTest(overlay=overlay):
                code, out, err = self.terminal("--from", "input.md")
                self.assertEqual(code, 1)
                self.assertIn("overlay must be a file inside state_dir", err)
                self.assertEqual(outside.stat().st_mode & 0o777, 0o755)
                self.assertFalse((outside / "patterns.md").exists())

    def test_core_import_rejects_git_and_fenced_overlays(self):
        checkout = self.h.root / "state/checkout"
        checkout.mkdir(parents=True)
        for git_dir in (False, True):
            entry = checkout / ".git"
            if git_dir: entry.mkdir()
            else: entry.write_text("gitdir: elsewhere\n")
            self.config["core"]["overlay"] = str(checkout / "nested/patterns.md")
            self.save()
            code, out, err = self.terminal("--from", "input.md")
            self.assertEqual(code, 1)
            self.assertIn("the overlay must stay out of git and out of fences", err)
            self.assertFalse((checkout / "nested").exists())
            if git_dir: entry.rmdir()
            else: entry.unlink()
        self.config["core"]["overlay"] = str(self.h.root / "fence/patterns.md")
        self.save()
        code, out, err = self.terminal("--from", "input.md")
        self.assertEqual(code, 1)
        self.assertIn("the overlay must stay out of git and out of fences", err)
        self.assertFalse((self.h.root / "fence").exists())

    def test_core_import_single_regular_file(self):
        link = self.h.root / "link"
        link.symlink_to(self.h.root / "input.md")
        large = self.h.root / "large"
        large.write_bytes(b"x" * (256 * 1024 + 1))
        for path in (link, self.h.root, large):
            for option in ("--from", "--block-list"):
                with self.subTest(path=path.name, option=option):
                    args = ("--from", "input.md") if option == "--block-list" else ()
                    code, out, err = self.terminal(*args, option, str(path))
                    self.assertEqual(code, 1)
                    self.assertFalse(self.overlay.exists())

    def test_core_import_fenced_source_refused_before_any_open(self):
        self.assert_fenced_import_refused("--from")

    def assert_fenced_import_refused(self, option):
        fence = self.h.root / "fence"
        fence.mkdir()
        source = fence / "chosen.md"
        source.write_text("A distilled pattern.\n")
        resolved_fence = fence.resolve()
        m = self.c.load_member(self.c.read_member(self.member))
        args = [option, str(source)]
        if option == "--block-list":
            args = ["--from", str(self.h.root / "input.md"), *args]

        def guard(fn):
            def call(path, *args, **kwargs):
                if isinstance(path, (str, bytes, os.PathLike)):
                    path = Path(os.fsdecode(path))
                    self.assertFalse(self.c.under(path, fence) or self.c.under(path, resolved_fence),
                                     "touched a fenced path before refusal")
                return fn(path, *args, **kwargs)
            return call

        with ExitStack() as stack:
            for module, name in ((os, "open"), (os, "stat"), (os, "lstat"), (os, "scandir"),
                                 (os, "listdir"), (builtins, "open"), (io, "open")):
                stack.enter_context(patch.object(module, name, guard(getattr(module, name))))
            # Member loading is covered separately; imports still get no fence probes.
            stack.enter_context(patch.object(self.c, "load_member", return_value=m))
            stack.enter_context(patch.object(os, "isatty", return_value=True))
            confirm = stack.enter_context(patch.object(self.c, "confirm_import", return_value=True))
            out = stack.enter_context(redirect_stdout(io.StringIO()))
            err = stack.enter_context(redirect_stderr(io.StringIO()))
            self.assertEqual(self.c.main(["--member", self.member, "core-import", *args]), 4)
            self.assertIn("fenced", err.getvalue())
            parsed = self.c.parser_for(m, "test").parse_args(["core-import", *args])
            with self.assertRaisesRegex(self.c.Failed, "fenced"):
                self.c.cmd_core_import(m, parsed)
            confirm.assert_not_called()
        self.assertEqual(out.getvalue(), "")
        self.assertFalse(self.overlay.exists())


class CompartmentFilterCommands(unittest.TestCase):
    def setUp(self):
        self.h = Harness()
        self.addCleanup(self.h.dir.cleanup)
        self.config = {"version": 1, "fenced": [], "compartments": {
            "noor": {"folders": ["~/p/noor"], "filters": {
                "personal": "zzoverride", "excluded_folders": "zzexcluded"}},
            "fleet": {"folders": ["~/p/fleet"]}}}
        self.h.write("compartments.json", self.config)
        self.member = self.h.member({**ADA, "compartments": "compartments.json", "filters": {
            **ADA["filters"], "personal": "noor|zzmember", "excluded_folders": "noor|fleet"}})
        sys.path.insert(0, str(SCRIPTS))
        import crew_decisions
        self.c = crew_decisions

    def rows(self, name):
        return [json.loads(line) for line in self.h.read(name).splitlines()]

    def ok(self, *args):
        proc = self.h.crew(self.member, *args)
        self.assertEqual(proc.returncode, 0, proc.stderr)
        return proc

    def merge_records(self, records, out="merged.jsonl"):
        (self.h.root / "input.jsonl").write_text("".join(json.dumps(r) + "\n" for r in records))
        return self.ok("merge", "--in", "input.jsonl", "--out", out)

    def record(self, name, text, **extra):
        return {"id": name, "kind": "message", "timestamp": "2026-09-01T00:00:00Z",
                "project": "p-noor", "text": text, **extra}

    def test_merge_uses_record_compartment_and_always_drops_secrets(self):
        records = [self.record("own", "noor review", compartment="noor", filtered_as="noor"),
                   self.record("unscoped", "noor review"),
                   self.record("other", "noor review", compartment="fleet"),
                   self.record("unknown", "noor review", compartment="unknown"),
                   self.record("invalid", "noor review", compartment=[]),
                   self.record("override", "zzoverride", compartment="noor"),
                   self.record("old", "noor review", compartment="noor"),
                   self.record("mismatch", "noor review", compartment="noor", filtered_as="fleet"),
                   self.record("invalid-stamp", "noor review", compartment="noor", filtered_as=[])]
        records += [self.record("secret-" + str(i), "account 123456789", **extra)
                    for i, extra in enumerate(({}, {"compartment": "noor"}, {"compartment": "fleet"}))]
        proc = self.merge_records(records)
        self.assertEqual([r["id"] for r in self.rows("merged.jsonl")], ["own"])
        self.assertIn("dropped 8 personal records, 3 secret records", proc.stdout)
        config = json.loads(Path(self.member).read_text())
        del config["compartments"]
        self.h.write("member.json", config)
        self.merge_records(records[:1], out="legacy.jsonl")
        self.assertEqual(self.rows("legacy.jsonl"), [])

    def test_merge_only_reuses_override_for_own_mined_records(self):
        config = json.loads(Path(self.member).read_text())
        config["filters"]["personal"] = "zzunrelated"
        config["filters"]["excluded_folders"] = "zzexcluded"
        self.h.write("member.json", config)
        self.h.session(self.c.encode("~/p/noor"), "mixed",
                       said("2026-09-01T00:00:00Z", "zzmember from elsewhere", cwd="~/p/other"),
                       said("2026-09-01T00:01:00Z", "zzmember own review", cwd="~/p/noor"))
        self.ok("mine", "--projects", str(self.h.projects), "--out", "mined.jsonl")
        mined = self.rows("mined.jsonl")
        self.assertEqual(len(mined), 2)
        self.assertEqual([r["compartment"] for r in mined], ["noor", "noor"])
        config["filters"]["personal"] = "zzunrelated|zzmember"
        self.h.write("member.json", config)
        self.ok("merge", "--in", "mined.jsonl", "--out", "merged.jsonl")
        self.assertEqual([r["text"] for r in self.rows("merged.jsonl")], ["zzmember own review"])
        self.assertNotIn("filtered_as", mined[0])
        self.assertEqual(mined[1]["filtered_as"], "noor")

    def test_private_personal_addition_reaches_mine_override(self):
        self.h.session(self.c.encode("~/p/noor"), "own",
                       said("2026-09-01T00:00:00Z", "noor zzprivate", cwd="~/p/noor"),
                       said("2026-09-01T00:01:00Z", "noor zzoverride", cwd="~/p/noor"),
                       said("2026-09-01T00:02:00Z", "noor keep this queue", cwd="~/p/noor"))
        self.ok("mine", "--projects", str(self.h.projects), "--out", "baseline.jsonl")
        self.assertEqual([r["text"] for r in self.rows("baseline.jsonl")],
                         ["noor zzprivate", "noor keep this queue"])
        self.h.write("private.json", {"filters": {"personal": "zzprivate"}})
        self.ok("mine", "--projects", str(self.h.projects), "--out", "private.jsonl")
        self.assertEqual([r["text"] for r in self.rows("private.jsonl")], ["noor keep this queue"])

    def test_private_personal_addition_reaches_merge_override(self):
        records = [self.record("private", "noor zzprivate", compartment="noor", filtered_as="noor"),
                   self.record("override", "zzoverride", compartment="noor", filtered_as="noor"),
                   self.record("safe", "noor keep this queue", compartment="noor", filtered_as="noor")]
        self.merge_records(records, out="baseline.jsonl")
        self.assertEqual([r["id"] for r in self.rows("baseline.jsonl")], ["private", "safe"])
        self.h.write("private.json", {"filters": {"personal": "zzprivate"}})
        self.merge_records(records)
        self.assertEqual([r["id"] for r in self.rows("merged.jsonl")], ["safe"])

    def test_private_excluded_addition_reaches_mine_override(self):
        home = self.h.root / "home"
        for child in ("zzprivate", "zzexcluded"):
            (home / "p/noor" / child).mkdir(parents=True)
        with patch.dict(os.environ, {"HOME": str(home)}), patch.object(sys.modules[__name__], "TEST_HOME", home):
            for suffix in ("", "/zzprivate", "/zzexcluded"):
                self.h.session(self.c.encode("~/p/noor" + suffix), "own" + suffix.replace("/", "-"),
                               said("2026-09-01T00:00:00Z", "noor keep this queue", cwd="~/p/noor"))
            self.ok("mine", "--projects", str(self.h.projects), "--out", "baseline.jsonl")
            self.assertEqual([r["project"] for r in self.rows("baseline.jsonl")], ["p-noor", "p-noor-zzprivate"])
            self.h.write("private.json", {"filters": {"excluded_folders": "zzprivate"}})
            self.ok("mine", "--projects", str(self.h.projects), "--out", "private.jsonl")
            self.assertEqual([r["project"] for r in self.rows("private.jsonl")], ["p-noor"])

    def test_folder_compartment_distinguishes_siblings_from_descendants(self):
        home = self.h.root / "home"
        root = home / "p/noor"
        for child in ("sub", "x", "link"):
            (root / child).mkdir(parents=True)
        (home / "p/noor-x").mkdir()
        (home / "p/noor-y").mkdir()
        (home / "p/noor-note").touch()
        (home / "p/noor-link").symlink_to(root / "sub", target_is_directory=True)
        (root / "ln").symlink_to(root / "sub", target_is_directory=True)
        with patch.dict(os.environ, {"HOME": str(home)}):
            compartments = self.c.read_compartments("compartments.json", self.h.root)
            for suffix, expected in (("", "noor"), ("/sub", "noor"), ("/sub/deeper", "noor"),
                                     ("-old", "p:p-noor-old"), ("-x", "p:p-noor-x"),
                                     ("-y", "p:p-noor-y"),
                                     ("-x/sub", "p:p-noor-x-sub"), ("-note", "p:p-noor-note"),
                                     ("-link", "p:p-noor-link"), ("/ln", "p:p-noor-ln"),
                                     ("/submarine", "p:p-noor-submarine"),
                                     ("/.claude/worktrees/a", "noor"),
                                     ("-x/.claude/worktrees/a", "p:p-noor-x")):
                with self.subTest(suffix=suffix):
                    self.assertEqual(self.c.folder_compartment(compartments, self.c.encode(str(root) + suffix)),
                                     expected)
            compartments["compartments"]["fleet"]["folders"] = ["~/p"]
            compartments = self.c.check_compartments(compartments)
            self.assertEqual(self.c.folder_compartment(compartments, self.c.encode(home / "p/noor-x")), "fleet")

    def test_folder_compartment_never_lists_declared_link_into_fence(self):
        home = self.h.root / "home"
        secret = home / "secret"
        (secret / "inner").mkdir(parents=True)
        root = home / "q/noor"
        root.parent.mkdir()
        root.symlink_to(secret, target_is_directory=True)
        self.config["fenced"] = ["~/secret"]
        self.config["compartments"]["noor"]["folders"] = ["~/q/noor"]
        with patch.dict(os.environ, {"HOME": str(home)}):
            compartments = self.c.check_compartments(self.config)
            with patch.object(os, "scandir", wraps=os.scandir) as scan:
                result = self.c.folder_compartment(compartments, self.c.encode(root / "inner"))
                self.assertFalse(any(Path(call.args[0]).resolve().is_relative_to(secret.resolve())
                                     for call in scan.call_args_list))
                self.assertEqual(result, "p:q-noor-inner")
                self.assertIsNone(compartments._folder_children[root])

    def test_folder_compartment_never_lists_parent_link_into_fence(self):
        home = self.h.root / "home"
        root = home / "q/noor"
        (root / "inner").mkdir(parents=True)
        secret = home / "secret"
        secret.mkdir()
        self.config["fenced"] = ["~/secret"]
        self.config["compartments"]["noor"]["folders"] = ["~/q/noor"]
        with patch.dict(os.environ, {"HOME": str(home)}):
            compartments = self.c.check_compartments(self.config)
            # Keep inside evidence from before the parent became a fenced link.
            self.c.folder_children(compartments, root)
            root.parent.rename(home / "original")
            root.parent.symlink_to(secret, target_is_directory=True)
            with patch.object(os, "scandir", wraps=os.scandir) as scan:
                result = self.c.folder_compartment(compartments, self.c.encode(root / "inner"))
                self.assertFalse(any(Path(call.args[0]).resolve().is_relative_to(secret.resolve())
                                     for call in scan.call_args_list))
                self.assertEqual(result, "p:q-noor-inner")
                self.assertIsNone(compartments._folder_children[root.parent])

    def test_folder_compartment_caches_unsafe_resolution_as_unavailable(self):
        home = self.h.root / "home"
        root = home / "p/noor"
        (root / "inner").mkdir(parents=True)
        with patch.dict(os.environ, {"HOME": str(home)}):
            for error in (OSError, ValueError, RecursionError):
                with self.subTest(error=error.__name__):
                    compartments = self.c.check_compartments(self.config)
                    with patch.object(self.c, "safe_resolve", side_effect=error) as resolve, \
                            patch.object(os, "scandir", wraps=os.scandir) as scan:
                        for _ in range(2):
                            self.assertEqual(self.c.folder_compartment(compartments, self.c.encode(root / "inner")),
                                             "p:p-noor-inner")
                        scan.assert_not_called()
                        resolve.assert_called_once_with(compartments, root, os.getcwd())
                        self.assertIsNone(compartments._folder_children[root])

    def test_folder_compartment_keeps_unfenced_real_subfolder(self):
        home = self.h.root / "home"
        root = home / "p/noor"
        (root / "inner").mkdir(parents=True)
        with patch.dict(os.environ, {"HOME": str(home)}):
            compartments = self.c.check_compartments(self.config)
            self.assertEqual(self.c.folder_compartment(compartments, self.c.encode(root / "inner")), "noor")

    def test_folder_compartment_skips_unreadable_parent(self):
        home = self.h.root / "home"
        root = home / "p/noor"
        (root / "sub").mkdir(parents=True)
        parent = root.parent
        self.addCleanup(parent.chmod, 0o700)
        with patch.dict(os.environ, {"HOME": str(home)}):
            compartments = self.c.read_compartments("compartments.json", self.h.root)
            parent.chmod(0o000)
            self.assertEqual(self.c.folder_compartment(compartments, self.c.encode(root / "sub")), "p:p-noor-sub")

    def test_folder_compartment_requires_parent_listing_even_with_inside_evidence(self):
        home = self.h.root / "home"
        root = home / "p/noor"
        (root / "sub").mkdir(parents=True)
        scan = os.scandir

        def guarded(path):
            if Path(path) == root.parent:
                raise PermissionError
            return scan(path)

        with patch.dict(os.environ, {"HOME": str(home)}):
            compartments = self.c.read_compartments("compartments.json", self.h.root)
            with patch.object(os, "scandir", side_effect=guarded):
                self.assertEqual(self.c.folder_compartment(compartments, self.c.encode(root / "sub")),
                                 "p:p-noor-sub")

    def test_folder_compartment_requires_readable_inside_evidence(self):
        home = self.h.root / "home"
        root = home / "p/noor"
        root.mkdir(parents=True)
        with patch.dict(os.environ, {"HOME": str(home)}):
            for error in (PermissionError, FileNotFoundError):
                with self.subTest(error=error.__name__), patch.object(os, "scandir", side_effect=error):
                    compartments = self.c.read_compartments("compartments.json", self.h.root)
                    self.assertEqual(self.c.folder_compartment(compartments, self.c.encode(root / "sub")),
                                     "p:p-noor-sub")

    def test_folder_compartment_caches_directory_listings_per_map(self):
        home = self.h.root / "home"
        root = home / "p/noor"
        for child in ("a", "b"):
            (root / child).mkdir(parents=True)
        with patch.dict(os.environ, {"HOME": str(home)}):
            compartments = self.c.read_compartments("compartments.json", self.h.root)
            with patch.object(os, "scandir", wraps=os.scandir) as scan:
                for child in ("a", "b"):
                    self.assertEqual(self.c.folder_compartment(compartments, self.c.encode(root / child)), "noor")
                paths = [Path(call.args[0]) for call in scan.call_args_list]
                self.assertEqual(paths.count(root), 1)
                self.assertEqual(paths.count(root.parent), 1)
            # A new map must not inherit the prior member's cached evidence.
            (root / "a").rmdir()
            fresh = self.c.read_compartments("compartments.json", self.h.root)
            self.assertEqual(self.c.folder_compartment(fresh, self.c.encode(root / "a")), "p:p-noor-a")

    def test_folders_text_and_json_use_the_same_exclusion_as_mine(self):
        noor = self.c.encode("~/p/noor")
        fleet = self.c.encode("~/p/fleet")
        self.h.session(noor, "own", said("2026-09-01T00:00:00Z", "noor keep this queue", cwd="~/p/noor"))
        self.h.session(fleet, "other", said("2026-09-01T00:00:00Z", "keep this queue", cwd="~/p/fleet"))
        self.ok("mine", "--projects", str(self.h.projects), "--out", "mined.jsonl")
        self.assertEqual([r["compartment"] for r in self.rows("mined.jsonl")], ["noor"])
        for private, noor_state in ((False, "mined"), (True, "excluded")):
            with self.subTest(private=private):
                if private:
                    self.h.write("private.json", {"filters": {"excluded_folders": "noor"}})
                text = self.ok("folders", "--projects", str(self.h.projects)).stdout
                self.assertIn(f"{noor_state}\t1\tp-noor\t{noor}\n", text)
                self.assertIn(f"excluded\t1\tp-fleet\t{fleet}\n", text)
                rows = json.loads(self.ok("folders", "--projects", str(self.h.projects), "--json").stdout)
                self.assertEqual({r["compartment"]: r["state"] for r in rows},
                                 {"noor": noor_state, "fleet": "excluded"})

    def test_round_keeps_member_filter_with_compartment_override_loaded(self):
        self.h.write("questions.json", {"questions": [
            {"n": n, "question": "Which review order?", "options": [{"label": "Oldest"}, {"label": "Newest"}]}
            for n in (1, 2)]})
        self.h.write("answers.json", {"answered": "2026-09-01", "answers": {
            "1": {"own_words": "noor review"}, "2": {"own_words": "keep one queue"}}})
        proc = self.ok("round", "--name", "sample", "--questions", "questions.json",
                       "--answers", "answers.json", "--out", "round.jsonl")
        self.assertEqual([r["own_words"] for r in self.rows("round.jsonl")], ["keep one queue"])
        self.assertEqual(self.rows("round.jsonl")[0]["project"], "round-sample")
        self.assertNotIn("compartment", self.rows("round.jsonl")[0])
        self.assertIn("dropped 1 personal records, 0 secret records", proc.stdout)


if __name__ == "__main__":
    unittest.main()
