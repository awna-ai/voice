#!/usr/bin/env python3
"""Mine, split, tally and score a person's decision history: the corpus behind their crew assistant.

A crew assistant answers a decision the way its principal would. This script is the deterministic
half: no LLM, no network. It reads the principal's Claude Code transcripts, which hold their
verbatim words, so everything it writes belongs in the member's state dir (`state_dir` in
member.json), never in git.

Every command reads a member config: `crew_decisions.py --member crew/<name>/member.json <cmd>`
(or $CREW_MEMBER); a gitignored private.json beside it adds filters or replaces keys. It names the
member and the principal, the state dir, the gate mark word (`(Recommended · <Name>)`), the
principal's pronouns, and the privacy filters (excluded folders, personal topics, secrets, pasted prompts).
A fenced folder that is itself a link refuses the whole compartment map (exit 2).
"compartments": true in member.json says this assistant has a compartment map; on a computer whose
private.json points at it, that path replaces the marker, and anywhere else every command refuses (exit 2).
"follow" lists the folders whose links Voice may follow on a fenced folder's path; any other link
outside the home folder's own path stops the load before Voice reads it.
The optional `todo_command` (an argv list whose first element is an absolute or ~/ path) gets one
TODO item per linked fence, never two open at once: `<todo_command> list --json` prints a JSON
object whose `"open"` is a list of objects with string `"text"`, and `<todo_command> add <text>`
adds one open item, with the text as one argv element.

  mine  --projects DIR --out decisions.jsonl [--holdout 0.15 | --cutoff TS]
      Every answered AskUserQuestion question (options, the recommended label and the member's
      pick, the principal's picks, own words and notes) and every message they typed, with the end
      of the reply it answered. Drops excluded folders, and records on a personal topic or holding a
      secret. The newest share of questions, and every message from that point on, is split
      "heldout" for the backtest.
      compartments.<name>.filters applies to mine and folders; merge uses it only for records mine stamped filtered_as; private filters, secrets and fences still apply.
  documents [--dir FOLDER] [--sources] --out-dir DIR [--size 6000] [--pdftotext PATH]
      Read the principal's documents into filtered private lens inputs and an inventory; with
      --sources, also each consented folder source's files marked y in its review.
  sources list | review --name N [--projects DIR] | mark --name N --as y|n --path GLOB... | mine [--name N]
      The extra sources in private.json, each read only once it has a consent date. `mine` reads
      sent mail from an mbox into decisions-src-<name>.jsonl and the live log into
      decisions-live.jsonl (training only); `review` lists a folder's files for marking, with
      files Claude Code wrote or edited starting as not mine.
  round --name NAME --questions Q.json --answers A.json [--heldout] [--out PATH]
      Import an off-Claude question round, training by default or held out as a whole round.
  merge [--in FILE...] [--train FILE...] [--rounds FILE...] --out decisions.jsonl
      Merge history and training inputs; question rounds keep their imported split and never
      move the history cutoff.
      Records a fence now covers are left out, here and in chunk, split and tally.
  tally --corpus decisions.jsonl --labels labels.json [--json]
      Outcomes per decision category over the training split. Every training record must
      carry one label; a held-out record may carry a category but never a reason.
  split --corpus decisions.jsonl --questions q.jsonl --answers a.jsonl
      The held-out questions without their answers (what a blind predictor sees), and the
      answer key.
  score --answers a.jsonl --labels labels.json --predictions p.json [--json]
      Accuracy per confidence tier and per category, against the baseline of always taking
      the recommended option. Every held-out question needs a prediction.
  where [--cwd DIR] [--json]
      The cwd compartment, or all without config; fenced folders exit 4.
  facet list
      List the member's role lenses and their categories.
  facet for CATEGORY
      Find the lens owning a category.
  facet load ID [ID ...] [--compartment auto] [--cwd DIR]
      Read selected decision sections and taste, within the compartment wall.
  facet check [--skills-dir DIR]
      Check category and skill ownership.
  core-check [--file F ...] [--block-list F]
      Check shared core files and the local overlay; report hit locations and classes only.
  core-import --from F [--block-list F]
      In a terminal, import one distilled file outside every fence into the private core overlay.
  folders [--projects DIR] [--json]
      Inventory transcript folders without opening fenced folders.
  similar [--corpus decisions.jsonl] (--query TEXT | --stdin) [--k 6] [--json]
          [--compartment NAME|all|auto] [--cwd DIR]
      Past answers closest to a new question (shared rare words), training split only, so
      a backtest never sees the answers it is scored on.
  record [--log live.jsonl] (--work PATH --kind decided|escalated --category C --tier high|medium|low
         --question Q --<member>-pick P [--rule R] [--<principal>-answer A] [--mode tactical|linear] | --stdin) [--cwd DIR]
      --stdin reads the texts as one JSON object, so the shell never reads them.
      Appends one live decision: what the member decided alone, or escalated with their lean.
      A day log under <state_dir>/autonomous/<compartment>/ files under that compartment.
  pending [--projects DIR] [--queues DIR] [--seen FILE] [--since-hours 24] [--exclude ID]
          [--compartment NAME]
      One JSON line per question waiting on the principal that it has not printed before: an
      unanswered AskUserQuestion, a closing wrap_up ask nothing has replied to, an open CONTROL-Q
      (only when the member config names `queues`), or an answer to an escalation, written by the
      config's `queue_answerer`, for relay to its asking session. Uses the member privacy filters.
      An answer to a job run's question has a null session and its run.
      Asks come only from headless sessions (a job run): one the principal opened, in the
      desktop app or a terminal, is attended and never reported.
      --compartment prints and marks seen only that compartment's items; an unknown name exits 2.
      Seen is kept per compartment. It requires compartments configuration and refuses fenced.
      A member's watcher runs pending with no model.
"""
import argparse
import errno
import functools
import hashlib
import json
import math
import os
import re
import stat
import sys
import subprocess
import tempfile
import uuid
import unicodedata
import zipfile
from collections import Counter, defaultdict
from dataclasses import dataclass
from datetime import datetime, time, timedelta, timezone
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import crew_documents  # noqa: E402
import crew_filters  # noqa: E402
import crew_mail  # noqa: E402

NOISE = {"try again", "continue", "retry"}
CHUNK_NAME = re.compile(r"(train|heldout)-[0-9]+\.jsonl", re.ASCII)
REMINDER = re.compile(r"<system-reminder>.*?</system-reminder>", re.S)
CONTEXT_CHARS = 300
MAX_MESSAGE_CHARS = 4000
PART_WORDS = 500
QUEUE_TAIL_BYTES = 512 * 1024
HEADLESS_ENTRYPOINT = "sdk-cli"  # Claude Code's `entrypoint` for a `claude -p` run, which is how a job runs
PROJECT_COMPARTMENT = re.compile(r"p:[A-Za-z0-9.][A-Za-z0-9._-]*")
TIERS = ("high", "medium", "low")
REQUIRED = ("name", "slug", "principal", "principal_slug", "state_dir", "mark_word", "filters")
REQUIRED_FILTERS = ("excluded_folders", "personal", "secret", "pasted_prefixes")
MAX_CONFIG_DEPTH = 64


class Failed(Exception):
    pass


class Fenced(Failed):
    pass


class MemberConfigError(Failed):
    pass


class CompartmentConfigError(MemberConfigError):
    pass


class FenceLinkError(CompartmentConfigError):
    def __init__(self, message, links):
        super().__init__(message)
        self.links = links


class UnfollowedLink(Exception):
    pass


def fold(s):
    return unicodedata.normalize("NFC", s).casefold()


def encode(path):
    path = Path(path)
    if str(path) == "~" or str(path).startswith("~/"):
        path = path.expanduser()
    return re.sub(r"[^A-Za-z0-9]", "-", unicodedata.normalize("NFC", str(path)))


def fence_encode(path):
    """encode(path), each non-ASCII character case-folded first: APFS opens ſ as s and ß as ss."""
    path = unicodedata.normalize("NFC", str(Path(path).expanduser()))
    return encode("".join(c if c.isascii() else c.casefold() for c in path))


def _key(text):
    """Return the decomposed case-folded key APFS uses to compare names."""
    return unicodedata.normalize("NFD", unicodedata.normalize("NFD", text).casefold())


def fence_key(path):
    """Return a fence's key after expanding home and normalizing its written path."""
    return _key(unicodedata.normalize("NFC", str(Path(path).expanduser())))


@functools.lru_cache()
def key_clusters(key):
    """Return starters and sorted combining marks, so mark order within a cluster does not matter."""
    clusters = []
    starter, marks = "", []
    for char in key:
        if unicodedata.combining(char):
            marks.append(char)
        else:
            if starter or marks:
                clusters.append((starter, tuple(sorted(marks))))
            starter, marks = char, []
    if starter or marks:
        clusters.append((starter, tuple(sorted(marks))))
    return tuple(clusters)


# Steps each matcher took, summed over every call. Only the speed tests read it: a count of work, which a loaded
# machine doesn't change the way it changes CPU time.
WORK_STEPS = {"key_in": 0, "dashed_in": 0, "hub": 0}


def utf16_units(char):
    """Return how many dashes Claude Code writes for a non-ASCII character."""
    return 2 if ord(char) > 0xffff else 1


# Claude Code cuts a folder name longer than this and adds -<base-36 hash> (2.1.331, t$).
CLAUDE_CODE_NAME_LIMIT = 200
CUT_FOLDER_NAME = re.compile(r"[a-z0-9-]{200}-[0-9a-z]+")


def cut_head(folded):
    if len(folded) > CLAUDE_CODE_NAME_LIMIT and CUT_FOLDER_NAME.fullmatch(folded):
        return folded[:CLAUDE_CODE_NAME_LIMIT]
    return None


def unit_spelling(text):
    """Spell text as Claude Code does: each UTF-16 unit that is not an ASCII letter or digit becomes "-"."""
    return "".join(ch if ch.isascii() and ch.isalnum() else "-" * utf16_units(ch) for ch in text)


def cut_spellings(path):
    """Fence spellings only the cut rule needs: one dash per UTF-16 unit, from the fence as written,
    the texts fence_encodings spells, and the fence written NFD without the NFC step (a cwd stored decomposed
    spells each mark). An uncut name gets these from the key matcher, which has no prefix form.
    Folded; reads no file or folder."""
    expanded = str(Path(path).expanduser())
    nfc = unicodedata.normalize("NFC", expanded)
    folded = "".join(ch if ch.isascii() else ch.casefold() for ch in nfc)
    texts = (expanded, nfc, folded, unicodedata.normalize("NFC", folded),
             unicodedata.normalize("NFD", expanded), _key(nfc))
    return tuple(dict.fromkeys(fold(unit_spelling(text)) for text in texts))


MAX_CLUSTER_MARKS = 12
MAX_PRODUCER_SPAN = 3  # No producer's key spans more clusters.


def too_many_marks(clusters):
    """True when a producer could merge more marks than the matcher can check quickly."""
    return any(sum(len(marks) for _, marks in clusters[i:i + MAX_PRODUCER_SPAN]) > MAX_CLUSTER_MARKS
               for i in range(len(clusters)))


@functools.cache
def key_producers():
    """Return entries keyed by the first starter: clusters, UTF-16 units, and whether the key holds ASCII letters or digits.
    Scan only on first use; ordinary code points are handled directly by the matcher.
    Characters NFC changes count too: Claude Code spells a cwd as stored, so U+2F800 takes two dashes though its key
    is one BMP character, and U+0958 takes one though its key is two.
    """
    producers = defaultdict(set)
    for start in range(0, 0x110000, 256):
        block = "".join(chr(cp) for cp in range(start, start + 256))
        # An unchanged block has no character whose decomposition or case fold changes.
        # The ordinary-character check below would skip every character in it.
        if unicodedata.normalize("NFD", block) == block and block.casefold() == block:
            continue
        for char in block:
            if char.isascii() and char.isalnum():
                continue
            if unicodedata.normalize("NFD", char) == char and char.casefold() == char:
                continue
            key = _key(char)
            if key == char or (len(key) == 1 and not key.isascii() and utf16_units(char) == utf16_units(key)):
                continue
            clusters = key_clusters(key)
            covers_ascii = any(ch.isascii() and ch.isalnum() for ch in key)
            producers[clusters[0][0]].add((clusters, utf16_units(char), covers_ascii))
    return {starter: tuple(sorted(entries)) for starter, entries in producers.items()}


@functools.lru_cache(maxsize=4096)
def matcher_clusters(key):
    """key_clusters(key), or None when the matcher must fail closed: no clusters, or too many marks."""
    clusters = key_clusters(key)
    return None if not clusters or too_many_marks(clusters) else clusters


def subtract(marks, covered):
    """Return the marks left after covered is taken out, or None when marks do not hold it."""
    remaining = list(marks)
    for mark in covered:
        if mark not in remaining:
            return None
        remaining.remove(mark)
    return tuple(remaining)


@functools.lru_cache(maxsize=4096)
def fixed_key_text(key):
    """Return stretches that must occur literally in a key match.
    Any cluster a producer can cover is left out, so a missing stretch safely rules out a match.
    """
    clusters = matcher_clusters(key)
    if clusters is None:
        return ()
    fixed = [starter.isascii() and starter.isalnum() and not marks for starter, marks in clusters]
    producers = key_producers()
    for i, (starter, _) in enumerate(clusters):
        for produced, _, _ in producers.get(starter, ()):
            here = clusters[i:i + len(produced)]
            if len(here) == len(produced) and all(
                    starter == produced_starter and subtract(marks, produced_marks) is not None
                    for (starter, marks), (produced_starter, produced_marks) in zip(here, produced)):
                fixed[i:i + len(produced)] = [False] * len(produced)
    stretches = "".join(starter if literal else " " for (starter, _), literal in zip(clusters, fixed))
    return tuple(dict.fromkeys(stretches.split()))


@functools.lru_cache(maxsize=4096)
def key_in(key, name, *, anchored=False, prefix=False):
    """True when name holds a typed spelling of key, matching each cluster without expanding spellings.
    A final dash covering ASCII letters must end the name or precede another dash.
    With prefix, a name that ends part way through the key also matches: a cut folder name's head (use with anchored).
    """
    clusters = matcher_clusters(key)
    if clusters is None:
        return True
    if not prefix and any(text not in name for text in fixed_key_text(key)):
        return False
    producers = key_producers()

    def state(i, done=False, marks=None):
        if marks is None and i < len(clusters):
            marks = clusters[i][1]
            done = not clusters[i][0]
        while i < len(clusters) and done and not marks:
            i += 1
            if i < len(clusters):
                done, marks = not clusters[i][0], clusters[i][1]
        return i, done, marks, None

    dash_steps = {}

    def dashed(current):
        nonlocal work
        if current in dash_steps:
            return dash_steps[current]
        i, done, marks, half = current
        if half is not None:
            return (half,)
        steps = []

        def cover(target, units, covers_ascii=False):
            # Keep the end-boundary rule until the second UTF-16 unit has been consumed.
            steps.append(((i, done, marks, (target, covers_ascii)), False) if units == 2 else (target, covers_ascii))

        starter = clusters[i][0]
        if not done and not (starter.isascii() and starter.isalnum()):
            cover(state(i, True, marks), utf16_units(starter))
        if done:
            for mark in set(marks):
                cover(state(i, True, subtract(marks, (mark,))), utf16_units(mark))
        entries = producers.get("" if done else starter, ())
        work += 1 + len(entries)
        for produced, units, covers_ascii in entries:
            if done:
                # Keep the marks-only rule: no producer's key starts with a mark and holds a starter today (the test pins it).
                if len(produced) != 1:
                    continue
                remaining = subtract(marks, produced[0][1])
                if remaining is not None:
                    cover(state(i, True, remaining), units, covers_ascii)
                continue
            last = i + len(produced) - 1
            if last >= len(clusters):
                continue
            remaining = []
            for offset, (produced_starter, produced_marks) in enumerate(produced):
                cluster_starter, cluster_marks = clusters[i + offset]
                leftover = subtract(marks if offset == 0 else cluster_marks, produced_marks)
                if produced_starter != cluster_starter or leftover is None:
                    break
                remaining.extend(leftover)
            else:
                cover(state(last, True, tuple(sorted(remaining))), units, covers_ascii)
        dash_steps[current] = tuple(steps)
        return dash_steps[current]

    start = state(0)
    states = set()
    pending = False
    work = 0
    try:
        for position, char in enumerate(name):
            work += 1 + len(states)
            if pending and char == "-":
                return True
            pending = False
            if not anchored or position == 0:
                states.add(start)
            reached = set()
            for current in states:
                i, done, marks, half = current
                if char == "-":
                    steps = dashed(current)
                elif half is None and not done and clusters[i][0] == char and char.isascii() and char.isalnum():
                    steps = ((state(i, True, marks), False),)
                else:
                    continue
                for target, covers_ascii in steps:
                    if target[0] == len(clusters):
                        if covers_ascii:
                            pending = True
                        else:
                            return True
                    else:
                        reached.add(target)
            states = reached
        return pending or (prefix and bool(states))
    finally:
        WORK_STEPS["key_in"] += work


def fence_encodings(path):
    return expanded_fence_encodings(str(Path(path).expanduser()))


@functools.lru_cache(maxsize=4096)
def expanded_fence_encodings(path):
    """fence_encode(path), and the same folded spelling not normalized again. NFC turns ǰ's fold (j plus U+030C)
    back into ǰ, while a cwd typed J̌ keeps two characters; without NFC, ΐ and Ϊ́ spell apart. Any two names APFS
    opens as one folder share at least one of the two (a scan of every cased letter, alone and with one mark).
    An ASCII path that came through Path has one spelling, since nothing in it folds or normalizes further."""
    if path.isascii() and not path.startswith("~"):
        spelling = fence_encode(path)
        return spelling, spelling
    folded = "".join(c if c.isascii() else c.casefold()
                     for c in unicodedata.normalize("NFC", path))
    return fence_encode(path), re.sub(r"[^A-Za-z0-9]", "-", folded)


# fold(c) of every non-ASCII character c whose fold is ASCII letters: ſ→s, K (Kelvin)→k, ß and ẞ→ss,
# ﬀ→ff, ﬁ→fi, ﬂ→fl, ﬃ→ffi, ﬄ→ffl, ﬅ and ﬆ→st (a scan of every code point; the test rescans it).
FOLDS_TO_ASCII = frozenset({"ff", "ffi", "ffl", "fi", "fl", "k", "s", "ss", "st"})


# Each character whose fold is two or more characters that are not all letters, keyed by that fold, with the
# fold's spelling in a folder name: İ (U+0130) folds to i plus U+0307, spelled "i-"; և (U+0587) folds to two
# Armenian letters, spelled "--". These are every such code point (a scan; the test rescans it).
MULTI_FOLDS = {fold(chr(cp)): re.sub(r"[^A-Za-z0-9]", "-", fold(chr(cp)))
               for first, last in ((0x0130, 0x0130), (0x0149, 0x0149), (0x01F0, 0x01F0), (0x0390, 0x0390),
                                   (0x03B0, 0x03B0), (0x0587, 0x0587), (0x1E96, 0x1E9A), (0x1F50, 0x1F50),
                                   (0x1F52, 0x1F52), (0x1F54, 0x1F54), (0x1F56, 0x1F56), (0x1F80, 0x1FAF),
                                   (0x1FB2, 0x1FB4), (0x1FB6, 0x1FB7), (0x1FBC, 0x1FBC), (0x1FC2, 0x1FC4),
                                   (0x1FC6, 0x1FC7), (0x1FCC, 0x1FCC), (0x1FD2, 0x1FD2), (0x1FD6, 0x1FD7),
                                   (0x1FE2, 0x1FE2), (0x1FE4, 0x1FE4), (0x1FE6, 0x1FE7), (0x1FF2, 0x1FF4),
                                   (0x1FF6, 0x1FF7), (0x1FFC, 0x1FFC), (0xFB13, 0xFB17))
               for cp in range(first, last + 1)}


def fold_runs(texts):
    """The runs of a fence's spelling that a lone "-" in a folder name may stand for: FOLDS_TO_ASCII always,
    and the spelling of each MULTI_FOLDS fold that one of texts (fence paths) holds once folded. Each text is
    compared in NFD without the combining marks the fold doesn't have, so another mark between its letter and
    its mark doesn't hide it."""
    folded = [unicodedata.normalize("NFD", fold(str(text))) for text in texts]
    runs = set(FOLDS_TO_ASCII)
    groups = {}
    for key, run in MULTI_FOLDS.items():
        key = unicodedata.normalize("NFD", key)
        marks = frozenset(ch for ch in key if unicodedata.combining(ch))
        groups.setdefault(marks, []).append((key, run))
    for marks, keys in groups.items():
        filtered = ["".join(ch for ch in text if not unicodedata.combining(ch) or ch in marks)
                    for text in folded]
        for key, run in keys:
            if any(key in text for text in filtered):
                runs.add(run)
    return frozenset(runs)


@functools.lru_cache(maxsize=4096)
def fixed_text(spelling, runs):
    """Return literal stretches outside all occurrences of the runs.
    Only these characters must match themselves, so a missing stretch rules out a match.
    """
    fixed = [True] * len(spelling)
    for run in runs:
        start = spelling.find(run)
        while start != -1:
            fixed[start:start + len(run)] = [False] * len(run)
            start = spelling.find(run, start + 1)
    stretches = "".join(char if literal else "\0" for char, literal in zip(spelling, fixed))
    return tuple(dict.fromkeys(text for text in stretches.split("\0") if text))


@functools.lru_cache(maxsize=4096)
def dashed_in(spelling, name, runs=FOLDS_TO_ASCII):
    """True when spelling occurs in name, where a "-" in name may stand for any run of spelling in
    runs (fold_runs): Claude Code writes ſ, or İ, in a cwd as a lone "-". Both arguments are already folded.
    A "-" that stands for the spelling's last letters must end the name or be followed by "-", since
    ~/clientſ and its children are spelled …-client- and …-client--…."""
    if not spelling:
        return True
    if any(text not in name for text in fixed_text(spelling, runs)):
        return False
    positions = set()
    pending = False
    work = 0
    try:
        for char in name:
            work += 1 + len(positions)
            if pending and char == "-":
                return True
            pending = False
            positions.add(0)
            reached = set()
            for i in positions:
                if spelling[i] == char:
                    reached.add(i + 1)
                if char == "-":
                    work += len(runs)
                    for t in runs:
                        if spelling.startswith(t, i):
                            if i + len(t) == len(spelling):
                                pending = True
                            else:
                                reached.add(i + len(t))
            if len(spelling) in reached:
                return True
            positions = reached
        return pending
    finally:
        WORK_STEPS["dashed_in"] += work


def dashed_prefix(spelling, head, runs=FOLDS_TO_ASCII):
    """Match a cut folder name's head from the start of a fence spelling, allowing dashed runs."""
    if not spelling:
        return True
    positions = {0}
    for char in head:
        reached = set()
        for i in positions:
            if spelling[i] == char:
                reached.add(i + 1)
            if char == "-":
                for t in runs:
                    if spelling.startswith(t, i):
                        reached.add(i + len(t))
        if len(spelling) in reached:
            return True
        positions = reached
    return bool(positions)


class CompartmentMap(dict):
    """Validated config with lazily resolved fence roots, private to one member."""
    _fenced_roots = None
    _resolved_classification_roots = None
    _name_spellings = None
    _folder_spellings = None
    _declared_folders = None
    _folder_prefixes = None
    _stored_spellings = None
    _cut_spellings = None
    _stored_cut_spellings = None
    _folder_keys = None
    _stored_keys = None
    _stored_tails = None
    _stored_key_tails = None
    _stored_tail_folders = None
    _name_keys = None
    _resolved_home = None
    _lexical_fenced_roots = None
    _load_fence_forms = None
    _hub_children = None
    _folder_children = None
    _hub_projects = None
    base = None


