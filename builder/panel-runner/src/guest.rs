//! One assistant's turn in a deliberation another app convened. The panel is that app's: Voice keeps no
//! folder for it and never steps a round, so a turn that fails is left to the convener's step.
use crate::{
    brief::{Steer, Whose, brief_in},
    guard::post_findings_refs,
    interjections, post,
    rooms::{Held, RoomError, Rooms},
    run::{Convene, Convened},
    seats::Seat,
    text,
    turns::Turns,
};
use radio_panels::Kind;
use std::{collections::BTreeMap, path::Path};

/// What one seat's turns leave for its next. Lost when Voice quits, and then the next brief shows all of
/// the person's posts again.
#[derive(Clone, Debug, Default)]
pub struct Memory {
    tried: u32,
    /// The round whose posts couldn't be read, and how often.
    unread: (u32, u8),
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
    /// Counts a round that couldn't be read. That cost nothing, so it is asked again, but not for ever.
    pub fn count_unread(&mut self, round: u32) {
        let (before, times) = self.unread;
        self.unread = (round, if before == round { times + 1 } else { 1 });
        if self.unread.1 >= READS_A_ROUND {
            self.try_round(round);
        }
    }
}

const READS_A_ROUND: u8 = 3;

/// Why an assistant didn't take its turn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Missed {
    /// The panel couldn't be read, so nobody was asked.
    Unread(String),
    Turn(String),
}
impl From<String> for Missed {
    fn from(reason: String) -> Self {
        Self::Turn(reason)
    }
}

/// Asks the assistant for its turn in the open round, checks it and posts it, if there is still one to take.
#[expect(
    clippy::too_many_arguments,
    reason = "The guest turn keeps the caller's final permission check beside its room and memory."
)]
pub fn take_turn(
    home: &Path,
    rooms: &dyn Rooms,
    turns: &dyn Turns,
    seat: &Seat,
    room: &str,
    title: &str,
    memory: &mut Memory,
    wanted: &dyn Fn() -> bool,
) -> Result<(), Missed> {
    let slug = &seat.member.slug;
    let filters = [&seat.filters];
    let held = Held::read_unchecked(rooms, room).map_err(Missed::Unread)?;
    if held.outcome().is_some() || held.posted(slug) {
        return Ok(());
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
        return Err(line.into());
    }
    if let Some(error) = turn.error {
        return Err(error.into());
    }
    let (body, _) = fitted.ok_or_else(|| text::UNREADABLE.to_owned())?;
    // The convener may have stepped meanwhile, and Radio would count this in a round it wasn't written for.
    if rooms.state(room).map_err(RoomError::sentence)?.round != held.view.round {
        return Ok(());
    }
    if !wanted() {
        return Ok(());
    }
    // Before the post, which can't be taken back.
    crate::room::remember_sat(home, slug)?;
    match rooms.turn(room, slug, &body) {
        Ok(()) => memory.seen = held.seen,
        Err(RoomError::Closed) => {}
        Err(error) => return Err(error.sentence().into()),
    }
    Ok(())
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
    // A person can hold a seat in another app's panel, and then their turns are no interjections.
    let turns: Vec<_> = held
        .view
        .turns
        .iter()
        .flat_map(|turns| &turns.seqs)
        .collect();
    let posts: Vec<_> = held
        .interjections
        .iter()
        .filter(|post| !turns.contains(&&post.seq))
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
    Ok(brief_in(
        Whose::AnotherApps,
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
