//! What the person posts in a panel's room, for each seat's next brief.
use crate::{brief::Steer, guard, text};
use radio_client::Message;
use std::collections::BTreeSet;
use voice_ingest::filters::Filters;

/// The most bytes of the person's posts one brief holds. Radio takes 4096 in a post.
const SHOWN_MAX: usize = 8 * 1024;

/// Radio gives this kind to nobody but the person at this computer.
const PERSON_KIND: &str = "human";

/// Whether this is the person speaking, not a turn, another member or a status change.
pub(crate) fn is_one(message: &Message) -> bool {
    message.author.kind == PERSON_KIND && message.kind == "post"
}

/// The person's posts after message `seen`, in the room's order: the newest that fit, with a line
/// for those left out. One with a private detail is left out as an assistant's post is, but the
/// panel goes on: Radio keeps the post, so stopping here would stop the panel for good.
pub(crate) fn since(posts: &[Message], seen: u64, filters: &[&Filters]) -> Vec<Steer> {
    let mut found = BTreeSet::new();
    let mut private = 0;
    let mut clean = Vec::new();
    for post in posts.iter().filter(|post| post.seq > seen) {
        let said = text::interjection(&post.author.name, &post.author_host, &post.body);
        let findings = guard::post_findings_refs(&said, None, filters);
        if findings.is_empty() {
            clean.push(guard::forwarded(&said));
        } else {
            private += 1;
            found.extend(findings);
        }
    }
    let earlier = clean.len() - newest_that_fit(&clean);
    let mut steers = Vec::new();
    if private > 0 {
        let found: Vec<_> = found.into_iter().collect();
        steers.push(Steer::LeftOut(text::private_left_out(private, &found)));
    }
    if earlier > 0 {
        steers.push(Steer::LeftOut(text::earlier_left_out(earlier)));
    }
    steers.extend(clean.into_iter().skip(earlier).map(Steer::Interjected));
    steers
}

fn newest_that_fit(posts: &[String]) -> usize {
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
