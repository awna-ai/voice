use super::overlap::{Allowed, Pattern};
use std::ops::Range;
use std::sync::LazyLock;
static DETECTORS: LazyLock<Vec<(&str, Pattern)>> = LazyLock::new(|| {
    [
("email",r"[\w.+-]+@[\w-]+(?:\.[\w-]+)+"),
("phone",r"(?:\+\d{1,3}[\s.-]?)?\(?\b\d{3}\)?[\s.-]\d{3}[\s.-]\d{4}\b"),
("phone",r"\+\d{1,3}(?:[\s.-]?\d{2,4}){2,5}\b"),
("long number",r"\b\d{7,}\b|\b\d{3}-\d{2}-\d{4}\b"),
("secret",r#"\bsk-[A-Za-z0-9_-]{20,}|\bsk_(?:live|test)_[A-Za-z0-9]{16,}|\bgh[pousr]_[A-Za-z0-9]{20,}|\bgithub_pat_[A-Za-z0-9_]{20,}|\bxox[abprs]-[A-Za-z0-9-]{10,}|\bxapp-[A-Za-z0-9-]{10,}|\bAKIA[0-9A-Z]{16}\b|\beyJ[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}|\bAIza[0-9A-Za-z_-]{30,}|\bhf_[A-Za-z0-9]{30,}|\bglpat-[A-Za-z0-9_-]{20,}|\bnpm_[A-Za-z0-9]{30,}|-----BEGIN [A-Z ]*PRIVATE KEY-----|(?i:\b(?:passw(?:or)?d|secret|token|api[_-]?key|access[_-]?key)\b["']?\s*[:=]\s*["']?[A-Za-z0-9/+_.-]{8,})|(?i:\b[a-z][a-z0-9+.-]*://[^/\s:@]+:[^/\s@]+@)"#),
("home folder",r"~[A-Za-z][\w.-]*/"),
("private host",r"(?i)\b[a-z0-9](?:[a-z0-9-]*[a-z0-9])?(?:\.[a-z0-9](?:[a-z0-9-]*[a-z0-9])?)*\.(?:local|lan|internal|intranet|corp|home\.arpa|ts\.net)\b"),
("private address",r"\b(?:10\.\d{1,3}\.\d{1,3}\.\d{1,3}|192\.168\.\d{1,3}\.\d{1,3}|172\.(?:1[6-9]|2\d|3[01])\.\d{1,3}\.\d{1,3}|100\.(?:6[4-9]|[7-9]\d|1[01]\d|12[0-7])\.\d{1,3}\.\d{1,3}|169\.254\.\d{1,3}\.\d{1,3})\b"),
("ticket id",r"\b[A-Z][A-Z0-9]{1,9}-\d{1,6}\b"),
].into_iter().map(|(kind,pattern)|(kind,Pattern::new(pattern, false, 10 << 20).expect("fixed detector regex"))).collect()
});
const STANDARDS: &[&str] = &[
    "AES", "ARM", "CSS", "CVE", "CWE", "ECMA", "ES", "FIPS", "GPT", "HTML", "HTTP", "IEC", "IEEE",
    "IPV", "ISO", "MD", "NIST", "OWASP", "PEP", "PKCS", "RFC", "RSA", "SHA", "SP", "SSL", "TLS",
    "UCS", "UTF", "WCAG", "X86",
];
fn counts(kind: &str, text: &str, hit: &Range<usize>) -> bool {
    if kind == "email" {
        let domain = text[hit.clone()]
            .rsplit('@')
            .next()
            .unwrap_or_default()
            .to_lowercase();
        if ["example.com", "example.org", "example.net"].contains(&domain.as_str())
            || [".example", ".test", ".invalid", ".localhost"]
                .iter()
                .any(|suffix| domain.ends_with(suffix))
        {
            return false;
        }
    }
    if kind == "private host" {
        let after = &text[hit.end..];
        if after.starts_with(['-', '_'])
            || after
                .strip_prefix('.')
                .and_then(|s| s.chars().next())
                .is_some_and(|c| c.is_alphanumeric())
        {
            return false;
        }
    }
    if kind == "ticket id" {
        let prefix = text[hit.clone()]
            .rsplit_once('-')
            .expect("ticket separator")
            .0;
        if STANDARDS.contains(&prefix) {
            return false;
        }
    }
    true
}

/// The hit itself, or the one a skipped email hides: `a@example.com@…` holds a second address
/// that starts in the first one's domain. The other kinds hide none (the tests try every start).
/// Every start before the `@` reads the same domain, and the one after it reaches as far as any later one.
fn counted(kind: &str, pattern: &Pattern, text: &str, hit: Range<usize>) -> Option<Range<usize>> {
    if counts(kind, text, &hit) {
        return Some(hit);
    }
    if kind != "email" {
        return None;
    }
    let domain = hit.start + text[hit].find('@')? + 1;
    pattern
        .longest_at(text, domain)
        .filter(|hidden| counts(kind, text, hidden))
}

pub(super) fn find(text: &str) -> impl Iterator<Item = (Range<usize>, &'static str)> + '_ {
    DETECTORS.iter().flat_map(move |(kind, pattern)| {
        pattern
            .find_iter(text)
            .filter_map(move |hit| counted(kind, pattern, text, hit))
            .map(move |hit| (hit, *kind))
    })
}

pub(super) fn reaching<'a>(
    text: &'a str,
    allowed: &'a Allowed,
) -> impl Iterator<Item = (Range<usize>, &'static str)> + 'a {
    DETECTORS.iter().flat_map(move |(kind, pattern)| {
        pattern
            .reaching(text, allowed)
            .into_iter()
            .filter_map(move |hit| counted(kind, pattern, text, hit))
            .filter(move |hit| !allowed.holds(hit))
            .map(move |hit| (hit, *kind))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Texts of up to five pieces: a check reports one exactly when the longest match from
    /// some start counts, and no one allowed phrase holds it.
    fn agrees_with_every_start(kind: &str, pieces: &[&str]) {
        let (_, pattern) = DETECTORS.iter().find(|(name, _)| *name == kind).unwrap();
        let mut real = 0;
        for len in 1..=5 {
            for mut number in 0..pieces.len().pow(len) {
                let mut text = String::new();
                let mut edges = vec![0];
                for _ in 0..len {
                    text += pieces[number % pieces.len()];
                    edges.push(text.len());
                    number /= pieces.len();
                }
                let counted: Vec<_> = text
                    .char_indices()
                    .filter_map(|(start, _)| pattern.longest_at(&text, start))
                    .filter(|hit| counts(kind, &text, hit))
                    .collect();
                real += usize::from(!counted.is_empty());
                assert_eq!(
                    find(&text).any(|(_, found)| found == kind),
                    !counted.is_empty(),
                    "{kind} in {text:?}"
                );
                if len > 4 {
                    continue;
                }
                for (i, start) in edges.iter().enumerate() {
                    for end in &edges[i + 1..] {
                        let allowed = Allowed::new(std::iter::once(*start..*end).collect());
                        assert_eq!(
                            reaching(&text, &allowed).any(|(_, found)| found == kind),
                            counted.iter().any(|hit| !allowed.holds(hit)),
                            "{kind} in {text:?}, allow {start}..{end}"
                        );
                    }
                }
            }
        }
        assert!(real > 0, "{kind}: no text holds a real one");
    }

    #[test]
    fn a_skipped_email_hides_no_other() {
        agrees_with_every_start(
            "email",
            &["a", "@b.test", "@example.com", "@c.co", "+", ".", " "],
        );
    }

    #[test]
    fn a_skipped_private_host_hides_no_other() {
        agrees_with_every_start("private host", &["a", ".lan", ".local", "-", "_", ".", " "]);
    }

    #[test]
    fn a_skipped_ticket_id_hides_no_other() {
        agrees_with_every_start("ticket id", &["SHA", "UTF", "AB", "-", "25", "_", " "]);
    }
}
