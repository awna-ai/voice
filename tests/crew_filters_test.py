#!/usr/bin/env python3
"""The personal and secret filters find a phrase that formatting or a line wrap breaks (invented phrases only)."""
import itertools
import json
import random
import re
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path
from unittest.mock import patch

REPO = Path(__file__).resolve().parent.parent
sys.dont_write_bytecode = True
sys.path.insert(0, str(REPO / "scripts"))
import crew_decisions as crew  # noqa: E402
import crew_filters as filters  # noqa: E402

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
    ("maple[/ ]+orchard", "maple/ **orchard**"),
    ("maple[. ]+orchard", "**maple** " + ". " * 9 + "." * 200 + " **orchard**"),
    (r"maple[\s.]+orchard", "**maple**.\n\n> orchard"), ("credit[ _-]card number", "credit_card\nnumber"),
    ("maple[ *]orchard day", "maple*orchard\nday"), ("plan 9 2024 budget", "plan 9\n2024 budget"),
    (r"participant #?\d+", "participant\n4"), (r"participant #?\d+", "participant **#4**"),
    ("room #?4 key", "room\n4 key"), ("maple ?(?:#4|day)", "maple\nday"), ("a (?:#4|)$", "a\n"),
    ("24/7 clinic", "24/\n7 clinic"), ("24/7 clinic", "24\\/7 clinic"), ("12-14 maple street", "12-\n14 maple street"),
    ("9 #4", "9 **#4**"), ("2-/7", "2-\n/7"), (r"\b(?:maple orchard|\d{9})\b", "maple\norchard"),
    (r"(?:mrn|#) ?\d{6}", "**mrn** 123456"), ("(?:big )?maple orchard", "maple\norchard"),
    (r"room \d+(?: ?b)?", "**room** 12"), (r"allerg(?:y|ies)[\s:]*maple", "Allergies:\n- Maple"),
    (r"maple[\s.]+orchard", "maple.\n\n- orchard"), (r"maple[\s|]+orchard", "| maple |\n|---|\n| orchard |"),
    (r"maple \B#4", "maple **#4**"), ("a {0}?b", "a **b")]
CLEAN = [
    ("x-ray results", "x-ray/results"), ("plan 9 2024 budget", "plan 9/2024 budget"),
    ("maple orchard", "maple big orchard"), ("maple orchard", "maples orchard"), ("maple orchard", "maple\n\norchard"),
    (r"\bmy_?doctor\b", "my_doctor_name"), (r"\btoken\b", "token_count"), (r"\d{3}[-. ]\d{4}", "123/**4567"),
    ("a[ -/]b", "a’b"), ("-----BEGIN", "-----\nBegin by installing"), ("-----BEGIN", "|-----|Begin|"),
    ("room #?4 key", "room\n#4 key"), ("maple ?(?:#4|day)", "maple\n#4"),
    ("maple[. ]+orchard", "maple_orchard"), ("maple[. ]+orchard", "maple.\n\norchard"),
    ("maple[. ]+orchard", "maple > orchard"),
    ("maple[. ]+orchard", "maple\n- orchard"),
    (r"maple[\s.]+orchard", "maple.\n\n# orchard"), (r"maple[\s*]+orchard", "maple / orchard"),
    ("maple[. ]?#4", "maple.\n#4"), (r"maple \B#4", "maple\n#4"),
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
                                  str(folder / "member.json"), "privacy-check", "--dir", str(folder)],
                                 capture_output=True, text=True)
        self.assertEqual(run.returncode, 1, run.stderr)
        self.assertIn("notes.md:3 (personal)", run.stdout + run.stderr)
        self.assertNotIn("orchard", run.stdout + run.stderr)


