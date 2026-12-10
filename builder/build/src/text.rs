//! Every sentence the build shows a person, in plain words.

pub const ALREADY_DRAFTED: &str = "Your interview questions are already drafted and waiting for your answers. Answer them, or add --replace to draft new ones.";
pub const NO_ANSWERS: &str =
    "None of the interview questions has an answer yet, so nothing was saved.";
pub const ALREADY_ANSWERED: &str =
    "Your interview answers are already kept. Add --replace to keep these answers in their place.";
pub const ALL_LEFT_OUT: &str =
    "Every answer looked personal or secret, so none was kept and nothing was saved.";
pub const NOTHING_TO_ASK: &str = "Your assistant's settings name no kinds of decision to ask about (codebook.categories holds only other).";
pub const TOO_MANY_PRACTICE_KINDS: &str = "Name at most 5 kinds of decision.";

pub fn invalid_practice_kind(kind: &str) -> String {
    format!(
        "{kind:?} isn't one of the kinds of decision in your assistant's settings (other doesn't count)."
    )
}

pub fn repeated_practice_kind(kind: &str) -> String {
    format!("{kind:?} is named twice.")
}

fn kinds_list(kinds: &[(String, Option<usize>)]) -> String {
    kinds
        .iter()
        .map(|(kind, _)| kind.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}

pub fn drafted_practice(count: usize, kinds: &[(String, Option<usize>)]) -> String {
    let kinds = kinds_list(kinds);
    format!("Drafted {count} practice questions on: {kinds}.")
}

pub fn practice_next(folder: &str) -> String {
    format!(
        "Keep each answer as a test for your assistant: voice keep {folder} --signal <a file in its private folder>"
    )
}

pub fn enough(answered: usize) -> String {
    format!(
        "Your history already holds {answered} answered questions, enough to build from, and no kind of decision is thin."
    )
}

pub fn draft_failed(who: &str, problem: &str) -> String {
    let fix = match who {
        voice_agent::claude::SHORT_NAME => {
            "Try again; if it keeps happening, try another model with --model."
        }
        voice_agent::self_hosted::SHORT_NAME => {
            "Try again; if it keeps happening, set your model server up with another model (voice self-hosted set)."
        }
        _ => "Try again.",
    };
    let who = voice_agent::text::sentence_start(who);
    format!(
        "{who} drafted interview questions that didn't fit the form twice, so nothing was saved (the last problem: {problem}). {fix}"
    )
}

pub fn drafted(count: usize, weighted: bool) -> String {
    if weighted {
        format!(
            "Drafted {count} interview questions from your areas of work, more of them on the kinds of decision your history holds least of."
        )
    } else {
        format!(
            "Drafted {count} interview questions from your areas of work, at least one on each kind of decision."
        )
    }
}

pub fn swap(folder: &str) -> String {
    format!(
        "Swap any question that doesn't fit your work, then answer them. Save your answers in the same private folder, then: voice interview answer {folder} --answers <the answers file's name>"
    )
}

pub fn merge_next(folder: &str) -> String {
    format!("Next, add them to your history: voice merge {folder}")
}

pub const NOTHING_TO_BUILD: &str = "There's no history to build from yet. Read your history in first (voice mine, then voice merge), then try again.";
pub const NO_CODEBOOK: &str = "Your assistant's folder has no briefs/codebook.md, which says what each kind of decision means. Put it back from crew/_template/briefs/codebook.md, then try again.";
pub const CHECKING: &str = "Checking the draft for anything private before it's saved.";

pub fn reading(answered: usize, held: usize) -> String {
    format!(
        "Reading your history: {answered} answered questions, {held} of them kept back to test your assistant."
    )
}

const LABELLING: &str = "Sorting your decisions by kind, part ";
const DISTILLING: &str = "Learning how you decide, group ";
const TESTING: &str = "Testing your assistant on ";

pub fn labelling(at: usize, of: usize) -> String {
    format!("{LABELLING}{at} of {of}")
}

pub fn distilling(at: usize, of: usize) -> String {
    format!("{DISTILLING}{at} of {of}")
}

pub fn testing(at: usize, of: usize, held: usize) -> String {
    format!("{TESTING}{held} questions it hasn't seen, batch {at} of {of}")
}

pub fn step_line(what: &str, reused: bool) -> String {
    if reused {
        format!("{what}: already done.")
    } else {
        format!("{what}: done.")
    }
}

pub fn too_few(held: usize) -> String {
    format!(
        "Only {held} questions were kept back to test your assistant, fewer than 30, so there's too little to measure yet. Your assistant decides nothing on its own until it can be tested."
    )
}

const MISFIT_PROBLEM: &str = "'s answer didn't fit twice, so the build stopped (the last problem: ";
const MISFIT_END: &str = "). What it already finished is kept: run the build again to carry on.";

const MISFIT_AGAIN: &str = "). This part has now stopped the build ";

fn misfit_again_end(who: &str) -> String {
    format!(
        " times, so running the build again is unlikely to help. What it already finished is kept, and {who}'s answers that didn't fit are saved privately on this computer."
    )
}

pub fn misfit(who: &str, what: &str, problem: &str, times: usize) -> String {
    if times <= 1 {
        format!("{what}: {who}{MISFIT_PROBLEM}{problem}{MISFIT_END}")
    } else {
        let end = misfit_again_end(who);
        format!("{what}: {who}{MISFIT_PROBLEM}{problem}{MISFIT_AGAIN}{times}{end}")
    }
}

/// Only the build's fixed failure sentences, safe to show at the app boundary.
pub fn is_misfit(message: &str) -> bool {
    !message.chars().any(char::is_control)
        && [
            voice_agent::claude::SHORT_NAME,
            voice_agent::self_hosted::SHORT_NAME,
        ]
        .iter()
        .any(|who| {
            (message.ends_with(MISFIT_END)
                || message
                    .strip_suffix(&misfit_again_end(who))
                    .and_then(|rest| rest.rsplit_once(MISFIT_AGAIN))
                    .is_some_and(|(_, times)| {
                        !times.is_empty() && times.bytes().all(|b| b.is_ascii_digit())
                    }))
                && message
                    .split_once(&format!(": {who}{MISFIT_PROBLEM}"))
                    .is_some_and(|(what, _)| {
                        [LABELLING, DISTILLING, TESTING]
                            .iter()
                            .any(|opening| what.starts_with(opening))
                    })
        })
}

pub fn private_hits(places: &[String]) -> String {
    format!(
        "The draft has something that looks personal or secret ({}), so nothing was saved. Run the build again; if it keeps happening, check your filters.",
        places.join(", ")
    )
}

pub fn thin_history(answered: usize) -> String {
    format!(
        "Your history holds {answered} answered questions. Fewer than 150 is thin: voice interview draft adds twenty questions to fill it out."
    )
}

pub fn written(folder: &str) -> String {
    format!(
        "Saved how you decide in {folder}/decisions.md, and the test's result in {folder}/measurements.md."
    )
}

pub fn no_group(category: &str) -> String {
    format!(
        "Your assistant's settings put the kind of decision {category} in no group (codebook.groups), so the build couldn't write about it. Add it to a group, then try again."
    )
}

pub fn too_big(what: &str, rows: usize) -> String {
    format!(
        "{what}: its {rows} records are more than one step can read at once, so the build stopped before spending on it. Splitting a large group is not built yet."
    )
}

pub const REPORT_BAD_NAME: &str = "A kind of decision in your assistant's settings (codebook.categories) has a name that is empty, longer than 100 characters, or holds a character that can't be shown, so nothing was saved. Rename it, then try again.";

pub const REPORT_UNREADABLE: &str = "Your last report couldn't be read, so it isn't shown. Build your assistant again to make a new one.";

pub fn no_report(folder: &str) -> String {
    format!("There's no report yet. Build your assistant first: voice build {folder}")
}
pub fn report_from(day: &str) -> String {
    format!("From the build on {day}:")
}

pub const REPORT_ENOUGH_HISTORY: &str =
    "There's enough history to learn from, but too little to test yet.";
pub const REPORT_INTERVIEW: &str = "The interview fills out a thin history: voice interview draft";
pub const REPORT_AREAS: &str = "By kind of decision:";
pub const REPORT_NO_AREAS: &str = "By kind of decision: none yet.";
pub const REPORT_STRENGTHEN_INTERVIEW: &str = "answer the interview (voice interview draft)";
pub const REPORT_STRENGTHEN_CLAUDEAI: &str = "add your claude.ai chats (voice claudeai)";
pub const REPORT_STRENGTHEN_TIME: &str = "keep using Claude, since it learns from every answer";

pub fn report_level(level: crate::report::Level) -> &'static str {
    match level {
        crate::report::Level::Strong => "Strong",
        crate::report::Level::GettingThere => "Getting there",
        crate::report::Level::Thin => "Thin",
    }
}

