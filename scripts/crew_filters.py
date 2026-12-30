"""A member's personal and secret filters, read twice: as written, and past formatting.

The Python half of builder/ingest/src/filters.rs and filters/loose.rs. A filter such as `credit card` runs exactly as
written on the raw text, and a looser pattern made from it runs on a plain copy, so the phrase is found over a line
wrap, in bold or with a hidden character inside. A finding from either counts.

`loosen` gives the same looser pattern as Rust, and one table of examples holds both
(builder/ingest/tests/fixtures/loose_patterns.json). Python doesn't run that pattern as it is: its engine backtracks,
and a search takes about 4 seconds over 1,000 hidden characters and eight times that for each doubling. `Filter` prints
it from FAST instead. Those pieces have a bound and take a text in one way only, and `_plain` shortens a long run of
one character. The gap for a repeated class is a little wider than Rust's.

Nothing here prints a filter or a matched word.
"""
import functools
import re
import unicodedata

HIDDEN = "\x01"  # what a hidden character becomes in the plain copy
# INVISIBLE in builder/ingest/src/anonymize.rs; tests/crew_filters_test.py holds the two together.
INVISIBLE = (
    (0x00ad, 0x00ad), (0x034f, 0x034f), (0x061c, 0x061c), (0x115f, 0x1160), (0x17b4, 0x17b5), (0x180b, 0x180f),
    (0x200b, 0x200f), (0x202a, 0x202e), (0x2060, 0x206f), (0x3164, 0x3164), (0xfe00, 0xfe0f), (0xfeff, 0xfeff),
    (0xffa0, 0xffa0), (0x1d173, 0x1d17a), (0xe0000, 0xe007f), (0xe0100, 0xe01ef))
ALSO_HIDDEN = ((0x2800, 0x2800), (0xfff9, 0xfffb), (0x1bca0, 0x1bca3), (0xe0080, 0xe00ff))
SPACES = "\t \u00a0\u1680\u2000\u2001\u2002\u2003\u2004\u2005\u2006\u2007\u2008\u2009\u200a\u202f\u205f\u3000"
LINE_BREAKS = "\r\x0b\x0c\x85\u2028\u2029"
MARK_FORMS = {**dict.fromkeys("\u2018\u2019\u02bc", "'"),
              **dict.fromkeys("\u2010\u2011\u2012\u2013\u2014\u2015\u2212", "-")}


def _plain_table():
    table = {c: HIDDEN for c in (*range(0x20), *range(0x7f, 0xa0)) if chr(c) != "\n"}
    for low, high in INVISIBLE + ALSO_HIDDEN:
        table.update(dict.fromkeys(range(low, high + 1), HIDDEN))
    table.update(dict.fromkeys(map(ord, SPACES), " "))
    table.update(dict.fromkeys(map(ord, LINE_BREAKS), "\r"))
    table.update({ord(c): form for c, form in MARK_FORMS.items()})
    table.update({c: chr(c - 0xfee0) for c in range(0xff01, 0xff5f)})
    return table


PLAIN = _plain_table()


def plain(text):
    """The text with its formatting made plain, one character for one; only the \\r of a \\r\\n goes, so lines count
    the same."""
    return text.replace("\r\n", "\n").translate(PLAIN)


class Junk:
    """The pieces the looser pattern puts between a phrase's characters."""

    def __init__(self, *, word, mark, mark_wrap, gap, inline_gap, class_gap):
        self.word = word              # inside a word: hidden characters, or a hyphen or a hidden character at a wrap
        self.mark = mark              # beside a mark: formatting
        self.mark_wrap = mark_wrap    # after a mark that follows a word: a line wrap too (always after `mark`)
        self.gap = gap                # for a space: spaces, formatting and at most one line break
        self.inline_gap = inline_gap  # the same without the line break
        self.class_gap = class_gap    # for a repeated class that names marks of its own, such as [. ]+


def _shared_class_gap(name, inline):
    gap = SHARED.inline_gap if inline else SHARED.gap
    return f"(?:{name}*{gap}{name}*|{name}+)"


# Word for word the pieces of filters/loose.rs. The shared table is written with these.
SHARED = Junk(
    word=r"(?:(?:-[ \x01]*|\x01+ *)[\n\r][ >\x01]*|\x01)*",
    mark=r"[*_~`\\\x01]*",
    mark_wrap=r"(?:[ \x01]*[\n\r][ >\x01]*)?",
    gap=r"(?:[*_~`\\\x01]*(?:[ \x01-][ \x01*_~`\\-]*(?:[\n\r][ >\x01]*)?|[\n\r][ >\x01]*)[*_~`\\\x01]*)",
    inline_gap=r"(?:[*_~`\\\x01]*[ \x01-][ \x01*_~`\\-]*[*_~`\\\x01]*)",
    class_gap=_shared_class_gap)