def check_compartments(c):
    def fail(key):
        raise CompartmentConfigError(f"compartments: invalid {key}")

    def keys(value, allowed, key):
        if not isinstance(value, dict):
            fail(key)
        for unknown in value.keys() - allowed:
            fail(key + "." + unknown)

    def path(value, key):
        if not isinstance(value, str) or not value.startswith(("/", "~/")) or any(c in value for c in ("\x00", "\n")):
            fail(key)

    keys(c, {"version", "fenced", "follow", "compartments", "hub", "core"}, "config")
    if type(c.get("version")) is not int or c["version"] != 1:
        fail("version")
    if not isinstance(c.get("fenced"), list):
        fail("fenced")
    for value in c["fenced"]:
        path(value, "fenced")
        if too_many_marks(key_clusters(fence_key(value))):
            raise CompartmentConfigError(
                f"compartments: the fenced folder {shown(value)} has more than {MAX_CLUSTER_MARKS} accents "
                "on one letter or on letters next to each other; "
                "Voice can't check it quickly. Rename the folder or fence the folder around it.")
    if "follow" in c:
        if not isinstance(c["follow"], list):
            fail("follow")
        for value in c["follow"]:
            path("~/" if value == "~" else value, "follow")
    if not isinstance(c.get("compartments"), dict):
        fail("compartments")
    reserved = {"all", "auto", "fenced", "hub-mixed", "excluded"}
    compiled_filters = {}
    for name, entry in c["compartments"].items():
        key = "compartments." + name
        if not re.fullmatch(r"[a-z][a-z0-9-]{0,30}", name) or name in reserved:
            fail(key)
        keys(entry, {"folders", "filters"}, key)
        if "filters" in entry:
            keys(entry["filters"], {"excluded_folders", "personal"}, key + ".filters")
            compiled_filters[name] = {}
            for filter_name, value in entry["filters"].items():
                filter_key = key + ".filters." + filter_name
                if not isinstance(value, str):
                    fail(filter_key)
                try:
                    compiled_filters[name][filter_name] = (
                        crew_filters.Filter(value) if filter_name == "personal" else re.compile(value, re.I))
                except (re.error, OverflowError):
                    fail(filter_key)
        if not isinstance(entry.get("folders"), list):
            fail(key + ".folders")
        for value in entry["folders"]:
            path(value, key + ".folders")
    if "hub" in c:
        hub = c["hub"]
        keys(hub, {"paths", "routes"}, "hub")
        if not isinstance(hub.get("paths"), list) or not hub["paths"]:
            fail("hub.paths")
        for value in hub["paths"]:
            path(value, "hub.paths")
        if not isinstance(hub.get("routes"), dict):
            fail("hub.routes")
        for name, target in hub["routes"].items():
            if (not name or any(c in name for c in ("/", "\x00", "\n")) or name in (".", "..")
                    or not isinstance(target, str)
                    or (target not in c["compartments"] and not PROJECT_COMPARTMENT.fullmatch(target))):
                fail("hub.routes." + name)
    if "core" in c:
        core = c["core"]
        keys(core, {"files", "markers", "patterns", "overlay"}, "core")
        if "files" in core:
            if not isinstance(core["files"], list) or not core["files"]:
                fail("core.files")
            seen = set()
            for value in core["files"]:
                if (not isinstance(value, str) or not value or value.startswith(("/", "~"))
                        or "" in value.split("/") or not Path(value).name
                        or ".." in Path(value).parts or any(c in value for c in ("\x00", "\n"))):
                    fail("core.files")
                normalized = str(Path(value))
                if normalized in seen:
                    fail("core.files")
                seen.add(normalized)
        if "markers" in core:
            if not isinstance(core["markers"], dict):
                fail("core.markers")
            for name, terms in core["markers"].items():
                if (not isinstance(name, str)
                        or name not in c["compartments"] and not PROJECT_COMPARTMENT.fullmatch(name)
                        or not isinstance(terms, list) or not terms
                        or any(not isinstance(s, str) or not s.strip()
                               or not s.isprintable()
                               or any(c in s for c in "\u200b\u200c\u200d\u2060\ufeff") for s in terms)):
                    fail("core.markers")
        if "patterns" in core:
            if not isinstance(core["patterns"], list):
                fail("core.patterns")
            for value in core["patterns"]:
                if not isinstance(value, str):
                    fail("core.patterns")
                try:
                    if re.compile(value, re.I).search("") is not None:
                        fail("core.patterns")
                except re.error:
                    fail("core.patterns")
        if "overlay" in core:
            path(core["overlay"], "core.overlay")
            if core["overlay"].endswith("/"):
                fail("core.overlay")
    checked = CompartmentMap(c)
    checked.filters = compiled_filters
    checked.base = getattr(c, "base", None)
    return checked


MAP_ELSEWHERE = ("compartments: member.json says this assistant has a compartment map, but this computer's "
                 "private.json doesn't point at it, so nothing here reads its history. Run this command on the "
                 "computer that has the map, or point private.json's \"compartments\" at it.")


def read_compartments(value, base):
    if value is True:
        raise CompartmentConfigError(MAP_ELSEWHERE)
    if not isinstance(value, str) or not value:
        raise CompartmentConfigError("compartments: expected a file path")
    path = Path(value).expanduser()
    if not path.is_absolute():
        path = base / path
    try:
        c = check_compartments(json.loads(path.read_text()))
        c.base = path.absolute().parent
        return c
    except (OSError, ValueError, UnicodeDecodeError, RecursionError):
        raise CompartmentConfigError("compartments: cannot read JSON file")


def declared_folders(c):
    cached = getattr(c, "_declared_folders", None)
    if cached is None:
        cached = tuple((name, Path(folder).expanduser()) for name, entry in c["compartments"].items()
                       for folder in entry["folders"])
        if isinstance(c, CompartmentMap):
            c._declared_folders = cached
    return cached


def folder_prefixes(c):
    """Hub, route and declared-folder spellings folder_compartment compares, computed once per validated map."""
    cached = getattr(c, "_folder_prefixes", None)
    if cached is None:
        hub = c.get("hub")
        routes = tuple((key, fold(encode(key))) for key in hub["routes"]) if hub else ()
        hubs = tuple((path, encode(path), routes) for path in hub["paths"]) if hub else ()
        declared = tuple((name, folder, fold(encode(folder))) for name, folder in declared_folders(c))
        cached = hubs, declared
        if isinstance(c, CompartmentMap):
            c._folder_prefixes = cached
    return cached


def under(path, root):
    return tuple(map(fold, path.parts[:len(root.parts)])) == tuple(map(fold, root.parts))


def under_follow(path, root):
    return tuple(unicodedata.normalize("NFC", part) for part in path.parts[:len(root.parts)]) == tuple(
        unicodedata.normalize("NFC", part) for part in root.parts)


def absolute_path(path, cwd):
    def expand(value):
        value = str(value)
        if value == "~":
            return Path.home()
        if value.startswith("~/"):
            return Path.home() / value[2:].lstrip("/")
        return Path(value)
    path = expand(path)
    if not path.is_absolute():
        path = expand(cwd) / path
    return path


class FenceRoots(tuple):
    """Fence spellings and their folded comparisons, prepared once per member."""
    def __new__(cls, roots):
        value = super().__new__(cls, roots)
        value.comparisons = tuple((tuple(map(fold, root.parts)),
                                   tuple(map(fold, fence_encodings(root)))) for root in value)
        return value


def matches_fence(path, roots):
    if not roots:
        return False
    comparisons = roots.comparisons if isinstance(roots, FenceRoots) else FenceRoots(roots).comparisons
    parts = tuple(map(fold, path.parts))
    encoded = tuple(map(fold, fence_encodings(path)))
    return any(parts[:len(root)] == root or any(s in e for s, e in zip(spellings, encoded))
               for root, spellings in comparisons)


def lexical_fences(c, cwd):
    cached = getattr(c, "_lexical_fenced_roots", None)
    if cached is None:
        cached = FenceRoots(Path(os.path.abspath(absolute_path(root, cwd))) for root in c["fenced"])
        if isinstance(c, CompartmentMap):
            c._lexical_fenced_roots = cached
    return cached


def walk_resolve(path, roots, *, may_follow=None, looked=None):
    """Resolve links, checking the next component before any filesystem probe."""
    prefix = Path(path.anchor)
    remaining = list(path.parts[1:])
    hops = 0
    while remaining:
        name = remaining.pop(0)
        if name in ("", "."):
            continue
        if name == "..":
            prefix = prefix.parent
            if matches_fence(prefix, roots):
                return prefix, True
            continue
        candidate = prefix / name
        if matches_fence(candidate, roots):
            return candidate, True
        if looked is not None:
            looked.append(candidate)
        try:
            mode = os.lstat(candidate).st_mode
        except FileNotFoundError:
            prefix = candidate
            continue
        if stat.S_ISLNK(mode):
            if may_follow is not None and not may_follow(candidate):
                raise UnfollowedLink(candidate)
            # The candidate was checked before lstat and before readlink.
            hops += 1
            if hops > 40:
                return candidate, True
            target = Path(os.readlink(candidate))
            if target.is_absolute():
                prefix = Path(target.anchor)
                remaining = list(target.parts[1:]) + remaining
            else:
                remaining = list(target.parts) + remaining
        else:
            prefix = candidate
    return prefix, matches_fence(prefix, roots)


def runtime_fence_forms(c, cwd):
    """Each fence's lexical and resolved path, walked with the guards and follow rule of the load.

    A link that leads into another fence, or that no follow folder allows, fences the root instead:
    the map was checked at load, so a walk that now meets either has changed since and fails closed."""
    raws = [absolute_path(value, cwd) for value in c["fenced"]]
    lexical = [Path(os.path.abspath(raw)) for raw in raws]
    if not lexical:
        return []
    at_load = getattr(c, "_load_fence_forms", None) or {}
    home_path = []
    home = Path(os.path.abspath(Path.home()))
    home_resolved, home_blocked = walk_resolve(home, FenceRoots([*lexical, *at_load.values()]), looked=home_path)
    if home_blocked:
        return [*lexical, Path(raws[0].anchor)]
    _, allowed = follow_rule(c, home, home_resolved, home_path)
    resolved, looked = {}, list(home_path)
    for i in sorted(range(len(raws)), key=lambda i: len(lexical[i].parts)):
        # Every load form guards the walk, including this fence's own real folder.
        guards = FenceRoots([path for j, path in enumerate(lexical) if j != i] + list(resolved.values())
                            + list(at_load.values()))
        try:
            # Resolve only the parent: never lstat the fence folder itself.
            parent, blocked = walk_resolve(raws[i].parent, guards, may_follow=allowed, looked=looked)
        except UnfollowedLink:
            blocked = True
        resolved[i] = Path(raws[i].anchor) if blocked else parent / raws[i].name
    forms = [form for i in range(len(raws)) for form in (lexical[i], resolved[i])]
    # As at load: a walk that looked inside any fence fails closed.
    if any(matches_fence(path, FenceRoots([*forms, *at_load.values()])) for path in looked):
        forms.append(Path(raws[0].anchor))
    return forms


def fenced_forms(c, cwd):
    cached = getattr(c, "_fenced_roots", None)
    if cached is None:
        cached = FenceRoots(runtime_fence_forms(c, cwd))
        if isinstance(c, CompartmentMap):
            c._fenced_roots = cached
    return cached


def safe_resolve(c, path, cwd):
    """Return a resolved path and whether resolving it encounters a fence."""
    raw = absolute_path(path, cwd)
    lexical = Path(os.path.abspath(raw))
    if matches_fence(lexical, lexical_fences(c, cwd)):
        return lexical, True
    return walk_resolve(raw, fenced_forms(c, cwd))


def path_forms(path, cwd, c):
    return Path(os.path.abspath(absolute_path(path, cwd))), safe_resolve(c, path, cwd)[0]


def route_compartment(hub, project):
    return next((target for name, target in hub["routes"].items() if fold(name) == fold(project)), "p:" + project)


def hub_project_compartment(c, hub_path, project):
    """Accept only route keys or listed hub children, without probing fenced paths."""
    if not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9._-]*", project):
        return None
    target = Path(hub_path).expanduser() / project
    if matches_fence(Path(os.path.abspath(target)), lexical_fences(c, os.getcwd())):
        return None
    hub = c["hub"]
    if any(fold(name) == fold(project) for name in hub["routes"]):
        return route_compartment(hub, project)
    children = getattr(c, "_hub_children", None)
    if children is None:
        children = {}
        if isinstance(c, CompartmentMap):
            c._hub_children = children
    if hub_path not in children:
        names = set()
        real, fenced = safe_resolve(c, hub_path, os.getcwd())
        if not fenced:
            try:
                with os.scandir(real) as entries:
                    for entry in entries:
                        if entry.is_symlink() or entry.is_dir(follow_symlinks=False):
                            names.add(fold(entry.name))
            except OSError:
                pass
        children[hub_path] = names
    if fold(project) not in children[hub_path]:
        return None
    projects = getattr(c, "_hub_projects", None)
    if projects is None:
        projects = {}
        if isinstance(c, CompartmentMap):
            c._hub_projects = projects
    key = (hub_path, project)
    if key not in projects:
        real, fenced = safe_resolve(c, target, os.getcwd())
        projects[key] = not fenced and os.path.isdir(real)
    return route_compartment(hub, project) if projects[key] else None


def folder_children(c, folder):
    """Cache real directories and symlinks; None means the listing was unavailable."""
    children = getattr(c, "_folder_children", None)
    if children is None:
        children = {}
        if isinstance(c, CompartmentMap):
            c._folder_children = children
    if folder not in children:
        children[folder] = None
        try:
            _, fenced = safe_resolve(c, folder, os.getcwd())
            if fenced:
                return None
            with os.scandir(folder) as entries:
                children[folder] = {Path(entry.path): entry.is_dir(follow_symlinks=False)
                                    for entry in entries
                                    if entry.is_symlink() or entry.is_dir(follow_symlinks=False)}
        except (OSError, ValueError, RecursionError):
            children[folder] = None
    return children[folder]


def fence_folder_spellings(c):
    """The folded encode and fence_encode spelling of every fence, computed once per validated map."""
    cached = getattr(c, "_folder_spellings", None)
    if cached is not None:
        return cached
    spellings = tuple(dict.fromkeys(s for f in c["fenced"]
                                   for path in (f, os.path.abspath(Path(f).expanduser()))
                                   for s in (fold(encode(path)), *map(fold, fence_encodings(path)))))
    if isinstance(c, CompartmentMap):
        c._folder_spellings = spellings
    return spellings


def fence_folder_keys(c):
    """Return fence keys as written and made absolute, once per validated map."""
    cached = getattr(c, "_folder_keys", None)
    if cached is None:
        cached = tuple(dict.fromkeys(fence_key(path) for f in c["fenced"]
                                     for path in (f, os.path.abspath(Path(f).expanduser()))))
        if isinstance(c, CompartmentMap):
            c._folder_keys = cached
    return cached


def fence_folder_runs(c):
    """fold_runs of every fence as written and made absolute, the texts fence_folder_spellings and
    fence_name_spellings spell; computed once per validated map. Reads no file or folder."""
    cached = getattr(c, "_folder_runs", None)
    if cached is not None:
        return cached
    runs = fold_runs(text for f in c["fenced"] for text in (f, os.path.abspath(Path(f).expanduser())))
    if isinstance(c, CompartmentMap):
        c._folder_runs = runs
    return runs


def folder_fenced(c, folded):
    """True when a folded folder spelling (fold(encode(path)), Claude Code's transcript folder name) holds a
    fence's spelling. A cut name is fenced when its head starts a fence spelling with one dash per UTF-16 unit or
    from the fence written decomposed, or a typed spelling of a fence's key. Reads no file or folder."""
    runs = fence_folder_runs(c)
    if (any(dashed_in(s, folded, runs) for s in fence_folder_spellings(c)) or
            any(key_in(k, folded) for k in fence_folder_keys(c))):
        return True
    if (head := cut_head(folded)) is not None:
        return (any(dashed_prefix(s, head, runs) for s in fence_cut_spellings(c)) or
                any(key_in(k, head, anchored=True, prefix=True) for k in fence_folder_keys(c)))
    return False


def stored_fence_spellings(c):
    """Fence spellings for stored records, also matched beneath another computer's home."""
    cached = getattr(c, "_stored_spellings", None)
    if cached is None:
        spellings = (*fence_folder_spellings(c),
                     *(s for root in fenced_forms(c, "/")
                       for s in (fold(encode(root)), *map(fold, fence_encodings(root)))))
        home = fold(encode(Path.home()))
        cached = tuple(dict.fromkeys((*spellings, *(s[len(home):] for s in spellings
                                                   if s.startswith(home + "-")))))
        if isinstance(c, CompartmentMap):
            c._stored_spellings = cached
    return cached


def stored_fence_keys(c):
    """Return fence keys including resolved roots and tails beneath another computer's home."""
    cached = getattr(c, "_stored_keys", None)
    if cached is None:
        keys = (*fence_folder_keys(c), *(fence_key(root) for root in fenced_forms(c, "/")))
        home = fence_key(Path.home())
        cached = tuple(dict.fromkeys((*keys, *(k[len(home):] for k in keys if k.startswith(home + "/")))))
        if isinstance(c, CompartmentMap):
            c._stored_keys = cached
    return cached


def stored_fence_tails(c):
    """The home-less spellings stored_fence_spellings adds, for the cut rule; computed once per validated map."""
    cached = getattr(c, "_stored_tails", None)
    if cached is None:
        home = fold(encode(Path.home()))
        cached = tuple(dict.fromkeys(s[len(home):] for s in stored_fence_spellings(c) if s.startswith(home + "-")))
        if isinstance(c, CompartmentMap):
            c._stored_tails = cached
    return cached


def stored_fence_key_tails(c):
    """The home-less keys stored_fence_keys adds, for the cut rule; computed once per validated map."""
    cached = getattr(c, "_stored_key_tails", None)
    if cached is None:
        home = fence_key(Path.home())
        cached = tuple(dict.fromkeys(k[len(home):] for k in stored_fence_keys(c) if k.startswith(home + "/")))
        if isinstance(c, CompartmentMap):
            c._stored_key_tails = cached
    return cached


def stored_tail_folders(c):
    """The spellings of the first folder name of each fence beneath this computer's home, with the home taken off,
    and whether it is the fence's only folder name; computed once per validated map. Reads no file or folder."""
    cached = getattr(c, "_stored_tail_folders", None)
    if cached is None:
        home = str(Path.home())
        roots = (*(path for f in c["fenced"] for path in (str(Path(f).expanduser()),
                                                           os.path.abspath(Path(f).expanduser()))),
                 *map(str, fenced_forms(c, "/")))
        folders = []
        for root in roots:
            if root.startswith(home + "/"):
                parts = [part for part in root[len(home):].split("/") if part]
                if parts:
                    first = "/" + parts[0]
                    folders.extend((s, len(parts) == 1)
                                   for s in (fold(encode(first)), *map(fold, fence_encodings(first))))
        cached = tuple(dict.fromkeys(folders))
        if isinstance(c, CompartmentMap):
            c._stored_tail_folders = cached
    return cached


def stored_tail_first_end(c, tail):
    """Where a home-less spelling tail's first folder name ends (the index of the dash after it), or -1 for a tail
    that is the fence's only folder name. The folder name comes from the fence's path, since a dot, dash or space
    in it spells a dash too. Where two fences disagree, the shorter end wins, so the cut rule fails closed."""
    ends = [len(first) for first, _ in stored_tail_folders(c) if tail.startswith(first + "-")]
    if ends:
        return min(ends)
    if any(only and tail == first for first, only in stored_tail_folders(c)):
        return -1
    return tail.find("-", 1)


OTHER_HOME = re.compile(r"-(?:users|home)-[a-z0-9]+(?=-)|[a-z]--users-[a-z0-9]+(?=-)|-root(?=-)")


def tail_starts(head, first_end):
    """Where a home-less tail may start in a cut name's head: right after another computer's home spelled with a
    login holding no dash, and, for a tail of more than one folder name (first_end is where its first folder name
    ends, -1 when it has one), at any dash leaving that whole first folder name and the separator after it."""
    home = OTHER_HOME.match(head)
    anchor = (home.end(),) if home else ()
    if first_end == -1:
        return anchor
    return tuple(dict.fromkeys((*anchor, *(j for j in range(1, len(head) - first_end) if head[j] == "-"))))


def stored_fence_runs(c):
    """fence_folder_runs plus the runs each fenced_forms root holds, the texts stored_fence_spellings
    spells; computed once per validated map."""
    cached = getattr(c, "_stored_runs", None)
    if cached is None:
        cached = fence_folder_runs(c) | fold_runs(fenced_forms(c, "/"))
        if isinstance(c, CompartmentMap):
            c._stored_runs = cached
    return cached


def fence_cut_spellings(c):
    """The spellings folder_fenced's cut rule compares, computed once per validated map."""
    cached = getattr(c, "_cut_spellings", None)
    if cached is None:
        cached = tuple(dict.fromkeys((*fence_folder_spellings(c),
                                     *(s for f in c["fenced"]
                                       for path in (f, os.path.abspath(Path(f).expanduser()))
                                       for s in cut_spellings(path)))))
        if isinstance(c, CompartmentMap):
            c._cut_spellings = cached
    return cached


def stored_cut_spellings(c):
    """The spellings stored_folder_fenced's cut rule compares, computed once per validated map."""
    cached = getattr(c, "_stored_cut_spellings", None)
    if cached is None:
        cached = tuple(dict.fromkeys((*stored_fence_spellings(c), *fence_cut_spellings(c),
                                     *(s for root in fenced_forms(c, "/") for s in cut_spellings(root)))))
        if isinstance(c, CompartmentMap):
            c._stored_cut_spellings = cached
    return cached


def stored_folder_fenced(c, folded):
    """Check a stored spelling lexically, including fences under another home. A cut name is fenced when its
    head starts a fence spelling with one dash per UTF-16 unit or from the fence written decomposed,
    or a typed spelling of a fence's key. It is also fenced when its head starts a fence's spelling or key with this
    computer's home taken off, either right after another home's spelling (tail_starts) or after any dash, holding at
    least that tail's first folder name and the separator after it."""
    runs = stored_fence_runs(c)
    if (any(dashed_in(s, folded, runs) for s in stored_fence_spellings(c)) or
            any(key_in(k, folded) for k in stored_fence_keys(c))):
        return True
    if (head := cut_head(folded)) is not None:
        return (any(dashed_prefix(s, head, runs) for s in stored_cut_spellings(c)) or
                any(key_in(k, head, anchored=True, prefix=True) for k in stored_fence_keys(c)) or
                any(dashed_prefix(t, head[j:], runs)
                    for t in stored_fence_tails(c) for j in tail_starts(head, stored_tail_first_end(c, t))) or
                any(key_in(k, head[j:], anchored=True, prefix=True)
                    for k in stored_fence_key_tails(c) for j in tail_starts(head, k.find("/", 1))))
    return False


def folder_compartment(c, folder_name):
    folded = fold(folder_name)
    if folder_fenced(c, folded):
        return "fenced"
    name = re.sub(r"--claude-worktrees-.*", "", folder_name, flags=re.I)
    hubs, declared = folder_prefixes(c)
    for path, prefix, routes in hubs:
        if fold(name).startswith(fold(prefix) + "-"):
            rest = name[len(prefix) + 1:]
            if re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9._-]*", rest):
                matches = [(len(key_prefix), route) for key, key_prefix in routes
                           if (fold(rest) == key_prefix or fold(rest).startswith(key_prefix + "-"))
                           and (route := hub_project_compartment(c, path, key)) is not None]
                route = max(matches)[1] if matches else hub_project_compartment(c, path, rest)
                if route is not None:
                    return route
        if fold(name) == fold(prefix):
            break
    matches = []
    name = fold(name)
    for compartment, folder, prefix in declared:
        if name == prefix:
            matches.append((len(prefix), compartment))
        elif name.startswith(prefix + "-"):
            inside = folder_children(c, folder)
            if not inside or not any(real and (name == (child := fold(encode(path))) or
                                               name.startswith(child + "-"))
                                     for path, real in inside.items()):
                continue
            siblings = folder_children(c, folder.parent)
            if siblings is None or any(path != folder and len(sibling := fold(encode(path))) > len(prefix)
                                       and (name == sibling or name.startswith(sibling + "-"))
                                       for path in siblings):
                continue
            matches.append((len(prefix), compartment))
    return max(matches)[1] if matches else "p:" + project_name(folder_name)


def fallback_compartment(c, path, cwd):
    """Use the home spelling for names only; matching keeps the resolved path."""
    cached = getattr(c, "_resolved_home", None)
    if cached is None:
        cached = safe_resolve(c, Path.home(), cwd)
        if isinstance(c, CompartmentMap):
            c._resolved_home = cached
    home, fenced = cached
    path = Path(path)
    if not fenced and path.is_relative_to(home):
        path = Path.home() / path.relative_to(home)
    return "p:" + project_name(encode(path))


def classification_root(c, path, cwd):
    """Cache configured roots only; candidate paths must always be fence-checked afresh."""
    if not isinstance(c, CompartmentMap):
        return safe_resolve(c, path, cwd)[0]
    if c._resolved_classification_roots is None:
        c._resolved_classification_roots = {}
    key = (str(cwd), str(path))
    if key not in c._resolved_classification_roots:
        c._resolved_classification_roots[key] = safe_resolve(c, path, cwd)[0]
    return c._resolved_classification_roots[key]


def path_compartment(c, path, cwd, *, resolve=True, follow_last=True):
    if resolve:
        if follow_last:
            real, fenced = safe_resolve(c, path, cwd)
        else:
            raw = absolute_path(path, cwd)
            parent, parent_fenced = safe_resolve(c, raw.parent, cwd)
            real = parent / raw.name
            fenced = (parent_fenced or matches_fence(Path(os.path.abspath(raw)), lexical_fences(c, cwd))
                      or matches_fence(real, fenced_forms(c, cwd)))
        forms = (real,)
    else:
        absolute = Path(os.path.abspath(absolute_path(path, cwd)))
        forms = (absolute,)
        fenced = matches_fence(absolute, fenced_forms(c, cwd))
    if fenced:
        return "fenced"
    hub = c.get("hub")
    if hub:
        for hub_path in hub["paths"]:
            for form in forms:
                hub_roots = (classification_root(c, hub_path, cwd),) if resolve else (Path(hub_path).expanduser(),)
                for root in hub_roots:
                    if under(form, root) and len(form.parts) > len(root.parts):
                        route = hub_project_compartment(c, hub_path, form.parts[len(root.parts)])
                        if route is not None:
                            return route
    matches = [(len(root.parts), compartment) for compartment, folder in declared_folders(c)
               for root in (((classification_root(c, folder, cwd),) if follow_last else
                             (classification_root(c, folder, cwd),
                              classification_root(c, folder.parent, cwd) / folder.name)) if resolve else (folder,))
               if any(under(form, root) for form in forms)]
    if matches:
        return max(matches)[1]
    if not resolve:
        return fallback_compartment(c, forms[0].parent, cwd)
    directory = forms[0] if forms[0].is_dir() else forms[0].parent
    for ancestor in (directory, *directory.parents):
        if os.path.lexists(ancestor / ".git"):
            base = str(ancestor).split("/.claude/worktrees/", 1)[0]
            return fallback_compartment(c, base, cwd)
    return fallback_compartment(c, directory, cwd)


def folded_project_name(folder):
    """fold(project_name(folder)), with every strip matched in any case: a fence may spell ~/PROJECTS."""
    name = re.sub(r"--claude-worktrees-.*", "", fold(folder))
    prefix = fold(encode(Path.home())) + "-"
    if name.startswith(prefix):
        name = name[len(prefix):]
    else:
        name = re.sub(r"^-(users|home)-[a-z0-9]+-", "", name)
    name = re.sub(r"^projects-", "", name)
    return "." + name[1:] if name.startswith("-") else name


def fence_parts(fence):
    """Fold the fence's absolute path parts and this home's parts without reading either folder."""
    parts = [fold(p) for p in Path(os.path.abspath(Path(fence).expanduser())).parts[1:]]
    home = [fold(p) for p in Path.home().parts[1:]]
    return parts, home


