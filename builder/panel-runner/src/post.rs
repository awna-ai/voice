//! A model's answer made into the exact post Radio keeps.
use crate::{
    guard::{post_findings_refs, scrub},
    rooms::Held,
};
use radio_panels::Block;
use voice_ingest::filters::Filters;

/// Radio's longest turn, in bytes.
pub const POST_MAX: usize = 4096;

/// Characters Radio turns into spaces, beside controls (`is_invisible` in its `radio-rooms`).
pub fn invisible(c: char) -> bool {
    matches!(c,
        '\u{00AD}' | '\u{034F}' | '\u{061C}' | '\u{115F}'..='\u{1160}'
            | '\u{17B4}'..='\u{17B5}' | '\u{180B}'..='\u{180F}'
            | '\u{200B}'..='\u{200F}' | '\u{2028}'..='\u{202E}'
            | '\u{2060}'..='\u{206F}' | '\u{3164}' | '\u{FE00}'..='\u{FE0F}'
            | '\u{FEFF}' | '\u{FFA0}' | '\u{FFF0}'..='\u{FFFB}'
            | '\u{1BCA0}'..='\u{1BCA3}' | '\u{1D173}'..='\u{1D17A}'
            | '\u{E0000}'..='\u{E0FFF}')
}

fn hidden(c: char) -> bool {
    (c.is_control() && !matches!(c, '\n' | '\t')) || invisible(c)
}

/// Text with nothing in it that Radio would change.
pub fn plain(text: &str) -> String {
    scrub(text)
        .chars()
        .map(|c| if hidden(c) { ' ' } else { c })
        .collect::<String>()
        .trim()
        .to_owned()
}

/// The body Radio takes for this answer and the block it reads there. None when no block is valid, or
/// when the block alone is longer than a turn may be.
pub fn fit(answer: &str, read: impl Fn(&str) -> Option<Block>) -> Option<(String, Block)> {
    let whole = plain(answer);
    let counted = |body: &str| {
        read(body)
            .filter(|_| body.len() <= POST_MAX)
            .filter(shows_everything)
    };
    if let Some(block) = counted(&whole) {
        return Some((whole, block));
    }
    let (start, end) = last_block(&whole)?;
    let fence = whole[start..end].trim_end();
    // The prose loses its end, never the block. An unfinished fence in it could swallow the block.
    let room = POST_MAX.checked_sub(fence.len())?;
    let prose = shortened(whole[..start].trim_end(), room.saturating_sub(2));
    [format!("{prose}\n\n{fence}"), fence.to_owned()]
        .into_iter()
        .find_map(|body| counted(body.trim_start()).map(|block| (body.trim_start().into(), block)))
}

/// A seat's answer to the open round as the post Radio would keep, and the kinds of private detail that
/// keep it from the others. One with any must not be posted.
pub(crate) fn checked(
    answer: &str,
    held: &Held,
    seat: &str,
    filters: &[&Filters],
) -> (Option<(String, Block)>, Vec<&'static str>) {
    let state = &held.state;
    let known = state.drafts.keys().cloned().collect();
    let round = held.view.round + 1;
    let read = |text: &str| {
        radio_panels::parse_block(text, state.kind, state.n, round, seat, &state.crew, &known)
    };
    let fitted = fit(answer, read);
    let mut findings = post_findings_refs(answer, read(answer).as_ref(), filters);
    if let Some((body, block)) = &fitted {
        findings.extend(post_findings_refs(body, Some(block), filters));
        findings.sort_unstable();
        findings.dedup();
    }
    (fitted, findings)
}

// A value can still hide a character behind a JSON escape. Radio would read it as a space.
fn shows_everything(block: &Block) -> bool {
    block
        .items
        .iter()
        .chain(&block.draft)
        .chain([&block.objections])
        .all(|value| !value.chars().any(hidden))
}

fn shortened(prose: &str, max: usize) -> String {
    if prose.len() <= max {
        return prose.into();
    }
    let mut cut = max.saturating_sub('…'.len_utf8());
    while !prose.is_char_boundary(cut) {
        cut -= 1;
    }
    if cut == 0 {
        String::new()
    } else {
        format!("{}…", &prose[..cut])
    }
}

/// The byte range of the last complete `deliberation` fence, as `radio-panels` finds it.
fn last_block(text: &str) -> Option<(usize, usize)> {
    let mut open: Option<(usize, usize)> = None;
    let mut last = None;
    let mut offset = 0;
    for line in text.split('\n') {
        let ticks = line.bytes().take_while(|b| *b == b'`').count();
        let rest = line[ticks..].trim_end_matches(' ');
        match open {
            Some((start, length)) if ticks >= length && rest.is_empty() => {
                last = Some((start, offset + line.len()));
                open = None;
            }
            None if ticks >= 3 && rest == "deliberation" => open = Some((offset, ticks)),
            _ => {}
        }
        offset += line.len() + 1;
    }
    last
}