RUN = 8       # a longer run of one junk character is cut to this many; the filter as written still reads it whole
SPAN = 32     # characters of mixed junk a piece crosses on one line, once runs are cut
WRAPS = 16    # line wraps one place inside a word may hold after its first
CLASS_WRAPS = 3  # line breaks a gap crosses when its own class names one, such as [\s.]+


def _fast():
    """SHARED's pieces, each taking a text in one way only, so a failed match gives up in one pass over the junk."""
    span = f"{{0,{SPAN}}}"
    body = rf"[\n\r][ >\x01]{span}"
    wrap = rf"(?:{body}(?:[*_~`\\][*_~`\\\x01]{span})?)"
    return Junk(
        word=rf"(?:(?:\x01+ *|\x01*-[ \x01]{span}){body}(?:(?:-[ \x01]{span}|(?<=\x01) *){body}){{0,{WRAPS}}}|\x01*)",
        mark=rf"[*_~`\\\x01]{span}",
        mark_wrap=rf"(?:(?: [ \x01]{span})?{body})?",
        gap=rf"(?:[*_~`\\]{span}(?:[ \x01-][ \x01*_~`\\-]{span}{wrap}?|{wrap}))",
        inline_gap=rf"(?:[*_~`\\]{span}[ \x01-][ \x01*_~`\\-]{span})",
        class_gap=_fast_class_gap)


def _fast_class_gap(name, inline):
    """A gap that may also hold its class's own marks, anywhere in it: a little wider than Rust's, never narrower."""
    own, below, wraps = "", "", 0 if inline else 1
    for item in re.findall(r"\\.|.", name[1:-1], re.S):
        if item in (r"\s", r"\n", r"\r", "\n", "\r"):
            wraps = CLASS_WRAPS
        if item == r"\s" or item[-1] == " ":
            below += " "
        elif item[-1] == "-":
            below += r"\-"
        elif item[-1] in EXTRA_MARKS:
            own += re.escape(item[-1])
    span = f"{{0,{SPAN}}}"
    either = rf"[ \x01*_~`\\{own}-]"
    # Below a line break a hyphen starts a list item, so it counts only when the class names it.
    wrap = rf"(?:[\n\r][ >\x01]{span}(?:(?![ >\x01])[\x01*_~`\\{own}{below}]{{1,{SPAN}}})?){{1,{wraps}}}"
    gap = rf"[ \x01-]{either}{span}" + (f"(?:{wrap})?|{wrap}" if wraps else "")
    return rf"(?:[*_~`\\{own}]{span}(?:{gap})|[{own}]{{1,{SPAN}}})"


FAST = _fast()
LONG_RUN = re.compile(rf"([ >\x01*_~`\\.,:/|#-])\1{{{RUN},}}")


@functools.lru_cache(maxsize=2)
def _plain(text):
    return LONG_RUN.sub(lambda run: run[1] * RUN, plain(text))


class Filter:
    """One filter, compiled. Raises what re.compile raises when the filter as written isn't a valid pattern."""

    def __init__(self, pattern):
        self._written = re.compile(pattern, re.I)
        self._loose = None

    def _looser(self):
        # Made on first use: a command that never reads text through this filter doesn't pay for it.
        if self._loose is None:
            self._loose = _compile_loose(self._written.pattern) or False
        return self._loose

    def search(self, text):
        """The first match of either reading, or None."""
        found = self._written.search(text)
        if found is None and self._looser():
            found = self._looser().search(_plain(text))
        return found

    def lines(self, text):
        """The 1-based lines where a match of either reading starts, as a set. Lines end at a \\n."""
        found, line, at = set(), 1, 0
        for match in self._written.finditer(text):
            line += text.count("\n", at, match.start())
            at = match.start()
            found.add(line)
        if self._looser():
            found |= _loose_lines(self._looser(), _plain(text))
        return found


def _loose_lines(pattern, text):
    found, line, at, search = set(), 1, 0, 0
    while True:
        match = pattern.search(text, search)
        if match is None:
            return found
        hit = match[0]
        # A match may start in a gap; it is reported where its first other character is.
        first = next((i for i, c in enumerate(hit) if c not in " \n\r\x01>*_~`\\-"), 0)
        start = match.start() + first
        line += text.count("\n", at, start)
        at = start
        found.add(line)
        if "\n" in hit:
            search = match.end()  # never the same long match again from each of its lines
            continue
        newline = text.find("\n", start)
        if newline < 0:
            return found
        search = newline + 1