pub fn report_heading(level: &str) -> String {
    format!("How well your assistant knows you: {level}.")
}

pub fn report_thin_history(answered: usize) -> String {
    format!(
        "Your history holds {answered} answered questions. It takes about 150 to know you well."
    )
}

pub fn report_tested(strong: usize, areas: usize, right: usize, of: usize) -> String {
    format!(
        "It passed the test on {strong} of {areas} kinds of decision, and got {right} of {of} test questions right."
    )
}

pub fn report_untested(held: usize) -> String {
    format!(
        "Only {held} questions were kept back to test your assistant, fewer than 30, so there's too little to measure yet. Until it can be tested, it decides nothing on its own."
    )
}

pub fn report_area(area: &str, level: &str) -> String {
    format!("- {area}: {level}")
}

pub fn report_examples(examples: usize) -> String {
    let noun = if examples == 1 { "example" } else { "examples" };
    format!(", {examples} {noun} so far")
}

pub fn report_strengthen(ways: &[&str]) -> String {
    format!(" To strengthen it: {}.", ways.join("; "))
}

/// A short interview focuses on the kinds with few examples.
pub fn drafted_short(count: usize, kinds: &[(String, Option<usize>)]) -> String {
    let kinds = kinds_list(kinds);
    format!(
        "Drafted {count} questions on the kinds of decision your history holds the fewest examples of: {kinds}."
    )
}
pub const REPORT_STRENGTHEN_SHORT: &str = "answer a few questions about it (voice interview draft)";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_misfit_accepts_only_safe_build_messages() {
        for what in [labelling(1, 2), distilling(1, 2), testing(1, 2, 32)] {
            for times in [1, 2, 12] {
                assert!(
                    is_misfit(&misfit(
                        "Claude",
                        &what,
                        "1 label didn't fit the codebook",
                        times
                    )),
                    "{what}: {times}"
                );
            }
        }
        let again = misfit(
            "Claude",
            &labelling(1, 2),
            "1 label didn't fit the codebook",
            2,
        );
        for message in [
            again.replace("build 2 times", "build two times"),
            again.replace("build 2 times", "build  times"),
            misfit("Claude", &labelling(1, 2), "bad\nproblem", 2),
        ] {
            assert!(!is_misfit(&message), "{message}");
        }
        for message in [
            draft_failed("Claude", "a question didn't fit"),
            "The build stopped before it finished, so your assistant is as it was. What it already finished is kept: run the build again to carry on.".into(),
            misfit("Claude", &labelling(1, 2), "bad\nproblem", 1),
            misfit("Claude", "anything else", "bad", 1),
            "Refreshing your assistant: Claude's draft didn't fit twice, so nothing was saved (bad). Run `voice refresh propose` again.".into(),
            "Testing your assistant: Claude's answers didn't fit twice, so nothing was saved (bad). Run `voice refresh apply` again.".into(),
        ] {
            assert!(!is_misfit(&message), "{message}");
        }
    }
    #[test]
    fn model_server_misfit_names_the_provider() {
        let message = misfit(
            voice_agent::self_hosted::SHORT_NAME,
            &labelling(1, 2),
            "bad form",
            1,
        );
        assert!(
            message.contains("your model server's answer didn't fit twice"),
            "{message}"
        );
        assert!(!message.contains("Claude"));
    }

    #[test]
    fn model_server_misfit_allowlist_is_fixed() {
        for who in ["Claude", "your model server"] {
            for times in [1, 2, 12] {
                let message = misfit(who, &labelling(1, 2), "bad form", times);
                assert!(is_misfit(&message), "{message}");
            }
        }
        assert!(!is_misfit(&misfit(
            "someone else",
            &labelling(1, 2),
            "bad form",
            2
        )));
    }

    #[test]
    fn model_server_interview_failure_names_a_working_fix() {
        let message = draft_failed(voice_agent::self_hosted::SHORT_NAME, "bad form");
        assert!(
            message.starts_with("Your model server drafted"),
            "{message}"
        );
        assert!(message.contains("voice self-hosted set"), "{message}");
        assert!(!message.contains("--model"));
        assert_eq!(
            draft_failed("another provider", "bad form")
                .split(". ")
                .last(),
            Some("Try again.")
        );
    }
}
