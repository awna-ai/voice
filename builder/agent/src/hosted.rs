//! A tool-less hosted API, with dated consent and a key read only for each request.
use crate::{
    guard::Sealed,
    ledger::{Line, Session},
    provider::{Provider, Reach, Reply, Usage, check_brief, valid_date, valid_server_model},
    self_hosted::{self, NetworkScope},
    text,
};
use serde_json::Value;
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use voice_core::error::{Error, Result};
use voice_ingest::private::{read_private_optional, remove_private, write_private};
use voice_save::{keychain::TokenStore, secret::Secret};
use zeroize::Zeroizing;

pub const AGENT_ID: &str = "hosted";
pub const AGENT_NAME: &str = "A hosted AI service";
pub const SHORT_NAME: &str = "your hosted AI service";
pub const REACH: Reach = Reach::ThirdParty;
pub const FILE: &str = "hosted.json";
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(15 * 60);
const CHECK_TIMEOUT: Duration = Duration::from_secs(30);
const BODY_CAP: u64 = 16 * 1024 * 1024;
const MODELS_CAP: u64 = 1024 * 1024;

fn invalid(message: &str) -> Error {
    Error::Invalid(message.into())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hosted {
    url: String,
    model: String,
    consented_on: String,
}
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Saved {
    url: String,
    model: String,
    consented_on: String,
}
impl Hosted {
    pub fn new(url: &str, model: &str, consented_on: &str) -> Result<Self> {
        let bad = || invalid(text::BAD_HOSTED_URL);
        if url.len() > 255
            || !url.is_ascii()
            || url.bytes().any(|b| {
                b.is_ascii_whitespace()
                    || b.is_ascii_control()
                    || matches!(b, b'@' | b'?' | b'#' | b'%')
            })
        {
            return Err(bad());
        }
        let (scheme, rest) = url
            .strip_prefix("https://")
            .map(|s| ("https", s))
            .or_else(|| url.strip_prefix("http://").map(|s| ("http", s)))
            .ok_or_else(bad)?;
        let (authority, path) = rest.split_once('/').map_or((rest, ""), |(a, p)| (a, p));
        let path = path.strip_suffix('/').unwrap_or(path);
        // An empty base path permits one slash, never two.
        if (path.is_empty() && rest.ends_with("//"))
            || (!path.is_empty()
                && !path.split('/').all(|s| {
                    !s.is_empty()
                        && s != "."
                        && s != ".."
                        && s.bytes().all(|b| {
                            b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'~' | b'-')
                        })
                }))
        {
            return Err(bad());
        }
        let (host, port, ip) = self_hosted::parse_authority(authority, text::BAD_HOSTED_URL)?;
        if scheme == "http" && !(host == "localhost" || ip.is_some_and(|ip| ip.is_loopback())) {
            return Err(invalid(text::HOSTED_NOT_HTTPS));
        }
        if !valid_server_model(model) {
            return Err(invalid(text::BAD_HOSTED_MODEL));
        }
        if consented_on.is_empty() {
            return Err(invalid(text::HOSTED_CONSENT));
        }
        if !valid_date(consented_on) {
            return Err(invalid(text::HOSTED_CONSENT_DATE));
        }
        let port = port.map(|p| format!(":{p}")).unwrap_or_default();
        let path = if path.is_empty() {
            String::new()
        } else {
            format!("/{path}")
        };
        Ok(Self {
            url: format!("{scheme}://{host}{port}{path}"),
            model: model.into(),
            consented_on: consented_on.into(),
        })
    }
    pub fn url(&self) -> &str {
        &self.url
    }
    pub fn model(&self) -> &str {
        &self.model
    }
    pub fn consented_on(&self) -> &str {
        &self.consented_on
    }
    /// Read without creating state; damaged settings name their file.
    pub fn load(home: &Path, slug: &str) -> Result<Option<Self>> {
        let path = home.join(".claude/state").join(slug).join(FILE);
        let damaged = || Error::Invalid(text::hosted_damaged(&path));
        let Some(bytes) = read_private_optional(home, slug, FILE).map_err(|_| damaged())? else {
            return Ok(None);
        };
        let saved: Saved = serde_json::from_slice(&bytes).map_err(|_| damaged())?;
        Self::new(&saved.url, &saved.model, &saved.consented_on)
            .map(Some)
            .map_err(|_| damaged())
    }
    /// Atomically save as 0600. The caller holds the state lock.
    pub fn save(&self, home: &Path, slug: &str) -> Result<()> {
        let bytes = serde_json::to_vec(&Saved {
            url: self.url.clone(),
            model: self.model.clone(),
            consented_on: self.consented_on.clone(),
        })
        .expect("strings serialize");
        write_private(home, slug, FILE, &bytes)?;
        Ok(())
    }
    /// Remove saved settings. The caller holds the state lock.
    pub fn remove(home: &Path, slug: &str) -> Result<bool> {
        remove_private(home, slug, FILE)
    }
}

