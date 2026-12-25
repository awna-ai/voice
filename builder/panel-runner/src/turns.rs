//! Panel model calls through each seat's chosen provider.
use serde::{Deserialize, Serialize};

pub const PANEL_STEP: &str = "panel-turn";
pub const GUEST_STEP: &str = "guest-panel-turn";
use std::{collections::BTreeMap, time::Duration};
use std::{
    ffi::OsStr,
    path::{Path, PathBuf},
    sync::{Arc, atomic::AtomicBool},
};
#[cfg(test)]
use voice_agent::provider::Provider;
use voice_agent::{
    chosen::{self, Chosen, Problem},
    claude::{self, Claude},
    guard::Guard,
    ledger::{Cap, Session},
    provider::Brief,
};
use voice_core::{
    assistants::assistant_dir,
    ceilings::{Ceilings, Source},
    error::Error,
    member::read_member,
};

/// Reported usage for one assistant's turn.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TurnUsage {
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cache_creation_input_tokens: u64,
    pub cache_read_input_tokens: u64,
    pub cost_usd: f64,
}
/// One assistant's answer or a plain failure sentence.
#[derive(Clone, Debug, Default)]
pub struct Turn {
    pub post: Option<String>,
    pub error: Option<String>,
    pub usage: Option<TurnUsage>,
}
/// Calls may run concurrently, with at most six assistants at once.
pub trait Turns: Sync {
    /// Ask one assistant to answer the supplied instructions and fenced prompt.
    fn turn(&self, seat: &str, system: &str, prompt: &str) -> Turn;
    /// Whether this caller already holds the assistant’s spending session.
    fn holds_session(&self, _seat: &str) -> bool {
        false
    }
}
/// Each seat's chosen provider and session, and the whole panel's ceilings.
pub struct ClaudeTurns {
    sessions: BTreeMap<String, Session>,
    chosen: BTreeMap<String, Chosen>,
    ceilings: Ceilings,
    step: &'static str,
}
impl ClaudeTurns {
    pub fn for_another_app(mut self) -> Self {
        self.step = GUEST_STEP;
        self
    }

