//! One assistant's turn in a deliberation another app convened. The panel is that app's: Voice keeps no
//! folder for it and never steps a round, so a turn that fails is left to the convener's step.
use crate::{
    brief::{Steer, make_brief},
    guard::post_findings_refs,
    interjections, post,
    rooms::{Held, RoomError, Rooms},
    run::{Convene, Convened},
    seats::Seat,
    text,
    turns::Turns,
};
use radio_panels::Kind;
use std::collections::BTreeMap;

/// What one seat's turns leave for its next. Lost when Voice quits, and then the next brief shows all of
/// the person's posts again.
#[derive(Clone, Debug, Default)]
pub struct Memory {
    tried: u32,
    /// The newest message its last turn could take in.
    seen: u64,
    /// Why its last answer was withheld, and in which round.
    withheld: Option<(u32, Vec<String>)>,
}

impl Memory {
    /// Whether this round was asked already. A turn costs money, so each round is asked once.
    pub fn has_tried(&self, round: u32) -> bool {
        self.tried >= round
    }
    pub fn try_round(&mut self, round: u32) {
        self.tried = self.tried.max(round);
    }
}

/// Asks the assistant for its turn in the open round, checks it and posts it. False when Radio had no
/// turn left for it to take.
pub fn take_turn(
    rooms: &dyn Rooms,
    turns: &dyn Turns,
    seat: &Seat,
    room: &str,
    title: &str,
    memory: &mut Memory,
) -> Result<bool, String> {
    let slug = &seat.member.slug;
    let filters = [&seat.filters];
    let held = Held::read_unchecked(rooms, room)?;
    if held.outcome().is_some() || held.posted(slug) {
        return Ok(false);
    }
    let round = held.view.round + 1;
    memory.try_round(round);
    let (system, prompt) = brief(&held, seat, title, memory)?;
    let turn = turns.turn(slug, &system, &prompt);
    let answer = turn.post.unwrap_or_default();
    let (fitted, findings) = post::checked(&answer, &held, slug, &filters);
    memory.withheld = None;
    if !findings.is_empty() {
        let line = text::guest_withheld(&findings);
        let kinds = findings.into_iter().map(str::to_owned).collect();
        memory.withheld = Some((round, kinds));
        return Err(line);
    }
    if let Some(error) = turn.error {
        return Err(error);
    }
    let (body, _) = fitted.ok_or(text::UNREADABLE)?;
    match rooms.turn(room, slug, &body) {
        Ok(()) => {
            memory.seen = held.seen;
            Ok(true)
        }
        Err(RoomError::Closed) => Ok(false),
        Err(error) => Err(error.sentence()),
    }
}

// Another app wrote the question, the names and the other seats' posts, so each is checked here. A post
// with a private detail is left out, and the assistant answers the rest.
fn brief(
    held: &Held,
    seat: &Seat,
    title: &str,
    memory: &Memory,
) -> Result<(String, String), String> {
    let slug = &seat.member.slug;
    let filters = [&seat.filters];
    let names: Vec<_> = held
        .view
        .seats
        .iter()
        .map(|seat| seat.name.clone())
        .collect();
    if names
        .iter()
        .map(String::as_str)
        .chain([title])
        .any(|text| !post_findings_refs(text, None, &filters).is_empty())
    {
        return Err(text::GUEST_QUESTION.into());
    }
    let mut previous = held.posts.clone();
    for (name, (body, block)) in &held.newest {
        if post_findings_refs(body, Some(block), &filters).is_empty() {
            continue;
        }
        if name == slug {
            // Its last block is in its brief too.
            return Err(text::PRIVATE_POST.into());
        }
        if let Some(post) = previous.get_mut(name) {
            *post = text::POST_LEFT_OUT.into();
        }
    }
    let convened = Convened {
        input: Convene {
            // Radio keeps 120 characters of a title, so this shortens nothing.
            question: radio_panels::clean(&crate::guard::scrub(title), 200),
            background: String::new(),
            kind: match held.state.kind {
                Kind::List => format!("list:{}", held.state.n.unwrap_or(1)),
                Kind::Text => "text".into(),
            },
            seats: names,
            time_box: held.view.time_box.clone(),
        },
        created_at: String::new(),
        where_left_off: None,
        box_offset_s: 0.0,
        rooms: Vec::new(),
    };
    let posts: Vec<_> = held
        .interjections
        .iter()
        .cloned()
        .map(|post| (0, post))
        .collect();
    let checked = interjections::check(&posts, &filters);
    let steers: Vec<Steer> = interjections::since(&checked, &[memory.seen]).steers();
    let withheld: BTreeMap<_, _> = memory
        .withheld
        .iter()
        .map(|why| (slug.clone(), why.clone()))
        .collect();
    Ok(make_brief(
        slug,
        &seat.member,
        &seat.decisions,
        &held.state,
        &convened,
        &previous,
        &steers,
        &held.reports,
        &withheld,
    ))
}
