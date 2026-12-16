//! Privacy routing and provider-bound briefs.
use crate::{
    claude::Claude,
    ledger::Session,
    provider::{Brief, Provider, Reach, Reply},
    self_hosted::SelfHosted,
    text,
};
use voice_core::{
    ceilings::{Ceiling, Ceilings, Source},
    error::{Error, Result},
};

/// One assistant's providers, in the guard's order: Claude Code, then the person's model server
/// when one is set up. A step goes to the first one its data may reach.
pub fn providers<'a>(claude: &'a Claude, server: Option<&'a SelfHosted>) -> Vec<&'a dyn Provider> {
    let mut providers: Vec<&dyn Provider> = vec![claude];
    if let Some(server) = server {
        providers.push(server);
    }
    providers
}

/// Whether data under this ceiling may go where a provider of this reach sends it.
/// Third parties need the person's dated consent and an `any-consented` source.
pub fn allows(ceiling: Ceiling, reach: Reach, consented: bool) -> bool {
    match reach {
        Reach::OwnMachines => true,
        Reach::Anthropic => ceiling >= Ceiling::Anthropic,
        Reach::ThirdParty => consented && ceiling >= Ceiling::AnyConsented,
    }
}
/// The ceiling needed for a reach, subject to the person's per-provider consent.
pub fn needed(reach: Reach) -> Ceiling {
    match reach {
        Reach::OwnMachines => Ceiling::LocalOnly,
        Reach::Anthropic => Ceiling::Anthropic,
        Reach::ThirdParty => Ceiling::AnyConsented,
    }
}

/// A brief the guard checked for one provider. Only this module makes one.
pub struct Sealed<'a> {
    brief: &'a Brief<'a>,
    provider: &'static str,
    provider_name: &'static str,
    ceilings: Vec<(Source, Ceiling)>,
}
impl<'a> Sealed<'a> {
    #[cfg(test)]
    pub(crate) fn for_test(
        brief: &'a Brief<'a>,
        provider: &'static str,
        provider_name: &'static str,
        ceilings: Vec<(Source, Ceiling)>,
    ) -> Self {
        Self {
            brief,
            provider,
            provider_name,
            ceilings,
        }
    }

    pub fn brief(&self) -> &Brief<'a> {
        self.brief
    }
    /// The provider's own re-check before it sends anything: the seal must be for this provider
    /// and every ceiling in it must allow this reach.
    pub fn check(&self, provider: &str, reach: Reach, consented: bool) -> Result<()> {
        if provider != self.provider {
            return Err(Error::Invalid(
                "this brief wasn't sealed for this provider, so nothing was sent".into(),
            ));
        }
        if let Some(&(source, ceiling)) = self
            .ceilings
            .iter()
            .find(|(_, ceiling)| !allows(*ceiling, reach, consented))
        {
            return Err(Error::Invalid(text::kept_home(
                source,
                ceiling,
                self.provider_name,
                reach,
            )));
        }
        Ok(())
    }
}

