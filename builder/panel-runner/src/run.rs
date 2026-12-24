//! Convene and carry on a panel. Radio holds its posts, rounds and result; Voice keeps what Radio
//! has no place for, beside the room's name.
use crate::{
    brief::{Steer, make_brief},
    interjections::Checked,
    notes::{Note, PostsLeftOut},
    post,
    room::Room,
    rooms::{Held, NewRoom, RoomError, Rooms},
    seats::Seat,
    turns::Turns,
};
use radio_panels::DeliberationState;
use serde::{Deserialize, Serialize};
use std::{
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};
use voice_core::member::Member;

/// How often a round is asked when nobody's post could be shared.
const ROUND_TRIES: u32 = 3;

/// The question and the assistants invited to discuss it.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Convene {
    pub question: String,
    pub background: String,
    pub kind: String,
    pub seats: Vec<String>,
    pub time_box: Option<String>,
}

/// A request to continue an existing panel.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Resume {
    pub id: String,
    pub steer: Option<String>,
    pub time_box: Option<String>,
}

/// A saved panel's question, and the Radio rooms it ran in.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Convened {
    #[serde(flatten)]
    pub input: Convene,
    pub created_at: String,
    /// The old result a reopened panel's briefs show. Read from Radio for each run; saved only by
    /// panels from before Radio.
    #[serde(rename = "where", default, skip_serializing_if = "Option::is_none")]
    pub where_left_off: Option<String>,
    /// Saved only by panels from before Radio.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub box_offset_s: f64,
    /// One deliberation each time the panel was opened, oldest first. A panel from before Radio has
    /// none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rooms: Vec<String>,
}
fn is_zero(seconds: &f64) -> bool {
    *seconds == 0.0
}

/// Progress before a run or after starting or finishing a round.
#[derive(Clone, Debug, PartialEq)]
pub enum Progress {
    SkillsNotRefreshed {
        round: u32,
        seat: String,
    },
    RoundStarted {
        round: u32,
    },
    /// Posts of the person that this round's briefs leave out, each told once in a panel's life.
    PostsLeftOut {
        round: u32,
        posts: PostsLeftOut,
    },
    RoundDone {
        round: u32,
        d: f64,
        withheld: Vec<String>,
        failed: Vec<String>,
    },
}

/// The outcome of a run.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ran {
    pub id: String,
    pub status: String,
    pub outcome: Option<String>,
}

/// The wall and elapsed clocks used by a panel.
pub trait Clock {
    /// UTC time for saved records.
    fn now_iso(&self) -> String;
    /// Monotonic elapsed seconds, for when to ask how long they may take.
    fn seconds(&self) -> f64;
}

/// The system clock for a real panel.
pub struct SystemClock(std::time::Instant);
impl Default for SystemClock {
    fn default() -> Self {
        Self::new()
    }
}
impl SystemClock {
    /// Start an elapsed clock.
    pub fn new() -> Self {
        Self(std::time::Instant::now())
    }
}
impl Clock for SystemClock {
    fn now_iso(&self) -> String {
        voice_agent::ledger::utc_stamp(std::time::SystemTime::now())
    }
    fn seconds(&self) -> f64 {
        self.0.elapsed().as_secs_f64()
    }
}

/// What a run needs from outside the panel.
pub struct Run<'a> {
    pub home: &'a Path,
    pub consented: &'a dyn Fn(&Path, &str) -> bool,
    pub refresh_mirror: &'a dyn Fn(&Member) -> bool,
    pub rooms: &'a dyn Rooms,
    pub turns: &'a dyn Turns,
    pub clock: &'a dyn Clock,
    pub stop: &'a AtomicBool,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Ask {
    asked_at: String,
    question: String,
    options: Vec<String>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Answer {
    time_box: String,
}

/// Where the run itself stands. The rounds and the outcome are Radio's.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Kept {
    pub status: String,
    pub updated_at: String,
}

/// Validate and start a panel with the supplied model, clock and Radio.
pub fn convene(
    run: &Run<'_>,
    request: &Convene,
    progress: &mut dyn FnMut(Progress),
) -> Result<Ran, String> {
    convene_named(run, &crate::room::new_id()?, request, progress)
}