    /// Find each seat's chosen provider and lock each assistant's spending session.
    pub fn new(
        home: &Path,
        path: Option<&OsStr>,
        fallbacks: &[PathBuf],
        seats: &[String],
    ) -> Result<Self, String> {
        let mut subscription = None;
        let mut claude: Option<Result<Claude, Error>> = None;
        let mut sessions = BTreeMap::new();
        let mut ceilings = Vec::new();
        let mut chosen = BTreeMap::new();
        for seat in seats {
            let settings = || {
                let folder = assistant_dir(home, seat)?;
                let member = read_member(&folder.join("member.json"))?;
                let ceilings = Ceilings::for_member(&member)?;
                Ok::<_, Error>((member, ceilings))
            };
            let (member, seat_ceilings) = settings()
                .map_err(|_| crate::text::assistant_problem(seat, crate::text::BAD_SETTINGS))?;
            if member.slug != *seat {
                return Err(crate::text::assistant_problem(
                    seat,
                    crate::text::BAD_SETTINGS,
                ));
            }
            ceilings.push(seat_ceilings);
            let problem = |problem| match problem {
                Problem::Settings(_) => {
                    crate::text::assistant_problem(seat, settings_problem(&member))
                }
                Problem::NoServer => {
                    crate::text::assistant_problem(seat, voice_agent::text::CHOSEN_NO_SERVER)
                }
                Problem::NoCommand => {
                    crate::text::assistant_problem(seat, voice_agent::text::CHOSEN_NO_COMMAND)
                }
                Problem::Claude(error) => message(error),
            };
            let found = chosen::choose_with(home, &member, &mut || match claude
                .get_or_insert_with(|| claude::find_in(home, path, fallbacks))
            {
                Ok(claude) => Ok(claude.clone()),
                Err(Error::Invalid(message)) => Err(Error::Invalid(message.clone())),
                Err(_) => Err(Error::Invalid(voice_agent::text::FAILED.into())),
            })
            .map_err(problem)?;
            let seat_subscription = if found.uses_claude() {
                match subscription {
                    Some(flag) => flag,
                    None => {
                        let flag = found.check(home).map_err(problem)?;
                        subscription = Some(flag);
                        flag
                    }
                }
            } else {
                false
            };
            chosen.insert(seat.clone(), found.with_timeout(Duration::from_secs(600)));
            let cap = Cap::load(home, seat)
                .map_err(|_| crate::text::assistant_problem(seat, crate::text::BAD_LIMIT))?
                .for_sign_in(seat_subscription);
            let session = Session::open_existing(home, seat, cap).map_err(|error| {
                let reason = if matches!(&error, Error::Invalid(value) if value == voice_ingest::private::BUSY) {
                    crate::text::ASSISTANT_BUSY
                } else { crate::text::NO_ASSISTANT };
                crate::text::assistant_problem(seat, reason)
            })?;
            sessions.insert(seat.clone(), session);
        }
        Ok(Self {
            sessions,
            chosen,
            ceilings: panel_ceilings(&ceilings),
            step: PANEL_STEP,
        })
    }
    /// Attach the app's stop flag to model calls.
    pub fn with_stop(mut self, stop: Arc<AtomicBool>) -> Self {
        self.chosen = self
            .chosen
            .into_iter()
            .map(|(seat, found)| (seat, found.with_stop(Arc::clone(&stop))))
            .collect();
        self
    }
}
fn panel_ceilings(ceilings: &[Ceilings]) -> Ceilings {
    ceilings
        .iter()
        .cloned()
        .reduce(|all, seat| all.narrowest(&seat))
        .unwrap_or_else(Ceilings::defaults)
}
/// Which saved settings a damaged-settings problem is about: the chosen command's, else the server's.
fn settings_problem(member: &voice_core::member::Member) -> &'static str {
    if voice_core::member::provider_choice(member)
        == Some(voice_core::member::ProviderChoice::Command)
    {
        crate::text::BAD_COMMAND
    } else {
        crate::text::BAD_SERVER
    }
}
fn message(error: Error) -> String {
    match error {
        Error::Invalid(message) => message,
        _ => voice_agent::text::FAILED.into(),
    }
}
/// `routed` is the id of the provider the turn went to ("" when none was routed).
fn turn_error(error: Error, routed: &str) -> String {
    use voice_agent::text as agent_text;
    match error {
        Error::Invalid(value)
            if [
                agent_text::PLAN_STOPPED,
                agent_text::SIGNED_OUT,
                agent_text::KEY_INVALID,
                agent_text::FAILED,
                agent_text::SERVER_TURN_FAILED,
                agent_text::STOPPED,
                agent_text::DOES_NOT_RUN,
            ]
            .contains(&value.as_str())
                || agent_text::SERVER_MESSAGES.contains(&value.as_str())
                || agent_text::COMMAND_MESSAGES.contains(&value.as_str())
                || value.starts_with(agent_text::SERVER_CUT_OFF_START)
                || value.starts_with("Nothing was sent.")
                || value.starts_with("Today's spending limit for this assistant is reached:")
                || value.starts_with("Claude Code was still working on this step after ") =>
        {
            value
        }
        _ if routed == claude::AGENT_ID => agent_text::FAILED.into(),
        _ if routed == voice_agent::command::AGENT_ID => agent_text::COMMAND_FAILED.into(),
        _ => agent_text::SERVER_TURN_FAILED.into(),
    }
}
impl Turns for ClaudeTurns {
    fn holds_session(&self, seat: &str) -> bool {
        self.sessions.contains_key(seat)
    }
    fn turn(&self, seat: &str, system: &str, prompt: &str) -> Turn {
        let Some(session) = self.sessions.get(seat) else {
            return Turn {
                error: Some(crate::text::NO_ASSISTANT.into()),
                ..Turn::default()
            };
        };
        let guard = Guard::new(self.chosen[seat].providers(), self.ceilings.clone());
        ask(
            &guard,
            session,
            system,
            prompt,
            self.chosen[seat].default_model(),
            self.step,
        )
    }
}

