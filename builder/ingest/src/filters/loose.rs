const WORD_JUNK: &str = r"(?:(?:-[ \x01]*|\x01+ *)[\n\r][ >\x01]*|\x01)*";
const MARK_JUNK: &str = r"[*_~`\\\x01]*";
const MARK_WRAP: &str = r"(?:[ \x01]*[\n\r][ >\x01]*)?";
const GAP: &str = r"(?:[*_~`\\\x01]*(?:[ \x01-][ \x01*_~`\\-]*(?:[\n\r][ >\x01]*)?|[\n\r][ >\x01]*)[*_~`\\\x01]*)";
const INLINE_GAP: &str = r"(?:[*_~`\\\x01]*[ \x01-][ \x01*_~`\\-]*[*_~`\\\x01]*)";

/// A character with nothing to see. Line breaks and tabs are not hidden.
pub(super) fn hidden(c: char) -> bool {
    crate::anonymize::invisible(c)
        || matches!(c, '\u{2800}' | '\u{fff9}'..='\u{fffb}' | '\u{1bca0}'..='\u{1bca3}' | '\u{e0080}'..='\u{e00ff}')
        || (c.is_control() && !matches!(c, '\t' | '\n' | '\r' | '\u{b}' | '\u{c}' | '\u{85}'))
}

pub(super) fn plain(text: &str) -> String {
    let mut chars = text.chars().peekable();
    let mut output = String::with_capacity(text.len());
    while let Some(c) = chars.next() {
        let c = match c {
            '\r' if chars.peek() == Some(&'\n') => continue,
            '\r' | '\u{b}' | '\u{c}' | '\u{85}' | '\u{2028}' | '\u{2029}' => '\r',
            '\n' => '\n',
            c if hidden(c) => '\x01',
            c if c.is_whitespace() => ' ',
            '\u{2018}' | '\u{2019}' | '\u{2bc}' => '\'',
            '\u{2010}'..='\u{2015}' | '\u{2212}' => '-',
            '\u{ff01}'..='\u{ff5e}' => char::from_u32(c as u32 - 0xfee0).unwrap(),
            c => c,
        };
        output.push(c);
    }
    output
}

/// The looser alternatives of a pattern, and whether every one of its alternatives could be read.
#[derive(Default)]
pub(super) struct Loosened {
    pub alternatives: Vec<String>,
    /// An alternative this tokenizer doesn't know. One that is left as written on purpose, such as a
    /// number's shape, is not one of these.
    pub unread: bool,
}
impl Loosened {
    pub fn joined(&self) -> Option<String> {
        match self.alternatives.as_slice() {
            [] => None,
            [only] => Some(only.clone()),
            parts => Some(
                parts
                    .iter()
                    .map(|part| format!("(?:{part})"))
                    .collect::<Vec<_>>()
                    .join("|"),
            ),
        }
    }
}