pub fn key_service(slug: &str) -> String {
    format!("voice.hosted-api.{slug}")
}
fn valid_key(key: &Secret) -> bool {
    voice_save::keychain::storable(key)
}
pub fn save_key(home: &Path, slug: &str, key: &Secret) -> Result<()> {
    if !valid_key(key) {
        return Err(invalid(text::HOSTED_KEY_SHAPE));
    }
    store(home, slug)
        .and_then(|store| store.save(key))
        .map_err(|_| invalid(text::HOSTED_KEY_NOT_KEPT))
}
pub fn forget_key(home: &Path, slug: &str) -> Result<()> {
    store(home, slug)
        .and_then(|store| store.forget())
        .map_err(|_| invalid(text::HOSTED_KEY_NOT_FORGOTTEN))
}
/// Whether a key is saved; the key itself is dropped at once.
pub fn has_key(home: &Path, slug: &str) -> Result<bool> {
    load_key(home, slug).map(|key| key.is_some())
}
pub(crate) fn load_key(home: &Path, slug: &str) -> Result<Option<Secret>> {
    let key = store(home, slug)
        .and_then(|store| store.load())
        .map_err(|_| invalid(text::HOSTED_KEY_UNREADABLE))?;
    if key.as_ref().is_some_and(|key| !valid_key(key)) {
        return Err(invalid(text::HOSTED_KEY_UNREADABLE));
    }
    Ok(key)
}
#[cfg(not(feature = "test-stubs"))]
fn store(_home: &Path, slug: &str) -> Result<impl TokenStore> {
    voice_save::keychain::Keychain::with_service(&key_service(slug))
}
#[cfg(feature = "test-stubs")]
fn store(home: &Path, slug: &str) -> Result<impl TokenStore> {
    if slug.is_empty()
        || !slug
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    {
        return Err(invalid(text::HOSTED_KEY_UNREADABLE));
    }
    Ok(crate::test_store::TestStore {
        path: home.join(format!(".voice-test-hosted-api-key-{slug}")),
        unreadable: text::HOSTED_KEY_UNREADABLE,
        not_kept: text::HOSTED_KEY_NOT_KEPT,
        not_forgotten: text::HOSTED_KEY_NOT_FORGOTTEN,
        max_bytes: 1024,
    })
}