/// Start a panel with a name reserved by the app's running registry.
pub fn convene_named(
    run: &Run<'_>,
    id: &str,
    request: &Convene,
    progress: &mut dyn FnMut(Progress),
) -> Result<Ran, String> {
    validate(request)?;
    let seats = crate::seats::load_for(run.home, &request.seats, run.consented, run.turns)?;
    let mut input = request.clone();
    input.question = radio_panels::clean(&crate::guard::scrub(&input.question), 200);
    input.background = crate::guard::scrub(&input.background);
    let state = new_state(&input)?;
    // With Radio down this stops here, before the panel has a folder.
    run.rooms.register()?;
    let room = Room::open(run.home, id, true)?;
    let _lock = room.lock()?;
    let time_box = input.time_box.clone();
    open_deliberation(run.rooms, id, &input, &state, time_box.as_deref())?;
    let metadata = Convened {
        input,
        created_at: run.clock.now_iso(),
        where_left_off: None,
        box_offset_s: 0.0,
        rooms: vec![id.into()],
    };
    room.write_json("convene.json", &metadata)?;
    let mut panel = Panel {
        run,
        room: &room,
        metadata,
        state,
        seats: &seats,
        notes: Vec::new(),
        earlier: 0,
    };
    panel.save_notes()?;
    panel.go(progress)
}

/// Check the question, answer format and time limit before starting model calls.
pub fn validate(request: &Convene) -> Result<(radio_panels::Kind, Option<i64>), String> {
    let kind = parse_kind(&request.kind)?;
    let question = radio_panels::clean(&request.question, usize::MAX);
    if question.is_empty() || question.chars().count() > 200 {
        return Err(crate::text::BAD_QUESTION.into());
    }
    if request.background.len() > 4096 {
        return Err(crate::text::BAD_BACKGROUND.into());
    }
    crate::guard::guard_input(&request.question)?;
    crate::guard::guard_input(&request.background)?;
    request.time_box.as_deref().map(check_time).transpose()?;
    Ok(kind)
}
fn parse_kind(word: &str) -> Result<(radio_panels::Kind, Option<i64>), String> {
    if word == "text" {
        return Ok((radio_panels::Kind::Text, None));
    }
    let n = word
        .strip_prefix("list:")
        .filter(|s| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit()))
        .and_then(|s| s.parse::<i64>().ok())
        .filter(|n| (1..=12).contains(n))
        .ok_or(crate::text::BAD_KIND)?;
    Ok((radio_panels::Kind::List, Some(n)))
}
fn check_time(word: &str) -> Result<(), String> {
    radio_panels::TimeBox::parse(word)
        .map(drop)
        .map_err(|_| crate::text::BAD_TIME.into())
}
pub(crate) fn new_state(input: &Convene) -> Result<DeliberationState, String> {
    let (kind, n) = parse_kind(&input.kind)?;
    DeliberationState::new(kind, n, input.seats.clone())
        .map_err(|_| crate::text::BAD_SEATS.to_owned())
}
fn open_deliberation(
    rooms: &dyn Rooms,
    id: &str,
    input: &Convene,
    state: &DeliberationState,
    time_box: Option<&str>,
) -> Result<(), RoomError> {
    rooms.convene(NewRoom {
        id,
        question: &input.question,
        kind: state.kind,
        n: state.n,
        seats: &input.seats,
        time_box,
    })
}
pub(crate) fn answer(room: &Room) -> Result<Option<String>, String> {
    if !room.exists("answer.json")? {
        return Ok(None);
    }
    let saved: Answer = room.read_json("answer.json")?;
    check_time(&saved.time_box)?;
    Ok(Some(saved.time_box))
}
pub(crate) fn asked(room: &Room) -> Result<bool, String> {
    if !room.exists("ask.json")? {
        return Ok(false);
    }
    let _: Ask = room.read_json("ask.json")?;
    Ok(true)
}

/// The assistants of a panel that can be carried on.
pub fn seats_to_resume(home: &Path, id: &str) -> Result<Vec<String>, String> {
    let room = Room::open(home, id, false)?;
    let metadata = room.metadata()?;
    if metadata.rooms.is_empty() {
        // A damaged panel says so first.
        crate::old::status(&room, &metadata)?;
        return Err(crate::text::OLD_PANEL.into());
    }
    Ok(metadata.input.seats)
}