pub(super) fn loosen(pattern: &str) -> Loosened {
    fn collect(pattern: &str, depth: usize, output: &mut Loosened) {
        if depth > 128 {
            output.unread = true;
            return;
        }
        let mut scanner = Parser {
            text: pattern,
            offset: 0,
        };
        let mut nesting = 0;
        let mut start = 0;
        let mut parts = Vec::new();
        let mut bare_flags = false;
        let mut first_close = None;
        while let Some(c) = scanner.take() {
            match c {
                '\\' => {
                    scanner.take();
                }
                '[' => {
                    if scanner.class().is_none() {
                        output.unread = true;
                        return;
                    }
                }
                '(' => {
                    if scanner.peek() == Some('?') {
                        let saved = scanner.offset;
                        match scanner.header() {
                            Some(true) => {
                                bare_flags |= nesting == 0;
                                continue;
                            }
                            Some(false) => {
                                nesting += 1;
                                continue;
                            }
                            None => scanner.offset = saved,
                        }
                        scanner.take();
                        while matches!(
                            scanner.peek(),
                            Some('i' | 'm' | 's' | 'u' | 'U' | 'R' | 'x' | '-')
                        ) {
                            scanner.take();
                        }
                        if scanner.peek() == Some(')') {
                            scanner.take();
                            bare_flags |= nesting == 0;
                            continue;
                        }
                        scanner.offset = saved;
                    }
                    nesting += 1;
                }
                ')' => {
                    if nesting == 0 {
                        output.unread = true;
                        return;
                    }
                    nesting -= 1;
                    if nesting == 0 && first_close.is_none() {
                        first_close = Some(scanner.offset);
                    }
                }
                '|' if nesting == 0 => {
                    parts.push(&pattern[start..scanner.offset - 1]);
                    start = scanner.offset;
                }
                _ => {}
            }
        }
        if nesting != 0 {
            output.unread = true;
            return;
        }
        parts.push(&pattern[start..]);
        if !bare_flags && parts.len() > 1 {
            for part in parts {
                collect(part, depth + 1, output);
            }
            return;
        }
        // Strip only a complete, unquantified noncapturing wrapper. This is how
        // member configuration joins public and private filters.
        if !bare_flags && pattern.starts_with("(?:") && first_close == Some(pattern.len()) {
            collect(&pattern[3..pattern.len() - 1], depth + 1, output);
            return;
        }
        let mut parser = Parser {
            text: pattern,
            offset: 0,
        };
        let Some(branches) = parser
            .branches(0)
            .filter(|_| parser.offset == pattern.len())
        else {
            output.unread = true;
            return;
        };
        if branches
            .iter()
            .any(|b| !b.iter().any(|p| p.has_other) || requires_letter(b))
        {
            let mut changed = false;
            let printed = print(&branches, false, None, &mut changed);
            if changed {
                output.alternatives.push(printed);
            }
        }
    }
    let mut output = Loosened::default();
    collect(pattern, 0, &mut output);
    output
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Word,
    Mark,
    Gap { extra: bool },
    Group,
    Other,
    Zero,
}

struct Piece {
    kind: Kind,
    text: String,
    quantifier: String,
    has_word: bool,
    has_letter: bool,
    has_other: bool,
    group: Option<(String, Branches)>,
}
impl Piece {
    fn literal(&self) -> bool {
        matches!(self.kind, Kind::Word | Kind::Mark) && self.quantifier.is_empty()
    }
    // Marks in a number prefix must not enable a loose number alternative.
    fn letter_like(&self) -> bool {
        self.has_letter && !self.has_other
    }
    fn starts_with_hash(&self) -> bool {
        self.text == "#"
            || self.text == r"\#"
            || self.group.as_ref().is_some_and(|(_, branches)| {
                branches.iter().any(|branch| {
                    branch
                        .iter()
                        .find(|p| p.kind != Kind::Zero)
                        .is_some_and(|p| p.starts_with_hash())
                })
            })
    }
}

