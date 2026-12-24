//! Fence every untrusted part of an assistant's turn as data.
use crate::{
    guard::{forwarded, scrub},
    notes::Withheld,
    run::Convened,
    text,
};
use radio_panels::{DeliberationState, RoundReport, clean, fence};
use std::collections::BTreeMap;
use voice_core::member::Member;

fn section(parts: &mut Vec<String>, label: &str, value: &str) {
    let fenced = fence(label, value).or_else(|_| fence(text::POST, &format!("{label}\n{value}")));
    if let Ok(fenced) = fenced {
        parts.push(fenced);
    }
}

/// What a brief says beside the question and the posts, and whose words it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Steer {
    /// The convener's new direction.
    Direction(String),
    /// A post of the person in the room.
    Interjected(String),
    /// Voice's own line about posts it left out.
    LeftOut(String),
}

/// Whose panel a brief is for. Another app chose its seats' names, so there they are data too.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Whose {
    Voices,
    AnotherApps,
}

/// The system instructions and prompt for one turn in a panel of Voice's own.
#[allow(clippy::too_many_arguments)]
pub fn make_brief(
    seat: &str,
    member: &Member,
    decisions: &str,
    state: &DeliberationState,
    convene: &Convened,
    previous: &BTreeMap<String, String>,
    steers: &[Steer],
    reports: &[RoundReport],
    withheld: &Withheld,
) -> (String, String) {
    brief_in(
        Whose::Voices,
        seat,
        member,
        decisions,
        state,
        convene,
        previous,
        steers,
        reports,
        withheld,
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn brief_in(
    whose: Whose,
    seat: &str,
    member: &Member,
    decisions: &str,
    state: &DeliberationState,
    convene: &Convened,
    previous: &BTreeMap<String, String>,
    steers: &[Steer],
    reports: &[RoundReport],
    withheld: &Withheld,
) -> (String, String) {
    let system = text::brief_system(
        &clean(&member.name, 64),
        &clean(&member.principal, 64),
        state,
        whose,
    );
    let mut parts = vec![text::round_started(state.round_no.saturating_add(1))];
    section(&mut parts, text::QUESTION, &convene.input.question);
    if !convene.input.background.is_empty() {
        section(&mut parts, text::BACKGROUND, &convene.input.background);
    }
    section(&mut parts, text::DECISIONS, decisions);
    if let Some(previous) = &convene.where_left_off {
        section(&mut parts, text::WHERE_LEFT_OFF, &scrub(previous));
    }
    if let Some((round, categories)) = withheld.get(seat) {
        parts.push(text::withheld(*round, categories));
    }
    if state.round_no > 0 {
        for name in &state.crew {
            let post = previous
                .get(name)
                .filter(|post| !post.is_empty())
                .map_or(text::NO_POST, String::as_str);
            match whose {
                Whose::Voices => section(
                    &mut parts,
                    &text::post_label(state.round_no, name),
                    &forwarded(post),
                ),
                Whose::AnotherApps => section(
                    &mut parts,
                    &text::guest_post_label(state.round_no),
                    &forwarded(&format!("{name}:\n{post}")),
                ),
            }
        }
        if whose == Whose::AnotherApps && state.kind == radio_panels::Kind::Text {
            section(&mut parts, text::DRAFT_IDS, &text::draft_ids(state));
        }
    }
    for steer in steers {
        match steer {
            Steer::Direction(said) => section(&mut parts, text::STEER, said),
            Steer::Interjected(said) => section(&mut parts, text::PERSON, said),
            Steer::LeftOut(line) => parts.push(line.clone()),
        }
    }
    for report in reports.iter().skip(reports.len().saturating_sub(2)) {
        parts.push(text::distances(
            report.round,
            report.d,
            report.own.get(seat).copied().unwrap_or_default(),
        ));
    }
    if state.holdout.get(seat).copied().unwrap_or_default() {
        parts.push(text::holdout(
            state.weight.get(seat).copied().unwrap_or_default(),
        ));
    }
    if let Some(Some(block)) = state.last_block.get(seat)
        && let Ok(block) = serde_json::to_string(block)
    {
        section(&mut parts, text::LAST_BLOCK, &scrub(&block));
    }
    (system, parts.join("\n\n") + "\n")
}
