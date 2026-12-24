//! What the person posts in a panel's rooms, for each seat's next brief.
use crate::{brief::Steer, guard, text};
use radio_client::Message;
use std::collections::BTreeSet;
use voice_ingest::filters::Filters;

/// The most bytes of the person's posts one brief holds, their fences not counted. Radio takes 4096
/// in a post.
const SHOWN_MAX: usize = 8 * 1024;

/// Radio gives this kind to nobody but the person at this computer.
const PERSON_KIND: &str = "human";

/// A message's place in the panel: its room, counted from 0, then its number there.
pub(crate) type Place = (usize, u64);

/// Whether this is the person speaking, not a turn, another member or a status change.
pub(crate) fn is_one(message: &Message) -> bool {
    message.author.kind == PERSON_KIND && message.kind == "post"
}

/// A post as a brief may show it, or the kinds of private detail in it.
pub(crate) struct Checked {
    place: Place,
    shown: Result<String, Vec<&'static str>>,
}

/// Runs the guard on each post, with the room it is in, once for every seat's brief. A rule may look at
/// how a text starts, so the name, the computer and the body are checked alone as well as together.
pub(crate) fn check(posts: &[(usize, Message)], filters: &[&Filters]) -> Vec<Checked> {
    posts
        .iter()
        .map(|(part, post)| {
            let (name, computer) = (&post.author.name, &post.author_host);
            let said = text::interjection(name, computer, &post.body);
            let found: BTreeSet<_> = [name, computer, &post.body, &said]
                .into_iter()
                .flat_map(|text| guard::post_findings_refs(text, None, filters))
                .collect();
            Checked {
                place: (*part, post.seq),
                shown: if found.is_empty() {
                    Ok(guard::forwarded(&said))
                } else {
                    Err(found.into_iter().collect())
                },
            }
        })
        .collect()
}

/// One seat's share of the person's posts, oldest first.
pub(crate) struct Fresh<'a> {
    shown: Vec<&'a str>,
    /// Kept out by the guard, with what each one had.
    private: Vec<(Place, &'a [&'static str])>,
    /// Older clean posts the brief has no space for.
    earlier: Vec<Place>,
}

/// The person's posts after the message `seen` names for their room: the newest that fit, and those
/// left out. One with a private detail is left out as an assistant's post is, but the panel goes on:
/// Radio keeps the post, so stopping here would stop the panel for good.
pub(crate) fn since<'a>(posts: &'a [Checked], seen: &[u64]) -> Fresh<'a> {
    let mut clean = Vec::new();
    let mut private = Vec::new();
    for post in posts {
        let (part, seq) = post.place;
        if seen.get(part).is_some_and(|seen| seq <= *seen) {
            continue;
        }
        match &post.shown {
            Ok(said) => clean.push((post.place, said.as_str())),
            Err(found) => private.push((post.place, found.as_slice())),
        }
    }
    let kept = clean.split_off(clean.len() - newest_that_fit(&clean));
    Fresh {
        shown: kept.into_iter().map(|(_, said)| said).collect(),
        private,
        earlier: clean.into_iter().map(|(place, _)| place).collect(),
    }
}

impl Fresh<'_> {
    /// The lines of the seat's brief: how many were left out and why, then the posts.
    pub(crate) fn steers(&self) -> Vec<Steer> {
        let mut steers = Vec::new();
        if !self.private.is_empty() {
            let found: BTreeSet<_> = self.private.iter().flat_map(|(_, found)| *found).collect();
            let found: Vec<_> = found.into_iter().copied().collect();
            steers.push(Steer::LeftOut(text::private_left_out(
                self.private.len(),
                &found,
            )));
        }
        if !self.earlier.is_empty() {
            steers.push(Steer::LeftOut(text::earlier_left_out(self.earlier.len())));
        }
        let shown = self.shown.iter().map(|said| (*said).to_owned());
        steers.extend(shown.map(Steer::Interjected));
        steers
    }

    /// Each post left out, with the kinds of private detail in it; none for one that didn't fit.
    pub(crate) fn left_out(&self) -> impl Iterator<Item = (Place, &[&'static str])> {
        let earlier = self.earlier.iter().map(|place| (*place, [].as_slice()));
        self.private.iter().copied().chain(earlier)
    }
}

fn newest_that_fit(posts: &[(Place, &str)]) -> usize {
    let mut room = SHOWN_MAX;
    posts
        .iter()
        .rev()
        .take_while(|(_, post)| {
            let left = room.checked_sub(post.len());
            room = left.unwrap_or_default();
            left.is_some()
        })
        .count()
}