type Branches = Vec<Vec<Piece>>;
struct Parser<'a> {
    text: &'a str,
    offset: usize,
}
impl Parser<'_> {
    fn peek(&self) -> Option<char> {
        self.text[self.offset..].chars().next()
    }
    fn take(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.offset += c.len_utf8();
        Some(c)
    }
    fn through(&mut self, end: char) -> Option<()> {
        while self.take()? != end {}
        Some(())
    }
    fn branches(&mut self, depth: usize) -> Option<Branches> {
        // The raw regex still runs when nesting exceeds this tokenizer's stack budget.
        if depth > 128 {
            return None;
        }
        let mut branches = vec![vec![]];
        while let Some(c) = self.peek() {
            match c {
                ')' => break,
                '|' => {
                    self.take();
                    branches.push(vec![]);
                }
                _ => branches.last_mut()?.push(self.piece(depth)?),
            }
        }
        Some(branches)
    }
    fn piece(&mut self, depth: usize) -> Option<Piece> {
        let start = self.offset;
        let c = self.take()?;
        let mut group = None;
        let kind = match c {
            '(' => {
                let zero = self.header()?;
                if zero {
                    Kind::Zero
                } else {
                    let header = self.text[start..self.offset].to_owned();
                    let branches = self.branches(depth + 1)?;
                    if self.take()? != ')' {
                        return None;
                    }
                    group = Some((header, branches));
                    Kind::Group
                }
            }
            '[' => self.class()?,
            '\\' => self.escape()?,
            '^' | '$' => Kind::Zero,
            '.' => Kind::Other,
            '*' | '+' | '?' => return None,
            c if c.is_whitespace() => Kind::Gap { extra: false },
            c if c.is_alphanumeric() => Kind::Word,
            _ => Kind::Mark,
        };
        let has_word = group.as_ref().map_or(kind == Kind::Word, |(_, branches)| {
            branches.iter().flatten().any(|p| p.has_word)
        });
        let has_other = group.as_ref().map_or(kind == Kind::Other, |(_, branches)| {
            branches.iter().flatten().any(|p| p.has_other)
        });
        let has_letter = group.as_ref().map_or(c.is_alphabetic(), |(_, branches)| {
            branches.iter().flatten().any(|p| p.has_letter)
        });
        let text = if kind == Kind::Mark {
            self.text[start..self.offset]
                .chars()
                .map(|c| match c {
                    '\u{2018}' | '\u{2019}' | '\u{2bc}' => '\'',
                    '\u{2010}'..='\u{2015}' | '\u{2212}' => '-',
                    c => c,
                })
                .collect()
        } else {
            self.text[start..self.offset].to_owned()
        };
        let quantifier = if kind == Kind::Zero {
            String::new()
        } else {
            self.quantifier()?
        };
        Some(Piece {
            kind,
            text,
            quantifier,
            has_word,
            has_letter,
            has_other,
            group,
        })
    }
    // Consume the header, including a closing ')' for a bare flag group.
    fn header(&mut self) -> Option<bool> {
        if self.peek() != Some('?') {
            return Some(false);
        }
        self.take();
        match self.peek()? {
            ':' => {
                self.take();
                Some(false)
            }
            'P' | '<' => {
                if self.take()? == 'P' && self.take()? != '<' {
                    return None;
                }
                let start = self.offset;
                self.through('>')?;
                let name = &self.text[start..self.offset - 1];
                if name.is_empty()
                    || !name
                        .chars()
                        .all(|c| c.is_alphanumeric() || "_.[]".contains(c))
                {
                    return None;
                }
                Some(false)
            }
            _ => {
                let mut flags = false;
                let mut disabling = false;
                while let Some(c) = self.peek() {
                    match c {
                        'u' if disabling => return None,
                        '-' => {
                            disabling = true;
                            flags = true;
                            self.take();
                        }
                        'i' | 'm' | 's' | 'u' | 'U' | 'R' => {
                            flags = true;
                            self.take();
                        }
                        ':' | ')' if flags => {
                            self.take();
                            return Some(c == ')');
                        }
                        _ => return None,
                    }
                }
                None
            }
        }
    }
    fn class(&mut self) -> Option<Kind> {
        let mut whitespace = false;
        let mut extra = false;
        let mut gap = true;
        let mut depth = 1;
        let mut first = true;
        if self.peek() == Some('^') {
            self.take();
            gap = false;
        }
        while let Some(c) = self.take() {
            match c {
                ']' if !first => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(if gap && whitespace {
                            Kind::Gap { extra }
                        } else {
                            Kind::Other
                        });
                    }
                }
                '-' if !first && self.peek() != Some(']') => gap = false,
                '[' => {
                    depth += 1;
                    gap = false;
                }
                '\\' => match self.take()? {
                    's' | 't' | 'n' | 'r' | 'f' | 'v' => whitespace = true,
                    c if c.is_whitespace() => whitespace = true,
                    c if !c.is_alphanumeric() && ".,-/_|*#~>\\:".contains(c) => {
                        extra |= matches!(
                            c,
                            '.' | ',' | ':' | '/' | '|' | '#' | '>' | '_' | '*' | '~' | '\\'
                        );
                    }
                    _ => gap = false,
                },
                c if c.is_whitespace() => whitespace = true,
                c if ".,-/_|*#~>\\:".contains(c) => {
                    extra |= matches!(
                        c,
                        '.' | ',' | ':' | '/' | '|' | '#' | '>' | '_' | '*' | '~' | '\\'
                    )
                }
                _ => gap = false,
            }
            first = false;
        }
        None
    }
    fn escape(&mut self) -> Option<Kind> {
        match self.take()? {
            'b' => {
                if self.peek() == Some('{') {
                    self.through('}')?;
                }
                Some(Kind::Zero)
            }
            'A' | 'z' | 'B' => Some(Kind::Zero),
            's' => Some(Kind::Gap { extra: false }),
            'p' | 'P' => {
                if self.peek() == Some('{') {
                    self.through('}')?;
                } else {
                    self.take()?;
                }
                Some(Kind::Other)
            }
            c @ ('x' | 'u' | 'U') => {
                if self.peek() == Some('{') {
                    self.through('}')?;
                } else {
                    for _ in 0..match c {
                        'x' => 2,
                        'u' => 4,
                        _ => 8,
                    } {
                        if !self.take()?.is_ascii_hexdigit() {
                            return None;
                        }
                    }
                }
                Some(Kind::Other)
            }
            'd' | 'D' | 'w' | 'W' | 'S' | 'n' | 'r' | 't' | 'a' | 'f' | 'v' => Some(Kind::Other),
            c if c.is_whitespace() => Some(Kind::Gap { extra: false }),
            c if !c.is_alphanumeric() => Some(Kind::Mark),
            _ => None,
        }
    }
    fn quantifier(&mut self) -> Option<String> {
        let start = self.offset;
        match self.peek() {
            Some('?' | '*' | '+') => {
                self.take();
            }
            Some('{') => {
                self.take();
                while matches!(self.peek(), Some('0'..='9' | ',')) {
                    self.take();
                }
                if self.take()? != '}' {
                    return None;
                }
            }
            _ => return Some(String::new()),
        }
        if self.peek() == Some('?') {
            self.take();
        }
        Some(self.text[start..self.offset].to_owned())
    }
}