class LooserPattern(unittest.TestCase):
    """The rewrite itself: the same as Rust's, and safe to run in Python."""
    rows = json.loads((FIXTURES / "loose_patterns.json").read_text())

    def test_the_shared_table(self):
        self.assertGreaterEqual(len(self.rows), 25)
        for row in self.rows:
            with self.subTest(pattern=row["pattern"]):
                self.assertEqual(filters.loosen(row["pattern"]), row["loose"])

    def test_a_filter_python_takes_has_a_looser_form_python_takes(self):
        compiled = 0
        for row in self.rows:
            try:
                re.compile(row["pattern"])
            except re.error:  # written for Rust alone, such as \z
                continue
            with self.subTest(pattern=row["pattern"]):
                compiled += 1
                self.assertEqual(filters.Filter(row["pattern"])._looser() is not False, row["loose"] is not None)
        self.assertGreater(compiled, 50)

    def test_the_hidden_characters_are_rusts(self):
        source = (REPO / "builder/ingest/src/anonymize.rs").read_text()
        ranges = source.split("const INVISIBLE", 1)[1].split("];", 1)[0]
        self.assertEqual(filters.INVISIBLE, tuple(
            (int(low, 16), int(high, 16)) for low, high in re.findall(r"\((0x[0-9a-f]+), (0x[0-9a-f]+)\)", ranges)))
        source = (REPO / "builder/ingest/src/filters/loose.rs").read_text()
        ranges = source.split("matches!(c, '\\u{2800}'", 1)[1].split(")", 1)[0]
        self.assertEqual(filters.ALSO_HIDDEN, ((0x2800, 0x2800), *(
            (int(low, 16), int(high, 16)) for low, high in re.findall(r"u\{(\w+)\}'\.\.='\\u\{(\w+)\}", ranges))))

    def test_the_plain_copy(self):
        text = "a\r\nb\rc\x0bd\x0ce\x85f\u2028g\u2029\n\t\u00a0‘’ʼ‐‑‒–—―−！Ａｚ９"
        self.assertEqual(filters.plain(text), "a\nb\rc\rd\re\rf\rg\r\n  '''-------!Az9")
        for hidden in "\x00\x01\x1b\x1c\x7f\x9f\u00ad\u200b\u2800\ufff9\U0001bca3\U000e0080\U000e01ef":
            self.assertEqual(filters.plain(hidden), filters.HIDDEN, ascii(hidden))
        self.assertEqual(filters.plain("unchanged\nwords é 語"), "unchanged\nwords é 語")

    def test_a_long_run_is_cut_and_a_short_one_is_not(self):
        self.assertEqual(filters._plain("a" + "-" * 40 + "b--\n\n" + "c" * 40), "a--------b--\n\n" + "c" * 40)

    def test_the_fast_pieces_accept_what_the_shared_pieces_accept(self):
        fast, shared = filters.FAST, filters.SHARED
        texts = ["".join(t) for n in range(7) for t in itertools.product(" \x01-*\n>", repeat=n)]
        for name in ("word", "mark", "gap", "inline_gap"):
            new, old = re.compile(getattr(fast, name)), re.compile(getattr(shared, name))
            self.assertEqual([t for t in texts if bool(new.fullmatch(t)) != bool(old.fullmatch(t))], [], name)
        new, old = (re.compile(junk.mark + junk.mark_wrap) for junk in (fast, shared))
        self.assertEqual([t for t in texts if bool(new.fullmatch(t)) != bool(old.fullmatch(t))], [], "mark_wrap")

    def test_a_repeated_class_loses_nothing_the_shared_gap_takes(self):
        texts = ["".join(t) for n in range(6) for t in itertools.product(" \x01-*\n>_.", repeat=n)]
        for name in ("[. ]", r"[\s.]", r"[\s_-]", "[-_. ]", r"[\n.]", "[> ]", r"[\s>.]", "[* ]", r"[ \\]"):
            for inline in (False, True):
                new, old = (re.compile(junk.class_gap(name, inline)) for junk in (filters.FAST, filters.SHARED))
                # More line breaks than the bound are Rust's alone.
                self.assertEqual([t for t in texts if t.count("\n") <= filters.CLASS_WRAPS and old.fullmatch(t)
                                  and not new.fullmatch(t)], [], (name, inline))
        gap = re.compile(filters.FAST.class_gap(r"[\s.]", False))
        self.assertEqual([bool(gap.fullmatch("\n" * n)) for n in range(5)], [False, True, True, True, False])

    def test_the_fast_pattern_finds_what_the_shared_pattern_finds(self):
        pick = random.Random(0x91b)
        patterns = ["ab", "a b", "a  b", "a-b", "a(?: b)? a", "a(?:b?)a", r"\bab\b", "a[. ]+b", "a #?4", "a (?:#4|b)",
                    "a(?:b|)-b", "(?:ab)+ b", "ab a|-a", r"a[\s.]?[-. ]*b"]
        pairs = []
        for pattern in patterns:
            fast = filters.Filter(pattern)._looser()
            pairs.append((pattern, fast, re.compile(filters.loosen(pattern), re.I)))
        found = 0
        for _ in range(4000):
            text = "".join(pick.choice("aabb  --**\x01\x01\n\n>_`.#4") for _ in range(pick.randrange(4, 14)))
            for pattern, fast, shared in pairs:
                expected = shared.search(text) is not None
                found += expected
                if "[" in pattern and not expected:
                    continue  # a class's own marks may stand anywhere in Python's gap, so it finds a little more
                self.assertEqual((fast.search(text) is not None, filters._loose_lines(fast, text)),
                                 (expected, filters._loose_lines(shared, text)), (pattern, text))
        self.assertGreater(found, 2000)

    def test_nothing_the_filter_as_written_finds_is_lost(self):
        pick = random.Random(0x91b)
        words = ["maple orchard", "maple\norchard", "orchard\nmaple", "mydoctor", "my_doctor", "123-4567", "c# lessons",
                 "x-ray results", "password", "token", "my doctor", "participant 9", "Order 1234\n5678 trees", "clean",
                 "**maple** orchard", "account number", "TOKEN", "-----BEGIN", "~" * 90,
                 "maple\torchard"]
        texts = ["".join(pick.choice(words) + pick.choice("\n ") for _ in range(8)) for _ in range(500)]
        for pattern in (TEMPLATE["personal"], TEMPLATE["secret"], "maple orchard", r"\bmy_?doctor\b", "passw(or)?d",
                        r"\d{3}[-. ]\d{4}", "(?x) my doctor", r"maple\norchard|orchard\nmaple", "(?s)maple.*orchard",
                        "~{80}", r"maple\torchard",
                        "(?=maple)maple orchard"):
            written, both = re.compile(pattern, re.I), filters.Filter(pattern)
            for text in texts:
                lines = {text.count("\n", 0, match.start()) + 1 for match in written.finditer(text)}
                self.assertLessEqual(lines, both.lines(text), (pattern, text))
                self.assertTrue(not lines or both.search(text), (pattern, text))

    def test_a_filter_without_a_looser_form_still_reads_as_written(self):
        for pattern in ("(?x) my doctor", "(?=my)mydoctor", r"(my)doctor\b(?<!\1)"):
            self.assertIsNone(filters.loosen(pattern))
            self.assertEqual(filters.Filter(pattern).lines("clean\nmydoctor"), {2}, pattern)
        # One alternative that can't be loosened leaves the others: a member's public and private filters are joined.
        joined = filters.Filter("(?:maple orchard)|(?:(?=x)x y)")
        self.assertEqual(joined.lines("maple\norchard x\ny x y"), {1, 3})

    def test_a_looser_alternative_python_refuses_leaves_the_others(self):
        for parts, found in ((["maple", "(bad"], {1}), (["(bad"], set())):
            with patch.object(filters, "loosen_alternatives", return_value=parts):
                self.assertEqual(filters.Filter("never this").lines("maple"), found)

    def test_a_vowel_sign_is_part_of_its_word(self):
        self.assertIn(filters.SHARED.word + "\u0941", filters.loosen("\u0915\u0941\u0932"))

    def test_a_match_that_starts_in_a_gap_is_on_its_phrases_line(self):
        self.assertEqual(filters.Filter(r"\s+maple orchard").lines("clean\nmaple\norchard"), {2})
        self.assertEqual(filters.Filter(r"\s+").lines("\n"), {1})

    def test_a_long_match_is_not_searched_again_from_each_of_its_lines(self):
        self.assertEqual(filters.Filter("(?s)maple.*orchard").lines("maple\n" * 8192 + "orchard"), {1})

    def test_a_long_run_of_junk_takes_no_time(self):
        """Processor time, so a busy computer doesn't matter. The shared pattern would not end on most of these."""
        def fill(start, unit):
            return (start + unit * 65536)[:65536]
        texts = [fill("maple", unit) for unit in ("-", "*", "\u200b", " ", "\u200b-", "* -\u200b_", "\u200b\n", "-\n",
                                                  "\u200b\u200b \n", ". ", "> \u200b", "_ ")]
        texts += [fill("", "maple" + unit * 40) for unit in ("* -", "- ", "- \n", ".- _")]
        for pattern in ("maple orchard", "maple  orchard", "maple(?: big)? orchard", "maple(?:b|)orchard", "-----BEGIN",
                        "maple[. ]+orchard", r"\bmaple -? ?orchard", "maple[-_. ]?[-_. ]?orchard",
                        r"maple[\s.]*[\s,]*orchard", r"maple[\s_.-]*orchard", "maple - - orchard",
                        "maple[ _-]*(?:number|no)?[ _-]*:?[ _-]*orchard", "maple[ ._-]*(?:big)?[ ._-]*orchard",
                        "maple[ _-]+[ ._]+orchard"):
            # Only the looser reading: what a filter as written costs is its author's.
            looser = filters.Filter(pattern)._looser()
            for text in texts:
                start = time.process_time()
                self.assertIsNone(looser.search(filters._plain(text)))
                self.assertLess(time.process_time() - start, 5, (pattern, text[:12]))


if __name__ == "__main__":
    unittest.main()