def fence_strips_from_names(fence):
    """True when project_name may drop this fence's whole folder from a record's name: the fence is the
    home folder, ~/projects, ~/.claude, ~/.claude/projects, another Mac's /Users/<name> or /home/<name>,
    whatever the name holds (or its projects), or a folder above one of them. Such a fence leaves no letter
    of itself in the names of the records under it."""
    parts, home = fence_parts(fence)
    if parts[:3] == ["system", "volumes", "data"]:
        parts = parts[3:]
    return (any(target[:len(parts)] == parts for target in
                (home, home + ["projects"], home + [".claude"], home + [".claude", "projects"])) or
            bool(parts and parts[0] in ("users", "home") and
                 (len(parts) <= 2 or (len(parts) == 3 and parts[2] == "projects"))))


def fence_name_spellings(c):
    """Compute folded fence name spellings and the every-record rule once per validated map."""
    cached = getattr(c, "_name_spellings", None)
    if cached is not None:
        return cached
    def spellings(f):
        parts, home = fence_parts(f)
        full_plain = fold(encode(f))
        full_folded = tuple(map(fold, fence_encodings(f)))
        for spelling in (folded_project_name(encode(f)), *map(folded_project_name, fence_encodings(f))):
            yield spelling
            if spelling.startswith("."):
                yield "--" + spelling[1:]
        for enc in (encode(f), *fence_encodings(f)):
            match = re.search(r"--claude(-worktrees)?$", enc, re.I)
            if match:
                spelling = folded_project_name(enc[:match.start()])
                yield spelling
                if spelling.startswith("."):
                    yield "--" + spelling[1:]
        if len(parts) > len(home) + 2 and parts[:len(home) + 2] == home + [".claude", "projects"]:
            spelling = folded_project_name(Path(f).expanduser().parts[len(home) + 3])
            yield spelling
            if spelling.startswith("."):
                yield "--" + spelling[1:]
        yield full_plain
        yield from full_folded
    spellings = tuple(dict.fromkeys(s for f in c["fenced"] for s in spellings(f)))
    result = (spellings, any(fence_strips_from_names(f) for f in c["fenced"]) or "" in spellings)
    if isinstance(c, CompartmentMap):
        c._name_spellings = result
    return result


def fence_name_keys(c):
    """Return (key, anchored) pairs for full fences and project-name tails, once per validated map."""
    cached = getattr(c, "_name_keys", None)
    if cached is not None:
        return cached
    home = fence_key(Path.home()) + "/"

    def keys(fence):
        key = fence_key(os.path.abspath(Path(fence).expanduser()))
        stripped = re.sub(r"/\.claude(?:/worktrees)?$", "", key)
        for full in dict.fromkeys((key, stripped)):
            yield full, False
            if full.startswith(home):
                tail = full[len(home):]
            else:
                other = re.match(r"^/(users|home)/[^/]+(/.*)$", full)
                if other:
                    yield other[2], False
                tail = re.sub(r"^/(users|home)/[^/]+/", "", full)
            tail = re.sub(r"^projects/", "", tail)
            yield tail, bool(tail and not tail.startswith("/") and not (tail[0].isascii() and tail[0].isalnum()))

    cached = tuple(dict.fromkeys(k for f in c["fenced"] for k in keys(f)))
    if isinstance(c, CompartmentMap):
        c._name_keys = cached
    return cached


def project_fenced(c, project):
    """True when a record's project name may come from a fenced folder. The name is all a stored record
    keeps, so a fence on a folder project_name drops from every name (home, ~/projects, or above one)
    fences every record."""
    folded = fold(project)
    dotless = "-" + folded[1:] if folded.startswith(".") else folded
    spellings, every = fence_name_spellings(c)
    runs = fence_folder_runs(c)
    # A project's leading "." stands for a leading "-", which may be a multi-character fold spelled with a "-"
    # first (ŉ as "-n", ᾀ as "--"). Compare that case from the start only: "/", which no spelling holds, pins it.
    pinned = "/" + dotless if folded.startswith(".") else None
    return every or any(dashed_in(s, folded, runs) or dashed_in(s, dotless, runs) or
                        (pinned is not None and s.startswith(".") and dashed_in("/-" + s[1:], pinned, runs))
                        for s in spellings) or any(
                            not k or (key_in(k, folded) or key_in(k, dotless) if not anchored else
                                      folded.startswith(".") and key_in(k, dotless, anchored=True))
                            for k, anchored in fence_name_keys(c))


def record_compartment(c, record):
    """Re-check every read record's project and stored folder spelling against today's fences, so a record
    mined before a fence was added never routes past it; a stored compartment is kept only when both are clear."""
    project = record.get("project") if "compartment" in record else record["project"]
    if isinstance(project, str) and project_fenced(c, project):
        return "fenced"
    stored = record.get("compartment")
    if isinstance(stored, str) and stored.startswith("p:") and len(stored) > 2 and project_fenced(c, stored[2:]):
        return "fenced"
    for key in ("fence_folder", "fence_folder_resolved"):
        if key in record:
            folder = record[key]
            if (not isinstance(folder, str) or not re.fullmatch(r"-[a-z0-9-]*", folder) or
                    stored_folder_fenced(c, folder)):
                return "fenced"
    if "compartment" in record:
        return record["compartment"]
    def matches(folder):
        prefix = fold(project_name(encode(folder)))
        return fold(project) == prefix or fold(project).startswith(prefix + "-")
    found = [(len(project_name(encode(folder))), name) for name, folder in declared_folders(c) if matches(folder)]
    return max(found)[1] if found else "p:" + project


def report_fenced(command, count):
    if count:
        print(f"{command}: left out {count} {'record' if count == 1 else 'records'} from a fenced folder",
              file=sys.stderr)


def unfenced(m, records, command):
    """Drop every stored record a fence covers today, so a record mined before its fence was added never
    reaches a written file or a count. Without a compartment map every record is kept."""
    if m.compartments is None:
        return records
    kept = [r for r in records if record_compartment(m.compartments, r) != "fenced"]
    report_fenced(command, len(records) - len(kept))
    return kept


def cwd_of(args):
    return getattr(args, "cwd", None) or os.environ.get("CLAUDE_PROJECT_DIR") or os.getcwd()


def cwd_compartment(m, cwd=None):
    if m.compartments is None:
        return "all"
    candidates = (cwd, os.environ.get("CLAUDE_PROJECT_DIR"), os.getcwd())
    names = [path_compartment(m.compartments, path, os.getcwd()) for path in candidates if path]
    return "fenced" if "fenced" in names else names[0]


def resolve_compartment(m, compartment="auto", cwd=None):
    current = cwd_compartment(m, cwd)
    if current == "fenced":
        raise Fenced("refusing: this folder is fenced")
    if m.compartments is not None and compartment != "auto":
        if compartment not in (*m.compartments["compartments"], "all") and not (compartment.startswith("p:") and len(compartment) > 2):
            raise CompartmentConfigError("compartments: unknown compartment")
    return current if compartment == "auto" else compartment


@dataclass(frozen=True)
class Member:
    """One crew member's config, compiled once: the filters, the gate mark and the derived names."""
    name: str
    slug: str
    principal: str
    principal_slug: str
    state_dir: Path
    mark_word: str
    excluded: re.Pattern
    personal: crew_filters.Filter
    secret: crew_filters.Filter
    pasted: tuple
    mark: re.Pattern
    queues: str
    queue_answerer: str
    codebook: dict
    principal_subject: str
    sources: object
    compartments: object = None

    @property
    def pick_field(self):
        return f"{self.slug}_pick"

    @property
    def answer_field(self):
        return f"{self.principal_slug}_answer"

    def state(self, name):
        return str(self.state_dir / name)


def compile_pattern(key, pattern, build=functools.partial(re.compile, flags=re.I)):
    try:
        return build(pattern)
    except (re.error, TypeError) as exc:
        raise Failed(f"member config: {key} is not a valid regex ({exc})")


def validate_config(config, source):
    if not isinstance(config, dict):
        raise MemberConfigError(f"member config: {source} must be a JSON object")
    filters = config.get("filters", {})
    if not isinstance(filters, dict):
        raise Failed(f"member config: {source}: filters must be a JSON object")
    if "pasted_prefixes" in filters:
        prefixes = filters["pasted_prefixes"]
        if not isinstance(prefixes, list) or not all(isinstance(v, str) for v in prefixes):
            raise Failed(f"member config: {source}: filters.pasted_prefixes must be a list of strings")
    if "queue_answerer" in config and not (isinstance(config["queue_answerer"], str) and config["queue_answerer"]):
        raise Failed(f"member config: {source}: queue_answerer must be a non-empty string")


def shown(text):
    return "".join("?" if unicodedata.category(ch)[0] == "C" else ch for ch in text)


DATA_VOLUME = Path("/System/Volumes/Data")


def mac_alias(path):
    """The start of path that a Mac may use as a second name for other folders, or None."""
    if len(path.parts) > 1 and path.parts[1].startswith("."):
        if fold(path.parts[1]) == ".resolve" and len(path.parts) > 2:
            return "/" + path.parts[1] + "/" + path.parts[2]
        return "/" + path.parts[1]
    if under(path, DATA_VOLUME):
        return str(DATA_VOLUME)
    return None


def refuse_two_slashes(kind, value, path):
    """Python keeps exactly two leading slashes as the anchor, so //x never matches /x and would fence nothing."""
    if path.anchor != "/":
        raise CompartmentConfigError(
            f'compartments: the {kind} folder {shown(value)} starts with "//", which is not the same folder as one '
            '"/"; write it with one "/" at the start')


def follow_rule(c, home, home_resolved, home_path):
    """The follow folders' spellings, and whether a link at a path may be followed."""
    follow_forms = {}
    for value in c.get("follow", []):
        path = Path(os.path.abspath(absolute_path(value, Path.cwd())))
        follow_forms[path] = value
        if under_follow(path, home):
            follow_forms[home_resolved.joinpath(*path.parts[len(home.parts):])] = value

    home_parts = {tuple(unicodedata.normalize("NFC", part) for part in path.parts) for path in home_path}

    def allowed(candidate):
        return (tuple(unicodedata.normalize("NFC", part) for part in candidate.parts) in home_parts
                or any(under_follow(candidate, folder) for folder in follow_forms))

    return follow_forms, allowed


def refuse_fence_links(c):
    for value in c.get("follow", []):
        if ".." in Path(value).expanduser().parts:
            raise CompartmentConfigError(
                f'compartments: the follow folder {shown(value)} has a ".." part; write it without ".."')
        follow = Path(os.path.abspath(absolute_path(value, Path.cwd())))
        refuse_two_slashes("follow", value, follow)
        prefix = mac_alias(follow)
        if prefix:
            raise CompartmentConfigError(
                f"compartments: the follow folder {shown(value)} starts with {shown(prefix)}, "
                "a second name the Mac uses for other folders; "
                f"write its path without {shown(prefix)}, or, if it has no path without it, "
                "move the folder into your home folder")
        for fence_value in c["fenced"]:
            fence = Path(os.path.abspath(absolute_path(fence_value, Path.cwd())))
            if under(follow, fence):
                raise CompartmentConfigError(
                    f"compartments: the follow folder {shown(value)} is inside the fenced folder {shown(fence_value)}; "
                    "a fenced folder's links are never followed")
    for value in c["fenced"]:
        if ".." in Path(value).expanduser().parts:
            raise CompartmentConfigError(
                f'compartments: the fenced folder {shown(value)} has a ".." part; write it without ".."')
        fence = Path(os.path.abspath(absolute_path(value, Path.cwd())))
        refuse_two_slashes("fenced", value, fence)
        prefix = mac_alias(fence)
        if prefix:
            raise CompartmentConfigError(
                f"compartments: the fenced folder {shown(value)} starts with {shown(prefix)}, "
                "a second name the Mac uses for other folders; "
                f"write its path without {shown(prefix)}, or, if it has no path without it, "
                "move the folder into your home folder")
    values = c["fenced"]
    lexical = [Path(os.path.abspath(absolute_path(value, Path.cwd()))) for value in values]
    if not lexical:
        return
    looked = []
    home_path = []
    try:
        home = Path(os.path.abspath(Path.home()))
        home_resolved, home_blocked = walk_resolve(home, FenceRoots(lexical), looked=home_path)
        looked.extend(home_path)
        if home_blocked:
            raise ValueError("home is fenced")
    except (OSError, ValueError):
        raise CompartmentConfigError(
            "compartments: cannot check the home folder, so the fenced folders cannot be checked")
    prefix = mac_alias(home_resolved)
    if prefix:
        raise CompartmentConfigError(
            f"compartments: the home folder is reached through a link into {shown(prefix)}, "
            "a second name the Mac uses for other folders; "
            f"Voice can only fence folders when the home folder has a path without {shown(prefix)}")
    follow_forms, allowed = follow_rule(c, home, home_resolved, home_path)

    def may_follow(candidate):
        if allowed(candidate):
            if not (len(candidate.parts) < len(home.parts) and under(home, candidate)):
                linked[i] = True
            return True
        return False

    resolved, linked = {}, {}
    for i in sorted(range(len(values)), key=lambda i: len(lexical[i].parts)):
        guards = FenceRoots([path for j, path in enumerate(lexical) if j != i] + list(resolved.values()))
        linked[i] = False
        try:
            parent, blocked = walk_resolve(lexical[i].parent, guards, may_follow=may_follow, looked=looked)
        except UnfollowedLink as exc:
            link = exc.args[0]
            for root in (home_resolved, home):
                if under(link, root):
                    link = Path("~").joinpath(*link.parts[len(root.parts):])
                    break
            raise CompartmentConfigError(
                f'compartments: the fenced folder {shown(values[i])} is reached through the link {shown(str(link))}, '
                'which is not in a "follow" folder; add the folder that holds the link to "follow", '
                'or write the fence by its real path')
        except (OSError, ValueError):
            raise CompartmentConfigError(
                f"compartments: cannot check whether the fenced folder {shown(values[i])} is a link")
        if blocked:
            raise CompartmentConfigError(
                f"compartments: the fenced folder {shown(values[i])} is reached through another fenced folder; "
                "fence only that folder")
        resolved[i] = parent / lexical[i].name
        prefix = mac_alias(resolved[i])
        if prefix:
            raise CompartmentConfigError(
                f"compartments: the fenced folder {shown(values[i])} is reached through a link "
                f"into {shown(prefix)}, a second name the Mac uses for other folders; "
                f"Voice can only fence a folder it can name without {shown(prefix)}, so move the folder "
                "into your home folder or fence the folder the link stands in for")
    for i, inner in enumerate(values):
        for j, outer in enumerate(values):
            if i == j or inner == outer:
                continue
            if any(len(inner_path.parts) > len(outer_path.parts) and under(inner_path, outer_path)
                   for inner_path in (lexical[i], resolved[i])
                   for outer_path in (lexical[j], resolved[j])):
                raise CompartmentConfigError(
                    f"compartments: the fenced folder {shown(inner)} is inside the fenced folder {shown(outer)}; "
                    f"fence only {shown(outer)}")
    for path, value in follow_forms.items():
        for j, fence_value in enumerate(values):
            if under(path, resolved[j]):
                raise CompartmentConfigError(
                    f"compartments: the follow folder {shown(value)} is inside the fenced folder {shown(fence_value)}; "
                    "a fenced folder's links are never followed")
    if isinstance(c, CompartmentMap):
        c._load_fence_forms = {i: resolved[i] for i in range(len(values))}
    found, identities = {}, set()
    for linked_parent in (False, True):
        for i, value in enumerate(values):
            if linked[i] != linked_parent:
                continue
            try:
                info = os.lstat(resolved[i])
            except (FileNotFoundError, NotADirectoryError):
                continue
            except (OSError, ValueError):
                raise CompartmentConfigError(
                    f"compartments: cannot check whether the fenced folder {shown(value)} is a link")
            identity = (info.st_dev, info.st_ino)
            if stat.S_ISLNK(info.st_mode) and identity not in identities:
                identities.add(identity)
                k = next(k for k in range(len(values))
                         if tuple(map(fold, resolved[k].parts)) == tuple(map(fold, resolved[i].parts)))
                found[k] = values[k]
        if found:
            links = [Path(found[k]).expanduser() for k in sorted(found)]
            clauses = [f'compartments: the fenced folder {shown(found[k])} is a link; '
                       'put the folder it points to in "fenced" instead, or remove the link'
                       for k in sorted(found)]
            raise FenceLinkError("; ".join(clauses), links)

    for j, value in enumerate(values):
        if any(matches_fence(path, FenceRoots([resolved[j], lexical[j]])) for path in looked):
            raise CompartmentConfigError(
                f"compartments: checking the fenced folders looked inside the fenced folder {shown(value)}, "
                "because another path leads into it through a link; write each fenced folder by its real path")


def post_fence_link_todos(argv, links):
    def run(*args):
        command = args[0]
        try:
            result = subprocess.run([*argv, *args], stdin=subprocess.DEVNULL, capture_output=True,
                                    timeout=10, check=False)
        except subprocess.TimeoutExpired:
            return None, f"could not add a TODO item: todo_command {command} timed out"
        except OSError:
            return None, "could not add a TODO item: cannot run todo_command"
        if result.returncode:
            return None, f"could not add a TODO item: todo_command {command} exited {result.returncode}"
        return result, None

    result, note = run("list", "--json")
    if note:
        return note
    try:
        data = json.loads(result.stdout.decode("utf-8"))
    except (ValueError, RecursionError):
        data = None
    if not isinstance(data, dict) or not isinstance(data.get("open"), list):
        return "could not add a TODO item: todo_command list printed no open list"
    texts = [" ".join(item["text"].split()) for item in data["open"]
             if isinstance(item, dict) and isinstance(item.get("text"), str)]
    for link in links:
        text = (f"Voice refused a compartment map: the fenced folder {shown(str(link))} is a link. "
                'Put the folder it points to in "fenced" instead, or remove the link.')
        if " ".join(text.split()) in texts:
            continue
        _, failure = run("add", text)
        note = note or failure
    return note


def load_member(config):
    validate_config(config, "member.json")
    missing = [k for k in REQUIRED if k not in config]
    missing += [f"filters.{k}" for k in REQUIRED_FILTERS if k not in (config.get("filters") or {})]
    if missing:
        raise Failed(f"member config: missing {', '.join(missing)}")
    todo_command = config.get("todo_command")
    if "todo_command" in config:
        if (not isinstance(todo_command, list) or not todo_command
                or any(not isinstance(value, str) or not value or "\x00" in value or "\n" in value
                       for value in todo_command)
                or not todo_command[0].startswith(("/", "~/"))):
            raise MemberConfigError("member config: todo_command must be a list of strings whose first is an "
                                    "absolute or ~/ path")
        todo_command = [os.path.expanduser(value) if value.startswith("~/") else value
                        for value in todo_command]
    f = config["filters"]
    word = re.escape(config["mark_word"])
    # Gate labels use (Recommended), (Recommended · <Name>), or (<Name>).
    mark = re.compile(rf"\s*\(\s*(recommended|{word})(?:\s*[·•/+,&-]\s*(recommended|{word}))?\s*\)", re.I)
    compartments = None
    if "compartments" in config:
        value = config["compartments"]
        if value is True:
            raise CompartmentConfigError(MAP_ELSEWHERE)
        if isinstance(value, str) and not value.startswith(("/", "~/")):
            raise Failed("compartments: a path given to load_member must be absolute or start with ~/")
        compartments = read_compartments(value, Path.cwd()) if isinstance(value, str) else check_compartments(value)
        try:
            refuse_fence_links(compartments)
        except FenceLinkError as exc:
            if todo_command:
                note = post_fence_link_todos(todo_command, exc.links)
                if note:
                    exc.args = (f"{exc} ({note})",)
            raise
    return Member(name=config["name"], slug=config["slug"], principal=config["principal"],
                  principal_slug=config["principal_slug"], state_dir=Path(config["state_dir"]).expanduser(),
                  mark_word=config["mark_word"],
                  excluded=compile_pattern("filters.excluded_folders", f["excluded_folders"]),
                  personal=compile_pattern("filters.personal", f["personal"], crew_filters.Filter),
                  secret=compile_pattern("filters.secret", f["secret"], crew_filters.Filter),
                  pasted=tuple(f["pasted_prefixes"]), mark=mark, queues=config.get("queues"),
                  queue_answerer=config.get("queue_answerer"),
                  codebook=config.get("codebook") or {},
                  principal_subject=config.get("principal_pronouns", "they/them").split("/")[0],
                  sources=config.get("sources"),
                  compartments=compartments)


def json_depth(text):
    """Count nesting without parsing JSON or counting brackets inside strings."""
    depth = deepest = 0
    in_string = escaped = False
    for char in text:
        if in_string:
            if escaped:
                escaped = False
            elif char == "\\":
                escaped = True
            elif char == '"':
                in_string = False
        elif char == '"':
            in_string = True
        elif char in "[{":
            depth += 1
            deepest = max(deepest, depth)
        elif char in "]}":
            depth -= 1
    return deepest


def read_json(path):
    try:
        text = path.read_text()
        if json_depth(text) > MAX_CONFIG_DEPTH:
            raise MemberConfigError(f"member config: {path.name}: nested deeper than {MAX_CONFIG_DEPTH} levels")
        return json.loads(text)
    except (RecursionError, UnicodeDecodeError):
        raise MemberConfigError(f"member config: {path.name}: cannot read JSON file")
    except ValueError as exc:
        raise MemberConfigError(f"member config: {path} is not JSON ({exc})")


def read_member(path):
    """member.json, with the gitignored private.json beside it laid over: its filters extend the
    member's (a record is dropped if either pattern matches), and any other key replaces the member's."""
    path = Path(path).expanduser()
    config = read_json(path)
    validate_config(config, path)
    if "sources" in config:
        raise Failed(f"member config: {path.name}: sources belong in private.json, never in a committed file")
    private = path.with_name("private.json")
    if not private.is_file():
        if "compartments" in config:
            config["compartments"] = read_compartments(config["compartments"], path.parent)
        return config
    extra = read_json(private)
    validate_config(extra, private)
    merged = {**config, **{k: v for k, v in extra.items() if k != "filters"}}
    filters = dict(config.get("filters") or {})
    for key, value in (extra.get("filters") or {}).items():
        if key != "pasted_prefixes" and not isinstance(value, str):
            raise Failed(f"member config: private.json: filters.{key} must be a string (a regex)")
        if key == "pasted_prefixes":
            filters[key] = [*filters.get(key, []), *value]
        elif filters.get(key):
            filters[key] = f"(?:{filters[key]})|(?:{value})"
        else:
            filters[key] = value
    merged["filters"] = filters
    if "compartments" in merged:
        compartments = read_compartments(merged["compartments"], path.parent)
        private_filters = extra.get("filters") or {}
        for entry in compartments["compartments"].values():
            for key, override in entry.get("filters", {}).items():
                if key in private_filters:
                    pattern = f"(?:{override})|(?:{private_filters[key]})"
                    entry["filters"][key] = pattern
        merged["compartments"] = compartments
    return merged


def project_name(folder):
    name = re.sub(r"--claude-worktrees-.*", "", folder)
    # Claude Code names a project folder by its path with every non-alphanumeric character as "-".
    prefix = re.sub(r"[^A-Za-z0-9]", "-", str(Path.home())) + "-"
    if name.startswith(prefix):
        name = name[len(prefix):]
    else:
        # A folder mined on another Mac: drop that home too, as far as its encoding allows.
        name = re.sub(r"^-(Users|home)-[A-Za-z0-9]+-", "", name)
    name = re.sub(r"^projects-", "", name)
    return "." + name[1:] if name.startswith("-") else name


def record_id(kind, session, when, text):
    digest = hashlib.sha1(f"{session}\n{when}\n{text}".encode()).hexdigest()[:12]
    return f"{kind}:{digest}"


def marks(m, label):
    return {word.lower() for match in m.mark.findall(label) for word in match if word}


def recommended_label(m, labels):
    return next((label for label in labels if "recommended" in marks(m, label)), None)


def member_label(m, labels):
    return next((label for label in labels if m.mark_word.lower() in marks(m, label)), None)


def parse_answer(answer, labels, multi):
    """Their picks among the labels, and whatever they wrote in their own words."""
    if not multi:
        return ([answer], "") if answer in labels else ([], answer.strip())
    picks, rest = [], answer
    for label in sorted(labels, key=len, reverse=True):
        if label in rest:
            picks.append(label)
            rest = rest.replace(label, "", 1)
    return picks, re.sub(r"\s*,(\s*,)+\s*", ", ", rest).strip(" ,")


def list_answer(answer, labels):
    """Exact label picks in list order, and the remaining own words."""
    picks, own_words = [], []
    for item in answer:
        if item in labels:
            if item not in picks:
                picks.append(item)
        else:
            text = item.strip()
            if text:
                own_words.append(text)
    return picks, ", ".join(own_words)


def outcome(picks, own_words, recommended):
    if own_words:
        return "own_words"
    if recommended is None:
        return "no_rec"
    return "took_rec" if recommended in picks else "other_option"


def questions_in(m, record, session, project):
    result = record.get("toolUseResult")
    if not (isinstance(result, dict) and "questions" in result and "answers" in result):
        return []
    out = []
    for q in result["questions"]:
        answer = result["answers"].get(q.get("question"))
        if answer is None:
            continue
        options = [{"label": o.get("label", ""), "description": o.get("description", "")}
                   for o in q.get("options", [])]
        labels = [o["label"] for o in options]
        multi = bool(q.get("multiSelect"))
        picks, own_words = (list_answer(answer, labels) if isinstance(answer, list)
                            else parse_answer(str(answer), labels, multi))
        recommended = recommended_label(m, labels)
        notes = ((result.get("annotations") or {}).get(q["question"]) or {}).get("notes") or ""
        out.append({"id": record_id("question", session, record["timestamp"], q["question"]),
                    "kind": "question", "timestamp": record["timestamp"], "project": project,
                    "header": q.get("header", ""), "question": q["question"], "multiSelect": multi,
                    "options": options, "recommended": recommended, m.pick_field: member_label(m, labels),
                    "picks": picks, "own_words": own_words, "notes": notes,
                    "outcome": outcome(picks, own_words, recommended)})
    return out


