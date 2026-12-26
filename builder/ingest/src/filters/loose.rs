const WORD_JUNK: &str = r"(?:\x{200B}|-[ \x{200B}]*[\n\r][ >\x{200B}]*)*";
const MARK_JUNK: &str = r"[*_~`|>\\\x{200B}]*";
const MARK_WRAP: &str = r"(?:[ \x{200B}]*[\n\r][ >\x{200B}]*)?";
const GAP: &str = r"[\s\x{200B}>#*_~`|/\\-]+";

pub(super) fn plain(text: &str) -> String {
    let mut chars = text.chars().peekable();
    let mut output = String::with_capacity(text.len());
    while let Some(c) = chars.next() {
        let c = match c {
            '\r' if chars.peek() == Some(&'\n') => continue,
            '\r' | '\u{b}' | '\u{c}' | '\u{85}' | '\u{2028}' | '\u{2029}' => '\r',
            '\n' => '\n',
            c if crate::anonymize::invisible(c)
                || matches!(c, '\u{2800}' | '\u{fff9}'..='\u{fffb}' | '\u{1bca0}'..='\u{1bca3}' | '\u{e0080}'..='\u{e00ff}')
                || (c.is_control() && c != '\t') =>
            {
                '\u{200b}'
            }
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

pub(super) fn loosen(pattern: &str) -> Option<String> {
    let mut parser = Parser {
        text: pattern,
        offset: 0,
    };
    let branches = parser.branches(0)?;
    (parser.offset == pattern.len()).then(|| print(&branches))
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
    has_other: bool,
}
impl Piece {
    fn word_like(&self) -> bool {
        self.has_word && !self.has_other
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
        let (text, has_word, has_other) = if let Some((header, branches)) = group {
            let has_word = branches.iter().flatten().any(|p| p.has_word);
            let has_other = branches.iter().flatten().any(|p| p.has_other);
            (
                format!("{header}{})", print(&branches)),
                has_word,
                has_other,
            )
        } else {
            (
                self.text[start..self.offset].to_owned(),
                kind == Kind::Word,
                kind == Kind::Other,
            )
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
            has_other,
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
                while let Some(c) = self.peek() {
                    match c {
                        'i' | 'm' | 's' | 'u' | 'U' | 'R' | '-' => {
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
                        extra |= matches!(c, '.' | ',' | ':');
                    }
                    _ => gap = false,
                },
                c if c.is_whitespace() => whitespace = true,
                c if ".,-/_|*#~>\\:".contains(c) => extra |= matches!(c, '.' | ',' | ':'),
                _ => gap = false,
            }
            first = false;
        }
        None
    }
    fn escape(&mut self) -> Option<Kind> {
        match self.take()? {
            'b' | 'A' | 'z' | 'B' => Some(Kind::Zero),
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

fn print(branches: &Branches) -> String {
    branches
        .iter()
        .map(|sequence| {
            let atoms: Vec<_> = sequence.iter().filter(|p| p.kind != Kind::Zero).collect();
            let mut index: usize = 0;
            let mut output = String::new();
            for piece in sequence {
                if piece.kind == Kind::Zero {
                    output.push_str(if piece.text == r"\b" {
                        r"_*\b_*"
                    } else {
                        &piece.text
                    });
                    continue;
                }
                let previous = index.checked_sub(1).map(|i| atoms[i]);
                let next = atoms.get(index + 1).copied();
                let enabled =
                    previous.is_some_and(|p| p.word_like()) || next.is_some_and(|p| p.word_like());
                let previous_mark = previous.is_some_and(|p| p.kind == Kind::Mark)
                    && (piece.word_like()
                        || index.checked_sub(2).is_some_and(|i| atoms[i].word_like()));
                let mut prefix = "";
                if previous_mark {
                    output.push_str(MARK_JUNK);
                    output.push_str(MARK_WRAP);
                } else if previous.is_some() && piece.kind == Kind::Mark && enabled {
                    output.push_str(MARK_JUNK);
                } else if previous.is_some_and(|p| matches!(p.kind, Kind::Word | Kind::Group))
                    && matches!(piece.kind, Kind::Word | Kind::Group)
                {
                    prefix = WORD_JUNK;
                }
                if let Kind::Gap { extra } = piece.kind
                    && enabled
                    && previous.is_some()
                {
                    let gap = if extra {
                        format!("(?:{}|{GAP})", piece.text)
                    } else {
                        GAP.into()
                    };
                    if piece.quantifier.starts_with(['?', '*'])
                        || piece
                            .quantifier
                            .strip_prefix('{')
                            .and_then(|s| s.split([',', '}']).next())
                            .is_some_and(|n| n.parse::<usize>() == Ok(0))
                    {
                        output.push_str(&format!("(?:{gap})?"));
                    } else {
                        output.push_str(&gap);
                    }
                } else if !prefix.is_empty() && !piece.quantifier.is_empty() {
                    output.push_str(&format!("(?:{prefix}{}){}", piece.text, piece.quantifier));
                } else {
                    output.push_str(prefix);
                    output.push_str(&piece.text);
                    output.push_str(&piece.quantifier);
                }
                index += 1;
            }
            output
        })
        .collect::<Vec<_>>()
        .join("|")
}