pub const SOURCES: &[Source] = &[Source::CrewFolder, Source::Typed];

fn ask(
    guard: &Guard,
    session: &Session,
    system: &str,
    prompt: &str,
    model: &str,
    step: &str,
) -> Turn {
    let schema = serde_json::json!({"type":"object","properties":{"post":{"type":"string","minLength":1,"maxLength":12000}},"required":["post"],"additionalProperties":false});
    match guard.call(
        session,
        &Brief {
            sources: SOURCES,
            step,
            system,
            prompt,
            model,
            schema: &schema,
        },
    ) {
        Ok(reply) => {
            let usage = Some(TurnUsage {
                input_tokens: reply.usage.input_tokens,
                output_tokens: reply.usage.output_tokens,
                cache_creation_input_tokens: reply.usage.cache_creation_input_tokens,
                cache_read_input_tokens: reply.usage.cache_read_input_tokens,
                cost_usd: reply.cost_usd,
            });
            match reply.output.get("post").and_then(serde_json::Value::as_str) {
                Some(post) if post.chars().count() <= 12000 => Turn {
                    post: Some(post.into()),
                    error: None,
                    usage,
                },
                _ => Turn {
                    error: Some(crate::text::UNREADABLE.into()),
                    usage,
                    ..Turn::default()
                },
            }
        }
        Err(error) => Turn {
            error: Some(turn_error(
                error,
                guard.route(SOURCES).map_or("", |provider| provider.id()),
            )),
            ..Turn::default()
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
    };
    use voice_agent::{
        guard::{Guard, Sealed},
        provider::{Reach, Reply, Usage},
    };
    use voice_core::ceilings::{Ceilings, Source};

    #[test]
    fn panel_ceiling_fold_keeps_every_seats_narrowest_and_explicit_settings() {
        use voice_core::ceilings::Ceiling;
        let seat = |settings| {
            let mut member: voice_core::member::Member =
                serde_json::from_str(include_str!("../../../crew/_template/member.json")).unwrap();
            member.extra.insert("ceilings".into(), settings);
            Ceilings::for_member(&member).unwrap()
        };
        let first = seat(serde_json::json!({"mail":"anthropic", "crew-folder":"local-only"}));
        let second = seat(serde_json::json!({"mail":"anthropic", "typed":"local-only"}));
        let third = seat(serde_json::json!({"mail":"anthropic", "calendar":"local-only"}));
        let all = panel_ceilings(&[first.clone(), second.clone(), third.clone()]);
        assert_eq!(all.get(Source::Typed), Ceiling::LocalOnly);
        assert_eq!(all.get(Source::CrewFolder), Ceiling::LocalOnly);
        assert_eq!(all.get(Source::Mail), Ceiling::Anthropic);
        assert!(all.is_set(Source::Calendar));
        assert_eq!(panel_ceilings(&[third, second, first]), all);
    }

    #[test]
    fn sign_in_guidance_is_shown_verbatim() {
        use voice_agent::text;
        for message in [text::KEY_INVALID, text::SIGNED_OUT] {
            assert_eq!(
                turn_error(Error::Invalid(message.into()), claude::AGENT_ID),
                message
            );
        }
    }

    #[test]
    fn server_turn_errors_are_shown_verbatim() {
        use voice_agent::text;
        for message in [text::SERVER_FAILED.to_owned(), text::server_cut_off(3)] {
            assert_eq!(
                turn_error(Error::Invalid(message.clone()), claude::AGENT_ID),
                message
            );
        }
    }

    #[test]
    fn generic_server_failure_is_passed_through_for_either_seat_choice() {
        for routed in ["self-hosted", claude::AGENT_ID] {
            assert_eq!(
                turn_error(
                    Error::Invalid(voice_agent::text::SERVER_TURN_FAILED.into()),
                    routed
                ),
                voice_agent::text::SERVER_TURN_FAILED
            );
        }
    }

    #[test]
    fn command_turn_errors_pass_through_and_unknown_ones_name_the_command() {
        use voice_agent::{command, text};
        for message in text::COMMAND_MESSAGES {
            for routed in [command::AGENT_ID, claude::AGENT_ID, "self-hosted"] {
                assert_eq!(turn_error(Error::Invalid(message.into()), routed), message);
            }
        }
        let unknown = || Error::Invalid("private unexpected detail".into());
        assert_eq!(
            turn_error(unknown(), command::AGENT_ID),
            text::COMMAND_FAILED
        );
        assert_eq!(turn_error(unknown(), claude::AGENT_ID), text::FAILED);
        assert_eq!(
            turn_error(unknown(), "self-hosted"),
            text::SERVER_TURN_FAILED
        );
    }

    #[test]
    fn damaged_settings_name_the_command_when_it_is_chosen() {
        let mut member: voice_core::member::Member =
            serde_json::from_str(include_str!("../../../crew/_template/member.json")).unwrap();
        assert_eq!(settings_problem(&member), crate::text::BAD_SERVER);
        member.extra.insert("provider".into(), "self-hosted".into());
        assert_eq!(settings_problem(&member), crate::text::BAD_SERVER);
        member.extra.insert("provider".into(), "command".into());
        assert_eq!(settings_problem(&member), crate::text::BAD_COMMAND);
    }

    struct FailingServer(bool);
    impl Provider for FailingServer {
        fn id(&self) -> &'static str {
            if self.0 {
                claude::AGENT_ID
            } else {
                "self-hosted"
            }
        }
        fn name(&self) -> &'static str {
            "your model server"
        }
        fn short_name(&self) -> &'static str {
            "your model server"
        }
        fn default_model(&self) -> &str {
            "test-model"
        }
        fn reach(&self) -> Reach {
            if self.0 {
                Reach::Anthropic
            } else {
                Reach::OwnMachines
            }
        }
        fn call(&self, _session: &Session, sealed: &Sealed) -> voice_core::error::Result<Reply> {
            sealed.check(self.id(), self.reach(), self.consented())?;
            Err(Error::Invalid("private unexpected server detail".into()))
        }
    }

    #[test]
    fn server_only_seat_hides_unrecognised_errors_and_names_the_server() {
        let home = Scratch(std::env::temp_dir().join(format!(
            "panel-server-failure-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        )));
        std::fs::create_dir(&home.0).unwrap();
        let member: voice_core::member::Member =
            serde_json::from_str(include_str!("../../../crew/_template/member.json")).unwrap();
        voice_agent::self_hosted::Server::new("http://127.0.0.1:1", "test-model", false)
            .unwrap()
            .save(&home.0, &member.slug)
            .unwrap();
        let chosen = chosen::choose_with(&home.0, &member, &mut || {
            Err(Error::Invalid(voice_agent::text::NOT_INSTALLED.into()))
        })
        .unwrap();
        assert!(!chosen.uses_claude());
        let session = Session::open(&home.0, &member.slug, Cap::default()).unwrap();
        let server = FailingServer(false);
        let guard = Guard::new(vec![&server], Ceilings::defaults());
        let turn = ask(
            &guard,
            &session,
            "Answer briefly.",
            "Choose a step.",
            chosen.default_model(),
            PANEL_STEP,
        );
        assert_eq!(
            turn.error.as_deref(),
            Some(
                "Your model server couldn't finish this step. Check it's running and answers, then try again."
            )
        );
        assert!(turn.post.is_none());
        assert!(turn.usage.is_none());
    }

    #[test]
    fn mixed_seat_unknown_errors_name_the_routed_provider() {
        let home = Scratch(std::env::temp_dir().join(format!(
            "panel-mixed-failure-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        )));
        std::fs::create_dir(&home.0).unwrap();
        let session = Session::open(&home.0, "pebble", Cap::default()).unwrap();
        let claude = FailingServer(true);
        let server = FailingServer(false);
        for local in [false, true] {
            let mut member: voice_core::member::Member =
                serde_json::from_str(include_str!("../../../crew/_template/member.json")).unwrap();
            if local {
                member.extra.insert(
                    "ceilings".into(),
                    serde_json::json!({"crew-folder":"local-only"}),
                );
            }
            let ceilings = Ceilings::for_member(&member).unwrap();
            let guard = Guard::new(vec![&claude, &server], ceilings);
            let turn = ask(
                &guard,
                &session,
                "Answer briefly.",
                "Choose a step.",
                "sonnet",
                PANEL_STEP,
            );
            assert_eq!(
                turn.error.as_deref(),
                Some(if local {
                    voice_agent::text::SERVER_TURN_FAILED
                } else {
                    voice_agent::text::FAILED
                })
            );
        }
    }

    struct Fake(Mutex<Vec<Vec<Source>>>, String);
    impl Provider for Fake {
        fn id(&self) -> &'static str {
            "fake"
        }
        fn name(&self) -> &'static str {
            "Fake"
        }
        fn short_name(&self) -> &'static str {
            "the test model"
        }
        fn default_model(&self) -> &str {
            "sonnet"
        }
        fn reach(&self) -> Reach {
            Reach::OwnMachines
        }
        fn call(&self, _session: &Session, sealed: &Sealed) -> voice_core::error::Result<Reply> {
            sealed.check(self.id(), self.reach(), self.consented())?;
            self.0.lock().unwrap().push(sealed.brief().sources.to_vec());
            Ok(Reply {
                output: serde_json::json!({"post": self.1}),
                usage: Usage {
                    input_tokens: 7,
                    output_tokens: 11,
                    cache_creation_input_tokens: 2,
                    cache_read_input_tokens: 3,
                },
                cost_usd: 0.25,
            })
        }
    }
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    struct Scratch(PathBuf);
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    #[test]
    fn panel_turn_briefs_name_crew_folder_and_typed() {
        let home = Scratch(std::env::temp_dir().join(format!(
            "panel-sources-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        )));
        std::fs::create_dir(&home.0).unwrap();
        let session = Session::open(&home.0, "pebble", Cap::default()).unwrap();
        let fake = Fake(Mutex::new(Vec::new()), "Try a small step.".into());
        let guard = Guard::new(vec![&fake], Ceilings::defaults());
        let turn = ask(
            &guard,
            &session,
            "Answer as Pebble.",
            "Choose a small step.",
            "sonnet",
            PANEL_STEP,
        );
        assert_eq!(turn.error, None);
        assert_eq!(turn.post.as_deref(), Some("Try a small step."));
        assert_eq!(
            *fake.0.lock().unwrap(),
            vec![vec![Source::CrewFolder, Source::Typed]]
        );
    }
    #[test]
    fn panel_post_length_is_enforced_in_characters_and_keeps_usage() {
        let home = Scratch(std::env::temp_dir().join(format!(
            "panel-post-length-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        )));
        std::fs::create_dir(&home.0).unwrap();
        let session = Session::open(&home.0, "pebble", Cap::default()).unwrap();
        for length in [12001, 12000] {
            let post = "界".repeat(length);
            let fake = Fake(Mutex::new(Vec::new()), post.clone());
            let guard = Guard::new(vec![&fake], Ceilings::defaults());
            let turn = ask(
                &guard,
                &session,
                "Answer as Pebble.",
                "Choose a small step.",
                "sonnet",
                PANEL_STEP,
            );
            if length > 12000 {
                assert!(turn.post.is_none(), "accepted a 12,001-character post");
                assert_eq!(turn.error.as_deref(), Some(crate::text::UNREADABLE));
            } else {
                assert_eq!(turn.error, None);
                assert_eq!(turn.post.as_deref(), Some(post.as_str()));
            }
            assert_eq!(
                turn.usage,
                Some(TurnUsage {
                    input_tokens: 7,
                    output_tokens: 11,
                    cache_creation_input_tokens: 2,
                    cache_read_input_tokens: 3,
                    cost_usd: 0.25,
                })
            );
        }
    }
}