def text_blocks(content):
    """Text strings from a message's string content or typed block list."""
    if isinstance(content, str):
        return [content]
    return [b.get("text", "") for b in content or []
            if isinstance(b, dict) and b.get("type") == "text"]


def typed_text(m, record):
    """Their own words in a user record, or None for anything a tool or another session wrote."""
    if record.get("isMeta") or record.get("isCompactSummary"):
        return None
    if (record.get("origin") or {}).get("kind") != "human":
        return None
    content = record.get("message", {}).get("content")
    blocks = text_blocks(content)
    text = "\n".join(t for t in (REMINDER.sub("", b).strip() for b in blocks) if t and not t.startswith("<"))
    return own_message(m, text)


def own_message(m, text):
    """The text, unless it is empty, pasted, a one-word nudge or too long to be typed."""
    if not text or text.startswith(m.pasted) or text.lower() in NOISE or len(text) > MAX_MESSAGE_CHARS:
        return None
    return text


def assistant_text(record):
    content = record.get("message", {}).get("content")
    return "\n".join(text_blocks(content))


def searchable(record):
    if record["kind"] == "message":
        return record["text"]
    labels = " ".join(o["label"] for o in record["options"])
    return " ".join((record["question"], labels, " ".join(record["picks"]), record["own_words"], record["notes"]))


def filtered(record):
    """Everything a record keeps, including the reply it answered: what the privacy filters read."""
    text = " ".join((searchable(record), record.get("context", ""), record.get("project", "")))
    if record["kind"] == "question":
        text += " " + record["header"] + " " + " ".join(o["description"] for o in record["options"])
    return text


def parse_session(lines):
    """Parse session lines, skipping invalid JSON just as a transcript read does."""
    records = []
    for line in lines:
        try:
            records.append(json.loads(line))
        except ValueError:
            continue
    return records


def read_session(path):
    return parse_session(path.read_text(errors="ignore").splitlines())


def harvest(m, path, project, records=None):
    return [record for record, _ in _harvest(m, path, project, records)]


def _harvest(m, path, project, records=None):
    seen, context = set(), ""
    for r in read_session(path) if records is None else records:
        if r.get("type") == "assistant":
            context = assistant_text(r).strip() or context
        if r.get("type") != "user" or not r.get("timestamp"):
            continue
        if isinstance(r.get("uuid"), str) and r["uuid"] in seen:
            continue
        harvested = questions_in(m, r, path.stem, project)
        text = typed_text(m, r)
        if text is not None:
            harvested.append(message_record(path.stem, r["timestamp"], project, text, context))
        if harvested and isinstance(r.get("uuid"), str):
            seen.add(r["uuid"])
        for record in harvested:
            yield record, r.get("cwd")


def message_record(session, when, project, text, context):
    return {"id": record_id("message", session, when, text), "kind": "message", "timestamp": when,
            "project": project, "text": text, "context": context[-CONTEXT_CHARS:]}


def privacy(m, record, *, personal=None):
    """Which filter drops the record: "secret", "personal", or None to keep it."""
    text = filtered(record)
    if m.secret.search(text):
        return "secret"
    if (m.personal if personal is None else personal).search(text):
        return "personal"
    return None


def mark_split(records, holdout, cutoff):
    questions = sorted(r["timestamp"] for r in records if r["kind"] == "question")
    if cutoff is None and questions:
        held = max(1, round(len(questions) * holdout))
        cutoff = questions[len(questions) - held]
    for r in records:
        r["split"] = "heldout" if cutoff is not None and r["timestamp"] >= cutoff else "train"
    return cutoff


def private_directory(path):
    """Create missing directories with mode 0700 and return an open directory descriptor."""
    path = Path(path).expanduser().resolve()
    directory_flags = os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW
    parent_fd = os.open(path.anchor, directory_flags)
    try:
        for part in path.parts[1:]:
            try:
                os.mkdir(part, 0o700, dir_fd=parent_fd)
            except FileExistsError:
                pass
            child_fd = os.open(part, directory_flags, dir_fd=parent_fd)
            os.close(parent_fd)
            parent_fd = child_fd
        return parent_fd
    except OSError:
        os.close(parent_fd)
        raise


def private_write(path, text):
    """Atomically replace private output through exclusive, owner-only temporary files."""
    path = Path(path).expanduser()
    parent_fd = private_directory(path.parent)
    temporary = None
    try:
        temporary_name = "." + path.name + "." + uuid.uuid4().hex + ".tmp"
        fd = os.open(temporary_name, os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW,
                     0o600, dir_fd=parent_fd)
        temporary = temporary_name
        with os.fdopen(fd, "w", encoding="utf-8") as output:
            os.fchmod(output.fileno(), 0o600)
            output.write(text)
        os.replace(temporary, path.name, src_dir_fd=parent_fd, dst_dir_fd=parent_fd)
        temporary = None
    finally:
        if temporary is not None:
            try:
                os.unlink(temporary, dir_fd=parent_fd)
            except FileNotFoundError:
                pass
        os.close(parent_fd)


def write_jsonl(path, records):
    private_write(path, "".join(json.dumps(r, ensure_ascii=False) + "\n" for r in records))


def read_jsonl(path):
    return [json.loads(line) for line in Path(path).read_text().split("\n") if line.strip()]


def transcript_root(m, path):
    root = Path(path).expanduser()
    if m.compartments is not None and path_compartment(m.compartments, root, os.getcwd()) == "fenced":
        raise Fenced("refusing: fenced")
    return root


def entry_fenced(c, path, real, cwd):
    """Check listed and resolved entry paths without looking at either.
    Equal paths need only fenced_forms, which holds every root lexical_fences holds.
    """
    if path != real:
        path = Path(os.path.abspath(absolute_path(path, cwd)))
        if path != real and matches_fence(path, lexical_fences(c, cwd)):
            return True
    return matches_fence(real, fenced_forms(c, cwd))


def transcript_place(m, folder, real_parent=None, cwd=None):
    """Return the compartment and resolved folder, or ("fenced", None), checking fences before reading.
    With no map, return (None, folder).
    """
    if m.compartments is None:
        return None, folder
    name = folder_compartment(m.compartments, folder.name)
    if name == "fenced":
        return "fenced", None
    if cwd is None:
        cwd = os.getcwd()
    if real_parent is not None:
        real = real_parent / folder.name
        if entry_fenced(m.compartments, folder, real, cwd):
            return "fenced", None
        try:
            mode = os.lstat(real).st_mode
        except FileNotFoundError:
            return name, real
        if not stat.S_ISLNK(mode):
            return name, real
    real, fenced = safe_resolve(m.compartments, folder, cwd)
    return ("fenced", None) if fenced else (name, real)


def transcript_compartment(m, folder):
    return transcript_place(m, folder)[0]


def old_regular_file(c, path, real_folder, cutoff, cwd=None):
    """True for an old regular file in a folder that has passed its fence checks; never probe a fenced name.
    A link is never skipped here because its own age says nothing about its target.
    """
    if cwd is None:
        cwd = os.getcwd()
    real = real_folder / path.name
    if entry_fenced(c, path, real, cwd):
        return False
    try:
        info = os.lstat(real)
    except OSError:
        return False
    return stat.S_ISREG(info.st_mode) and info.st_mtime < cutoff


def hub_compartment(c, folder_name, compartment, records):
    hub = c.get("hub")
    if not hub:
        return compartment
    name = fold(re.sub(r"--claude-worktrees-.*", "", folder_name, flags=re.I))
    if any(name.startswith(fold(encode(path)) + "-") for path in hub["paths"]):
        return compartment
    parents = [fold(encode(Path(path).expanduser().parent)) for path in hub["paths"]]
    owners = {path: path_compartment(c, Path(path).expanduser().parent, os.getcwd()) for path in hub["paths"]}
    if not any(compartment == owners[path] and (name == parent or name.startswith(parent + "-"))
               for path, parent in zip(hub["paths"], parents)):
        return compartment
    home = str(Path.home())
    forms = {}
    for path in hub["paths"]:
        absolute = str(Path(path).expanduser())
        forms[absolute] = path
        if fold(absolute).startswith(fold(home) + "/"):
            suffix = absolute[len(home):]
            forms.update((form, path) for form in ("~" + suffix, "$HOME" + suffix, "${HOME}" + suffix))
    # Inspect every slash-delimited project, then compare its preceding hub text
    # with fold on both sides. Keep the original capture for unknown project names.
    pattern = re.compile(r"/([^/\s\"'`;&|)><]+)(?=/|$|[\s\"'`;&|)><])")
    folded_forms = [(fold(form), path) for form, path in forms.items()]
    window = 4 * max(map(len, forms)) + 16
    last_components = {fold(Path(form).name) for form in forms}
    route_cache = {}
    routes = set()
    work = 0

    def folded(text):
        # Count what fold is handed, so a wider slice counts even when the result is cut afterwards.
        nonlocal work
        work += 1 + len(text)
        return fold(text)

    try:
        for record in records:
            if record.get("type") != "assistant":
                continue
            content = record.get("message", {}).get("content", [])
            for block in content if isinstance(content, list) else []:
                if not isinstance(block, dict) or block.get("type") != "tool_use":
                    continue
                for _, value, is_key in string_paths(block.get("input", {})):
                    if is_key:
                        continue
                    folded_value = folded(value)
                    if not any(component in folded_value for component in last_components):
                        continue
                    for match in pattern.finditer(value):
                        prefix = folded(value[max(0, match.start() - window):match.start()])
                        work += len(folded_forms)
                        for form, hub_path in folded_forms:
                            if prefix.endswith(form):
                                key = (hub_path, match.group(1))
                                if key not in route_cache:
                                    route_cache[key] = hub_project_compartment(c, *key)
                                route = route_cache[key]
                                if route is not None:
                                    routes.add(route)
    finally:
        WORK_STEPS["hub"] += work
    routes.discard(compartment)
    return "hub-mixed" if len(routes) > 1 else next(iter(routes), compartment)


def look_spellings(path):
    """path, and path with a leading "//" written as one "/": Python keeps "//" as its own anchor, but the Mac
    and Linux open //a as /a."""
    if path.anchor == "//":
        return path, Path("/").joinpath(*path.parts[1:])
    return (path,)


def fence_spellings(fence):
    """fence, and its /System/Volumes/Data spelling: on a Mac the data volume is a second name for every folder
    on it, and it is a mount, not a link, so no resolve turns it back."""
    if under(fence, DATA_VOLUME):
        return (fence,)
    # parts[1:] drops a "/" anchor: refuse_fence_links refuses a fence written with "//" or in the Data spelling.
    return fence, DATA_VOLUME.joinpath(*fence.parts[1:])


def overlaps_fenced(m, root):
    if m.compartments is None:
        return False
    c = m.compartments
    if safe_resolve(c, root, os.getcwd())[1]:
        return True
    forms = [spelling for form in path_forms(root, os.getcwd(), c) for spelling in look_spellings(form)]
    return any(under(spelling, form) for fenced in fenced_forms(c, os.getcwd())
               for spelling in fence_spellings(fenced) for form in forms)


def refuse_fenced_root(m, root):
    if overlaps_fenced(m, root):
        raise Failed("refusing: folder root overlaps fenced paths")


def queue_files(m, queues):
    root = Path(queues).expanduser()
    if m.compartments is None:
        yield from sorted(root.glob("*/queue.md"))
        return
    if path_compartment(m.compartments, root, os.getcwd()) == "fenced":
        return
    for folder in sorted(root.iterdir()):
        path = folder / "queue.md"
        if path_compartment(m.compartments, path, os.getcwd()) != "fenced" and path.is_file():
            yield path


def queue_compartment(m, path):
    if m.compartments is None:
        return {}
    c = m.compartments
    root, name = path.parent.parent, path.parent.name
    real_root, fenced = safe_resolve(c, root, os.getcwd())
    if fenced:
        return {"compartment": "fenced"}
    if safe_resolve(c, real_root / name, os.getcwd())[1]:
        return {"compartment": "fenced"}
    hub = c.get("hub")
    if hub:
        for hub_path in hub["paths"]:
            real_hub, blocked = safe_resolve(c, hub_path, os.getcwd())
            if not blocked and fold(str(real_hub)) == fold(str(real_root)):
                return {"compartment": route_compartment(hub, name)}
    return {"compartment": path_compartment(c, real_root / name, os.getcwd(), follow_last=False)}


def mining_filter(m, compartment, key):
    """Select a compiled compartment override for mine, falling back per key."""
    fallback = m.excluded if key == "excluded_folders" else m.personal
    if m.compartments is None:
        return fallback
    return m.compartments.filters.get(compartment, {}).get(key, fallback)


def cwd_resolution(c, path, cache):
    """The folded spelling of a message's absolute cwd with its links followed, as `record` resolves work, and
    whether that path is fenced. path is the cwd as written (absolute, ".." kept, never normalised), so a ".."
    after a link goes up from where the link leads. Nothing inside a fence is looked at (walk_resolve checks each
    part before lstat). A cwd that can't be walked is fenced: a mined record fails closed."""
    key = str(path)
    if key not in cache:
        try:
            resolved, fenced = safe_resolve(c, path, "/")
            cache[key] = (fold(encode(resolved)), fenced)
        except (OSError, ValueError, RecursionError):
            cache[key] = (None, True)
    return cache[key]


def record_cwd_drop_reason(m, record, *, excluded=None, resolutions=None):
    cwd = record.get("cwd")
    if not isinstance(cwd, str) or not cwd:
        return None
    cwd_folder = encode(cwd)
    c = m.compartments
    if c is not None and (folder_compartment(c, cwd_folder) == "fenced" or
            matches_fence(Path(os.path.abspath(os.path.expanduser(cwd))), lexical_fences(c, os.getcwd()))):
        return "fenced"
    if c is not None and resolutions is not None:
        # A cwd that stays relative can't be placed, so it fails closed.
        if lexical_path(cwd, None) is None or cwd_resolution(c, absolute_path(cwd, "/"), resolutions)[1]:
            return "fenced"
    if (m.excluded if excluded is None else excluded).search(cwd_folder):
        return "excluded"
    return None


def cmd_mine(m, args):
    root = transcript_root(m, args.projects)
    kept, excluded, dropped, fenced, duplicates = {}, 0, Counter(), 0, 0
    resolutions = {}
    for folder in sorted(root.iterdir()):
        compartment = transcript_compartment(m, folder)
        if compartment == "fenced":
            fenced += 1
            continue
        if not folder.is_dir():
            continue
        member_excluded = m.excluded.search(folder.name)
        override_excluded = mining_filter(m, compartment, "excluded_folders")
        if override_excluded.search(folder.name):
            excluded += 1
            continue
        admitted = bool(member_excluded)
        project = project_name(folder.name)
        for path in sorted(folder.glob("*.jsonl")):
            if m.compartments is not None and path_compartment(m.compartments, path, os.getcwd()) == "fenced":
                continue
            records = read_session(path)
            allowed = []
            for record in records:
                reason = record_cwd_drop_reason(m, record, excluded=override_excluded if admitted else None,
                                                resolutions=resolutions)
                if reason:
                    dropped[reason] += 1
                else:
                    allowed.append(record)
            records = allowed
            session_compartment = hub_compartment(m.compartments, folder.name, compartment, records) if m.compartments is not None else None
            if admitted:
                if session_compartment != compartment:
                    dropped["excluded"] += len(records)
                    continue
                allowed = []
                for record in records:
                    cwd = record.get("cwd")
                    if isinstance(cwd, str) and cwd and folder_compartment(m.compartments, encode(cwd)) != compartment:
                        dropped["excluded"] += 1
                    else:
                        allowed.append(record)
                records = allowed
            for h, cwd in _harvest(m, path, project, records):
                cwd_folder = encode(cwd) if isinstance(cwd, str) and cwd else None
                spelling_path = lexical_path(cwd, None) if isinstance(cwd, str) and cwd else None
                if spelling_path is not None:
                    h["fence_folder"] = fold(encode(spelling_path))
                    if m.compartments is not None:
                        resolved_spelling, _ = cwd_resolution(m.compartments, absolute_path(cwd, "/"), resolutions)
                        if resolved_spelling is not None and resolved_spelling != h["fence_folder"]:
                            h["fence_folder_resolved"] = resolved_spelling
                if m.compartments is not None:
                    h["compartment"] = session_compartment
                own_record = (session_compartment == compartment and
                              (cwd_folder is None or (m.compartments is not None and
                               folder_compartment(m.compartments, cwd_folder) == compartment)))
                personal = mining_filter(m, compartment, "personal") if own_record else m.personal
                if own_record and m.compartments is not None:
                    h["filtered_as"] = compartment
                reason = privacy(m, h, personal=personal)
                if reason:
                    dropped[reason] += 1
                else:
                    score = 0
                    if cwd_folder is not None and folder.name.isascii():
                        name = folder.name.lower()
                        stripped = re.sub(r"--claude-worktrees-.*", "", name)
                        cwd_name = cwd_folder.lower()
                        if cwd_name == name:
                            score = 3
                        elif cwd_name == stripped:
                            score = 2
                        elif cwd_name.startswith(stripped + "-"):
                            score = 1
                    if h["id"] in kept:
                        duplicates += 1
                        if score <= kept[h["id"]][1]:
                            continue
                    kept[h["id"]] = (h, score)
    kept = sorted((record for record, _ in kept.values()), key=lambda r: (r["timestamp"], r["id"]))
    cutoff = mark_split(kept, args.holdout, args.cutoff)
    write_jsonl(args.out, kept)
    questions = [r for r in kept if r["kind"] == "question"]
    held = sum(r["split"] == "heldout" for r in questions)
    span = f"{kept[0]['timestamp'][:10]} → {kept[-1]['timestamp'][:10]}" if kept else "none"
    print(f"mined {len(questions)} questions ({held} held out) and {len(kept) - len(questions)} messages, "
          f"{span}; held out from {cutoff or 'nothing'}")
    print(f"dropped {excluded} excluded folders, {dropped['personal']} personal records, "
          f"{dropped['secret']} secret records" + (f", {fenced} fenced folders" if m.compartments is not None else "") +
          (f", {dropped['fenced']} fenced records" if dropped['fenced'] else "") +
          (f", {dropped['excluded']} excluded records" if dropped['excluded'] else "") +
          (f", {duplicates} duplicate records" if duplicates else ""))
    return 0


def check_labels(corpus, labels):
    ids = {r["id"]: r for r in corpus}
    missing = sorted(i for i, r in ids.items() if r["split"] == "train" and i not in labels)
    unknown = sorted(labels.keys() - ids.keys())
    peeked = sorted(i for i, label in labels.items() if i in ids and ids[i]["split"] == "heldout" and "reason" in label)
    problems = []
    if missing:
        problems.append(f"unlabelled {', '.join(missing)}")
    if unknown:
        problems.append(f"unknown {', '.join(unknown)}")
    if peeked:
        problems.append(f"held-out records carry a reason: {', '.join(peeked)}")
    if problems:
        raise Failed("labels do not match the corpus: " + "; ".join(problems))


def share(n, total):
    return round(n / total, 4) if total else 0.0


def tally(corpus, labels):
    check_labels(corpus, labels)
    out = defaultdict(lambda: {"questions": 0, "took_rec": 0, "other_option": 0, "own_words": 0,
                               "no_rec": 0, "messages": 0, "rec_share": 0.0, "last_seen": ""})
    for r in corpus:
        if r["split"] != "train":
            continue
        c = out[labels[r["id"]]["category"]]
        if r["kind"] == "question":
            c["questions"] += 1
            c[r["outcome"]] += 1
        else:
            c["messages"] += 1
        c["last_seen"] = max(c["last_seen"], r["timestamp"][:10])
    for c in out.values():
        c["rec_share"] = share(c["took_rec"], c["questions"] - c["no_rec"])
    return dict(sorted(out.items(), key=lambda kv: (-kv[1]["questions"] - kv[1]["messages"], kv[0])))


def tally_markdown(result):
    lines = ["| Category | Questions | Took rec | Other option | Own words | No rec | Rec share | Messages | Last seen |",
             "|---|---|---|---|---|---|---|---|---|"]
    for name, c in result.items():
        lines.append(f"| {name} | {c['questions']} | {c['took_rec']} | {c['other_option']} | {c['own_words']} | "
                     f"{c['no_rec']} | {c['rec_share']:.0%} | {c['messages']} | {c['last_seen']} |")
    return "\n".join(lines)


def cmd_tally(m, args):
    full = read_jsonl(args.corpus)
    corpus = unfenced(m, full, "tally")
    removed = {r["id"] for r in full} - {r["id"] for r in corpus}
    labels = json.loads(Path(args.labels).read_text())
    labels = {k: v for k, v in labels.items() if k not in removed}
    result = tally(corpus, labels)
    print(json.dumps(result, indent=2, ensure_ascii=False) if args.json else tally_markdown(result))
    return 0


QUESTION_FIELDS = ("id", "timestamp", "project", "header", "question", "multiSelect", "options", "recommended")


def answer_fields(m):
    return ("id", "recommended", m.pick_field, "picks", "own_words", "notes", "outcome", "multiSelect")


def cmd_split(m, args):
    corpus = unfenced(m, read_jsonl(args.corpus), "split")
    held = [r for r in corpus if r["kind"] == "question" and r["split"] == "heldout"]
    write_jsonl(args.questions, [{k: r[k] for k in QUESTION_FIELDS} for r in held])
    write_jsonl(args.answers, [{k: r[k] for k in answer_fields(m)} for r in held])
    print(f"split {len(held)} held-out questions")
    return 0


def bare(m, label):
    return m.mark.sub("", label).strip()


def is_hit(m, answer, prediction):
    pick = prediction.get("pick")
    if answer["outcome"] == "own_words":
        return pick == "own"
    if answer["multiSelect"]:
        picks = pick if isinstance(pick, list) else [pick]
        return {bare(m, p) for p in picks if isinstance(p, str)} == {bare(m, p) for p in answer["picks"]}
    return bool(answer["picks"]) and isinstance(pick, str) and bare(m, pick) == bare(m, answer["picks"][0])


def cell(n, hits):
    return {"n": n, "hits": hits, "accuracy": share(hits, n)}


def score(m, answers, labels, predictions):
    missing = sorted(a["id"] for a in answers if a["id"] not in predictions)
    if missing:
        raise Failed(f"no prediction for {', '.join(missing)}")
    tiers, categories = defaultdict(lambda: [0, 0]), defaultdict(lambda: defaultdict(lambda: [0, 0]))
    hits = baseline = 0
    led_n = led_hits = took_member = 0
    for a in answers:
        p = predictions[a["id"]]
        tier = p.get("confidence")
        if tier not in TIERS:
            raise Failed(f"{a['id']}: confidence must be one of {', '.join(TIERS)}")
        hit = is_hit(m, a, p)
        hits += hit
        baseline += a["outcome"] == "took_rec"
        if a.get(m.pick_field):
            led_n += 1
            led_hits += hit
            took_member += bare(m, a[m.pick_field]) in {bare(m, p) for p in a["picks"]}
        for bucket in (tiers[tier], categories[(labels.get(a["id"]) or {}).get("category", "unlabelled")][tier]):
            bucket[0] += 1
            bucket[1] += hit
    n = len(answers)
    return {"overall": dict(cell(n, hits), baseline=share(baseline, n)),
            f"{m.slug}_led": dict(cell(led_n, led_hits), **{f"took_{m.slug}": share(took_member, led_n)}),
            "tiers": {t: cell(*tiers[t]) for t in TIERS if t in tiers},
            "categories": {c: {t: cell(*v[t]) for t in TIERS if t in v} for c, v in sorted(categories.items())}}


def score_markdown(m, result):
    o = result["overall"]
    lines = [f"Overall: {o['hits']} of {o['n']} ({o['accuracy']:.0%}); always-take-the-recommendation "
             f"baseline {o['baseline']:.0%}"]
    c = result[f"{m.slug}_led"]
    if c["n"]:
        lines.append(f"{m.name}-led questions: {c['hits']} of {c['n']} ({c['accuracy']:.0%}); "
                     f"{m.principal} took {m.name}'s pick {c[f'took_{m.slug}']:.0%}")
    lines += ["", "| Tier | N | Hits | Accuracy |", "|---|---|---|---|"]
    lines += [f"| {t} | {c['n']} | {c['hits']} | {c['accuracy']:.0%} |" for t, c in result["tiers"].items()]
    lines += ["", "| Category | " + " | ".join(TIERS) + " |", "|---|" + "---|" * len(TIERS)]
    for name, tiers in result["categories"].items():
        cells = [f"{tiers[t]['hits']}/{tiers[t]['n']}" if t in tiers else "–" for t in TIERS]
        lines.append(f"| {name} | " + " | ".join(cells) + " |")
    return "\n".join(lines)


def cmd_score(m, args):
    result = score(m, read_jsonl(args.answers), json.loads(Path(args.labels).read_text()),
                   json.loads(Path(args.predictions).read_text()))
    print(json.dumps(result, indent=2) if args.json else score_markdown(m, result))
    return 0


STOPWORDS = set("the and for that this with what should which from into when where does would there their "
                "they them then than have has had will can are was were you your our its it's not but all any "
                "now one two how who why use".split())


def words(text):
    return {w for w in re.findall(r"[a-z][a-z0-9-]{2,}", text.lower()) if w not in STOPWORDS}


MIN_SHARED_WORDS = 2  # one shared word matched "review that PR" to any question about reviews
MIN_MESSAGE_WORDS = 8  # a one-line status check or go-ahead is no precedent for a decision


def similar(m, corpus, query, k):
    train = [r for r in corpus if r["split"] == "train"
             and (r["kind"] == "question" or len(r["text"].split()) >= MIN_MESSAGE_WORDS)]
    docs = [(r, words(searchable(r) + " " + r.get("header", ""))) for r in train]
    df = Counter(w for _, ws in docs for w in ws)
    wanted = words(query)
    scored = []
    for r, ws in docs:
        shared = wanted & ws
        if len(shared) >= MIN_SHARED_WORDS:
            weight = sum(math.log(len(docs) / df[w]) + 1 for w in shared) / math.sqrt(len(ws))
            scored.append((weight, r["timestamp"], r))
    scored.sort(key=lambda t: (-t[0], t[1]))
    return [precedent(m, r) for _, _, r in scored[:k]]


