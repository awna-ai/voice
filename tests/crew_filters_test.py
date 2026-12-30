#!/usr/bin/env python3
"""The personal and secret filters find a phrase that formatting or a line wrap breaks (invented phrases only)."""
import json
import re
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
sys.dont_write_bytecode = True
sys.path.insert(0, str(REPO / "scripts"))
import crew_decisions as crew  # noqa: E402

TEMPLATE = json.loads((REPO / "crew/_template/member.json").read_text())["filters"]
FIXTURES = REPO / "builder/ingest/tests/fixtures"
NEVER = "never-this-sentinel"


def member(personal=NEVER, secret=NEVER, **extra):
    config = {"name": "Ada", "slug": "ada", "principal": "Sam", "principal_slug": "sam", "mark_word": "ada",
              "state_dir": "/nonexistent-state", "codebook": {}, "filters": {
                  "excluded_folders": "^-private-", "personal": personal, "secret": secret,
                  "pasted_prefixes": ["You are "]}, **extra}
    return crew.load_member(config)


def kind(m, text):
    return crew.privacy(m, {"kind": "message", "text": text, "context": ""})


FOUND = [("maple orchard", text) for text in (
    "maple\norchard", "maple\r\norchard", "maple\rorchard", "maple\torchard", "maple  orchard",
    "maple\u00a0orchard", "maple\u2028orchard", "**maple** orchard", "_maple orchard_", "> maple\n> orchard",
    "maple orch-\nard", "ma\u200bple orchard", "maple orch\u00ad-\nard", "maple orch\u00ad\nard",
    "maple\u200bor\u200bchard", "ｍａｐｌｅ ｏｒｃｈａｒｄ", "maple" + " " * 5000 + "orchard",
    *(f"maple{hidden}or{hidden}chard" for hidden in "\u2800\ufff9\U0001bca0\U000e0080"))]
FOUND += [
    ("x-ray results", "x-**ray** results"), ("x-ray results", "**x**-ray results"),
    ("x-ray results", "x-ray - results"), ("x-ray results", "x-\nray res-\nults"),
    ("c# lessons", "c**#** lessons"), ("c# lessons", "c\\# lessons"),
    ("blue/green house", "blue/**green** house"), ("blue/green house", "blue/\ngreen house"),
    ("garden_club dues", "garden\\_club dues"), (r"ops \| legal review", "ops | legal **review**"),
    ("robin's notes", "robin’s notes"), ("robin’s notes", "robin's\nnotes"), (r"\bmy doctor\b", "_my doctor_"),
    ("x–ray", "x-**ray**"), ("my(?: old)? orchard", "my **old** orchard"), ("[^]]maple orchard", "xmaple\norchard"),
    ("maple[. ]+orchard", "maple. **orchard**"), ("maple[. ]{1,3}orchard", "maple. **orchard**"),
    ("maple[/ ]+orchard", "maple/ **orchard**"), ("credit[ _-]card number", "credit_card\nnumber"),
    ("maple[ *]orchard day", "maple*orchard\nday"), ("plan 9 2024 budget", "plan 9\n2024 budget"),
    (r"participant #?\d+", "participant\n4"), (r"participant #?\d+", "participant **#4**"),
    ("room #?4 key", "room\n4 key"), ("maple ?(?:#4|day)", "maple\nday"), ("a (?:#4|)$", "a\n"),
    ("24/7 clinic", "24/\n7 clinic"), ("24/7 clinic", "24\\/7 clinic"), ("12-14 maple street", "12-\n14 maple street"),
    ("9 #4", "9 **#4**"), ("2-/7", "2-\n/7"), (r"\b(?:maple orchard|\d{9})\b", "maple\norchard"),
    (r"(?:mrn|#) ?\d{6}", "**mrn** 123456"), ("(?:big )?maple orchard", "maple\norchard"),
    (r"room \d+(?: ?b)?", "**room** 12"), (r"maple \B#4", "maple **#4**"), ("a {0}?b", "a **b")]
CLEAN = [
    ("x-ray results", "x-ray/results"), ("plan 9 2024 budget", "plan 9/2024 budget"),
    ("maple orchard", "maple big orchard"), ("maple orchard", "maples orchard"), ("maple orchard", "maple\n\norchard"),
    (r"\bmy_?doctor\b", "my_doctor_name"), (r"\btoken\b", "token_count"), (r"\d{3}[-. ]\d{4}", "123/**4567"),
    ("a[ -/]b", "a’b"), ("-----BEGIN", "-----\nBegin by installing"), ("-----BEGIN", "|-----|Begin|"),
    ("room #?4 key", "room\n#4 key"), ("maple ?(?:#4|day)", "maple\n#4"), (r"maple \B#4", "maple\n#4"),
    (r"\b123 \d{4}\b", "123\t4567"),
    (r"(?:\+?1[-. ]?)?\(?\d{3}\)?[-. ]?\d{3}[-. ]?\d{4}", "512\t640\t1024")]