/// The privacy guard: every model call goes through it.
pub struct Guard<'a> {
    providers: Vec<&'a dyn Provider>,
    ceilings: Ceilings,
}
impl<'a> Guard<'a> {
    pub fn new(providers: Vec<&'a dyn Provider>, ceilings: Ceilings) -> Self {
        Self {
            providers,
            ceilings,
        }
    }
    /// The first provider, in order, whose reach every source's ceiling allows.
    pub fn route(&self, sources: &[Source]) -> Result<&'a dyn Provider> {
        if sources.is_empty() {
            return Err(Error::Invalid(
                "a step must name the sources of what it sends".into(),
            ));
        }
        let first = self
            .providers
            .first()
            .ok_or_else(|| Error::Invalid("no model provider is set up".into()))?;
        for provider in &self.providers {
            if sources.iter().all(|source| {
                allows(
                    self.ceilings.get(*source),
                    provider.reach(),
                    provider.consented(),
                )
            }) {
                return Ok(*provider);
            }
        }
        let source = *sources
            .iter()
            .find(|source| {
                !allows(
                    self.ceilings.get(**source),
                    first.reach(),
                    first.consented(),
                )
            })
            .expect("first provider refused a source");
        let mut message = text::kept_home(
            source,
            self.ceilings.get(source),
            first.name(),
            first.reach(),
        );
        if !self
            .providers
            .iter()
            .any(|provider| provider.reach() == Reach::OwnMachines)
        {
            // A chosen command is the only provider, so a model server can't help.
            let hint = if first.id() == crate::command::AGENT_ID {
                text::COMMAND_HINT
            } else {
                text::SELF_HOSTED_HINT
            };
            message = format!("{message} {hint}");
        }
        Err(Error::Invalid(message))
    }
    /// Route, seal, and hand the sealed brief to that provider.
    pub fn call(&self, session: &Session, brief: &Brief) -> Result<Reply> {
        let provider = self.route(brief.sources)?;
        session.note_reach(provider.reach());
        let sealed = Sealed {
            brief,
            provider: provider.id(),
            provider_name: provider.name(),
            ceilings: brief
                .sources
                .iter()
                .map(|source| (*source, self.ceilings.get(*source)))
                .collect(),
        };
        provider.call(session, &sealed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use voice_core::member::Member;

    struct Fake {
        id: &'static str,
        reach: Reach,
        consented: bool,
    }
    impl Provider for Fake {
        fn id(&self) -> &'static str {
            self.id
        }
        fn name(&self) -> &'static str {
            "Invented provider"
        }
        fn short_name(&self) -> &'static str {
            "the invented provider"
        }
        fn default_model(&self) -> &str {
            "model"
        }
        fn reach(&self) -> Reach {
            self.reach
        }
        fn consented(&self) -> bool {
            self.consented
        }
        fn call(&self, _: &Session, _: &Sealed) -> Result<Reply> {
            panic!("route must not call a provider")
        }
    }
    fn ceilings() -> Ceilings {
        let mut member: Member =
            serde_json::from_str(include_str!("../../../crew/_template/member.json")).unwrap();
        member
            .extra
            .insert("ceilings".into(), json!({"typed":"any-consented"}));
        Ceilings::for_member(&member).unwrap()
    }
    #[test]
    fn consent_and_ceiling_matrix() {
        for ceiling in [
            Ceiling::LocalOnly,
            Ceiling::Anthropic,
            Ceiling::AnyConsented,
        ] {
            for consented in [false, true] {
                assert!(allows(ceiling, Reach::OwnMachines, consented));
                assert_eq!(
                    allows(ceiling, Reach::Anthropic, consented),
                    ceiling != Ceiling::LocalOnly
                );
                assert_eq!(
                    allows(ceiling, Reach::ThirdParty, consented),
                    consented && ceiling == Ceiling::AnyConsented
                );
            }
        }
    }
    #[test]
    fn third_party_routes_only_consented_sources_and_mixed_briefs_choose_first_allowed() {
        let third = Fake {
            id: "third",
            reach: Reach::ThirdParty,
            consented: true,
        };
        let anthropic = Fake {
            id: "anthropic",
            reach: Reach::Anthropic,
            consented: false,
        };
        let own = Fake {
            id: "own",
            reach: Reach::OwnMachines,
            consented: false,
        };
        let guard = Guard::new(vec![&third, &anthropic, &own], ceilings());
        assert_eq!(guard.route(&[Source::Typed]).unwrap().id(), "third");
        assert_eq!(
            guard
                .route(&[Source::Typed, Source::ClaudeHistory])
                .unwrap()
                .id(),
            "anthropic"
        );
        assert_eq!(
            guard.route(&[Source::Typed, Source::Mail]).unwrap().id(),
            "own"
        );
        let guard = Guard::new(vec![&third], ceilings());
        assert!(guard.route(&[Source::ClaudeHistory]).is_err());
        assert!(guard.route(&[Source::Mail]).is_err());
        let no_consent = Fake {
            consented: false,
            ..third
        };
        assert!(
            Guard::new(vec![&no_consent], ceilings())
                .route(&[Source::Typed])
                .is_err()
        );
    }
    #[test]
    fn seal_rechecks_third_party_consent() {
        let schema = json!({});
        let brief = Brief {
            sources: &[Source::Typed],
            step: "label",
            system: "Invented instructions.",
            prompt: "Invented records.",
            model: "model",
            schema: &schema,
        };
        let sealed = Sealed {
            brief: &brief,
            provider: "third",
            provider_name: "Invented provider",
            ceilings: vec![(Source::Typed, Ceiling::AnyConsented)],
        };
        assert!(sealed.check("third", Reach::ThirdParty, true).is_ok());
        assert!(sealed.check("third", Reach::ThirdParty, false).is_err());
    }
}