def precedent(m, r):
    if r["kind"] == "message":
        return {"kind": "message", "date": r["timestamp"][:10], "project": r["project"], "text": r["text"][:400]}
    return {"kind": "question", "date": r["timestamp"][:10], "project": r["project"], "header": r["header"],
            "question": r["question"], "options": [o["label"] for o in r["options"]],
            "recommended": r["recommended"], m.pick_field: r.get(m.pick_field),
            "picks": r["picks"], "own_words": r["own_words"][:400],
            "notes": r["notes"][:400], "outcome": r["outcome"]}


def stdin_object(usage_error, required, optional=(), choices=None):
    """Read bounded UTF-8 JSON, refusing ambiguous keys and non-text values before use."""
    raw = sys.stdin.buffer.read(65537)
    if len(raw) > 65536:
        usage_error("--stdin takes at most 64 KiB")
    try:
        text = raw.decode("utf-8")
    except UnicodeDecodeError:
        usage_error("--stdin needs UTF-8 text")

    def unique_object(pairs):
        result = {}
        for key, value in pairs:
            if key in result:
                raise ValueError(f"duplicate key {key!r}")
            result[key] = value
        return result

    try:
        values = json.loads(text, object_pairs_hook=unique_object)
        if not isinstance(values, dict):
            raise ValueError("expected an object")
        for key, value in values.items():
            key.encode("utf-8")
            if key not in required and key not in optional:
                raise ValueError(f"unknown key {key!r}")
            if value is None and key in optional:
                continue
            if choices and key in choices and value not in choices[key]:
                raise ValueError(f"{key} must be " + " or ".join(choices[key]))
            if not isinstance(value, str):
                raise ValueError(f"{key} must be a string" + (" or null" if key in optional else ""))
            value.encode("utf-8")
        for key in required:
            if key not in values:
                raise ValueError(f"missing required key {key!r}")
    except (ValueError, UnicodeEncodeError, RecursionError) as exc:
        usage_error(f"--stdin needs one JSON object: {exc}")
    return values


def cmd_where(m, args):
    name = cwd_compartment(m, getattr(args, "cwd", None))
    print(json.dumps({"compartment": name, "fenced": name == "fenced"}) if args.json else name)
    return 4 if name == "fenced" else 0


# Facets


def facet_fences(m, cwd=None, paths=()):
    """Run for every member whose fences apply before load_facets or any other
    facet read when calling the function API.
    """
    if cwd_compartment(m, cwd) == "fenced":
        raise Fenced("refusing: this folder is fenced")
    for path in paths:
        if path is not None:
            refuse_fenced_path(m, Path(path).expanduser())


class FacetError(Failed):
    """A facet failure with the CLI exit status required by its caller."""

    def __init__(self, message, code=1):
        super().__init__(message)
        self.code = code


def facet_read(path):
    """Read UTF-8 from a regular file descriptor without following a final link."""
    try:
        fd = os.open(path, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK)
    except OSError as exc:
        if exc.errno == errno.ELOOP:
            raise FacetError(f"refusing symlink: {path}") from exc
        raise
    with os.fdopen(fd, "rb") as source:
        if not stat.S_ISREG(os.fstat(source.fileno()).st_mode):
            raise FacetError(f"not a regular file: {path}")
        return source.read().decode("utf-8")


def load_facets(member_dir):
    """Read and validate the member's facet map before dispatching a command."""
    try:
        config = json.loads(facet_read(member_dir / "facets.json"))
    except (OSError, ValueError, RecursionError) as exc:
        raise FacetError(f"facets.json: {exc}", 2) from exc
    if not isinstance(config, dict) or type(config.get("version")) is not int or config["version"] != 1:
        raise FacetError("facets.json: version must be 1", 2)
    facets = config.get("facets")
    if not isinstance(facets, dict) or not facets:
        raise FacetError("facets.json: facets must be a non-empty object", 2)
    for name, facet in facets.items():
        if not re.fullmatch(r"[a-z][a-z0-9-]*", name):
            raise FacetError(f"facets.json: invalid facet id {name!r}", 2)
        if (not isinstance(facet, dict) or not isinstance(facet.get("label"), str)
                or not facet["label"].strip()):
            raise FacetError(f"facets.json: facet {name} needs a non-empty label", 2)
        for field in ("categories", "skills"):
            values = facet.get(field)
            if not isinstance(values, list) or any(not isinstance(value, str) for value in values):
                raise FacetError(f"facets.json: facet {name} {field} must be a list of strings", 2)
        for field in ("label", "categories", "skills"):
            values = [facet[field]] if field == "label" else facet[field]
            if any(ord(char) < 0x20 or ord(char) == 0x7f for value in values for char in value):
                raise FacetError(f"facets.json: facet {name} {field} must not contain control characters", 2)
    exempt = config.get("exempt_skills")
    if not isinstance(exempt, dict) or any(not isinstance(reason, str) or not reason.strip()
                                           for reason in exempt.values()):
        raise FacetError("facets.json: exempt_skills must map strings to non-empty strings", 2)
    if any(ord(char) < 0x20 or ord(char) == 0x7f for name in exempt for char in name):
        raise FacetError("facets.json: exempt_skills names must not contain control characters", 2)
    if "skills_dir" in config and (not isinstance(config["skills_dir"], str) or not config["skills_dir"]):
        raise FacetError("facets.json: skills_dir must be a non-empty string", 2)
    return config


def facet_sections(member_dir):
    """Separate the head and kind sections, excluding all later level-two headings."""
    lines = facet_read(member_dir / "decisions.md").splitlines(keepends=True)
    start = next((i for i, line in enumerate(lines) if line.rstrip("\r\n") == "## By kind of question"), None)
    if start is None:
        raise FacetError("decisions.md: missing ## By kind of question")
    sections = []
    category = None
    body = []
    preamble = []
    for line in lines[start + 1:]:
        if line.startswith(("### ", "## ")):
            if category is not None:
                sections.append((category, "".join(body)))
            category, body = None, []
            if line.startswith("## "):
                break
            category = line[4:].rstrip("\r\n")
        if category is not None:
            body.append(line)
        else:
            preamble.append(line)
    else:
        if category is not None:
            sections.append((category, "".join(body)))
    return "".join(lines[:start]), lines[start] + "".join(preamble), sections


def facet_list(config):
    """List facets in the member's declared order."""
    return "".join(f"{name}\t{facet['label']}\t{', '.join(facet['categories'])}\n"
                   for name, facet in config["facets"].items())


def facet_for(config, category):
    """Return the facet owning a category, or refuse an unknown category."""
    for name, facet in config["facets"].items():
        if category in facet["categories"]:
            return name + "\n"
    raise FacetError(f"unknown category: {category}")


def checked_facet_files(directory, ids, parents=()):
    """Validate taste paths without following links, returning only regular files."""
    paths = [directory / f"{name}.md" for name in ids]
    for path in [*parents, directory, *paths]:
        if os.path.islink(path):
            raise FacetError(f"refusing symlink: {path}")
    return [path for path in paths if os.path.lexists(path)]


def compartment_facet_files(member_dir, compartment, ids):
    """Check only the selected compartment's paths before any taste files are read."""
    if any(char in compartment for char in ("/", "\\", "\0")) or compartment in (".", ".."):
        raise FacetError("unsafe compartment name", 2)
    if compartment.casefold() in ("all", "unsorted"):
        return []
    folder = "p-" + compartment[2:] if compartment.startswith("p:") else compartment
    if folder.casefold() == "unsorted":
        raise FacetError("unsafe compartment folder", 2)
    root = member_dir / "compartments"
    directory = root / folder
    return checked_facet_files(directory / "facets", ids, parents=(root, directory))


def facet_load(m, member_dir, config, ids, compartment="auto", cwd=None):
    """Build a facet's shared and compartment taste in memory, then return it once."""
    compartment = resolve_compartment(m, compartment, cwd)
    ids = list(dict.fromkeys(ids))
    for name in ids:
        if name not in config["facets"]:
            raise FacetError(f"unknown facet: {name}")
    compartment_files = compartment_facet_files(member_dir, compartment, ids)
    shared_files = checked_facet_files(member_dir / "facets", ids)
    head, heading, sections = facet_sections(member_dir)
    categories = {category for name in ids for category in config["facets"][name]["categories"]}
    output = head + heading
    output += "".join(text for category, text in sections if category in categories)
    for path in shared_files + compartment_files:
        text = facet_read(path)
        separator = "\n" if output.endswith("\n") else "\n\n"
        if output.endswith("\n\n"):
            separator = ""
        output += separator + text
    return output


def facet_owners(facets, field):
    """Index distinct owning facets for each category or skill."""
    owners = {}
    for name, facet in facets.items():
        for value in set(facet[field]):
            owners.setdefault(value, []).append(name)
    return {value: sorted(names) for value, names in owners.items()}


def facet_check(m, member_dir, config, skills_dir=None, fence_members=None):
    """Collect deterministic coverage, ownership and installed-skill problems."""
    _, _, sections = facet_sections(member_dir)
    present = {category for category, _ in sections}
    if isinstance(m.codebook, dict) and isinstance(m.codebook.get("categories"), list):
        present.update(category for category in m.codebook["categories"] if isinstance(category, str))
    categories = facet_owners(config["facets"], "categories")
    skills = facet_owners(config["facets"], "skills")
    exempt = config["exempt_skills"]
    problems = [f"unowned category: {category}" for category in sorted(present - categories.keys())]
    problems += [f"category {category} owned by {', '.join(names)}"
                 for category, names in sorted(categories.items()) if len(names) > 1]
    problems += sorted(f"facet {name} names unknown category {category}"
                       for category in categories.keys() - present for name in categories[category])
    problems += [f"skill {skill} owned by {', '.join(names)}"
                 for skill, names in sorted(skills.items()) if len(names) > 1]
    problems += [f"skill {skill} is both owned ({', '.join(skills[skill])}) and exempt"
                 for skill in sorted(skills.keys() & exempt.keys())]
    for name, facet in sorted(config["facets"].items()):
        for field, label in (("categories", "category"), ("skills", "skill")):
            problems += [f"facet {name} lists {label} {value} twice"
                         for value, count in sorted(Counter(facet[field]).items()) if count > 1]
    def fenced_for(members, path):
        return any(m.compartments is not None and
                   path_compartment(m.compartments, path, os.getcwd()) == "fenced"
                   for m in members)

    members = (m,) if fence_members is None else fence_members
    configured_directory = skills_dir or config.get("skills_dir")
    if configured_directory is not None:
        directory = Path(configured_directory).expanduser()
        for member in members:
            refuse_fenced_path(member, directory)
        if not directory.is_dir():
            problems.append(f"skills dir {directory} does not exist or is not a directory")
        else:
            problems += [f"skill folder {path.name} has no owner and is not exempt"
                         for path in sorted(directory.iterdir())
                         if not fenced_for(members, path)
                         and not path.name.startswith(".") and path.is_dir()
                         and path.name not in skills and path.name not in exempt]
    if problems:
        return 1, "\n".join(problems) + "\n"
    return 0, (f"facet check: clean, {len(config['facets'])} facets, "
               f"{len(categories)} categories, {len(skills)} skills\n")


def facet_core_files(member_dir):
    """Return the sorted shared facet taste files for core-check."""
    directory = member_dir / "facets"
    return sorted(path for path in directory.iterdir() if path.suffix.lower() == ".md") if directory.is_dir() else []


def cmd_facet(m, args):
    """Fence facet inputs before loading the map and dispatching its step."""
    member_file = args.member or os.environ.get("CREW_MEMBER")
    member_dir = Path(member_file).expanduser().parent if member_file else None
    facet_fences(m, getattr(args, "cwd", None), (member_dir,))
    if not member_file:
        raise FacetError("facet: no member folder (--member or CREW_MEMBER)", 2)
    config = load_facets(member_dir)
    code = 0
    if args.step == "load":
        text = facet_load(m, member_dir, config, args.ids, args.compartment, args.cwd)
    elif args.step == "check":
        code, text = facet_check(m, member_dir, config, args.skills_dir)
    else:
        text = facet_list(config) if args.step == "list" else facet_for(config, args.category)
    sys.stdout.write(text)
    return code


def core_config(m, command):
    if m.compartments is None or "core" not in m.compartments:
        raise Failed(f"{command}: no core in compartments.json")
    return m.compartments["core"]


def core_import_file(path, label):
    """Read one non-fenced named file, without following a link and with a size cap."""
    fd = os.open(Path(path).expanduser(), os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK)
    with os.fdopen(fd, "rb") as source:
        info = os.fstat(source.fileno())
        if not stat.S_ISREG(info.st_mode) or info.st_size > 256 * 1024:
            raise Failed(f"core-import: {label} must be a regular file of at most 256 KiB")
        data = source.read(256 * 1024 + 1)
        if len(data) > 256 * 1024:
            raise Failed(f"core-import: {label} must be a regular file of at most 256 KiB")
    return data


def core_text(data, command, label):
    try:
        return data.decode("utf-8")
    except UnicodeDecodeError:
        raise Failed(f"{command}: {label} is not UTF-8 text") from None


def core_rules(m, core, block_list, command):
    def term(s):
        return re.compile(r"(?<![A-Za-z0-9])" + re.escape(s) + r"(?![A-Za-z0-9])", re.I)

    rules = [("marker " + name, [term(s) for s in terms]) for name, terms in core.get("markers", {}).items()]
    rules += [(f"pattern {i}", [re.compile(s, re.I)]) for i, s in enumerate(core.get("patterns", []))]
    rules += [("personal", [m.personal]), ("secret", [m.secret])]
    if block_list:
        refuse_fenced_root(m, block_list)
        data = core_import_file(block_list, "--block-list")
        terms = core_text(data, command, "--block-list").splitlines()
        rules.append(("block-list", [term(s.strip()) for s in terms if s.strip() and not s.lstrip().startswith("#")]))
    return rules


def core_hits(files, rules):
    hits = []
    for name, text in sorted(files):
        lines = text.splitlines()
        # A filter also finds a phrase that runs over a line break, which no single line shows.
        wrapped = {kind: set().union(*(p.lines("\n".join(lines)) for p in patterns
                                       if isinstance(p, crew_filters.Filter)))
                   for kind, patterns in rules}
        for number, line in enumerate(lines, 1):
            for kind, patterns in rules:
                if number in wrapped[kind] or any(p.search(line) for p in patterns):
                    hits.append(f"{name}:{number}: {kind}")
    return hits


def cmd_core_check(m, args):
    core = core_config(m, "core-check")
    paths = args.file
    if not paths:
        base = getattr(m.compartments, "base", None)
        if core.get("files") and base is None:
            raise Failed("core-check: no base folder for core.files")
        paths = [str(base / name) for name in core.get("files", [])]
        if core.get("overlay"):
            overlay = Path(core["overlay"]).expanduser()
            refuse_fenced_root(m, overlay)
            if overlay.exists():
                paths.append(str(overlay))
    rules = core_rules(m, core, args.block_list, "core-check")
    files = []
    for name in sorted(set(paths)):
        refuse_fenced_root(m, name)
        files.append((name, core_text(Path(name).expanduser().read_bytes(), "core-check", "core file")))
    hits = core_hits(files, rules)
    for hit in hits:
        print(hit)
    if hits:
        raise Failed(f"core-check: {len(hits)} hits in {len(files)} files")
    print(f"core-check: clean, {len(files)} files")
    return 0


def refuse_agent_import():
    if any(os.environ.get(name) for name in
           ("CLAUDECODE", "CLAUDE_CODE_ENTRYPOINT", "CODEX_SANDBOX", "CODEX_THREAD_ID")):
        raise Failed("core-import: run this yourself in a terminal, not from an agent")


def confirm_import(text):
    if sys.platform != "darwin":
        return False
    escaped = text.replace("\\", "\\\\").replace('"', '\\"')
    script = (f'display dialog "{escaped}" buttons {{"Cancel", "Import"}} '
              'default button "Cancel" cancel button "Cancel" with icon caution')
    try:
        executable = Path("/usr/bin/osascript")
        info = executable.lstat()
        if not stat.S_ISREG(info.st_mode) or info.st_uid != 0:
            return False
        result = subprocess.run([str(executable), "-e", script], capture_output=True, text=True, timeout=600,
                                env={"PATH": "/usr/bin:/bin", "HOME": str(Path.home())})
    except (OSError, subprocess.TimeoutExpired):
        return False
    return result.returncode == 0 and "button returned:Import" in result.stdout


def cmd_core_import(m, args):
    try:
        refuse_agent_import()
        return import_core(m, args)
    except KeyboardInterrupt:
        raise Failed("core-import: not imported") from None


def import_core(m, args):
    core = core_config(m, "core-import")
    if not core.get("overlay"):
        raise Failed("core-import: no core.overlay in compartments.json")
    if not os.isatty(0) or not os.isatty(1):
        raise Failed("core-import: run this yourself in a terminal")
    rules = core_rules(m, core, args.block_list, "core-import")
    refuse_fenced_root(m, args.from_file)
    data = core_import_file(args.from_file, "--from")
    text = core_text(data, "core-import", "--from")
    hits = core_hits([(args.from_file, text)], rules)
    for hit in hits:
        print(hit)
    if hits:
        raise Failed(f"core-import: {len(hits)} hits in 1 files")
    overlay, fenced = safe_resolve(m.compartments, core["overlay"], os.getcwd())
    if fenced or any(os.path.lexists(parent / ".git") for parent in (overlay, *overlay.parents)):
        raise Failed("core-import: the overlay must stay out of git and out of fences")
    state_dir = m.state_dir.resolve()
    if overlay == state_dir or not under(overlay, state_dir) or not overlay.name or overlay.is_dir():
        raise Failed("core-import: overlay must be a file inside state_dir")
    old_data = overlay.read_bytes() if overlay.exists() else None
    old = core_text(old_data, "core-import", "core file") if old_data is not None else ""
    lines = len(text.splitlines())
    print(f"source: {lines} lines, {len(data)} bytes, sha256 {hashlib.sha256(data).hexdigest()[:12]}")
    if old_data is None:
        print("overlay: none")
    else:
        print(f"overlay: {len(old.splitlines())} lines, sha256 {hashlib.sha256(old_data).hexdigest()[:12]}")
    print(f"overlay path: {overlay}")
    if not confirm_import(f"Import {lines} lines into {overlay}?"):
        raise Failed("core-import: not imported")
    overlay.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
    overlay.parent.chmod(0o700)
    fd, temporary = tempfile.mkstemp(dir=overlay.parent)
    try:
        with os.fdopen(fd, "wb") as dest:
            os.fchmod(dest.fileno(), 0o600)
            dest.write(data)
            dest.flush()
            os.fsync(dest.fileno())
        os.replace(temporary, overlay)
        folder = os.open(overlay.parent, os.O_RDONLY | os.O_DIRECTORY)
        try:
            os.fsync(folder)
        finally:
            os.close(folder)
    finally:
        if os.path.exists(temporary):
            os.unlink(temporary)
    print(f"core-import: imported {len(text.splitlines())} lines into {overlay}")
    return 0


def cmd_similar(m, args):
    compartment = resolve_compartment(m, args.compartment, cwd_of(args))
    query = stdin_object(args.usage_error, ("query",))["query"] if args.stdin else args.query
    corpus_path = args.corpus or m.state("decisions.jsonl")
    refuse_fenced_path(m, corpus_path)
    corpus = read_jsonl(corpus_path)
    if m.compartments is not None:
        if fence_name_spellings(m.compartments)[1]:
            print("similar: a fence covers the home folder, ~/projects or another Mac's home, "
                  "so every stored record is fenced", file=sys.stderr)
        corpus = [r for r in corpus if (stored := record_compartment(m.compartments, r)) != "fenced" and
                  (compartment == "all" or (compartment != "hub-mixed" and stored == compartment))]
    hits = similar(m, corpus, query, args.k)
    if args.json:
        print(json.dumps(hits, indent=2, ensure_ascii=False))
        return 0
    for h in hits:
        if h["kind"] == "message":
            print(f"- {h['date']} {h['project']} · {m.principal_subject} said: {h['text']}")
        else:
            answer = ", ".join(h["picks"]) + (f" + own words: {h['own_words']}" if h["own_words"] else "")
            print(f"- {h['date']} {h['project']} · {h['question']}\n    options: {' / '.join(h['options'])}"
                  f"\n    {m.principal_subject} chose: {answer} ({h['outcome']})" + (f"\n    notes: {h['notes']}" if h["notes"] else ""))
    return 0


def lexical_path(path, cwd):
    """path made absolute without touching the filesystem: only "~" and a leading "~/" are this home;
    any other "~text" is an ordinary relative name. None when it stays relative and cwd is None."""
    def expand(value):
        value = str(value)
        if value == "~":
            return Path.home()
        if value.startswith("~/"):
            return Path.home() / value[2:].lstrip("/")
        return Path(value)
    p = expand(path)
    if not p.is_absolute():
        if cwd is None:
            return None
        p = expand(cwd) / p
    return Path(os.path.abspath(p))


def day_log_compartment(m, resolved):
    """The compartment named by a job run's day-log folder, or None for another work path."""
    root = safe_resolve(m.compartments, m.state("autonomous"), "/")[0]
    if not under(resolved, root) or len(resolved.parts) < len(root.parts) + 2:
        return None
    name = resolved.parts[len(root.parts)]
    if name in m.compartments["compartments"]:
        return name
    project = "p:" + name[2:]
    if name.startswith("p-") and PROJECT_COMPARTMENT.fullmatch(project):
        if (project_fenced(m.compartments, project[2:]) or
                project_fenced(m.compartments, encode(project[2:])) or
                any(path_compartment(m.compartments, Path(hub) / project[2:], "/") == "fenced"
                    for hub in m.compartments.get("hub", {}).get("paths", []))):
            return "fenced"
        return project
    if name == "fenced":
        return "fenced"
    raise CompartmentConfigError("record: the day log's folder is not a known compartment")


def cmd_record(m, args):
    if cwd_compartment(m, getattr(args, "cwd", None)) == "fenced":
        raise Fenced("refusing: fenced")
    if args.stdin:
        text_dests = [dest for dest, _ in args.record_required] + ["rule", "principal_answer", "mode"]
        if any(getattr(args, dest) is not None for dest in text_dests):
            args.usage_error("give the texts either on stdin (--stdin) or as flags, not both")
        values = stdin_object(args.usage_error, ("work", "kind", "category", "tier", "question", "pick"),
                              ("rule", "answer", "mode"), choices={"mode": ("tactical", "linear")})
        if values["kind"] not in ("decided", "escalated"):
            args.usage_error("kind must be decided or escalated")
        if values["tier"] not in TIERS:
            args.usage_error("tier must be high, medium or low")
    else:
        missing = [flag for dest, flag in args.record_required if getattr(args, dest) is None]
        if missing:
            args.usage_error("the following arguments are required: " + ", ".join(missing))
        values = {"work": args.work, "kind": args.kind, "category": args.category, "tier": args.tier,
                  "question": args.question, "pick": args.member_pick, "rule": args.rule,
                  "answer": args.principal_answer, "mode": args.mode}
    compartment = None
    spelling_path = lexical_path(values["work"], cwd_of(args))
    if m.compartments is not None:
        written_path = absolute_path(values["work"], absolute_path(cwd_of(args), os.getcwd()))
        compartment = path_compartment(m.compartments, written_path, "/")
        if compartment == "fenced":
            raise Fenced("refusing: fenced")
        resolved_path = safe_resolve(m.compartments, written_path, "/")[0]
        day_compartment = day_log_compartment(m, resolved_path)
        if day_compartment is not None:
            compartment = day_compartment
        if compartment == "fenced":
            raise Fenced("refusing: fenced")
    line = {"timestamp": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"), "work": values["work"],
            "kind": values["kind"], "category": values["category"], "tier": values["tier"], "question": values["question"],
            m.pick_field: values["pick"], "rule": values.get("rule"), m.answer_field: values.get("answer"),
            "fence_folder": fold(encode(spelling_path))}
    if m.compartments is not None:
        resolved_spelling = fold(encode(resolved_path))
        if resolved_spelling != line["fence_folder"]:
            line["fence_folder_resolved"] = resolved_spelling
        line["compartment"] = compartment
    if values.get("mode") is not None:
        line["mode"] = values["mode"]
    log = Path(args.log or m.state("live.jsonl")).expanduser()
    refuse_fenced_path(m, log)
    previous = log.read_text() if log.exists() else ""
    private_write(log, previous + json.dumps(line, ensure_ascii=False) + "\n")
    print(f"recorded a {values['kind']} {values['category']} decision ({values['tier']}) for {values['work']}")
    return 0


def opens_a_turn(record):
    """A message from the principal or another session: a user record with text left once the app's
    system reminders are removed (those arrive as user records too, and answer nothing)."""
    if record.get("type") != "user" or record.get("isMeta"):
        return False
    content = record.get("message", {}).get("content")
    blocks = text_blocks(content)
    return any(REMINDER.sub("", b).strip() for b in blocks)


ASK_TOOLS = ("AskUserQuestion", "mcp__ccd_turn__wrap_up")


def headless_asks(path):
    """Return open asks only when the first recorded entrypoint is headless.
    Stop at an attended entrypoint; parse the whole session only if an ask tool is present.
    """
    lines = []
    with path.open(errors="ignore") as f:
        for piece in f:
            split = piece.splitlines()
            lines.extend(split)
            entrypoint = next((r["entrypoint"] for r in parse_session(split) if r.get("entrypoint")), None)
            if entrypoint:
                if entrypoint != HEADLESS_ENTRYPOINT:
                    return []
                break
        else:
            return []
        lines.extend(f.read().splitlines())
    candidates = parse_session(line for line in lines if any(tool in line for tool in ASK_TOOLS))
    for r in candidates:
        content = r.get("message", {}).get("content")
        if isinstance(content, list) and any(
                b.get("type") == "tool_use" and b.get("name") in ASK_TOOLS
                for b in content if isinstance(b, dict)):
            return open_asks(parse_session(lines))
    return []