def _compile_loose(pattern):
    def build(text):
        try:
            return re.compile(text, re.I)
        except (re.error, OverflowError, RecursionError):
            return None

    parts = loosen_alternatives(pattern, FAST)
    whole = build(_join(parts)) if parts else None
    if whole is None and len(parts) > 1:
        parts = [part for part in parts if build(part) is not None]
        whole = build(_join(parts)) if parts else None
    return whole


def loosen(pattern, junk=SHARED):
    """The looser pattern for a filter, or None when there is none to make or the filter isn't understood."""
    parts = loosen_alternatives(pattern, junk)
    return _join(parts) if parts else None


def _join(parts):
    return parts[0] if len(parts) == 1 else "|".join(f"(?:{part})" for part in parts)


# The rest follows filters/loose.rs step by step. Change the two together, with a row in the shared table.

WORD, MARK, GAP, GROUP, OTHER, ZERO = "word", "mark", "gap", "group", "other", "zero"
DEPTH = 128
GAP_MARKS = ".,-/_|*#~>\\:"
EXTRA_MARKS = ".,:/|#>_*~\\"


class _Unknown(Exception):
    """The tokenizer doesn't understand this pattern."""


def _space(c):
    return c in SPACES or c == "\n" or c in LINE_BREAKS


def _alphanumeric(c):
    # A vowel sign is part of its word, as in Rust; str.isalnum says no.
    return c.isalnum() or (unicodedata.category(c) in ("Mn", "Mc") and not unicodedata.combining(c))


def _alphabetic(c):
    return _alphanumeric(c) and not unicodedata.category(c) in ("Nd", "No")


def loosen_alternatives(pattern, junk=SHARED):
    """The looser form of each alternative that has one, so one Voice can't loosen leaves the others."""
    output = []
    _collect(pattern, junk, 0, output)
    return output


def _collect(pattern, junk, depth, output):
    if depth > DEPTH:
        return
    try:
        parts, bare_flags, first_close = _split(pattern)
    except _Unknown:
        return
    if not bare_flags and len(parts) > 1:
        for part in parts:
            _collect(part, junk, depth + 1, output)
        return
    # Strip only a whole, unquantified noncapturing wrapper: a member's public and private filters are joined that way.
    if not bare_flags and pattern.startswith("(?:") and first_close == len(pattern):
        _collect(pattern[3:-1], junk, depth + 1, output)
        return
    parser = _Parser(pattern)
    try:
        branches = parser.branches(0)
    except _Unknown:
        return
    if parser.offset != len(pattern) or not any(
            not any(p.has_other for p in branch) or _requires_letter(branch) for branch in branches):
        return
    printer = _Printer(junk)
    printed = printer.branches(branches, False, None)
    if printer.changed:
        output.append(printed)


def _split(pattern):
    """Its top-level alternatives, whether a bare flag group stands at the top level, and where the first group ends."""
    scanner = _Parser(pattern)
    nesting = start = 0
    parts, bare_flags, first_close = [], False, None
    while scanner.peek():
        c = scanner.take()
        if c == "\\":
            if scanner.peek():
                scanner.take()
        elif c == "[":
            scanner.char_class()
        elif c == "(":
            if scanner.peek() == "?":
                saved = scanner.offset
                try:
                    if scanner.header():
                        bare_flags |= nesting == 0
                    else:
                        nesting += 1
                    continue
                except _Unknown:
                    scanner.offset = saved + 1
                while scanner.peek() and scanner.peek() in "imsuURx-":
                    scanner.take()
                if scanner.peek() == ")":
                    scanner.take()
                    bare_flags |= nesting == 0
                    continue
                scanner.offset = saved
            nesting += 1
        elif c == ")":
            if nesting == 0:
                raise _Unknown
            nesting -= 1
            if nesting == 0 and first_close is None:
                first_close = scanner.offset
        elif c == "|" and nesting == 0:
            parts.append(pattern[start:scanner.offset - 1])
            start = scanner.offset
    if nesting:
        raise _Unknown
    return [*parts, pattern[start:]], bare_flags, first_close