fn allows_none(quantifier: &str) -> bool {
    quantifier.starts_with(['?', '*'])
        || quantifier
            .strip_prefix('{')
            .and_then(|s| s.split([',', '}']).next())
            .is_some_and(|n| n.parse::<usize>() == Ok(0))
}

fn requires_letter(sequence: &[Piece]) -> bool {
    sequence.iter().any(|p| {
        !allows_none(&p.quantifier)
            && ((p.kind == Kind::Word && p.has_letter)
                || p.group
                    .as_ref()
                    .is_some_and(|(_, branches)| branches.iter().any(|b| requires_letter(b))))
    })
}

// Keep class extras and optionality identical in the inline and ordinary forms.
fn print_gap(piece: &Piece, inline: bool) -> String {
    let pattern = if inline { INLINE_GAP } else { GAP };
    let gap = if piece.kind == (Kind::Gap { extra: true }) {
        if piece.quantifier.is_empty() {
            format!("(?:{}|{pattern})", piece.text)
        } else {
            format!("(?:{0}*{pattern}{0}*|{0}+)", piece.text)
        }
    } else {
        pattern.into()
    };
    if allows_none(&piece.quantifier) {
        format!("(?:{gap})?")
    } else {
        gap
    }
}

fn print_gap_atom(gap: &Piece, atom: &Piece, changed: &mut bool) -> String {
    let together = if let Some((header, branches)) = &atom.group
        && (atom.quantifier.is_empty() || atom.quantifier == "?")
    {
        format!("{header}{})", print(branches, true, Some(gap), changed))
    } else {
        let text = atom
            .group
            .as_ref()
            .map(|(header, branches)| format!("{header}{})", print(branches, true, None, changed)));
        format!(
            "{}{}",
            print_gap(gap, atom.starts_with_hash()),
            text.as_deref().unwrap_or(&atom.text)
        )
    };
    if atom.quantifier == "?" {
        format!("(?:{together}|{})", print_gap(gap, false))
    } else {
        format!("{together}{}", atom.quantifier)
    }
}