def open_asks(records):
    """AskUserQuestion calls with no tool result yet, and a closing wrap_up ask nothing has replied to."""
    asks, results = [], set()
    for i, r in enumerate(records):
        content = r.get("message", {}).get("content")
        for b in content if isinstance(content, list) else []:
            if not isinstance(b, dict):
                continue
            if b.get("type") == "tool_result":
                results.add(b.get("tool_use_id"))
            elif b.get("type") == "tool_use" and b.get("name") == ASK_TOOLS[0]:
                for q in (b.get("input") or {}).get("questions") or []:
                    asks.append({"kind": "ask", "tool_id": b.get("id"), "when": r.get("timestamp"),
                                 "question": q.get("question", ""),
                                 "options": [o.get("label", "") for o in q.get("options") or []]})
            elif b.get("type") == "tool_use" and b.get("name") == ASK_TOOLS[1]:
                ask = (b.get("input") or {}).get("ask")
                if ask and not any(opens_a_turn(later) for later in records[i + 1:]):
                    asks.append({"kind": "wrap_up", "tool_id": b.get("id"), "when": r.get("timestamp"),
                                 "question": ask,
                                 "options": [a.get("label", "") for a in (b.get("input") or {}).get("actions") or []]})
    return [a for a in asks if a["kind"] == "wrap_up" or a["tool_id"] not in results]


def _dial_row(line):
    """Strip indentation and an optional one-to-six-hash heading prefix."""
    row = line.lstrip()
    text = row.lstrip("#")
    if 1 <= len(row) - len(text) <= 6 and text.startswith(" "):
        row = text.lstrip()
    return row


def control_header(line):
    """`(Q|A, key)` for a queue question or answer header, plain or as a heading; None for prose."""
    row = _dial_row(line)
    if not row.startswith("🎛"):
        return None
    m = re.search(r"CONTROL-([QA]) ([A-Za-z0-9._-]+)(?: · |$)", re.sub(r"[*`]", "", row))
    return (m.group(1), m.group(2)) if m else None


def is_dial_line(line):
    """Whether a plain or heading line starts with a dial, even without a control header."""
    return _dial_row(line).startswith("🎛")


def control_body(m, lines, index):
    """The bounded block after a control header, withheld when its text is private."""
    heading = re.match(r"^#{1,6} ", lines[index].lstrip())
    body = []
    for line in lines[index + 1:]:
        if is_dial_line(line) or (heading and re.match(r"^#{1,6} ", line.lstrip())):
            break
        if not heading and not line.strip():
            break
        body.append(line.rstrip())
    if heading:
        while body and not body[0]:
            body.pop(0)
        while body and not body[-1]:
            body.pop()
    text = "\n".join(body)
    if any(p.search(text) for p in (m.personal, m.secret)):
        return {"body": None, "body_withheld": True}
    return {"body": text}


def open_control_qs(m, queues):
    """Questions waiting in a queue file: keys whose newest header is a question.
    Read the last 512 KiB (QUEUE_TAIL_BYTES)."""
    found = []
    for path in queue_files(m, queues):
        data = path.read_bytes()
        tail = data[-QUEUE_TAIL_BYTES:]
        first = data[:len(data) - len(tail)].count(b"\n") + 1
        open_by_key = {}
        lines = tail.decode(errors="ignore").splitlines()
        for n, line in enumerate(lines, first):
            header = control_header(line)
            if not header:
                continue
            if header[0] == "Q":
                open_by_key[header[1]] = (n, line.strip(), control_body(m, lines, n - first))
            else:
                open_by_key.pop(header[1], None)
        for key, (n, line, body) in open_by_key.items():
            if not any(p.search(line) for p in (m.personal, m.secret)):
                options = [match.group(1) for row in (body["body"] or "").splitlines()
                           if (match := re.match(r"^\s*[a-z]\)\s+(.*)$", row))]
                found.append({"kind": "control-q", "project": path.parent.name, "key": key, "line": n,
                              "question": line, "options": options, **body, **queue_compartment(m, path)})
    return found


def answered_escalations(m, queues):
    """Answers after each key's newest escalation, with the asking session or job run.
    Only headers written by the member's queue_answerer count, so a human ruling is never confused
    with an agent's answer; with no queue_answerer configured, none do.
    Read the same 512 KiB tail as open_control_qs."""
    found = []
    if not m.queue_answerer:
        return found
    for path in queue_files(m, queues):
        data = path.read_bytes()
        tail = data[-QUEUE_TAIL_BYTES:]
        first = data[:len(data) - len(tail)].count(b"\n") + 1
        sessions, answers = {}, {}
        lines = tail.decode(errors="ignore").splitlines()
        for n, line in enumerate(lines, first):
            header = control_header(line)
            if not header:
                continue
            kind, key = header
            if kind == "Q":
                sessions.pop(key, None)
                answers.pop(key, None)
                session = re.search(r"session (\S+) \(Autonomous on\)", line)
                if session:
                    sessions[key] = {"session": session.group(1)}
                else:
                    run = re.search(r" · job run ([A-Za-z0-9._-]+/[A-Za-z0-9._-]+) \(Autonomous on\)", line)
                    if run:
                        sessions[key] = {"session": None, "run": run.group(1)}
            elif key in sessions:
                parts = re.sub(r"[*`]", "", line).split(" · ")
                if len(parts) < 4 or parts[2] != m.queue_answerer or not parts[3].startswith("answered by "):
                    continue
                name = parts[3][len("answered by "):].strip()
                if not name or name == m.name or any(p.search(line) for p in (m.personal, m.secret)):
                    continue
                answers[key] = {"kind": "control-a", "project": path.parent.name, "key": key,
                                "line": n, "answer": line.strip(), **sessions[key],
                                **control_body(m, lines, n - first), **queue_compartment(m, path)}
        found.extend(answers.values())
    return found


def cmd_pending(m, args):
    if args.compartment is not None:
        if args.compartment == "fenced":
            raise Failed("pending: refusing compartment fenced")
        if m.compartments is None:
            raise Failed("pending: --compartment requires compartments configuration")
        names = m.compartments["compartments"]
        if args.compartment not in names and not PROJECT_COMPARTMENT.fullmatch(args.compartment):
            raise CompartmentConfigError(f"pending: unknown compartment; known: {', '.join(sorted(names))}, or p:<project>")
    seen_path = Path(args.seen or m.state("autonomous/seen.json")).expanduser()
    refuse_fenced_path(m, seen_path)
    if m.compartments is None:
        data = json.loads(seen_path.read_text()) if seen_path.exists() else []
        seen = {entry for entry in data if not isinstance(entry, list)} if isinstance(data, list) else set(data)
        pairs = [entry for entry in data if isinstance(entry, list)] if isinstance(data, list) else []
    else:
        try:
            entries = json.loads(seen_path.read_text()) if seen_path.exists() else []
        except (OSError, ValueError, RecursionError):
            raise Failed("pending: the seen file is not readable") from None
        if not isinstance(entries, list) or any(
                not isinstance(entry, str) and not (isinstance(entry, list) and len(entry) == 2
                                                   and all(isinstance(value, str) for value in entry))
                for entry in entries):
            raise Failed("pending: the seen file is not readable")
        seen = {entry for entry in entries if isinstance(entry, str)}
        scoped_seen = {tuple(entry) for entry in entries if isinstance(entry, list)}
    cutoff = datetime.now(timezone.utc).timestamp() - args.since_hours * 3600
    projects = Path(args.projects).expanduser()
    cwd, real_parent = None, None
    if m.compartments is not None:
        cwd = os.getcwd()
        real_parent, fenced = safe_resolve(m.compartments, projects, cwd)
        if fenced:
            raise Fenced("refusing: fenced")
    items = []
    for folder in sorted(projects.iterdir()) if projects.is_dir() else []:
        compartment, real_folder = transcript_place(m, folder, real_parent, cwd)
        if compartment == "fenced":
            continue
        if not real_folder.is_dir() or m.excluded.search(folder.name):
            continue
        # List the folder that was checked, in case a link on the listed path moves; name each file as listed.
        for found in sorted(real_folder.glob("*.jsonl")):
            path = folder / found.name
            if m.compartments is not None and old_regular_file(m.compartments, path, real_folder, cutoff, cwd):
                continue
            if m.compartments is not None and path_compartment(m.compartments, path, cwd) == "fenced":
                continue
            if path.stem in args.exclude or path.stat().st_mtime < cutoff:
                continue
            for a in headless_asks(path):
                text = a["question"] + " " + " ".join(a["options"])
                if m.personal.search(text) or m.secret.search(text):
                    continue
                items.append({**a, "session": path.stem, "project": project_name(folder.name),
                              "id": f"{path.stem}:{a['tool_id']}",
                              **({"compartment": compartment} if m.compartments is not None else {})})
    queues = args.queues or m.queues
    if queues and (m.compartments is None or
                   path_compartment(m.compartments, queues, cwd) != "fenced") and Path(queues).expanduser().is_dir():
        items += [{**q, "id": f"{q['project']}:{q['key']}:{q['line']}"}
                  for q in open_control_qs(m, Path(queues).expanduser())]
        items += [{**a, "id": f"{a['project']}:{a['key']}:A:{a['line']}"}
                  for a in answered_escalations(m, Path(queues).expanduser())]
    new = [i for i in items if i["id"] not in seen
           and i.get("compartment") != "fenced"
           and (m.compartments is None or (i["compartment"], i["id"]) not in scoped_seen)
           and (args.compartment is None or i.get("compartment") == args.compartment)]
    for i in new:
        print(json.dumps(i, ensure_ascii=False))
    if new:
        if m.compartments is None:
            private_write(seen_path, json.dumps(sorted(seen | {i["id"] for i in new}) + pairs))
        else:
            entries += [list(key) for key in {(i["compartment"], i["id"]) for i in new} - scoped_seen]
            private_write(seen_path, json.dumps(sorted(entries, key=lambda entry: json.dumps(entry, ensure_ascii=False))))
    return 0


# The claude.ai export. Anthropic documents how to request it but not its fields; these are the
# fields community documentation describes, and the only ones the adapter reads. `claudeai inspect`
# checks a real export has them before anything is mined.
CONVERSATION_FIELDS = ("uuid", "name", "created_at", "chat_messages")
MESSAGE_FIELDS = ("sender", "created_at")
MINE_MARKS = {"y", "yes", "mine"}
REVIEW_COLUMNS = ("mine", "created", "updated", "messages", "project", "title", "uuid")


def export_files(m, path):
    """The export's file names and its parsed conversations.json, from a zip, a folder or the file itself.
    Read in memory: nothing from the export is unpacked to disk."""
    path = Path(path).expanduser()
    refuse_fenced_path(m, path)
    if path.is_dir():
        conversations = path / "conversations.json"
        # The folder's check does not see a link on a file inside it.
        refuse_fenced_path(m, conversations)
        names = sorted(p.name for p in path.iterdir() if not p.is_symlink() and p.is_file())
        return names, json.loads(conversations.read_text())
    if zipfile.is_zipfile(path):
        with zipfile.ZipFile(path) as z:
            names = sorted(n for n in z.namelist() if not n.endswith("/"))
            found = [n for n in names if Path(n).name == "conversations.json"]
            if len(found) != 1:
                raise Failed(f"{path}: expected one conversations.json, found {len(found)}")
            info = z.getinfo(found[0])
            if info.file_size > 2 * 1024**3:
                raise Failed("export member exceeds the 2 GB size cap")
            if info.file_size > 100 * info.compress_size:
                raise Failed("export member compression ratio exceeds 100:1")
            return [Path(n).name for n in names], json.loads(z.read(info))
    return [path.name], json.loads(path.read_text())


def type_name(value):
    return {dict: "object", list: "list", str: "str", bool: "bool", int: "int", float: "float",
            type(None): "null"}[type(value)]


def key_tree(items, prefix, tree):
    """Every key under prefix: the types seen and how many of the objects carry it."""
    objects = [i for i in items if isinstance(i, dict)]
    keys = sorted({k for o in objects for k in o})
    for k in keys:
        values = [o[k] for o in objects if k in o]
        entry = tree.setdefault(f"{prefix}.{k}", {"types": set(), "count": 0, "of": 0, "values": set()})
        entry["types"] |= {type_name(v) for v in values}
        entry["count"] += len(values)
        entry["of"] += len(objects)
        if k == "sender":
            entry["values"] |= {v for v in values if isinstance(v, str)}
        children = [c for v in values if isinstance(v, list) for c in v]
        if children:
            key_tree(children, f"{prefix}.{k}[]", tree)
        nested = [v for v in values if isinstance(v, dict)]
        if nested:
            key_tree(nested, f"{prefix}.{k}", tree)
    return tree


def missing_fields(tree):
    wanted = [f".{k}" for k in CONVERSATION_FIELDS] + [f".chat_messages[].{k}" for k in MESSAGE_FIELDS]
    missing = [w for w in wanted if w not in tree]
    if ".chat_messages[].text" not in tree and ".chat_messages[].content[].text" not in tree:
        missing.append(".chat_messages[].text or .chat_messages[].content[].text")
    return missing


def cmd_claudeai_inspect(m, args):
    names, conversations = export_files(m, args.export)
    if not isinstance(conversations, list):
        raise Failed(f"conversations.json is a {type_name(conversations)}, not a list")
    tree = key_tree(conversations, "", {})
    print(f"files: {len(names)}")
    print(f"conversations.json: list of {len(conversations)}")
    for key, e in tree.items():
        values = f" values: {', '.join(sorted(e['values']))}" if e["values"] else ""
        print(f"  {key}: {'|'.join(sorted(e['types']))} ({e['count']}/{e['of']}){values}")
    missing = missing_fields(tree)
    if missing:
        raise Failed(f"export lacks fields the adapter reads; missing: {', '.join(missing)}")
    print("ok: every field the adapter reads is present")
    return 0


def day_forms(day):
    """Every way fromisoformat writes a day at the start of a timestamp."""
    year, week, weekday = day.isocalendar()
    forms = (day.isoformat(), f"{day.year:04d}{day.month:02d}{day.day:02d}",
             f"{year:04d}-W{week:02d}-{weekday}", f"{year:04d}W{week:02d}{weekday}")
    return forms + ((f"{year:04d}-W{week:02d}", f"{year:04d}W{week:02d}") if weekday == 1 else ())


def utc(when):
    """An export timestamp as UTC with milliseconds and a Z, the shape Claude Code transcripts use."""
    try:
        parsed = datetime.fromisoformat(when.replace("Z", "+00:00"))
        if parsed.tzinfo is None:
            parsed = parsed.replace(tzinfo=timezone.utc)
        if parsed.time() == time() and not when.startswith(day_forms(parsed.date())):
            raise ValueError("hour 24")
        return parsed.astimezone(timezone.utc).isoformat(timespec="milliseconds").replace("+00:00", "Z")
    except (AttributeError, TypeError, ValueError, OverflowError):
        raise Failed(f"{when!r} is not a timestamp: the export's shape changed, run claudeai inspect")


def dotted(value, path):
    for part in path.split("."):
        value = value.get(part) if isinstance(value, dict) else None
    return value if isinstance(value, str) else ""


def flat(text):
    return re.sub(r"\s+", " ", text or "").strip()


def chat_text(message):
    text = message.get("text")
    if isinstance(text, str) and text.strip():
        return text
    return "\n".join(text_blocks(message.get("content")))


def read_review(path):
    path = Path(path)
    if not path.exists():
        return []
    lines = path.read_text().splitlines()
    if not lines or tuple(lines[0].split("\t")) != REVIEW_COLUMNS:
        raise Failed(f"{path}: not a review file (header must be {' '.join(REVIEW_COLUMNS)})")
    return [dict(zip(REVIEW_COLUMNS, line.split("\t"))) for line in lines[1:] if line.strip()]


def write_review(path, rows):
    private_write(path, "\t".join(REVIEW_COLUMNS) + "\n" +
                  "".join("\t".join(r[c] for c in REVIEW_COLUMNS) + "\n" for r in rows))


OPENING_WORDS, LONGEST_WORD = 8, 24


def opening_title(m, humans):
    """An untitled conversation's stand-in title: its first human words, or [filtered] when that
    whole message trips a privacy filter, so the principal can tell their own from another's. A long
    word (a link, an ID) shows as …, since the filters do not catch every identifier."""
    text = next((t for t in (chat_text(x) for x in humans) if flat(t)), "")
    if not text:
        return ""
    if m.personal.search(text) or m.secret.search(text):
        return "[filtered]"
    words = flat(text).split(" ")
    shown = [w if len(w) <= LONGEST_WORD else "…" for w in words[:OPENING_WORDS]]
    return "opens: " + " ".join(shown) + ("…" if len(words) > OPENING_WORDS else "")


def cmd_claudeai_titles(m, args):
    _, conversations = export_files(m, args.export)
    marks_by_uuid = {r["uuid"]: r["mine"] for r in read_review(args.out)}
    rows, untitled = [], Counter()
    for c in sorted(conversations, key=lambda c: (utc(c["created_at"]), c["uuid"])):
        humans = [x for x in c["chat_messages"] if x.get("sender") == "human"]
        title = flat(c.get("name"))
        if not title:
            title = opening_title(m, humans)
            untitled["all"] += 1
            untitled["filtered" if title == "[filtered]" else "opens" if title else "empty"] += 1
        rows.append({"mine": marks_by_uuid.get(c["uuid"], ""), "created": utc(c["created_at"])[:10],
                     "updated": utc(c.get("updated_at") or c["created_at"])[:10], "messages": str(len(humans)),
                     "project": flat(dotted(c, args.project_field)) if args.project_field else "",
                     "title": title, "uuid": c["uuid"]})
    write_review(args.out, rows)
    kept = sum(1 for r in rows if r["mine"])
    shown = (f"; {untitled['all']} untitled: {untitled['opens']} by opening words, {untitled['filtered']} filtered"
             if untitled["all"] else "")
    print(f"listed {len(rows)} conversations in {args.out} ({kept} already marked{shown})")
    return 0


def cmd_claudeai_mark(m, args):
    if not (args.uuid or args.project or args.title or args.before or args.after or args.unmarked or args.all):
        raise Failed("mark needs a selector: --uuid, --project, --title, --before, --after, --unmarked or --all")
    try:
        title = re.compile(args.title) if args.title else None
    except re.error as exc:
        raise Failed(f"--title is not a valid regex ({exc})")
    rows, changed = read_review(args.review), 0
    for r in rows:
        if ((not args.uuid or r["uuid"] in args.uuid) and (not args.project or r["project"] == args.project)
                and (not title or title.search(r["title"])) and (not args.before or r["created"] <= args.before)
                and (not args.after or r["created"] >= args.after) and (not args.unmarked or not r["mine"])):
            changed += r["mine"] != args.mark
            r["mine"] = args.mark
    write_review(args.review, rows)
    print(f"marked {changed} conversations {args.mark}")
    return 0


def cmd_claudeai_mine(m, args):
    _, conversations = export_files(m, args.export)
    review = {r["uuid"]: r for r in read_review(args.review)}
    kept, dropped, read, not_mine, unmarked = [], Counter(), 0, 0, 0
    for c in conversations:
        row = review.get(c["uuid"])
        mark = (row or {}).get("mine", "").strip().lower()
        if mark not in MINE_MARKS:
            if mark:
                not_mine += 1
            else:
                unmarked += 1
            continue
        read += 1
        project = "claude.ai" + (f"/{row['project']}" if row["project"] else "")
        context = ""
        for x in c["chat_messages"]:
            if x.get("sender") == "assistant":
                context = chat_text(x).strip() or context
                continue
            if x.get("sender") != "human":
                continue
            text = own_message(m, chat_text(x).strip())
            if text is None:
                continue
            record = message_record(c["uuid"], utc(x["created_at"]), project, text, context)
            reason = privacy(m, record)
            if reason:
                dropped[reason] += 1
            else:
                kept.append(record)
    kept.sort(key=lambda r: (r["timestamp"], r["id"]))
    mark_split(kept, args.holdout, args.cutoff)
    write_jsonl(args.out, kept)
    print(f"read {read} conversations marked mine; skipped {not_mine} not mine and {unmarked} unmarked")
    print(f"mined {len(kept)} messages; dropped {dropped['personal']} personal records, "
          f"{dropped['secret']} secret records")
    return 0


def pack_words(items, limit, text_of):
    """Pack whole items in order; an oversized item stays whole."""
    current, words = [], 0
    for item in items:
        count = len(text_of(item).split())
        if current and words + count > limit:
            yield current
            current, words = [], 0
        current.append(item)
        words += count
    if current:
        yield current


def document_parts(m, source, paragraphs):
    kept, dropped = [], Counter(personal=0, secret=0)
    for paragraph in paragraphs:
        text = flat(paragraph)
        if not text:
            continue
        reason = "secret" if m.secret.search(text) else "personal" if m.personal.search(text) else None
        if reason:
            dropped[reason] += 1
        else:
            kept.append(text)
    parts = []
    for part, paragraphs in enumerate(pack_words(kept, PART_WORDS, lambda text: text), 1):
        text = "\n\n".join(paragraphs)
        parts.append({"id": record_id("document", source, str(part), text), "kind": "document",
                      "source": source, "part": part, "text": text})
    return parts, dropped


def document_roots(m, args):
    """(root, prefix, allowed) for --dir and every consented folder source: a source reads only the
    files its review marks y, each named <source>/<path>."""
    roots = []
    if args.dir:
        root = Path(args.dir).expanduser()
        refuse_fenced_root(m, root)
        if root.is_symlink() or not root.is_dir():
            raise Failed("documents: dir must be a directory, not a symlink")
        roots.append((root, "", None))
    for source in sources(m) if args.sources else []:
        if source["kind"] != "folder":
            continue
        name = source["name"]
        if not source.get("consent"):
            print(f"{name}: no consent yet, not read")
            continue
        try:
            rows = read_file_review(review_file(m, source))
            if rows is None:
                print(f"{name}: no review yet (sources review --name {name})")
                continue
            root = folder_root(m, source)
            covered = set(folder_files(m, source, root, Counter()))
        except OSError as exc:
            raise Failed(f"{name}: cannot read the source ({exc.strerror or 'unreadable'})")
        roots.append((root, name + "/", {r["path"] for r in rows if r["mine"] == "y"} & covered))
    return roots


def cmd_documents(m, args):
    output = Path(args.out_dir).expanduser()
    if not (args.dir or args.sources):
        raise Failed("documents needs --dir, --sources or both")
    resolved = output.resolve()
    if any(os.path.lexists(parent / ".git") for parent in (resolved, *resolved.parents)):
        raise Failed("out dir must not be inside a git work tree")
    if args.size <= 0:
        raise Failed("documents: size must be positive")
    inventory, parts, totals, dropped = [], [], Counter(), Counter()
    for root, prefix, allowed in document_roots(m, args):
        read_documents(m, args, root, prefix, allowed, inventory, parts, totals, dropped)
    os.close(private_directory(output))
    for path in output.glob("documents-*.jsonl"):
        path.unlink()
    chunks = 0
    for chunks, records in enumerate(pack_words(parts, args.size, lambda r: r["text"]), 1):
        write_jsonl(output / f"documents-{chunks:02d}.jsonl", records)
    write_jsonl(output / "inventory.jsonl", inventory)
    print(f"read {totals['documents']} documents into {len(parts)} parts ({totals['words']} words) "
          f"in {chunks} chunks; listed {totals['images']} images; skipped {totals['skipped']} files")
    print(f"dropped {dropped['personal']} personal and {dropped['secret']} secret paragraphs")
    return 0


def read_documents(m, args, root, prefix, allowed, inventory, parts, totals, dropped):
    for relative in crew_documents.walk(root):
        if allowed is not None and relative.as_posix() not in allowed:
            continue
        source = prefix + relative.as_posix()
        if m.personal.search(source) or m.secret.search(source):
            inventory.append({"source": "[filtered]", "kind": "skipped", "reason": "filtered"})
            totals["skipped"] += 1
            continue
        try:
            kind, paragraphs = crew_documents.read(root / relative, args.pdftotext)
        except crew_documents.Unreadable as exc:
            inventory.append({"source": source, "kind": "skipped", "reason": str(exc)})
            totals["skipped"] += 1
            continue
        if kind == "image":
            inventory.append({"source": source, "kind": kind})
            totals["images"] += 1
            continue
        document, counts = document_parts(m, source, paragraphs)
        words = sum(len(part["text"].split()) for part in document)
        inventory.append({"source": source, "kind": kind, "words": words,
                          "parts": len(document), "dropped": dict(counts)})
        parts.extend(document)
        dropped.update(counts)
        totals["documents"] += 1
        totals["words"] += words


def round_error(number, message):
    raise Failed(f"round: question {number}: {message}")


def round_string(value, field, number, nonempty=False):
    if not isinstance(value, str) or (nonempty and not value.strip()):
        round_error(number, f"{field} must be {'a non-empty string' if nonempty else 'a string'}")
    return value


def round_question(question, seen):
    if not isinstance(question, dict):
        round_error("?", "question must be an object")
    number = question.get("n")
    if type(number) is not int or number <= 0 or number in seen:
        round_error(number, "n must be a distinct positive integer")
    seen.add(number)
    text = round_string(question.get("question"), "question", number, nonempty=True)
    header = round_string(question.get("header", ""), "header", number)
    multi = question.get("multiSelect", False)
    if not isinstance(multi, bool):
        round_error(number, "multiSelect must be a bool")
    options = question.get("options")
    if not isinstance(options, list) or not 2 <= len(options) <= 4:
        round_error(number, "options must contain 2 to 4 options")
    labels, normalized = set(), []
    for option in options:
        if not isinstance(option, dict):
            round_error(number, "options must be objects with a label")
        label = round_string(option.get("label"), "label", number, nonempty=True)
        if label in labels:
            round_error(number, "label must be distinct")
        labels.add(label)
        description = round_string(option.get("description", ""), "description", number)
        normalized.append({"label": label, "description": description})
    recommended = question.get("recommended")
    if recommended is not None and recommended not in list("ABCD"[:len(options)]):
        round_error(number, "recommended must be an option letter")
    for letter, option in zip("ABCD", normalized):
        if letter == recommended:
            option["label"] += " (Recommended)"
    recommendation = next((o["label"] for letter, o in zip("ABCD", normalized) if letter == recommended), None)
    return {"n": number, "question": text, "header": header, "multiSelect": multi,
            "options": normalized, "recommended": recommendation}