class _Piece:
    """One atom of a sequence with its quantifier, or a zero-width piece."""
    __slots__ = ("kind", "extra", "text", "quantifier", "has_word", "has_letter", "has_other", "header", "branches")

    def __init__(self, kind, extra, text, quantifier, first, header, branches):
        self.kind, self.extra, self.text, self.quantifier = kind, extra, text, quantifier
        self.header, self.branches = header, branches
        if branches is None:
            self.has_word, self.has_other, self.has_letter = kind == WORD, kind == OTHER, _alphabetic(first)
        else:
            inside = [p for branch in branches for p in branch]
            self.has_word = any(p.has_word for p in inside)
            self.has_other = any(p.has_other for p in inside)
            self.has_letter = any(p.has_letter for p in inside)

    @property
    def literal(self):
        return self.kind in (WORD, MARK) and not self.quantifier

    @property
    def letter_like(self):
        # Marks in a number prefix must not enable a loose number alternative.
        return self.has_letter and not self.has_other

    @property
    def starts_with_hash(self):
        if self.text in ("#", r"\#"):
            return True
        firsts = (next((p for p in branch if p.kind != ZERO), None) for branch in self.branches or ())
        return any(p is not None and p.starts_with_hash for p in firsts)


class _Parser:
    def __init__(self, text):
        self.text, self.offset = text, 0

    def peek(self):
        return self.text[self.offset:self.offset + 1]

    def take(self):
        c = self.peek()
        if not c:
            raise _Unknown
        self.offset += 1
        return c

    def through(self, end):
        while self.take() != end:
            pass

    def branches(self, depth):
        # The filter as written still runs when it nests deeper than this.
        if depth > DEPTH:
            raise _Unknown
        branches = [[]]
        while self.peek() not in ("", ")"):
            if self.peek() == "|":
                self.take()
                branches.append([])
            else:
                branches[-1].append(self.piece(depth))
        return branches

    def piece(self, depth):
        start = self.offset
        c = self.take()
        extra, header, branches = False, None, None
        if c == "(":
            if self.header():
                kind = ZERO
            else:
                kind = GROUP
                header = self.text[start:self.offset]
                branches = self.branches(depth + 1)
                if self.take() != ")":
                    raise _Unknown
        elif c == "[":
            kind, extra = self.char_class()
        elif c == "\\":
            kind = self.escape()
        elif c in "^$":
            kind = ZERO
        elif c == ".":
            kind = OTHER
        elif c in "*+?":
            raise _Unknown
        elif _space(c):
            kind = GAP
        else:
            kind = WORD if _alphanumeric(c) else MARK
        text = self.text[start:self.offset]
        if kind == MARK:
            text = "".join(MARK_FORMS.get(mark, mark) for mark in text)
        quantifier = "" if kind == ZERO else self.quantifier()
        return _Piece(kind, extra, text, quantifier, c, header, branches)

    def header(self):
        """Read a group's header after its `(`; True when it is a whole bare flag group."""
        if self.peek() != "?":
            return False
        self.take()
        c = self.take()
        if c == ":":
            return False
        if c in "P<":
            if c == "P" and self.take() != "<":
                raise _Unknown
            start = self.offset
            self.through(">")
            name = self.text[start:self.offset - 1]
            if not name or not all(_alphanumeric(ch) or ch in "_.[]" for ch in name):
                raise _Unknown
            return False
        flags = disabling = False
        while True:
            if c in ":)" and flags:
                return c == ")"
            if c == "-":
                disabling = True
            elif c not in "imsuUR" or (c == "u" and disabling):
                raise _Unknown
            flags = True
            c = self.take()

    def char_class(self):
        """Read a bracket class after its `[`: a gap when it holds white space and nothing but gap marks."""
        white = extra = False
        gap = first = True
        depth = 1
        if self.peek() == "^":
            self.take()
            gap = False
        while True:
            c = self.take()
            if c == "]" and not first:
                depth -= 1
                if depth == 0:
                    return (GAP, extra) if gap and white else (OTHER, False)
            elif c == "-" and not first and self.peek() != "]":
                gap = False
            elif c == "[":
                depth += 1
                gap = False
            elif c == "\\":
                c = self.take()
                if c in "stnrfv" or _space(c):
                    white = True
                elif c in GAP_MARKS:
                    extra |= c in EXTRA_MARKS
                else:
                    gap = False
            elif _space(c):
                white = True
            elif c in GAP_MARKS:
                extra |= c in EXTRA_MARKS
            else:
                gap = False
            first = False

    def escape(self):
        c = self.take()
        if c == "b":
            if self.peek() == "{":
                self.through("}")
            return ZERO
        if c in "AzB":
            return ZERO
        if c == "s":
            return GAP
        if c in "pP":
            if self.peek() == "{":
                self.through("}")
            else:
                self.take()
            return OTHER
        if c in "xuU":
            if self.peek() == "{":
                self.through("}")
            else:
                for _ in range({"x": 2, "u": 4, "U": 8}[c]):
                    if self.take() not in "0123456789abcdefABCDEF":
                        raise _Unknown
            return OTHER
        if c in "dDwWSnrtafv":
            return OTHER
        if _space(c):
            return GAP
        if _alphanumeric(c):
            raise _Unknown
        return MARK

    def quantifier(self):
        start = self.offset
        c = self.peek()
        if c and c in "?*+":
            self.take()
        elif c == "{":
            self.take()
            while self.peek() and self.peek() in "0123456789,":
                self.take()
            if self.take() != "}":
                raise _Unknown
        else:
            return ""
        if self.peek() == "?":
            self.take()
        return self.text[start:self.offset]