fn print(
    branches: &Branches,
    preceded: bool,
    leading_gap: Option<&Piece>,
    changed: &mut bool,
) -> String {
    branches
        .iter()
        .map(|sequence| {
            let atoms: Vec<_> = sequence.iter().filter(|p| p.kind != Kind::Zero).collect();
            let mut index: usize = 0;
            let mut output = String::new();
            let mut pending_gap = leading_gap;
            for piece in sequence {
                if piece.kind == Kind::Zero {
                    if let Some(gap) = pending_gap.take() {
                        output.push_str(&print_gap(
                            gap,
                            atoms
                                .get(index)
                                .is_some_and(|p| p.group.is_none() && p.starts_with_hash()),
                        ));
                    }
                    output.push_str(if piece.text == r"\b" {
                        r"_*\b_*"
                    } else {
                        &piece.text
                    });
                    continue;
                }
                if let Some(gap) = pending_gap.take() {
                    output.push_str(&print_gap_atom(gap, piece, changed));
                    index += 1;
                    continue;
                }
                let previous = index.checked_sub(1).map(|i| atoms[i]);
                let text = piece.group.as_ref().map(|(header, branches)| {
                    format!(
                        "{header}{})",
                        print(branches, previous.is_some() || preceded, None, changed)
                    )
                });
                let text = text.as_deref().unwrap_or(&piece.text);
                let next = atoms.get(index + 1).copied();
                let enabled = previous.is_some_and(|p| p.letter_like())
                    || next.is_some_and(|p| p.letter_like())
                    || (previous.is_some_and(|p| p.literal()) && next.is_some_and(|p| p.literal()));
                let previous_mark = previous.is_some_and(|p| p.kind == Kind::Mark)
                    && (piece.letter_like()
                        || index.checked_sub(2).is_some_and(|i| atoms[i].letter_like())
                        || (piece.literal()
                            && index.checked_sub(2).is_some_and(|i| atoms[i].literal())));
                let mut prefix = "";
                if previous_mark {
                    *changed = true;
                    output.push_str(MARK_JUNK);
                    if index
                        .checked_sub(2)
                        .is_some_and(|i| atoms[..=i].iter().any(|p| p.has_word && !p.has_other))
                    {
                        output.push_str(MARK_WRAP);
                    }
                } else if previous.is_some()
                    && piece.kind == Kind::Mark
                    && (previous.is_some_and(|p| p.letter_like())
                        || next.is_some_and(|p| p.letter_like())
                        || (previous.is_some_and(|p| p.literal())
                            && next.is_some_and(|p| p.literal())))
                {
                    *changed = true;
                    output.push_str(MARK_JUNK);
                } else if previous.is_some_and(|p| matches!(p.kind, Kind::Word | Kind::Group))
                    && matches!(piece.kind, Kind::Word | Kind::Group)
                    && previous.is_some_and(|p| {
                        // Number groups stay written; literal letters or two literal characters allow W.
                        p.has_letter
                            || piece.has_letter
                            || (p.kind == Kind::Word && piece.kind == Kind::Word)
                    })
                {
                    // Digit-only word junk must not enable reading normalized tabs or dashes.
                    *changed |= piece.has_letter || previous.is_some_and(|p| p.has_letter);
                    prefix = WORD_JUNK;
                }
                if let Kind::Gap { .. } = piece.kind
                    && enabled
                    && (previous.is_some() || preceded)
                {
                    *changed = true;
                    if next.is_some_and(|p| p.starts_with_hash()) {
                        pending_gap = Some(piece);
                    } else {
                        output.push_str(&print_gap(piece, false));
                    }
                } else if !prefix.is_empty() && !piece.quantifier.is_empty() {
                    output.push_str(&format!("(?:{prefix}{text}){}", piece.quantifier));
                } else {
                    output.push_str(prefix);
                    output.push_str(text);
                    output.push_str(&piece.quantifier);
                }
                index += 1;
            }
            if let Some(gap) = pending_gap {
                output.push_str(&print_gap(gap, false));
            }
            output
        })
        .collect::<Vec<_>>()
        .join("|")
}