TEMPLATE_CLEAN = [
    "Order 1234\n5678 trees", "Order 1234\r\n5678 trees", "We briefed the participant\n\n## 3 Results",
    "each participant\n- 3 sessions", "| Sessions per participant | 12 |", "| Subject | Number |",
    "The subject\n\nNumber of trials: 4", "## Tax\n\nReturn the form", "- child\n- support", "| my | partner |",
    "per participant / 3 visits", "credit_card", "participant_id", "docs/bank/account.md",
    "https://example.com/my/family", "512\t640\t1024", "123–45–6789", "We briefed the participant\n#3 is next"]
TEMPLATE_FOUND = [
    ("credit-card", "personal"), ("credit\ncard", "personal"), ("**credit** card", "personal"),
    ("my\npartner", "personal"), ("sorted by patient\nID, then by date.", "secret"),
    ("participant\nnumber 12", "secret"), ("> the student\n> number is on the form", "secret"),
    ("**Participant** #4", "secret")]


class EveryReader(unittest.TestCase):
    """Each place crew_decisions.py searches a filter reads past formatting."""

    def test_a_record_is_dropped_however_the_phrase_is_formatted(self):
        for pattern, text in FOUND:
            m = member(personal=pattern)
            for prefix, line in (("", 1), ("clean\nclean\nclean\n", 4)):
                with self.subTest(pattern=pattern, text=text[:40], line=line):
                    self.assertEqual(kind(m, prefix + text), "personal")
                    self.assertEqual(crew.privacy_lines(m, prefix + text), [(line, "personal")])

    def test_unrelated_words_and_numbers_stay_clean(self):
        for pattern, text in CLEAN:
            with self.subTest(pattern=pattern, text=text):
                m = member(personal=pattern)
                self.assertIsNone(kind(m, text))
                self.assertEqual(crew.privacy_lines(m, text), [])
        m = member(personal=TEMPLATE["personal"], secret=TEMPLATE["secret"])
        for text in TEMPLATE_CLEAN:
            with self.subTest(text=text):
                self.assertIsNone(kind(m, text))
                self.assertEqual(crew.privacy_lines(m, text), [])

    def test_the_templates_filters_read_past_formatting(self):
        m = member(personal=TEMPLATE["personal"], secret=TEMPLATE["secret"])
        for text, expected in TEMPLATE_FOUND:
            with self.subTest(text=text):
                self.assertEqual(kind(m, text), expected)

    def test_secret_wins_over_personal_in_either_reading(self):
        m = member(personal="maple orchard", secret="cobalt lantern")
        self.assertEqual(kind(m, "maple orchard cobalt\nlantern"), "secret")
        self.assertEqual(crew.privacy_lines(m, "maple orchard cobalt\nlantern"), [(1, "secret")])
        self.assertEqual(crew.privacy_lines(m, "cobalt lantern maple\norchard"), [(1, "secret")])
        self.assertEqual(crew.privacy_lines(m, "**\n> maple orchard"), [(2, "personal")])
        self.assertEqual(crew.privacy_lines(m, "maple\norchard\n\ncobalt\nlantern\nmaple *orchard*"),
                         [(1, "personal"), (4, "secret"), (6, "personal")])

    def test_a_compartments_own_personal_filter_reads_past_formatting(self):
        m = member(compartments={"version": 1, "fenced": [], "compartments": {
            "alpha": {"folders": ["~/projects/alpha"], "filters": {"personal": "maple orchard"}}}})
        personal = crew.mining_filter(m, "alpha", "personal")
        record = {"kind": "message", "text": "maple\norchard", "context": ""}
        self.assertEqual(crew.privacy(m, record, personal=personal), "personal")
        self.assertIsNone(crew.privacy(m, record))

    def test_a_core_file_is_checked_past_formatting(self):
        rules = crew.core_rules(member(personal="maple orchard"), {}, None, "core-check")
        self.assertEqual(crew.core_hits([("notes.md", "clean\n> maple\n> orchard\nmaple orchard\n")], rules),
                         ["notes.md:2: personal", "notes.md:4: personal"])
        # Lines count as the rest of the check counts them, a form feed included.
        self.assertEqual(crew.core_hits([("notes.md", "one\x0ctwo\nmaple\norchard")], rules), ["notes.md:3: personal"])
        self.assertEqual(crew.core_hits([("notes.md", "maple\n\norchard")], rules), [])

    def test_the_privacy_check_names_the_line_where_a_wrapped_phrase_starts(self):
        with tempfile.TemporaryDirectory() as temp:
            folder = Path(temp)
            config = json.loads((REPO / "crew/_template/member.json").read_text())
            config["filters"]["personal"] = "maple orchard"
            (folder / "member.json").write_text(json.dumps(config))
            (folder / "notes.md").write_text("clean\nclean\n> maple\n> orchard")
            for args in (["init", "-q"], ["add", "member.json", "notes.md"]):
                subprocess.run(["git", "-C", str(folder), *args], check=True)
            run = subprocess.run([sys.executable, str(REPO / "scripts/crew_decisions.py"), "--member",
                                  str(folder / "member.json"), "privacy-check", str(folder)],
                                 capture_output=True, text=True)
        self.assertEqual(run.returncode, 1, run.stderr)
        self.assertIn("notes.md:3 (personal)", run.stdout + run.stderr)
        self.assertNotIn("orchard", run.stdout + run.stderr)


if __name__ == "__main__":
    unittest.main()