def _allows_none(quantifier):
    if quantifier[:1] in ("?", "*"):
        return True
    least = re.match(r"\{([0-9]+)[,}]", quantifier)
    return least is not None and int(least[1]) == 0


def _requires_letter(sequence):
    return any(not _allows_none(p.quantifier) and (
        (p.kind == WORD and p.has_letter) or any(_requires_letter(branch) for branch in p.branches or ()))
        for p in sequence)


class _Printer:
    def __init__(self, junk):
        self.junk, self.changed = junk, False

    def gap(self, piece, inline):
        pattern = self.junk.inline_gap if inline else self.junk.gap
        if piece.extra:
            pattern = (self.junk.class_gap(piece.text, inline) if piece.quantifier
                       else f"(?:{piece.text}|{pattern})")
        return f"(?:{pattern})?" if _allows_none(piece.quantifier) else pattern

    def group(self, piece, preceded, leading_gap):
        return f"{piece.header}{self.branches(piece.branches, preceded, leading_gap)})"

    def gap_and_atom(self, gap, atom):
        """A gap before something that may start with `#`: a `#` below a line break is a heading, not the phrase."""
        if atom.branches is not None and atom.quantifier in ("", "?"):
            together = self.group(atom, True, gap)
        else:
            text = atom.text if atom.branches is None else self.group(atom, True, None)
            together = self.gap(gap, atom.starts_with_hash) + text
        if atom.quantifier == "?":
            return f"(?:{together}|{self.gap(gap, False)})"
        return together + atom.quantifier

    def branches(self, branches, preceded, leading_gap):
        return "|".join(self.sequence(sequence, preceded, leading_gap) for sequence in branches)

    def sequence(self, sequence, preceded, pending_gap):
        atoms = [p for p in sequence if p.kind != ZERO]
        words = [p.has_word and not p.has_other for p in atoms]
        first_word = words.index(True) if True in words else len(atoms)
        index, output = 0, []
        for piece in sequence:
            following = atoms[index] if index < len(atoms) else None
            if piece.kind == ZERO:
                if pending_gap is not None:
                    output.append(self.gap(pending_gap, following is not None and following.branches is None
                                           and following.starts_with_hash))
                    pending_gap = None
                output.append(r"_*\b_*" if piece.text == r"\b" else piece.text)
                continue
            if pending_gap is not None:
                output.append(self.gap_and_atom(pending_gap, piece))
                pending_gap = None
                index += 1
                continue
            before = atoms[index - 1] if index else None
            earlier = atoms[index - 2] if index > 1 else None
            after = atoms[index + 1] if index + 1 < len(atoms) else None
            text = piece.text if piece.branches is None else self.group(piece, before is not None or preceded, None)
            beside = ((before is not None and before.letter_like) or (after is not None and after.letter_like)
                      or (before is not None and before.literal and after is not None and after.literal))
            prefix = ""
            if before is not None and before.kind == MARK and (
                    piece.letter_like or (earlier is not None and (
                        earlier.letter_like or (piece.literal and earlier.literal)))):
                self.changed = True
                output.append(self.junk.mark)
                if first_word <= index - 2:
                    output.append(self.junk.mark_wrap)
            elif before is not None and piece.kind == MARK and beside:
                self.changed = True
                output.append(self.junk.mark)
            elif before is not None and before.kind in (WORD, GROUP) and piece.kind in (WORD, GROUP) and (
                    before.has_letter or piece.has_letter or before.kind == piece.kind == WORD):
                # Junk between two digits alone must not make a number filter read a normalized tab or dash.
                self.changed |= piece.has_letter or before.has_letter
                prefix = self.junk.word
            if piece.kind == GAP and beside and (before is not None or preceded):
                self.changed = True
                if after is not None and after.starts_with_hash:
                    pending_gap = piece
                else:
                    output.append(self.gap(piece, False))
            elif prefix and piece.quantifier:
                output.append(f"(?:{prefix}{text}){piece.quantifier}")
            else:
                output.append(prefix + text + piece.quantifier)
            index += 1
        if pending_gap is not None:
            output.append(self.gap(pending_gap, False))
        return "".join(output)
