//! A model's answer becomes the exact body Radio keeps, and the block Voice reads there is the one
//! Radio counts.
use radio_panels::{Block, Kind, parse_block};
use voice_panel_runner::post::{POST_MAX, fit, invisible, plain};

fn read(text: &str) -> Option<Block> {
    let crew = ["pebble".to_owned(), "quill".to_owned()];
    parse_block(
        text,
        Kind::Text,
        None,
        1,
        "pebble",
        &crew,
        &Default::default(),
    )
}
fn block(draft: &str) -> String {
    let draft = serde_json::to_string(draft).unwrap();
    format!("```deliberation\nposition: propose\ndraft: {draft}\nobjections: \"\"\n```")
}
fn fitted(answer: &str) -> String {
    let (body, counted) = fit(answer, read).expect("a post Radio takes");
    assert_eq!(read(&body), Some(counted));
    assert!(body.len() <= POST_MAX, "{}", body.len());
    body
}

#[test]
fn a_short_answer_is_posted_whole() {
    let answer = format!("Go small.\n{}\nThat is all.", block("Try it"));
    assert_eq!(fitted(&answer), answer);
}

#[test]
fn a_body_at_the_limit_is_whole_and_one_byte_more_is_cut() {
    let end = format!("\n\n{}", block("Try it"));
    let whole = format!("{}{end}", "a".repeat(POST_MAX - end.len()));
    assert_eq!(fitted(&whole), whole);
    let over = format!("a{whole}");
    let cut = fitted(&over);
    assert!(cut.ends_with(&end) && cut.contains("a…\n\n"), "{cut}");
    assert!(cut.len() > POST_MAX - 4);
}

#[test]
fn prose_is_cut_between_characters() {
    for pad in 0..4 {
        let answer = format!(
            "{}{}\n{}",
            "a".repeat(pad),
            "漢".repeat(2000),
            block("Try it")
        );
        assert!(fitted(&answer).contains("漢…"));
    }
}

#[test]
fn an_unfinished_fence_in_cut_prose_never_swallows_the_block() {
    let earlier = format!(
        "{}\n{}",
        "```deliberation",
        "position: propose\n".repeat(400)
    );
    let answer = format!("{earlier}```\n{}", block("Try it"));
    assert_eq!(fitted(&answer), block("Try it"));
}

#[test]
fn the_last_block_is_the_one_kept() {
    let answer = format!("{}\n{}\n{}", block("Old"), "a".repeat(5000), block("New"));
    let body = fitted(&answer);
    assert_eq!(read(&body).unwrap().draft.as_deref(), Some("New"));
}

#[test]
fn a_block_longer_than_a_turn_is_no_post() {
    assert!(fit(&block(&"漢".repeat(1400)), read).is_none());
}

#[test]
fn an_answer_with_no_block_is_no_post() {
    assert!(fit("Only words.", read).is_none());
    assert!(fit(&"Only words. ".repeat(600), read).is_none());
    assert!(fit("", read).is_none());
}

#[test]
fn nothing_radio_would_change_is_left_in_a_body() {
    let answer = format!(
        "Ti\u{200b}ny\u{7} st\u{e0041}ep\u{fff9}s\n{}",
        block("Try it")
    );
    assert_eq!(fitted(&answer).lines().next().unwrap(), "Tiny  step s");
    assert_eq!(plain("a\u{fff9}b\r\n"), "a b");
}

#[test]
fn a_character_hidden_behind_an_escape_makes_the_block_no_post() {
    // Radio would count these words with a space in them, so Voice's copy would differ.
    for escape in ["\\u00ad", "\\u034f", "\\ufe0f"] {
        let answer = block("Try it").replace("Try it", &format!("Try{escape} it"));
        assert!(read(&answer).is_some(), "{escape}");
        assert!(fit(&answer, read).is_none(), "{escape}");
        let answer = block("Try it").replace(
            "objections: \"\"",
            &format!("objections: \"Too{escape} slow\""),
        );
        assert!(read(&answer).is_some(), "{escape}");
        assert!(fit(&answer, read).is_none(), "{escape}");
    }
}

#[test]
fn ordinary_letters_marks_and_emoji_are_not_hidden() {
    assert!(!"é漢ع 🙂 – “x”".chars().any(invisible));
}

#[test]
fn spaces_after_the_closing_fence_are_not_posted() {
    let answer = format!("{}\n{}  \nBye.", "a".repeat(5000), block("Try it"));
    assert!(fitted(&answer).ends_with("\n```"));
}