def round_answer(question, answer):
    number = question["n"]
    if not isinstance(answer, dict):
        round_error(number, "answer must be an object")
    own_words = round_string(answer.get("own_words", ""), "own_words", number)
    notes = round_string(answer.get("notes", ""), "notes", number)
    pick = answer.get("pick", [])
    picks = [pick] if isinstance(pick, str) else pick
    if not isinstance(picks, list) or any(letter not in list("ABCD"[:len(question["options"])]) for letter in picks):
        round_error(number, "pick is not an option")
    if not question["multiSelect"] and len(picks) > 1:
        round_error(number, "pick must have one option for a single-select question")
    labels = [o["label"] for letter, o in zip("ABCD", question["options"]) if letter in picks]
    return labels, own_words, notes


def read_round_file(path, field):
    try:
        value = json.loads(Path(path).expanduser().read_text())
    except (OSError, ValueError, RecursionError) as exc:
        raise Failed(f"round: {field}: {exc}")
    if not isinstance(value, dict):
        raise Failed(f"round: {field} must be an object")
    return value


def cmd_round(m, args):
    if not re.fullmatch(r"[a-z0-9][a-z0-9-]{0,39}", args.name):
        raise Failed("round: name must be 1 to 40 lowercase letters, digits or hyphens, starting with a letter or digit")
    questions = read_round_file(args.questions, "questions").get("questions")
    answers_file = read_round_file(args.answers, "answers")
    if not isinstance(questions, list):
        raise Failed("round: questions must be a list")
    seen = set()
    questions = [round_question(q, seen) for q in questions]
    answered = answers_file.get("answered")
    if not isinstance(answered, str) or not re.fullmatch(r"\d{4}-\d{2}-\d{2}", answered):
        raise Failed("round: answered must be YYYY-MM-DD")
    try:
        timestamp = datetime.strptime(answered, "%Y-%m-%d").replace(hour=12, tzinfo=timezone.utc)
    except ValueError:
        raise Failed("round: answered must be a valid date")
    answers = answers_file.get("answers")
    if not isinstance(answers, dict):
        raise Failed("round: answers must be an object")
    numbers = {str(q["n"]) for q in questions}
    for number in answers:
        if number not in numbers:
            round_error(number, "answer has no question")
    kept, unanswered, dropped = [], 0, Counter()
    split = "heldout" if args.heldout else "train"
    for question in questions:
        number = question["n"]
        picks, own_words, notes = round_answer(question, answers.get(str(number), {}))
        if not picks and not own_words.strip():
            unanswered += 1
            continue
        try:
            when = (timestamp + timedelta(seconds=number)).isoformat(timespec="milliseconds").replace("+00:00", "Z")
        except OverflowError:
            round_error(number, "n exceeds the timestamp range")
        record = {k: v for k, v in question.items() if k != "n"}
        record.update(id=f"question:{args.name}-{number:02d}", kind="question", timestamp=when,
                      project=f"round-{args.name}", picks=picks, own_words=own_words, notes=notes,
                      outcome=outcome(picks, own_words, question["recommended"]), split=split)
        record[m.pick_field] = None
        reason = privacy(m, record)
        if reason:
            dropped[reason] += 1
        else:
            kept.append(record)
    write_jsonl(args.out or m.state(f"decisions-round-{args.name}.jsonl"), kept)
    print(f"imported {len(kept)} answers from round {args.name} ({split}); {unanswered} unanswered")
    print(f"dropped {dropped['personal']} personal records, {dropped['secret']} secret records")
    return 0


def cmd_merge(m, args):
    """Every input's records once, re-split as one corpus. The privacy filters run again, so a
    filter tightened since another Mac mined its corpus still applies. Records from a --train input
    (the calibration interview) always train; --rounds keeps imported splits. Neither moves the cutoff.
    Older mines without filtered_as use the member filter, failing closed. Live records carry no filtered_as, so a
    compartment personal override tightened since the mine reaches them at the next sources mine, not here."""
    inputs = ([(p, "history") for p in args.inputs] + [(p, "train") for p in args.train] +
              [(p, "round") for p in args.rounds])
    if not inputs:
        raise Failed("merge needs at least one input")
    by_id, seen, fixed_splits, duplicates, dropped = {}, set(), {}, 0, Counter()
    fenced = 0
    for path, mode in inputs:
        for r in read_jsonl(path):
            if not isinstance(r, dict):
                raise Failed(f"{path}: a line is not a JSON object")
            if mode == "round" and r.get("split") not in ("train", "heldout"):
                raise Failed(f"{path}: round split must be train or heldout")
            if m.compartments is not None and record_compartment(m.compartments, r) == "fenced":
                fenced += 1
                continue
            if r["id"] in seen:
                duplicates += 1
                continue
            seen.add(r["id"])
            personal = (mining_filter(m, r["compartment"], "personal")
                        if m.compartments is not None and isinstance(r.get("filtered_as"), str)
                        and r["filtered_as"] == r.get("compartment") else m.personal)
            reason = privacy(m, r, personal=personal)
            if reason:
                dropped[reason] += 1
                continue
            by_id[r["id"]] = r
            if mode != "history":
                fixed_splits[r["id"]] = "train" if mode == "train" else r["split"]
    report_fenced("merge", fenced)
    merged = sorted(by_id.values(), key=lambda r: (r["timestamp"], r["id"]))
    cutoff = mark_split([r for r in merged if r["id"] not in fixed_splits], args.holdout, args.cutoff)
    for r in merged:
        if r["id"] in fixed_splits:
            r["split"] = fixed_splits[r["id"]]
    write_jsonl(args.out, merged)
    questions = [r for r in merged if r["kind"] == "question"]
    held = sum(r["split"] == "heldout" for r in questions)
    print(f"merged {len(questions)} questions ({held} held out) and {len(merged) - len(questions)} messages "
          f"from {len(inputs)} files; {duplicates} duplicates dropped; "
          f"held out from {cutoff or 'nothing'}")
    print(f"dropped {dropped['personal']} personal records, {dropped['secret']} secret records")
    return 0


def cmd_folders(m, args):
    root = transcript_root(m, args.projects)
    totals = {"mined": [0, 0], "excluded": [0, 0], "fenced": [0, 0]}
    rows = []
    for folder in sorted(root.iterdir(), key=lambda p: (project_name(p.name), p.name)):
        compartment = transcript_compartment(m, folder)
        if compartment == "fenced":
            state, sessions = "fenced", None
        else:
            if not folder.is_dir():
                continue
            state = "excluded" if mining_filter(m, compartment, "excluded_folders").search(folder.name) else "mined"
            sessions = len(list(folder.glob("*.jsonl")))
        totals[state][0] += 1
        totals[state][1] += sessions or 0
        rows.append({"folder": folder.name, "project": project_name(folder.name), "state": state,
                     "compartment": compartment, "sessions": sessions})
    if getattr(args, "json", False):
        print(json.dumps(rows, ensure_ascii=False))
        return 0
    for row in rows:
        count = "-" if row["sessions"] is None else row["sessions"]
        print(f"{row['state']}\t{count}\t{row['project']}\t{row['folder']}")
    print(f"{totals['mined'][0]} mined folders ({totals['mined'][1]} sessions), "
          f"{totals['excluded'][0]} excluded ({totals['excluded'][1]} sessions)" +
          (f", {totals['fenced'][0]} fenced" if m.compartments is not None else ""))
    return 0


def cmd_claudeai(m, args):
    return {"inspect": cmd_claudeai_inspect, "titles": cmd_claudeai_titles, "mark": cmd_claudeai_mark,
            "mine": cmd_claudeai_mine}[args.step](m, args)



# Extra sources: what a principal adds beyond their Claude history, listed under `sources` in the
# gitignored private.json. A source without a `consent` date is listed and never read; the build
# writes the date only after the principal says yes (PROMPT.md step 5b).
SOURCE_NAME = re.compile(r"[a-z0-9][a-z0-9-]{0,39}")
SOURCE_COMMON = {"name", "kind", "consent"}
SOURCE_KEYS = {"folder": {"path", "include", "exclude"},
               "live": {"path"},
               "mbox": {"path", "own_addresses", "exclude_to", "after", "before"}}
MAIL_SKIPS = ("not from you", "not in Sent", "to excluded recipients", "outside the dates", "undated",
              "with no plain text", "unreadable", "too big", "too long", "empty once stripped",
              "filtered whole")
NOT_SENT = {"Drafts", "Spam", "Trash"}
FILE_REVIEW_COLUMNS = ("mine", "modified", "kind", "claude", "path")
FOLDER_SKIPS = ("excluded", "filtered names", "odd names", "links", "not included")
AGENT_FILES = {"AGENTS.md", "CLAUDE.md", "GEMINI.md"}
AGENT_FOLDERS = {"node_modules"}
WRITE_TOOLS = {"Write": "wrote", "Edit": "edited", "MultiEdit": "edited", "NotebookEdit": "edited"}
MAIL_SECONDS = 10
MAX_LIVE_BYTES = 64 * 1024**2


def is_date(value):
    if not isinstance(value, str) or not re.fullmatch(r"\d{4}-\d{2}-\d{2}", value):
        return False
    try:
        datetime.strptime(value, "%Y-%m-%d")
    except ValueError:
        return False
    return True


def string_list(value):
    return isinstance(value, list) and all(isinstance(v, str) and v for v in value)


def check_source(source, where, earlier):
    """One registry entry's errors name the entry and the key, never a value: values are paths
    and addresses."""
    if not isinstance(source, dict):
        raise Failed(f"{where} must be an object")
    name = source.get("name")
    if not isinstance(name, str) or not SOURCE_NAME.fullmatch(name):
        raise Failed(f"{where}: name must be 1 to 40 lowercase letters, digits or hyphens")
    where += f" ({name})"
    if any(s["name"] == name for s in earlier):
        raise Failed(f"{where}: name is used twice")
    kind = source.get("kind")
    if kind not in SOURCE_KEYS:
        raise Failed(f"{where}: kind must be one of {', '.join(sorted(SOURCE_KEYS))}")
    if kind == "live" and any(s["kind"] == "live" for s in earlier):
        raise Failed(f"{where}: only one live source")
    unknown = sorted(set(source) - SOURCE_COMMON - SOURCE_KEYS[kind])
    if unknown:
        raise Failed(f"{where}: unknown key {', '.join(unknown)}")
    for key in ("consent", "after", "before"):
        if key in source and not is_date(source[key]):
            raise Failed(f"{where}: {key} must be a YYYY-MM-DD date")
    if "path" in source and not (isinstance(source["path"], str) and source["path"]):
        raise Failed(f"{where}: path must be a non-empty string")
    if kind != "live" and "path" not in source:
        raise Failed(f"{where}: path is required")
    if kind == "mbox":
        if not (string_list(source.get("own_addresses")) and source["own_addresses"]
                and all("@" in a for a in source["own_addresses"])):
            raise Failed(f"{where}: own_addresses must be a non-empty list of addresses")
        if "exclude_to" in source:
            compile_pattern(f"{where}: exclude_to", source["exclude_to"])
    for key in ("include", "exclude"):
        if key in source and not string_list(source[key]):
            raise Failed(f"{where}: {key} must be a list of strings")


def sources(m):
    if m.sources is None:
        return []
    if not isinstance(m.sources, list):
        raise Failed("private.json: sources must be a list")
    checked = []
    for i, source in enumerate(m.sources):
        check_source(source, f"private.json: sources[{i}]", checked)
        checked.append(source)
    return checked


def named_source(m, name, kind=None):
    source = next((s for s in sources(m) if s["name"] == name), None)
    if source is None:
        raise Failed(f"no source named {name}")
    if kind and source["kind"] != kind:
        raise Failed(f"{name}: review is for {kind} sources")
    if not source.get("consent"):
        raise Failed(f"{name}: no consent yet, not read")
    return source


def cmd_sources_list(m, args):
    listed = sources(m)
    if not listed:
        print("no sources in private.json")
    for s in listed:
        consent = f"consent {s['consent']}" if s.get("consent") else "no consent yet: not read"
        print(f"{s['name']}\t{s['kind']}\t{consent}")
    return 0


def mail_record(m, source, message, own, excluded, dropped):
    """The message record for one mail, or the reason it is skipped. Recipients, the subject and
    every other header are read only to decide, and never stored."""
    sender = crew_mail.addresses(message, "From")
    if not sender or sender[0] not in own:
        return "not from you"
    labels = crew_mail.labels(message)
    if labels is not None and ("Sent" not in labels or labels & NOT_SENT):
        return "not in Sent"
    if excluded and any(excluded.search(a) for a in crew_mail.addresses(message, "To", "Cc", "Bcc")):
        return "to excluded recipients"
    when = crew_mail.date(message)
    if when is None:
        return "undated"
    if when[:10] < source.get("after", "") or when[:10] > source.get("before", "9999"):
        return "outside the dates"
    text = crew_mail.plain_text(message)
    if text is None:
        return "with no plain text"
    paragraphs = [flat(p) for p in crew_mail.own_words(text)]
    if not paragraphs:
        return "empty once stripped"
    # Before the filters: a long token makes the address pattern slow, and Python 3.9's regex
    # engine never yields to the timer.
    if len("\n\n".join(paragraphs)) > MAX_MESSAGE_CHARS:
        return "too long"
    kept = []
    for paragraph in paragraphs:
        reason = "secret" if m.secret.search(paragraph) else "personal" if m.personal.search(paragraph) else None
        if reason:
            dropped[reason] += 1
        else:
            kept.append(paragraph)
    if not kept:
        return "filtered whole"
    text = "\n\n".join(kept)
    if len(text) > MAX_MESSAGE_CHARS:
        return "too long"
    return message_record(f"src-{source['name']}", when, source["name"], text, "")


def refuse_fenced_path(m, path):
    if m.compartments is not None and path_compartment(m.compartments, path, os.getcwd()) == "fenced":
        raise Fenced("refusing: fenced")


def open_source_file(m, name, path, what):
    """A source's file opened read-only without following a link, so it cannot be swapped for one
    between the check and the read."""
    refuse_fenced_path(m, path)
    if not os.path.lexists(path):
        raise Failed(f"{name}: no {what} at the source's path")
    try:
        # O_NONBLOCK: a FIFO planted at the path must not hang the open before fstat refuses it.
        fd = os.open(path, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK)
    except OSError as exc:
        if exc.errno == errno.ELOOP:
            raise Failed(f"{name}: the {what} must be a regular file, not a link")
        raise
    if not stat.S_ISREG(os.fstat(fd).st_mode):
        os.close(fd)
        raise Failed(f"{name}: the {what} must be a regular file, not a link")
    return os.fdopen(fd, "rb")


def mine_mbox(m, source):
    name = source["name"]
    own = {a.lower() for a in source["own_addresses"]}
    excluded = compile_pattern(f"{name}: exclude_to", source["exclude_to"]) if "exclude_to" in source else None
    kept, skipped, dropped, records, read, inside = [], Counter(), Counter(), Counter(), 0, 0
    with open_source_file(m, name, Path(source["path"]).expanduser(), "mbox") as box:
        for raw, from_lines in crew_mail.messages(box):
            read += 1
            inside += from_lines
            if raw is None:
                skipped["too big"] += 1
                continue
            try:
                with crew_mail.budget(MAIL_SECONDS):
                    result = mail_record(m, source, crew_mail.parse(raw), own, excluded, dropped)
            except (crew_mail.Unreadable, *crew_mail.UNREADABLE):
                result = "unreadable"
            if isinstance(result, str):
                skipped[result] += 1
                continue
            reason = privacy(m, result)
            if reason:
                records[reason] += 1
            else:
                kept.append(result)
    kept.sort(key=lambda r: (r["timestamp"], r["id"]))
    # Every record trains here; the merge splits the whole corpus once.
    mark_split(kept, 0, "9999")
    write_jsonl(m.state(f"decisions-src-{name}.jsonl"), kept)
    print(f"{name}: read {read} messages; kept {len(kept)} you sent; {inside} From lines left inside a message")
    print(f"{name}: skipped " + ", ".join(f"{skipped[k]} {k}" for k in MAIL_SKIPS))
    print(f"{name}: dropped {dropped['personal']} personal and {dropped['secret']} secret paragraphs, "
          f"{records['personal']} personal and {records['secret']} secret records")


def asked(text):
    return re.sub(r"\s+", " ", text).strip().casefold()


def history_questions(m):
    """Every question already in a corpus file: an escalation asked in Claude Code is mined there."""
    known = set()
    for path in m.state_dir.glob("decisions-*.jsonl"):
        if path.name == "decisions-live.jsonl":
            continue
        refuse_fenced_path(m, path)
        for r in read_jsonl(path):
            if isinstance(r, dict) and r.get("kind") == "question" and isinstance(r.get("question"), str):
                known.add(asked(r["question"]))
    return known


def live_record(m, line):
    """A question record for one answered live line, or the reason it is skipped. The member's pick
    is the one recommended option; the principal's answer is that pick or their own words."""
    if not isinstance(line, dict):
        return "unreadable lines"
    spellings = {}
    for key in ("fence_folder", "fence_folder_resolved"):
        value = line.get(key)
        if isinstance(value, str) and re.fullmatch(r"-[a-z0-9-]*", value):
            spellings[key] = value
        elif key in line and m.compartments is not None:
            return "in a fenced folder"
    work = line.get("work")
    work_path = lexical_path(work, None) if isinstance(work, str) and work else None
    work_spelling = fold(encode(work_path)) if work_path is not None else None
    spelling = spellings.get("fence_folder", work_spelling)
    if m.compartments is not None:
        if (any(stored_folder_fenced(m.compartments, s)
                for s in (*spellings.values(), work_spelling) if s is not None) or
                (not spellings and work_spelling is None and m.compartments["fenced"])):
            return "in a fenced folder"
    answer = line.get(m.answer_field)
    if not isinstance(answer, str) or not answer.strip():
        return "with no answer from you"
    question, pick = line.get("question"), line.get(m.pick_field)
    if not (isinstance(question, str) and question.strip() and isinstance(pick, str) and pick.strip()):
        return "unreadable lines"
    try:
        when = utc(line.get("timestamp"))
    except Failed:
        return "unreadable lines"
    label = f"{pick.strip()} (Recommended)"
    picks, own_words = ([label], "") if answer.strip() == pick.strip() else ([], answer.strip())
    record = {"id": record_id("question", "live", when, question), "kind": "question", "timestamp": when,
              "project": "live",
              **({"fence_folder": spelling} if spelling is not None else {}),
              **({"fence_folder_resolved": spellings["fence_folder_resolved"]}
                 if "fence_folder_resolved" in spellings else {}),
              **({"compartment": line["compartment"]}
                 if isinstance(line.get("compartment"), str) and line["compartment"] else {}),
              "header": "", "question": question, "multiSelect": False,
              "options": [{"label": label, "description": ""}], "recommended": label,
              "picks": picks, "own_words": own_words, "notes": "",
              "outcome": outcome(picks, own_words, label), "split": "train"}
    record[m.pick_field] = label
    return record


def mine_live(m, source):
    name = source["name"]
    path = Path(source.get("path") or m.state("live.jsonl")).expanduser()
    refuse_fenced_path(m, path)
    if not os.path.lexists(path):
        print(f"{name}: no log yet")
        return
    with open_source_file(m, name, path, "log") as log:
        data = log.read(MAX_LIVE_BYTES + 1)
    if len(data) > MAX_LIVE_BYTES:
        raise Failed(f"{name}: the log is over {MAX_LIVE_BYTES // 1024**2} MiB")
    known = history_questions(m)
    kept, skipped, dropped = [], Counter(), Counter()
    for text in data.decode("utf-8", errors="replace").split("\n"):
        if not text.strip():
            continue
        try:
            result = live_record(m, json.loads(text))
        except (ValueError, RecursionError):
            result = "unreadable lines"
        if isinstance(result, dict) and asked(result["question"]) in known:
            result = "already in the history"
        if isinstance(result, str):
            skipped[result] += 1
            continue
        reason = privacy(m, result)
        if reason is None and m.compartments is not None and "compartment" in result:
            reason = privacy(m, result, personal=mining_filter(m, result["compartment"], "personal"))
        if reason:
            dropped[reason] += 1
        else:
            kept.append(result)
    kept.sort(key=lambda r: (r["timestamp"], r["id"]))
    write_jsonl(m.state("decisions-live.jsonl"), kept)
    print(f"{name}: kept {len(kept)} answers; skipped {skipped['with no answer from you']} with no answer "
          f"from you, {skipped['already in the history']} already in the history, "
          f"{skipped['unreadable lines']} unreadable lines" +
          (f", {skipped['in a fenced folder']} in a fenced folder" if skipped['in a fenced folder'] else ""))
    print(f"{name}: dropped {dropped['personal']} personal records, {dropped['secret']} secret records")


def mine_folder(m, source):
    print(f"{source['name']}: a folder feeds the lens (documents --sources)")


def withdraw(m, listed):
    """Delete each corpus file whose source no longer has consent, or is no longer listed: what the
    principal withdrew never reaches another merge."""
    consented = {s["name"] for s in listed if s.get("consent") and s["kind"] == "mbox"}
    stale = [p for p in m.state_dir.glob("decisions-src-*.jsonl")
             if p.name[len("decisions-src-"):-len(".jsonl")] not in consented]
    if not any(s.get("consent") and s["kind"] == "live" for s in listed):
        stale += [p for p in (m.state_dir / "decisions-live.jsonl",) if os.path.lexists(p)]
    for path in sorted(stale):
        path.unlink()
        print(f"removed {path.name}: its source has no consent")


def cmd_sources_mine(m, args):
    listed = sources(m)
    chosen = [s for s in listed if args.name in (None, s["name"])]
    if args.name and not chosen:
        raise Failed(f"no source named {args.name}")
    withdraw(m, listed)
    if not chosen:
        print("no sources in private.json")
    for source in chosen:
        if not source.get("consent"):
            print(f"{source['name']}: no consent yet, not read")
            continue
        try:
            {"mbox": mine_mbox, "live": mine_live, "folder": mine_folder}[source["kind"]](m, source)
        except OSError as exc:
            raise Failed(f"{source['name']}: cannot read the source ({exc.strerror or 'unreadable'})")
    return 0


def claude_touched(m, projects):
    """Each file a Claude Code session on this Mac wrote or edited, by path ("wrote" wins). Only the
    tool calls' file paths are read, never what was written."""
    touched = {}
    root = transcript_root(m, projects)
    if not root.is_dir():
        print("no Claude Code transcripts there: no file starts as not mine for being Claude's")
        return touched
    if m.compartments is None:
        paths = sorted(root.rglob("*.jsonl"))
    else:
        paths = []
        for folder in sorted(root.iterdir()):
            if transcript_compartment(m, folder) == "fenced" or overlaps_fenced(m, folder):
                continue
            if folder.is_symlink() or not folder.is_dir() or m.excluded.search(folder.name):
                continue
            paths.extend(sorted(folder.rglob("*.jsonl")))
    for path in paths:
        try:
            if path.is_symlink():
                continue
            records = read_session(path)
        except OSError:
            continue
        for record in records:
            message = record.get("message") if isinstance(record, dict) and record.get("type") == "assistant" else None
            content = message.get("content") if isinstance(message, dict) else None
            for block in content if isinstance(content, list) else []:
                how = WRITE_TOOLS.get(block.get("name")) if isinstance(block, dict) else None
                inputs = block.get("input") if how and block.get("type") == "tool_use" else None
                target = (inputs.get("file_path") or inputs.get("notebook_path")) if isinstance(inputs, dict) else None
                if not isinstance(target, str):
                    continue
                if m.compartments is None:
                    real = os.path.realpath(target)
                else:
                    real, fenced = safe_resolve(m.compartments, target, os.getcwd())
                    if fenced:
                        continue
                    real = str(real)
                for key in {os.path.normpath(target), real}:
                    if touched.get(key) != "wrote":
                        touched[key] = how
    return touched


def folder_root(m, source):
    root = Path(source["path"]).expanduser()
    refuse_fenced_root(m, root)
    if root.is_symlink() or not root.is_dir():
        raise Failed(f"{source['name']}: the folder must be a folder, not a link")
    return root


def folder_files(m, source, root, skipped):
    """The relative paths the source covers, as the review lists them."""
    refuse_fenced_root(m, root)
    include = [crew_documents.glob_matcher(p) for p in source.get("include", [])]
    exclude = [crew_documents.glob_matcher(p) for p in source.get("exclude", [])]
    # Strict: a subfolder the walk cannot open must stop a review, not drop its rows and marks.
    for relative in crew_documents.walk(root, strict=True):
        path = relative.as_posix()
        reason = ("links" if (root / relative).is_symlink() else
                  "excluded" if any(matches(path) for matches in exclude) else
                  "not included" if include and not any(matches(path) for matches in include) else
                  "odd names" if re.search(r"[\t\n\r]", path) else
                  "filtered names" if m.personal.search(path) or m.secret.search(path) else None)
        if reason:
            skipped[reason] += 1
        else:
            yield path


def review_file(m, source):
    path = m.state_dir / "sources" / f"{source['name']}-review.tsv"
    refuse_fenced_path(m, path)
    return path