/// Validate and continue a panel from where Radio has it.
pub fn resume(
    run: &Run<'_>,
    request: &Resume,
    progress: &mut dyn FnMut(Progress),
) -> Result<Ran, String> {
    seats_to_resume(run.home, &request.id)?;
    let room = Room::open(run.home, &request.id, false)?;
    let _lock = room.lock()?;
    let metadata = room.metadata()?;
    let saved: Kept = room.kept()?;
    let seats = crate::seats::load_for(run.home, &metadata.input.seats, run.consented, run.turns)?;
    if saved.status == "closed" && request.steer.is_none() {
        return Err(crate::text::NEED_STEER.into());
    }
    let steer = request
        .steer
        .as_deref()
        .map(|steer| {
            crate::guard::guard_input(steer)?;
            Ok::<_, String>(radio_panels::clean(&crate::guard::scrub(steer), 8000))
        })
        .transpose()?;
    if let Some(word) = &request.time_box {
        check_time(word)?;
    }
    run.rooms.register()?;
    let mut panel = Panel {
        run,
        room: &room,
        state: new_state(&metadata.input)?,
        notes: room.lines(crate::notes::FILE)?,
        metadata,
        seats: &seats,
        earlier: 0,
    };
    panel.earlier = panel.earlier_rounds()?;
    let held = panel.read()?;
    let ended = held.outcome().map(str::to_owned);
    let waiting = ended.is_none() && held.view.time_box.is_none() && asked(&room)?;
    match &request.time_box {
        Some(_) if !waiting => return Err(crate::text::NO_ASK.into()),
        None if waiting && saved.status == "paused" => {
            return Err(crate::text::ANSWER_FIRST.into());
        }
        _ => {}
    }
    match (&ended, steer.as_deref()) {
        // It ended while nothing was running here.
        (Some(outcome), None) => return panel.save("closed", Some(outcome.clone())),
        (Some(_), Some(steer)) => panel.reopen(&held, steer)?,
        (None, steer) => {
            if let Some(word) = &request.time_box {
                run.rooms
                    .time_box(panel.deliberation(), &panel.metadata.input.seats[0], word)?;
            }
            if let Some(steer) = steer {
                panel.save_steer(panel.part(), held.view.round.saturating_add(1), steer)?;
            }
        }
    }
    panel.go(progress)
}

/// One panel while its run holds the folder and the assistants.
struct Panel<'a> {
    run: &'a Run<'a>,
    room: &'a Room,
    metadata: Convened,
    /// The protocol's state before the first round.
    state: DeliberationState,
    seats: &'a [Seat],
    notes: Vec<Note>,
    /// Rounds the panel had before its newest deliberation.
    earlier: u32,
}

/// What came of one round's answers.
#[derive(Default)]
struct Shared {
    withheld: Vec<String>,
    failed: Vec<String>,
}