pub struct HostedProvider {
    hosted: Hosted,
    home: PathBuf,
    slug: String,
    timeout: Duration,
    stop: Option<Arc<AtomicBool>>,
    agent: ureq::Agent,
}
impl std::fmt::Debug for HostedProvider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HostedProvider")
            .field("hosted", &self.hosted)
            .finish_non_exhaustive()
    }
}
impl HostedProvider {
    pub fn new(hosted: Hosted, home: &Path, slug: &str) -> Self {
        Self {
            agent: self_hosted::scoped_agent(DEFAULT_TIMEOUT, Self::scope(&hosted)),
            hosted,
            home: home.into(),
            slug: slug.into(),
            timeout: DEFAULT_TIMEOUT,
            stop: None,
        }
    }
    pub fn load(home: &Path, slug: &str) -> Result<Option<Self>> {
        Ok(Hosted::load(home, slug)?.map(|hosted| Self::new(hosted, home, slug)))
    }
    fn scope(hosted: &Hosted) -> NetworkScope {
        NetworkScope::Hosted {
            https: hosted.url.starts_with("https://"),
        }
    }
    pub fn with_timeout(self, timeout: Duration) -> Self {
        Self {
            agent: self_hosted::scoped_agent(timeout, Self::scope(&self.hosted)),
            timeout,
            ..self
        }
    }
    pub fn with_stop(self, stop: Arc<AtomicBool>) -> Self {
        Self {
            stop: Some(stop),
            ..self
        }
    }
    pub fn hosted(&self) -> &Hosted {
        &self.hosted
    }
    fn key(&self) -> Result<Secret> {
        load_key(&self.home, &self.slug)?.ok_or_else(|| invalid(text::HOSTED_NO_KEY))
    }
    pub fn check(&self) -> Result<()> {
        let key = self.key()?;
        let bearer = Zeroizing::new(format!("Bearer {}", key.expose()));
        let timeout = CHECK_TIMEOUT.min(self.timeout);
        let mut response = self_hosted::scoped_agent(timeout, Self::scope(&self.hosted))
            .get(format!("{}/v1/models", self.hosted.url))
            .header("Authorization", bearer.as_str())
            .header("Accept", "application/json")
            .call()
            .map_err(|e| transport_error(e, timeout).1)?;
        response_status(response.status().as_u16()).map_err(|(_, error)| error)?;
        let bytes = response
            .body_mut()
            .with_config()
            .limit(MODELS_CAP)
            .read_to_vec()
            .map_err(|e| transport_error(e, timeout).1)?;
        if self_hosted::lists_model(&bytes, &self.hosted.model, text::HOSTED_FAILED)? {
            Ok(())
        } else {
            Err(Error::Invalid(text::hosted_no_model(&self.hosted.model)))
        }
    }
    fn send(
        &self,
        brief: &crate::provider::Brief,
        key: &Secret,
    ) -> std::result::Result<(Usage, Value), (&'static str, Error)> {
        let body = self_hosted::chat_body(&self.hosted.model, brief);
        let bearer = Zeroizing::new(format!("Bearer {}", key.expose()));
        let mut response = self
            .agent
            .post(format!("{}/v1/chat/completions", self.hosted.url))
            .header("Content-Type", "application/json")
            .header("Accept", "application/json")
            .header("Authorization", bearer.as_str())
            .send(body.to_string())
            .map_err(|e| transport_error(e, self.timeout))?;
        response_status(response.status().as_u16())?;
        let bytes = response
            .body_mut()
            .with_config()
            .limit(BODY_CAP)
            .read_to_vec()
            .map_err(|e| transport_error(e, self.timeout))?;
        self_hosted::judge(&bytes, text::HOSTED_FAILED)
    }
}
fn transport_error(error: ureq::Error, timeout: Duration) -> (&'static str, Error) {
    match error {
        ureq::Error::Other(ref inner) if inner.is::<self_hosted::NotOwnNetwork>() => {
            ("refused", invalid(text::HOSTED_NOT_HTTPS))
        }
        ureq::Error::Timeout(ureq::Timeout::Resolve | ureq::Timeout::Connect) => {
            ("unreachable", invalid(text::HOSTED_UNREACHABLE))
        }
        ureq::Error::Timeout(_) => (
            "cut-off",
            Error::Invalid(text::hosted_cut_off(timeout.as_secs().div_ceil(60).max(1))),
        ),
        ureq::Error::BodyExceedsLimit(_) => ("unreadable", invalid(text::HOSTED_FAILED)),
        _ => ("unreachable", invalid(text::HOSTED_UNREACHABLE)),
    }
}
impl Provider for HostedProvider {
    fn id(&self) -> &'static str {
        AGENT_ID
    }
    fn name(&self) -> &'static str {
        AGENT_NAME
    }
    fn short_name(&self) -> &'static str {
        SHORT_NAME
    }
    fn reach(&self) -> Reach {
        REACH
    }
    fn default_model(&self) -> &str {
        self.hosted.model()
    }
    fn model<'b>(&'b self, _asked: &'b str) -> &'b str {
        self.hosted.model()
    }
    fn consented(&self) -> bool {
        // A Hosted always carries a validated consent date.
        true
    }
    fn call(&self, session: &Session, sealed: &Sealed) -> Result<Reply> {
        sealed.check(AGENT_ID, REACH, self.consented())?;
        let brief = sealed.brief();
        check_brief(brief)?;
        if self
            .stop
            .as_ref()
            .is_some_and(|stop| stop.load(Ordering::SeqCst))
        {
            return Err(invalid(text::HOSTED_STOPPED));
        }
        let key = self.key()?;
        let started = session.start(AGENT_ID, brief.step, &self.hosted.model)?;
        let begun = Instant::now();
        let sent = self.send(brief, &key);
        drop(key);
        let (outcome, usage, result) = match sent {
            Ok((usage, output)) => (
                "ok",
                usage,
                Ok(Reply {
                    output,
                    usage,
                    cost_usd: 0.0,
                }),
            ),
            Err((outcome, error)) => (outcome, Usage::default(), Err(error)),
        };
        session.finish(
            started,
            &Line {
                agent: AGENT_ID,
                step: brief.step,
                model: &self.hosted.model,
                outcome,
                plan: None,
                seconds: begun.elapsed().as_secs_f64(),
                usage,
                cost_usd: 0.0,
                cost_from: "hosted",
            },
        )?;
        result
    }
}