def read_file_review(path):
    if not path.exists():
        return None
    lines = path.read_text().split("\n")
    if tuple(lines[0].split("\t")) != FILE_REVIEW_COLUMNS:
        raise Failed(f"{path.name}: not a review file (header must be {' '.join(FILE_REVIEW_COLUMNS)})")
    rows = []
    for number, line in enumerate(lines[1:], 2):
        if not line.strip():
            continue
        cells = line.split("\t")
        if len(cells) != len(FILE_REVIEW_COLUMNS):
            raise Failed(f"{path.name}: line {number} does not have {len(FILE_REVIEW_COLUMNS)} columns")
        rows.append(dict(zip(FILE_REVIEW_COLUMNS, cells)))
    return rows


def write_file_review(path, rows):
    private_write(path, "\t".join(FILE_REVIEW_COLUMNS) + "\n" +
                  "".join("\t".join(r[c] for c in FILE_REVIEW_COLUMNS) + "\n" for r in rows))


def file_kind(path):
    suffix = Path(path).suffix.lower()
    if suffix in crew_documents.IMAGES:
        return "image"
    return {".docx": "docx", ".pdf": "pdf", ".md": "text", ".markdown": "text", ".txt": "text"}.get(suffix, "other")


def cmd_sources_review(m, args):
    source = named_source(m, args.name, "folder")
    root, review = folder_root(m, source), review_file(m, source)
    if not os.access(root, os.R_OK | os.X_OK):
        # The walk would skip what it cannot open, and the rewrite would lose every mark.
        raise Failed(f"{source['name']}: cannot read the folder")
    marks = {r["path"]: r["mine"] for r in read_file_review(review) or []}
    touched = claude_touched(m, args.projects)
    skipped, flagged, rows = Counter(), Counter(), []
    for path in folder_files(m, source, root, skipped):
        full = root / path
        real = str(safe_resolve(m.compartments, full, os.getcwd())[0]) if m.compartments is not None else os.path.realpath(full)
        claude = (touched.get(os.path.normpath(str(full))) or touched.get(real) or
                  ("agent" if Path(path).name in AGENT_FILES or AGENT_FOLDERS & set(Path(path).parts) else ""))
        if path not in marks and claude:
            flagged["agent" if claude == "agent" else "claude"] += 1
        modified = datetime.fromtimestamp(full.lstat().st_mtime, timezone.utc).date().isoformat()
        rows.append({"mine": marks.get(path, "n" if claude else ""), "modified": modified,
                     "kind": file_kind(path), "claude": claude, "path": path})
    write_file_review(review, rows)
    print(f"{source['name']}: listed {len(rows)} files; {sum(flagged.values())} start as not mine "
          f"({flagged['claude']} Claude wrote or edited, {flagged['agent']} agent files); skipped "
          + ", ".join(f"{skipped[k]} {k}" for k in FOLDER_SKIPS))
    return 0


def cmd_sources_mark(m, args):
    source = named_source(m, args.name, "folder")
    if not (args.path or args.unmarked or args.all):
        raise Failed("mark needs --path, --unmarked or --all")
    review = review_file(m, source)
    rows = read_file_review(review)
    if rows is None:
        raise Failed(f"{source['name']}: no review yet (sources review --name {source['name']})")
    patterns = [crew_documents.glob_matcher(p) for p in args.path]
    changed = 0
    for row in rows:
        if args.all or (args.unmarked and not row["mine"]) or any(matches(row["path"]) for matches in patterns):
            row["mine"] = args.mark
            changed += 1
    write_file_review(review, rows)
    print(f"{source['name']}: marked {changed} files {args.mark}")
    return 0


def cmd_sources(m, args):
    try:
        return {"list": cmd_sources_list, "review": cmd_sources_review, "mark": cmd_sources_mark,
                "mine": cmd_sources_mine}[args.step](m, args)
    except OSError as exc:
        # The OS's message names the file; a source's path is private.
        raise Failed(f"{args.step}: cannot read a source file ({exc.strerror or 'unreadable'})")


# Labelling. The member's codebook names the categories, domains, escalation classes and message
# signals a labeller may use, and the category groups distillation works in.
MAX_REASON_WORDS = 25
DESCRIPTION_CHARS = 150


def codebook(m):
    book = m.codebook
    if not book:
        raise Failed("member config: missing codebook")
    missing = [f"codebook.{k}" for k in ("categories", "escalates", "signals", "groups") if k not in book]
    if missing:
        raise Failed(f"member config: missing {', '.join(missing)}")
    return book


def cmd_chunk(m, args):
    corpus = unfenced(m, read_jsonl(args.corpus), "chunk")
    train = [{k: v for k, v in r.items() if k not in ("fence_folder", "fence_folder_resolved")}
             for r in corpus if r["split"] == "train"]
    held = [{"kind": "question", **{k: r[k] for k in QUESTION_FIELDS}}
            for r in corpus if r["split"] == "heldout" and r["kind"] == "question"]
    out = Path(args.out_dir).expanduser()
    refused = (f"{args.out_dir} is a link or not a folder: Voice writes your history only into a real folder. "
               "Move it away and try again")
    if out.is_symlink():
        raise Failed(refused)
    if out.name:
        parent_fd = private_directory(out.parent)
        try:
            try:
                os.mkdir(out.name, 0o700, dir_fd=parent_fd)
            except FileExistsError:
                pass
            try:
                fd = os.open(out.name, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW, dir_fd=parent_fd)
            except OSError as exc:
                if exc.errno in (errno.ELOOP, errno.ENOTDIR):
                    raise Failed(refused) from exc
                raise
        finally:
            os.close(parent_fd)
    else:
        fd = private_directory(out)
    try:
        with os.scandir(fd) as entries:
            names = [entry.name for entry in entries
                     if CHUNK_NAME.fullmatch(entry.name) and entry.is_file(follow_symlinks=False)]
        for name in names:
            try:
                os.unlink(name, dir_fd=fd)
            except FileNotFoundError:
                pass
        counts = {}
        for name, records in (("train", train), ("heldout", held)):
            parts = [records[i:i + args.size] for i in range(0, len(records), args.size)]
            for n, part in enumerate(parts, 1):
                write_jsonl(out / f"{name}-{n:02d}.jsonl", part)
            counts[name] = len(parts)
    finally:
        os.close(fd)
    print(f"{len(train)} train records in {counts['train']} chunks, "
          f"{len(held)} held-out questions in {counts['heldout']} chunks")
    return 0


def label_problems(book, records, labels, mode):
    problems = []
    if set(labels) != set(records):
        problems.append(f"ids differ: missing {len(set(records) - set(labels))}, extra {len(set(labels) - set(records))}")
    for i, label in labels.items():
        r = records.get(i)
        if not r:
            continue
        if label.get("category") not in book["categories"]:
            problems.append(f"{i} category")
        if book.get("domains") and label.get("domain") not in book["domains"]:
            problems.append(f"{i} domain")
        if r["kind"] == "question" and not set(label.get("escalates", [])) <= set(book["escalates"]):
            problems.append(f"{i} escalates")
        if r["kind"] == "message" and label.get("signal") not in book["signals"]:
            problems.append(f"{i} signal")
        reason = label.get("reason")
        if mode == "train" and not (isinstance(reason, str) and 0 < len(reason.split()) <= MAX_REASON_WORDS):
            problems.append(f"{i} reason")
        if mode == "heldout" and "reason" in label:
            problems.append(f"{i} has reason")
    return problems


def cmd_check_labels(m, args):
    book = codebook(m)
    records = {r["id"]: r for r in read_jsonl(args.chunk)}
    problems = label_problems(book, records, json.loads(Path(args.labels).read_text()), args.mode)
    print("OK" if not problems else "PROBLEMS:\n" + "\n".join(problems[:40]))
    return 1 if problems else 0


def distil_row(r, label):
    row = {"date": r["timestamp"][:10], "project": r["project"], "category": label["category"]}
    if "domain" in label:
        row["domain"] = label["domain"]
    if r["kind"] == "question":
        row.update(q=r["question"],
                   options=[o["label"] + (" — " + o["description"][:DESCRIPTION_CHARS] if o["description"] else "")
                            for o in r["options"]],
                   picks=r["picks"], own=r["own_words"], notes=r["notes"], outcome=r["outcome"],
                   reason=label["reason"])
    else:
        row.update(msg=r["text"], signal=label["signal"], reason=label["reason"])
    return row


def cmd_distil_in(m, args):
    groups = codebook(m)["groups"]
    group_of = {c: g for g, cs in groups.items() for c in cs}
    labels = json.loads(Path(args.labels).read_text())
    out = {g: [] for g in groups}
    for r in unfenced(m, read_jsonl(args.corpus), "distil-in"):
        if r["split"] != "train":
            continue
        label = labels[r["id"]]
        if label["category"] not in group_of:
            raise Failed(f"category {label['category']} is in no codebook group")
        out[group_of[label["category"]]].append(distil_row(r, label))
    folder = Path(args.out_dir)
    os.close(private_directory(folder))
    for g, rows in out.items():
        write_jsonl(folder / f"{g}.jsonl", rows)
        print(g, len(rows))
    return 0


def tokens(text):
    return re.findall(r"[a-z0-9']+", text.lower())


def shingles(text, n):
    t = tokens(text)
    return {" ".join(t[i:i + n]) for i in range(len(t) - n + 1)}


def cmd_shingle(m, args):
    raw = set()
    for path in args.corpora:
        for r in read_jsonl(path):
            for key in ("text", "own_words", "notes", "question", "context"):
                if r.get(key):
                    raw |= shingles(r[key], args.n)
            for o in r.get("options", []):
                raw |= shingles(o["label"] + " " + o["description"], args.n)
    hits = sorted(shingles(Path(args.doc).read_text(), args.n) & raw)
    print(f"{len(hits)} overlaps")
    for h in hits[:60]:
        print("  ", h)
    return 1 if hits else 0


def string_paths(value, path=""):
    """Every string in a JSON value as (key path, string, is a key). A key comes with its parent's
    path, so a key that trips a filter is never printed itself."""
    if isinstance(value, dict):
        for k, v in value.items():
            yield path or "(top level)", k, True
            yield from string_paths(v, f"{path}.{k}" if path else k)
    elif isinstance(value, list):
        for i, v in enumerate(value):
            yield from string_paths(v, f"{path}[{i}]")
    elif isinstance(value, str):
        yield path, value, False


def privacy_lines(m, text):
    """The 1-based lines a privacy filter matches in text, each with its kind (secret wins)."""
    found = {}
    for kind, pattern in (("personal", m.personal), ("secret", m.secret)):
        found.update(dict.fromkeys(pattern.lines(text), kind))
    return sorted(found.items())


def privacy_files(m, folder):
    """Tracked paths in a clone; otherwise walk files, excluding ignored paths and OS junk."""
    folder = folder.resolve()
    tracked = subprocess.run(["git", "-C", str(folder), "ls-files", "-z", "--", "."],
                             capture_output=True)
    if tracked.returncode == 0:
        paths = [folder / os.fsdecode(name) for name in tracked.stdout.split(b"\0") if name]
    else:
        paths = list(folder.rglob("*"))
        ignored = subprocess.run(["git", "-C", str(folder), "check-ignore", "--no-index", "-z", "--stdin"],
                                 input=b"".join(os.fsencode(p) + b"\0" for p in paths), capture_output=True)
        ignored_paths = set(ignored.stdout.split(b"\0")) if ignored.returncode in (0, 1) else set()
        paths = [p for p in paths if os.fsencode(p) not in ignored_paths
                 and not any(part in {".git", ".DS_Store", "__MACOSX", "Thumbs.db", "desktop.ini"}
                             or part.startswith("._") for part in p.relative_to(folder).parts)]
    for path in paths:
        refuse_fenced_path(m, path)
    return sorted(p for p in paths if not p.is_symlink() and p.is_file())


def cmd_privacy_check(m, args):
    """Step 11's gate over every committed file of a crew folder, at any depth (a kit may add any).
    The member's own filters are the patterns, so they are compared with the template's instead;
    the gitignored private.json is skipped."""
    folder = Path(args.dir).expanduser().resolve()
    refuse_fenced_root(m, folder)
    member = folder / "member.json"
    # Git opens .git itself.
    refuse_fenced_path(m, folder / ".git")
    refuse_fenced_path(m, member)
    paths = privacy_files(m, folder)
    if not member.is_file():
        raise Failed(f"{member}: no member.json to check")
    config = read_json(member)
    if not isinstance(config, dict):
        raise Failed(f"{member}: member.json must be a JSON object")
    hits = []
    for path in (p for p in paths if p not in (member, folder / "private.json")):
        name = path.relative_to(folder)
        try:
            text = path.read_bytes().decode("utf-8")
        except UnicodeDecodeError:
            hits.append(f"{name} (not text)")
            continue
        hits += [f"{name}:{line} ({kind})" for line, kind in privacy_lines(m, text)]
    config = config if member in paths else {}
    for key, text, is_key in string_paths({k: v for k, v in config.items() if k != "filters"}):
        hits += [f"member.json:{key} ({'a key, ' if is_key else ''}{kind})" for _, kind in privacy_lines(m, text)[:1]]
    template = read_json(Path(__file__).resolve().parent.parent / "crew" / "_template" / "member.json")["filters"]
    own = config.get("filters") or {}
    differ = [k for k in sorted({*template, *own}) if template.get(k) != own.get(k)] if config else []
    hits += [f"member.json:filters.{k} (differs from crew/_template)" for k in differ]
    for hit in hits:
        print(hit)
    if differ:
        print("move member-specific filter patterns to the gitignored private.json and copy filters from "
              "crew/_template/member.json")
    print(f"{len(hits)} hits" if hits else "clean")
    return 1 if hits else 0


COMMANDS = {"facet": cmd_facet, "where": cmd_where, "core-check": cmd_core_check, "core-import": cmd_core_import,
            "sources": cmd_sources, "mine": cmd_mine, "tally": cmd_tally, "split": cmd_split, "score": cmd_score,
            "similar": cmd_similar, "record": cmd_record, "pending": cmd_pending, "claudeai": cmd_claudeai,
            "documents": cmd_documents, "round": cmd_round, "merge": cmd_merge, "folders": cmd_folders,
            "chunk": cmd_chunk, "check-labels": cmd_check_labels, "distil-in": cmd_distil_in,
            "shingle": cmd_shingle, "privacy-check": cmd_privacy_check}


# Every parser destination whose value is a file or folder (including path lists).
PATH_ARGUMENTS = ("member", "cwd", "work", "projects", "queues", "corpus", "answers", "labels", "predictions",
                  "log", "out", "seen", "dir", "out_dir", "questions", "export", "review", "inputs",
                  "rounds", "train", "pdftotext", "chunk", "doc", "corpora", "file", "block_list", "from_file", "skills_dir")


def parser_for(m, description):
    parser = argparse.ArgumentParser(description=description)
    parser.add_argument("--member", help="the member config (default: $CREW_MEMBER)")
    sub = parser.add_subparsers(dest="cmd", required=True)
    facet = sub.add_parser("facet", help="role lenses: list, for, load, check")
    steps = facet.add_subparsers(dest="step", required=True)
    steps.add_parser("list")
    p = steps.add_parser("for")
    p.add_argument("category")
    p = steps.add_parser("load")
    p.add_argument("ids", nargs="+")
    p.add_argument("--compartment", default="auto")
    p.add_argument("--cwd")
    p = steps.add_parser("check")
    p.add_argument("--skills-dir")
    p = sub.add_parser("where")
    p.add_argument("--cwd")
    p.add_argument("--json", action="store_true")
    p = sub.add_parser("core-check")
    p.add_argument("--file", action="append")
    p.add_argument("--block-list")
    p = sub.add_parser("core-import")
    p.add_argument("--from", dest="from_file", required=True)
    p.add_argument("--block-list")
    p = sub.add_parser("mine")
    p.add_argument("--projects", default="~/.claude/projects")
    p.add_argument("--out", required=True)
    p.add_argument("--holdout", type=float, default=0.15)
    p.add_argument("--cutoff", help="hold out from this timestamp instead of a share")
    p = sub.add_parser("tally")
    p.add_argument("--corpus", required=True)
    p.add_argument("--labels", required=True)
    p.add_argument("--json", action="store_true")
    p = sub.add_parser("split")
    p.add_argument("--corpus", required=True)
    p.add_argument("--questions", required=True)
    p.add_argument("--answers", required=True)
    p = sub.add_parser("score")
    p.add_argument("--answers", required=True)
    p.add_argument("--labels", required=True)
    p.add_argument("--predictions", required=True)
    p.add_argument("--json", action="store_true")
    p = sub.add_parser("similar")
    p.add_argument("--compartment", default="auto")
    p.add_argument("--cwd")
    p.add_argument("--corpus", help="default: <state_dir>/decisions.jsonl")
    texts = p.add_mutually_exclusive_group(required=True)
    texts.add_argument("--query")
    texts.add_argument("--stdin", action="store_true", help='read {"query": …} as JSON from stdin')
    p.set_defaults(usage_error=p.error)
    p.add_argument("--k", type=int, default=6)
    p.add_argument("--json", action="store_true")
    p = sub.add_parser("record")
    p.add_argument("--cwd")
    p.add_argument("--log", help="default: <state_dir>/live.jsonl")
    required = [("work", "--work"), ("kind", "--kind"), ("category", "--category"), ("tier", "--tier"),
                ("question", "--question"), ("member_pick", f"--{m.slug}-pick" if m else "--member-pick")]
    p.add_argument("--work", required=False)
    p.add_argument("--kind", required=False, choices=("decided", "escalated"))
    p.add_argument("--category", required=False)
    p.add_argument("--tier", required=False, choices=TIERS)
    p.add_argument("--question", required=False)
    p.add_argument(required[-1][1], dest="member_pick", required=False)
    p.add_argument("--rule")
    p.add_argument("--mode", choices=("tactical", "linear"))
    p.add_argument(f"--{m.principal_slug}-answer" if m else "--principal-answer", dest="principal_answer")
    p.add_argument("--stdin", action="store_true", help="read the texts as one JSON object from stdin")
    p.set_defaults(usage_error=p.error, record_required=required)
    p = sub.add_parser("pending", help="unseen questions and escalation answers, optionally in one compartment")
    p.add_argument("--compartment", metavar="NAME",
                   help="print and mark seen only NAME; requires compartments configuration; refuses fenced")
    p.add_argument("--projects", default="~/.claude/projects")
    p.add_argument("--queues", help="default: the member config's queues, if any")
    p.add_argument("--seen", help="default: <state_dir>/autonomous/seen.json")
    p.add_argument("--since-hours", type=float, default=24)
    p.add_argument("--exclude", action="append", default=[], help="a session id to skip (the watcher's own)")
    claudeai = sub.add_parser("claudeai", help="the claude.ai export: inspect, review, mine")
    steps = claudeai.add_subparsers(dest="step", required=True)
    p = steps.add_parser("inspect")
    p.add_argument("--export", required=True, help="the export zip, its folder, or conversations.json")
    p = steps.add_parser("titles")
    p.add_argument("--export", required=True)
    p.add_argument("--out", required=True, help="the review file (TSV); marks already in it are kept")
    p.add_argument("--project-field", help="dotted path to a project name inspect showed, e.g. project.name")
    p = steps.add_parser("mark")
    p.add_argument("--review", required=True)
    p.add_argument("--as", dest="mark", required=True, choices=("y", "n"))
    p.add_argument("--uuid", action="append", default=[])
    p.add_argument("--project")
    p.add_argument("--title", help="a regex on the title")
    p.add_argument("--before", help="created on or before this date (YYYY-MM-DD)")
    p.add_argument("--after", help="created on or after this date (YYYY-MM-DD)")
    p.add_argument("--unmarked", action="store_true")
    p.add_argument("--all", action="store_true")
    p = steps.add_parser("mine")
    p.add_argument("--export", required=True)
    p.add_argument("--review", required=True)
    p.add_argument("--out", required=True)
    p.add_argument("--holdout", type=float, default=0.15)
    p.add_argument("--cutoff")
    srcs = sub.add_parser("sources", help="the extra sources in private.json: list, review, mark, mine")
    steps = srcs.add_subparsers(dest="step", required=True)
    steps.add_parser("list")
    p = steps.add_parser("review", help="list a folder source's files for the principal to mark")
    p.add_argument("--name", required=True)
    p.add_argument("--projects", default=os.environ.get("CLAUDE_PROJECTS", "~/.claude/projects"),
                   help="Claude Code transcripts: files a session wrote or edited start as not mine "
                        "(default: $CLAUDE_PROJECTS, else ~/.claude/projects)")
    p = steps.add_parser("mark")
    p.add_argument("--name", required=True)
    p.add_argument("--as", dest="mark", required=True, choices=("y", "n"))
    p.add_argument("--path", action="append", default=[], help="a path pattern (*, ?, **)")
    p.add_argument("--unmarked", action="store_true")
    p.add_argument("--all", action="store_true")
    p = steps.add_parser("mine", help="read every consented mbox and live source into its corpus file")
    p.add_argument("--name")
    p = sub.add_parser("merge")
    p.add_argument("--in", dest="inputs", nargs="*", default=[])
    p.add_argument("--rounds", nargs="*", default=[], help="question-round files: each record keeps its imported split")
    p.add_argument("--train", nargs="*", default=[], help="inputs whose records always train (the interview)")
    p.add_argument("--out", required=True)
    p.add_argument("--holdout", type=float, default=0.15)
    p.add_argument("--cutoff")
    p = sub.add_parser("documents")
    p.add_argument("--dir", help="a folder of documents the principal chose")
    p.add_argument("--sources", action="store_true", help="also the files marked mine in each folder source")
    p.add_argument("--out-dir", required=True)
    p.add_argument("--size", type=int, default=6000)
    p.add_argument("--pdftotext")
    p = sub.add_parser("round")
    p.add_argument("--name", required=True)
    p.add_argument("--questions", required=True)
    p.add_argument("--answers", required=True)
    p.add_argument("--heldout", action="store_true")
    p.add_argument("--out")
    p = sub.add_parser("folders")
    p.add_argument("--json", action="store_true")
    p.add_argument("--projects", default="~/.claude/projects")
    p = sub.add_parser("chunk")
    p.add_argument("--corpus", required=True)
    p.add_argument("--out-dir", required=True)
    p.add_argument("--size", type=int, default=300)
    p = sub.add_parser("check-labels")
    p.add_argument("--chunk", required=True)
    p.add_argument("--labels", required=True)
    p.add_argument("--mode", required=True, choices=("train", "heldout"))
    p = sub.add_parser("distil-in")
    p.add_argument("--corpus", required=True)
    p.add_argument("--labels", required=True)
    p.add_argument("--out-dir", required=True)
    p = sub.add_parser("shingle", help="exit 1 when the doc shares n words in a row with the corpus")
    p.add_argument("--doc", required=True)
    p.add_argument("--corpus", dest="corpora", nargs="+", required=True)
    p.add_argument("--n", type=int, default=6)
    p = sub.add_parser("privacy-check", help="exit 1 when a committed file in the crew folder trips a filter")
    p.add_argument("--dir", required=True, help="the crew folder, crew/<slug>")
    return parser


def resolve_member(argv, member):
    """The member dict passed in, else the file --member or $CREW_MEMBER names. The member must be
    known before parsing, because `record`'s option names come from it."""
    if member is not None:
        return member
    pre = argparse.ArgumentParser(add_help=False)
    pre.add_argument("--member")
    known, _ = pre.parse_known_args(argv)
    path = known.member or os.environ.get("CREW_MEMBER")
    if not path:
        raise Failed("no member config (--member or CREW_MEMBER)")
    return read_member(path)


def main(argv=None, member=None, prog="crew_decisions", description=None):
    argv = sys.argv[1:] if argv is None else argv
    pre = argparse.ArgumentParser(add_help=False)
    pre.add_argument("--member")
    pre.add_argument("cmd", nargs="?")
    command, _ = pre.parse_known_args(argv)
    try:
        if command.cmd == "core-import":
            refuse_agent_import()
        return run_main(argv, member, prog, description)
    except KeyboardInterrupt:
        if command.cmd != "core-import":
            raise
        print(f"{prog}: core-import: not imported", file=sys.stderr)
        return 1
    except Failed as exc:
        print(f"{prog}: {exc}", file=sys.stderr)
        return 1


def run_main(argv=None, member=None, prog="crew_decisions", description=None):
    argv = sys.argv[1:] if argv is None else argv
    description = description or __doc__.split("\n\n")[0]
    try:
        m = load_member(resolve_member(argv, member))
    except (Failed, OSError) as exc:
        if "-h" in argv or "--help" in argv:
            parser_for(None, description).print_help()
            return 0
        print(f"{prog}: " + " ".join(str(exc).splitlines()), file=sys.stderr)
        return 2 if isinstance(exc, MemberConfigError) else 1
    args = parser_for(m, description).parse_args(argv)
    for name in ("corpus", "answers", "labels", "predictions"):
        if getattr(args, name, None):
            setattr(args, name, str(Path(getattr(args, name)).expanduser()))
    try:
        refuse_fenced_path(m, m.state_dir)
        if m.compartments is not None:
            for name in PATH_ARGUMENTS:
                # These commands render/raise their own cwd refusal (where also prints JSON).
                if name == "cwd":
                    continue
                value = getattr(args, name, None)
                for path in (value if isinstance(value, list) else [value]):
                    if name == "work" and isinstance(path, str) and path.startswith("~") and path != "~" and not path.startswith("~/"):
                        path = lexical_path(path, cwd_of(args))
                    if path and path_compartment(m.compartments, path, cwd_of(args) if name == "work" else os.getcwd()) == "fenced":
                        raise Fenced("refusing: fenced")
        return COMMANDS[args.cmd](m, args)
    except CompartmentConfigError as exc:
        print(f"{prog}: " + " ".join(str(exc).splitlines()), file=sys.stderr)
        return 2
    except Fenced as exc:
        print(f"{prog}: {exc}", file=sys.stderr)
        return 4
    except FacetError as exc:
        print(f"{prog}: " + " ".join(str(exc).splitlines()), file=sys.stderr)
        return exc.code
    except (Failed, OSError, ValueError, KeyError, RecursionError) as exc:
        print(f"{prog}: " + " ".join(str(exc).splitlines()), file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
