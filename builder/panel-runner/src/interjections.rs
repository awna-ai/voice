//! What the person posts in a panel's room, for each seat's next brief.
use crate::{brief::Steer, guard, text};
use radio_client::Message;
use std::collections::BTreeSet;
use voice_ingest::filters::Filters;

/// The most bytes of the person's posts one brief holds, their fences not counted. Radio takes 4096
/// in a post.
const SHOWN_MAX: usize = 8 * 1024;

/// Radio gives this kind to nobody but the person at this computer.
const PERSON_KIND: &str = "human";

/// Whether this is the person speaking, not a turn, another member or a status change.
pub(crate) fn is_one(message: &Message) -> bool {
    message.author.kind == PERSON_KIND && message.kind == "post"
}

/// A post as a brief may show it, or the kinds of private detail in it.
pub(crate) struct Checked {
    seq: u64,
    shown: Result<String, Vec<&'static str>>,
}

/// Runs the guard on each post, once for every seat's brief. A rule may look at how a text starts, so
/// the name, the computer and the body are checked alone as well as together.
pub(crate) fn check(posts: &[Message], filters: &[&Filters]) -> Vec<Checked> {
    posts
        .iter()
        .map(|post| {
            let (name, computer) = (&post.author.name, &post.author_host);
            let said = text::interjection(name, computer, &post.body);
            let found: BTreeSet<_> = [name, computer, &post.body, &said]
                .into_iter()
                .flat_map(|part| guard::post_findings_refs(part, None, filters))
                .collect();
            Checked {
                seq: post.seq,
                shown: if found.is_empty() {
                    Ok(guard::forwarded(&said))
                } else {
                    Err(found.into_iter().collect())
                },
            }
        })
        .collect()
}

/// The person's posts after message `seen`, in the room's order: the newest that fit, with a line
/// for those left out. One with a private detail is left out as an assistant's post is, but the
/// panel goes on: Radio keeps the post, so stopping here would stop the panel for good.
pub(crate) fn since(posts: &[Checked], seen: u64) -> Vec<Steer> {
    let mut clean = Vec::new();
    let mut private = Vec::new();
    for post in posts.iter().filter(|post| post.seq > seen) {
        match &post.shown {
            Ok(said) => clean.push(said),
            Err(found) => private.push(found),
        }
    }
    let earlier = clean.len() - newest_that_fit(&clean);
    let mut steers = Vec::new();
    if !private.is_empty() {
        let found: BTreeSet<_> = private.iter().copied().flatten().copied().collect();
        let found: Vec<_> = found.into_iter().collect();
        steers.push(Steer::LeftOut(text::private_left_out(
            private.len(),
            &found,
        )));
    }
    if earlier > 0 {
        steers.push(Steer::LeftOut(text::earlier_left_out(earlier)));
    }
    let kept = clean.into_iter().skip(earlier).cloned();
    steers.extend(kept.map(Steer::Interjected));
    steers
}

fn newest_that_fit(posts: &[&String]) -> usize {
    let mut room = SHOWN_MAX;
    posts
        .iter()
        .rev()
        .take_while(|post| {
            let left = room.checked_sub(post.len());
            room = left.unwrap_or_default();
            left.is_some()
        })
        .count()
}