fn response_status(status: u16) -> std::result::Result<(), (&'static str, Error)> {
    match status {
        401 | 403 => Err(("refused", invalid(text::HOSTED_KEY_REFUSED))),
        200 => Ok(()),
        _ => Err(("error", invalid(text::HOSTED_FAILED))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn resolver_refusal_has_hosted_words() {
        let (outcome, error) = transport_error(
            ureq::Error::Other(Box::new(self_hosted::NotOwnNetwork)),
            DEFAULT_TIMEOUT,
        );
        assert_eq!(outcome, "refused");
        assert_eq!(error.to_string(), text::HOSTED_NOT_HTTPS);
    }
    #[test]
    fn key_shape_matches_the_store() {
        assert!(!valid_key(&Secret::new("has!bang".into())));
        assert!(valid_key(&Secret::new("Az09._~:+/=-".into())));
    }
    #[cfg(feature = "test-stubs")]
    #[test]
    fn call_rechecks_the_seal_before_connecting_or_spending() {
        use crate::{ledger::Cap, provider::Brief};
        use voice_core::ceilings::{Ceiling, Source};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let home = std::env::temp_dir().join(format!("voice-hosted-seal-{}", std::process::id()));
        std::fs::create_dir(&home).unwrap();
        save_key(&home, "wren", &Secret::new("test-key-0123456789".into())).unwrap();
        let provider = HostedProvider::new(
            Hosted::new(
                &format!("http://{}", listener.local_addr().unwrap()),
                "model",
                "2026-12-15",
            )
            .unwrap(),
            &home,
            "wren",
        )
        .with_timeout(Duration::from_secs(1));
        let session = Session::open(&home, "wren", Cap::default()).unwrap();
        let schema = json!({"type":"object"});
        let brief = Brief {
            sources: &[Source::Typed],
            step: "label",
            system: "Label records.",
            prompt: "Invented records.",
            model: "model",
            schema: &schema,
        };
        for (id, ceiling) in [
            ("another", Ceiling::AnyConsented),
            (AGENT_ID, Ceiling::Anthropic),
        ] {
            let sealed = Sealed::for_test(&brief, id, AGENT_NAME, vec![(Source::Typed, ceiling)]);
            let expected = sealed.check(AGENT_ID, REACH, true).unwrap_err().to_string();
            assert_eq!(
                provider.call(&session, &sealed).unwrap_err().to_string(),
                expected
            );
            assert_eq!(
                listener.accept().unwrap_err().kind(),
                std::io::ErrorKind::WouldBlock
            );
            let ledger = home.join(".claude/state/wren/runs.jsonl");
            assert!(!ledger.exists() || std::fs::read_to_string(ledger).unwrap().is_empty());
        }
        drop(session);
        std::fs::remove_dir_all(home).unwrap();
    }
    #[test]
    fn plain_http_requires_loopback() {
        for url in [
            "http://api.example.com",
            "http://10.0.0.5",
            "http://[2001:db8::1]",
        ] {
            assert_eq!(
                Hosted::new(url, "model", "2026-12-15")
                    .unwrap_err()
                    .to_string(),
                text::HOSTED_NOT_HTTPS
            );
        }
        for url in ["http://localhost", "http://127.0.0.2", "http://[::1]"] {
            assert!(Hosted::new(url, "model", "2026-12-15").is_ok());
        }
    }
    #[test]
    fn consent_is_required_and_must_be_a_date() {
        assert_eq!(
            Hosted::new("http://localhost", "model", "")
                .unwrap_err()
                .to_string(),
            text::HOSTED_CONSENT
        );
        assert_eq!(
            Hosted::new("http://localhost", "model", "2026-02-30")
                .unwrap_err()
                .to_string(),
            text::HOSTED_CONSENT_DATE
        );
    }
    #[test]
    fn status_refuses_both_authentication_failures() {
        for status in [401, 403] {
            let (outcome, error) = response_status(status).unwrap_err();
            assert_eq!(outcome, "refused");
            assert_eq!(error.to_string(), text::HOSTED_KEY_REFUSED);
        }
        assert!(response_status(200).is_ok());
        for status in [302, 500] {
            let (outcome, error) = response_status(status).unwrap_err();
            assert_eq!(outcome, "error");
            assert_eq!(error.to_string(), text::HOSTED_FAILED);
        }
    }
    #[cfg(feature = "test-stubs")]
    #[test]
    fn keys_round_trip_and_remain_separate() {
        let home = std::env::temp_dir().join(format!("voice-hosted-unit-{}", std::process::id()));
        std::fs::create_dir_all(&home).unwrap();
        let key = Secret::new("test-key-0123456789".into());
        save_key(&home, "wren", &key).unwrap();
        save_key(&home, "finch", &Secret::new("test-other-key".into())).unwrap();
        assert!(
            load_key(&home, "wren")
                .unwrap()
                .is_some_and(|saved| saved.expose() == key.expose())
        );
        assert!(
            load_key(&home, "finch")
                .unwrap()
                .is_some_and(|saved| saved.expose() == "test-other-key")
        );
        for bad in [
            "has!bang",
            "",
            "has space",
            "has\nnewline",
            "\u{1}",
            &"x".repeat(1025),
        ] {
            assert_eq!(
                save_key(&home, "wren", &Secret::new(bad.into()))
                    .unwrap_err()
                    .to_string(),
                text::HOSTED_KEY_SHAPE
            );
        }
        std::fs::write(home.join(".voice-test-hosted-api-key-wren"), "bad key").unwrap();
        assert_eq!(
            load_key(&home, "wren").err().unwrap().to_string(),
            text::HOSTED_KEY_UNREADABLE
        );
        forget_key(&home, "wren").unwrap();
        assert!(load_key(&home, "wren").unwrap().is_none());
        assert!(load_key(&home, "finch").unwrap().is_some());
        forget_key(&home, "finch").unwrap();
        std::fs::remove_dir(&home).unwrap();
    }
}