impl Panel<'_> {
    fn deliberation(&self) -> &str {
        self.metadata.rooms.last().map_or("", String::as_str)
    }

    fn part(&self) -> usize {
        self.metadata.rooms.len().saturating_sub(1)
    }

    fn read(&self) -> Result<Held, String> {
        let filters: Vec<_> = self.seats.iter().map(|seat| &seat.filters).collect();
        Held::read(self.run.rooms, self.deliberation(), &self.state, &filters)
    }

    fn earlier_rounds(&self) -> Result<u32, String> {
        let mut rounds: u32 = 0;
        for id in &self.metadata.rooms[..self.part()] {
            rounds = rounds.saturating_add(self.run.rooms.state(id)?.round);
        }
        Ok(rounds)
    }

    fn save(&self, status: &str, outcome: Option<String>) -> Result<Ran, String> {
        self.room.write_json(
            "status.json",
            &Kept {
                status: status.into(),
                updated_at: self.run.clock.now_iso(),
            },
        )?;
        Ok(Ran {
            id: self.room.id.clone(),
            status: status.into(),
            outcome,
        })
    }

    fn save_notes(&self) -> Result<(), String> {
        self.room.write_lines(crate::notes::FILE, &self.notes)
    }

    fn save_steer(&mut self, part: usize, round: u32, text: &str) -> Result<(), String> {
        self.notes.push(Note::Steer {
            part,
            round,
            text: text.into(),
            at: self.run.clock.now_iso(),
        });
        self.save_notes()
    }

    // Radio can't reopen a deliberation, so a closed panel goes on in a new one.
    fn reopen(&mut self, old: &Held, steer: &str) -> Result<(), String> {
        let id = crate::room::new_id()?;
        let time_box = old.view.time_box.as_deref();
        open_deliberation(
            self.run.rooms,
            &id,
            &self.metadata.input,
            &self.state,
            time_box,
        )?;
        // Should the run end here, the panel isn't left closed over an open deliberation, and carrying
        // on finds the direction. One saved by a reopening that got no further is replaced.
        let next = self.metadata.rooms.len();
        self.notes
            .retain(|note| !matches!(note, Note::Steer { part, .. } if *part == next));
        self.save_steer(next, 1, steer)?;
        self.save("stopped", None)?;
        self.earlier = self.earlier.saturating_add(old.view.round);
        self.metadata.rooms.push(id);
        self.room.write_json("convene.json", &self.metadata)?;
        self.room.delete("ask.json")
    }

    // The newest earlier result, checked as a post is: any program of the person's own can write one.
    fn where_left_off(&self) -> Result<Option<String>, String> {
        let filters: Vec<_> = self.seats.iter().map(|seat| &seat.filters).collect();
        for id in self.metadata.rooms[..self.part()].iter().rev() {
            if self.run.rooms.state(id)?.round == 0 {
                continue;
            }
            let markdown = self.run.rooms.result(id)?.1;
            if !crate::guard::post_findings_refs(&markdown, None, &filters).is_empty() {
                return Err(crate::text::PRIVATE_POST.into());
            }
            return Ok(Some(markdown));
        }
        Ok(None)
    }

    fn go(&mut self, progress: &mut dyn FnMut(Progress)) -> Result<Ran, String> {
        self.save("running", None)?;
        let ran = self.rounds(progress);
        if ran.is_err() {
            self.save("failed", None)?;
        }
        ran
    }

    fn rounds(&mut self, progress: &mut dyn FnMut(Progress)) -> Result<Ran, String> {
        let mut held = self.read()?;
        self.refresh_mirrors(self.earlier + held.view.round + 1, progress);
        let mut brief = self.metadata.clone();
        brief.where_left_off = self.where_left_off()?;
        let before = crate::notes::elapsed(&self.notes, self.part());
        let start = self.run.clock.seconds() - before;
        let mut tries = 0;
        loop {
            if let Some(outcome) = held.outcome() {
                return self.save("closed", Some(outcome.into()));
            }
            if self.stopped() {
                return self.save("stopped", None);
            }
            let round = held.view.round + 1;
            progress(Progress::RoundStarted {
                round: self.earlier + round,
            });
            let asked: Vec<_> = self
                .seats
                .iter()
                .filter(|seat| !held.posted(&seat.member.slug))
                .collect();
            let (posts, seen_before) = self.persons_posts(&held)?;
            if let Some(posts) = self.newly_left_out(&asked, &posts)? {
                let round = self.earlier + round;
                progress(Progress::PostsLeftOut { round, posts });
            }
            let briefs = self.briefs(&asked, &held, &brief, &posts)?;
            let turn_start = self.run.clock.seconds();
            let answers = parallel_turns(&asked, &briefs, self.run.turns);
            let duration_s = self.run.clock.seconds() - turn_start;
            if self.stopped() {
                return self.save("stopped", None);
            }
            let shared = self.share(&held, &seen_before, &asked, answers, round)?;
            if shared.failed.len() == self.seats.len() {
                return self.save("failed", None);
            }
            held = self.end_round(round)?;
            if held.view.round < round {
                if held.outcome().is_none() {
                    tries += 1;
                    if tries == ROUND_TRIES {
                        return self.save("failed", None);
                    }
                }
                continue;
            }
            tries = 0;
            let elapsed_s = self.run.clock.seconds() - start;
            self.notes.push(Note::Round {
                part: self.part(),
                round,
                duration_s,
                elapsed_s,
            });
            self.save_notes()?;
            progress(Progress::RoundDone {
                round: self.earlier + round,
                d: held.reports.last().map_or(0.0, |report| report.d),
                withheld: shared.withheld,
                failed: shared.failed,
            });
            if held.outcome().is_none() && self.must_wait(&held, elapsed_s)? {
                return self.save("paused", None);
            }
        }
    }

    fn stopped(&self) -> bool {
        self.run.stop.load(Ordering::SeqCst)
    }

    fn refresh_mirrors(&self, round: u32, progress: &mut dyn FnMut(Progress)) {
        // ClaudeTurns' sessions or Seat::_session already hold every seat's state lock.
        for seat in self.seats {
            if voice_ingest::skills::mirror_in_use(self.run.home, &seat.member.slug)
                && !(self.run.refresh_mirror)(&seat.member)
            {
                progress(Progress::SkillsNotRefreshed {
                    round,
                    seat: seat.member.name.clone(),
                });
            }
        }
    }

    /// What the person posted in the panel's rooms, checked and in the order it was sent, and the newest
    /// number in each room before this one. They may still post in a room the panel has left.
    fn persons_posts(&self, held: &Held) -> Result<(Vec<Checked>, Vec<u64>), String> {
        let mut posts = Vec::new();
        let mut newest = Vec::new();
        for (part, id) in self.metadata.rooms[..self.part()].iter().enumerate() {
            let mut messages = self.run.rooms.messages(id)?;
            newest.push(messages.last().map_or(0, |message| message.seq));
            messages.retain(crate::interjections::is_one);
            posts.extend(messages.into_iter().map(|message| (part, message)));
        }
        let here = held.interjections.iter().cloned();
        posts.extend(here.map(|message| (self.part(), message)));
        posts.sort_by(|(_, a), (_, b)| a.sent_at.total_cmp(&b.sent_at));
        let filters: Vec<_> = self.seats.iter().map(|seat| &seat.filters).collect();
        Ok((crate::interjections::check(&posts, &filters), newest))
    }

    /// The newest message this seat's turns could take in, for each of the panel's rooms.
    fn seen(&self, seat: &Seat) -> Vec<u64> {
        crate::notes::seen(&self.notes, &seat.member.slug, self.metadata.rooms.len())
    }

    /// Notes the posts these briefs leave out that the person hasn't been told of, and returns them.
    fn newly_left_out(
        &mut self,
        asked: &[&Seat],
        posts: &[Checked],
    ) -> Result<Option<PostsLeftOut>, String> {
        let told = self.notes.len();
        for seat in asked {
            let seen = self.seen(seat);
            for ((part, seq), kinds) in crate::interjections::since(posts, &seen).left_out() {
                if !crate::notes::is_told(&self.notes, (part, seq)) {
                    self.notes.push(Note::LeftOut {
                        part,
                        seq,
                        kinds: kinds.iter().map(|kind| (*kind).to_owned()).collect(),
                        at: self.run.clock.now_iso(),
                    });
                }
            }
        }
        let new = crate::notes::left_out(&self.notes[told..]);
        if new.is_some() {
            self.save_notes()?;
        }
        Ok(new)
    }

    fn briefs(
        &self,
        asked: &[&Seat],
        held: &Held,
        brief: &Convened,
        posts: &[Checked],
    ) -> Result<Vec<(String, String)>, String> {
        let told = crate::notes::told(&self.notes, self.part(), held.view.round);
        // Radio keeps no post without a block it can read, so Voice kept its text.
        // Checked again, as Radio's posts are: a filter may have been added since.
        let filters: Vec<_> = self.seats.iter().map(|seat| &seat.filters).collect();
        if told
            .unread
            .values()
            .any(|text| !crate::guard::post_findings_refs(text, None, &filters).is_empty())
        {
            return Err(crate::text::PRIVATE_POST.into());
        }
        let mut previous = told.unread;
        previous.extend(held.posts.clone());
        Ok(asked
            .iter()
            .map(|seat| {
                let seen = self.seen(seat);
                let mut steers: Vec<_> =
                    told.steers.iter().cloned().map(Steer::Direction).collect();
                steers.extend(crate::interjections::since(posts, &seen).steers());
                make_brief(
                    &seat.member.slug,
                    &seat.member,
                    &seat.decisions,
                    &held.state,
                    brief,
                    &previous,
                    &steers,
                    &held.reports,
                    &told.withheld,
                )
            })
            .collect())
    }

    // Checks each answer and posts what may be shared. Only a checked post leaves for Radio.
    fn share(
        &mut self,
        held: &Held,
        seen_before: &[u64],
        asked: &[&Seat],
        answers: Vec<crate::Turn>,
        round: u32,
    ) -> Result<Shared, String> {
        let filters: Vec<_> = self.seats.iter().map(|seat| &seat.filters).collect();
        let known = held.state.drafts.keys().cloned().collect();
        let mut shared = Shared::default();
        let mut notes = Vec::new();
        let mut posting = Ok(());
        for (seat, turn) in asked.iter().zip(answers) {
            let name = &seat.member.slug;
            let answer = turn.post.unwrap_or_default();
            let read = |text: &str| {
                let state = &held.state;
                radio_panels::parse_block(
                    text,
                    state.kind,
                    state.n,
                    round,
                    name,
                    &state.crew,
                    &known,
                )
            };
            let fitted = post::fit(&answer, read);
            let mut findings =
                crate::guard::post_findings_refs(&answer, read(&answer).as_ref(), &filters);
            if let Some((body, block)) = &fitted {
                findings.extend(crate::guard::post_findings_refs(
                    body,
                    Some(block),
                    &filters,
                ));
                findings.sort_unstable();
                findings.dedup();
            }
            if turn.error.is_some() {
                shared.failed.push(name.clone());
            }
            let mut unread = None;
            let mut seen = None;
            if !findings.is_empty() {
                shared.withheld.push(name.clone());
                self.room.write_json(
                    &format!("withheld/p{}-r{round}-{name}.json", self.part() + 1),
                    &serde_json::json!({"round":round,"seat":name,"text":answer}),
                )?;
            } else if posting.is_ok() {
                match self.post(name, fitted) {
                    Ok(()) => seen = Some(held.seen),
                    // It ended first, so this wasn't a turn.
                    Err(RoomError::Closed) => {}
                    Err(RoomError::NoBlock) if answer.is_empty() => {}
                    Err(RoomError::NoBlock) => unread = Some(answer),
                    Err(error) => posting = Err(error.sentence()),
                }
            }
            notes.push(Note::Post {
                part: self.part(),
                round,
                seat: name.clone(),
                withheld: findings.into_iter().map(str::to_owned).collect(),
                unread,
                error: turn.error,
                seen,
                seen_before: seen_before.to_vec(),
                usage: turn.usage,
                at: self.run.clock.now_iso(),
            });
        }
        // Kept even when Radio went away: they hold what each answer cost, and why one was withheld.
        self.notes.extend(notes);
        self.save_notes()?;
        posting.map(|()| shared)
    }

    /// Posts a checked answer; one without a readable block is refused as Radio would.
    fn post(
        &self,
        seat: &str,
        fitted: Option<(String, radio_panels::Block)>,
    ) -> Result<(), RoomError> {
        let (body, _) = fitted.ok_or(RoomError::NoBlock)?;
        self.run.rooms.turn(self.deliberation(), seat, &body)
    }

    // The last seat's turn ends a round in Radio. With a seat missing, Voice ends it.
    fn end_round(&self, round: u32) -> Result<Held, String> {
        let held = self.read()?;
        if held.view.round >= round || held.outcome().is_some() || held.view.posted.is_empty() {
            return Ok(held);
        }
        let seat = &self.metadata.input.seats[0];
        match self.run.rooms.step(self.deliberation(), seat) {
            Ok(()) | Err(RoomError::Closed) => self.read(),
            Err(error) => Err(error.sentence()),
        }
    }

    /// Asks how long they may take when it's time to; whether the run must wait for the answer.
    fn must_wait(&self, held: &Held, elapsed_s: f64) -> Result<bool, String> {
        if held.view.time_box.is_some() {
            return Ok(false);
        }
        let decision = radio_panels::timebox_decision(
            elapsed_s,
            &crate::notes::durations(&self.notes, self.part()),
            &held.state.d_history,
            None,
            asked(self.room)?,
            false,
        );
        if decision.ask {
            self.room.write_json(
                "ask.json",
                &Ask {
                    asked_at: self.run.clock.now_iso(),
                    question: crate::text::TIME_QUESTION.into(),
                    options: vec!["15m".into(), "1h".into(), "deadlock".into()],
                },
            )?;
        }
        Ok(decision.pause)
    }
}

fn parallel_turns(
    seats: &[&Seat],
    briefs: &[(String, String)],
    turns: &dyn Turns,
) -> Vec<crate::Turn> {
    let mut posts = Vec::new();
    for (group, prompts) in seats.chunks(6).zip(briefs.chunks(6)) {
        let batch = std::thread::scope(|scope| {
            let handles: Vec<_> = group
                .iter()
                .zip(prompts)
                .map(|(seat, (system, prompt))| {
                    let slug = &seat.member.slug;
                    scope.spawn(move || turns.turn(slug, system, prompt))
                })
                .collect();
            handles
                .into_iter()
                .map(|h| {
                    h.join().unwrap_or_else(|_| crate::Turn {
                        error: Some(crate::text::FAILED.into()),
                        ..crate::Turn::default()
                    })
                })
                .collect::<Vec<_>>()
        });
        posts.extend(batch);
    }
    posts
}
