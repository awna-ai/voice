mod common;
use common::*;
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    fs,
    os::unix::fs::PermissionsExt,
    sync::{Arc, atomic::AtomicBool},
    time::Duration,
};
use voice_agent::{
    guard::Guard,
    hosted::{self, FILE, Hosted, HostedProvider},
    ledger::{Cap, local_day},
    provider::{Provider, Reply},
    text,
};
use voice_core::{ceilings::Ceilings, error::Result};
use voice_save::secret::Secret;
const KEY: &str = "test-key-0123456789";
const MODEL: &str = "test-model";
const DATE: &str = "2026-12-15";
fn ceilings() -> Ceilings {
    let mut member: voice_core::member::Member =
        serde_json::from_str(include_str!("../../../crew/_template/member.json")).unwrap();
    member
        .extra
        .insert("ceilings".into(), json!({"claude-history":"any-consented"}));
    Ceilings::for_member(&member).unwrap()
}
fn provider(http: &HttpServer, home: &Scratch) -> HostedProvider {
    hosted::save_key(&home.0, "wren", &Secret::new(KEY.into())).unwrap();
    HostedProvider::new(
        Hosted::new(&http.url, MODEL, DATE).unwrap(),
        &home.0,
        "wren",
    )
}
fn ask(p: &HostedProvider, home: &Scratch) -> Result<Reply> {
    Guard::new(vec![p], ceilings()).call(&session(&home.0), &call("records", &schema()))
}
fn failure(status: u16, body: String, expected: &str, outcome: &str) {
    let http = HttpServer::new(status, body, String::new(), true);
    let home = Scratch::new("hosted-failure");
    let p = provider(&http, &home);
    let message = ask(&p, &home).unwrap_err().to_string();
    assert_eq!(message, expected);
    assert!(!message.contains(KEY));
    let lines = ledger_lines(&home.0);
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0]["agent"], "hosted");
    assert_eq!(lines[0]["outcome"], outcome);
    assert_eq!(lines[0]["cost_usd"], 0.0);
    assert_eq!(lines[0]["cost_from"], "hosted");
    assert!(!ledger(&home.0).unwrap().contains(KEY));
    http.request();
}
#[test]
fn done_reply_sends_only_the_brief_and_bearer_key() {
    let http = HttpServer::replying(200, answer());
    let home = Scratch::new("hosted-done");
    hosted::save_key(&home.0, "wren", &Secret::new(KEY.into())).unwrap();
    let p = HostedProvider::new(
        Hosted::new(&format!("{}/openai/api/", http.url), MODEL, DATE).unwrap(),
        &home.0,
        "wren",
    );
    assert_eq!(p.id(), "hosted");
    assert_eq!(p.name(), "A hosted AI service");
    assert_eq!(p.short_name(), "your hosted AI service");
    assert_eq!(p.reach(), voice_agent::provider::Reach::ThirdParty);
    assert!(p.consented());
    assert_eq!(p.default_model(), MODEL);
    assert_eq!(p.model("ignored"), MODEL);
    let reply = ask(&p, &home).unwrap();
    assert_eq!(reply.output, json!({"labels":["scope"]}));
    assert_eq!(reply.usage.input_tokens, 12);
    assert_eq!(reply.usage.output_tokens, 7);
    assert_eq!(reply.usage.cache_creation_input_tokens, 0);
    assert_eq!(reply.usage.cache_read_input_tokens, 0);
    assert_eq!(reply.cost_usd, 0.0);
    let request = http.request();
    assert_eq!(request.method, "post");
    assert_eq!(request.path, "/openai/api/v1/chat/completions");
    assert!(
        request
            .raw
            .starts_with("POST /openai/api/v1/chat/completions HTTP/1.1\r\n")
    );
    assert_eq!(request.raw.matches(KEY).count(), 1);
    assert!(
        request
            .raw
            .contains(&format!("authorization: Bearer {KEY}\r\n"))
    );
    assert_eq!(request.headers.matches("authorization:").count(), 1);
    assert!(
        request
            .headers
            .contains("content-type: application/json\r\n")
    );
    assert!(request.headers.contains("accept: application/json\r\n"));
    assert_eq!(
        request.body,
        json!({"model":MODEL,"messages":[{"role":"system","content":"Label each record."},{"role":"user","content":"records"}],"stream":false,"response_format":{"type":"json_schema","json_schema":{"name":"reply","strict":true,"schema":schema()}}})
    );
    let lines = ledger_lines(&home.0);
    assert_eq!(lines.len(), 1);
    for (key, value) in [
        ("agent", json!("hosted")),
        ("model", json!(MODEL)),
        ("outcome", json!("ok")),
        ("cost_usd", json!(0.0)),
        ("cost_from", json!("hosted")),
        ("input_tokens", json!(12)),
        ("output_tokens", json!(7)),
    ] {
        assert_eq!(lines[0][key], value);
    }
    assert!(lines[0].get("plan").is_none());
    assert!(!ledger(&home.0).unwrap().contains(KEY));
}
#[test]
fn refused_keys_never_echo_the_response_or_key() {
    for status in [401, 403] {
        failure(
            status,
            format!("private-response-{KEY}"),
            text::HOSTED_KEY_REFUSED,
            "refused",
        );
    }
}
#[test]
fn missing_key_never_connects_or_spends() {
    let http = HttpServer::replying(200, answer());
    let home = Scratch::new("hosted-no-key");
    let p = HostedProvider::new(
        Hosted::new(&http.url, MODEL, DATE).unwrap(),
        &home.0,
        "wren",
    );
    assert_eq!(ask(&p, &home).unwrap_err().to_string(), text::HOSTED_NO_KEY);
    http.no_request();
    assert!(ledger_lines(&home.0).is_empty());
}
#[test]
fn addresses_require_https_except_on_this_computer() {
    for url in [
        "http://api.example.com",
        "http://10.0.0.5",
        "http://[2001:db8::1]",
    ] {
        assert_eq!(
            Hosted::new(url, MODEL, DATE).unwrap_err().to_string(),
            text::HOSTED_NOT_HTTPS
        );
    }
    for (url, normal) in [
        (
            "https://API.example.com/openai/",
            "https://api.example.com/openai",
        ),
        (
            "https://api.example.com:8443/api/v2",
            "https://api.example.com:8443/api/v2",
        ),
        ("http://localhost/", "http://localhost"),
        ("http://127.2.3.4:80", "http://127.2.3.4:80"),
        ("http://[::1]:80/", "http://[::1]:80"),
    ] {
        assert_eq!(Hosted::new(url, MODEL, DATE).unwrap().url(), normal);
    }
    for url in [
        "https://user@api.example.com",
        "https://api.example.com?x",
        "https://api.example.com#x",
        "https://api.example.com/%41",
        "https://api.example.com/a/../b",
        "https://api.example.com/.",
        "https://api.example.com/a//b",
        "https://api.example.com//",
        "https://api.example.com:0",
        "https://api.example.com:65536",
        "https://api.example.com:+1",
        "https://api.example.com:",
        "ftp://localhost",
        "https://-bad.example.com",
        "https://localhost/has space",
        "https://localhost/a\nb",
        "https://localhost/é",
        "https://127.1",
        "https://[::1]junk",
        "https://localhost/a@b",
        "https://localhost/a:b",
        "https://localhost/a\\b",
    ] {
        assert_eq!(
            Hosted::new(url, MODEL, DATE).unwrap_err().to_string(),
            text::BAD_HOSTED_URL,
            "{url:?}"
        );
    }
    assert_eq!(
        Hosted::new(
            &format!("https://localhost/{}", "a".repeat(240)),
            MODEL,
            DATE
        )
        .unwrap_err()
        .to_string(),
        text::BAD_HOSTED_URL
    );
    for model in ["", "bad model", ".hidden", &"m".repeat(129)] {
        assert_eq!(
            Hosted::new("http://localhost", model, DATE)
                .unwrap_err()
                .to_string(),
            text::BAD_HOSTED_MODEL
        );
    }
}
#[test]
fn redirects_are_never_followed() {
    let target = HttpServer::replying(200, answer());
    let http = HttpServer::new(
        302,
        String::new(),
        format!("Location: {}/v1/chat/completions\r\n", target.url),
        true,
    );
    let home = Scratch::new("hosted-redirect");
    assert_eq!(
        ask(&provider(&http, &home), &home).unwrap_err().to_string(),
        text::HOSTED_FAILED
    );
    assert_eq!(ledger_lines(&home.0)[0]["outcome"], "error");
    http.request();
    target.no_request();
}
fn padded_json(mut body: Value, size: usize) -> String {
    body["id"] = json!("");
    let overhead = body.to_string().len();
    body["id"] = json!("x".repeat(size - overhead));
    let body = body.to_string();
    assert_eq!(body.len(), size);
    body
}
#[test]
fn oversized_body_is_refused() {
    failure(
        200,
        padded_json(answer(), 16 * 1024 * 1024 + 1),
        text::HOSTED_FAILED,
        "unreadable",
    );
    let http = HttpServer::new(
        200,
        padded_json(answer(), 16 * 1024 * 1024 - 1),
        String::new(),
        true,
    );
    let home = Scratch::new("hosted-under-cap");
    assert!(ask(&provider(&http, &home), &home).is_ok());
    http.request();
}
#[test]
fn tool_calls_and_unfinished_replies_are_refused() {
    let mut tools = answer();
    tools["choices"][0]["message"]["tool_calls"] = json!([{"id":"test-tool"}]);
    let mut length = answer();
    length["choices"][0]["finish_reason"] = json!("length");
    for body in [tools, length] {
        failure(200, body.to_string(), text::HOSTED_FAILED, "error");
    }
}
#[test]
fn source_ceilings_are_checked_before_sending_or_spending() {
    let http = HttpServer::replying(200, answer());
    let home = Scratch::new("hosted-ceiling");
    let p = provider(&http, &home);
    assert!(
        Guard::new(vec![&p], Ceilings::defaults())
            .call(&session(&home.0), &call("records", &schema()))
            .is_err()
    );
    http.no_request();
    assert!(ledger_lines(&home.0).is_empty());
    ask(&p, &home).unwrap();
    http.request();
}
#[test]
fn settings_require_consent_and_round_trip_privately() {
    assert_eq!(
        Hosted::new("http://localhost", MODEL, "")
            .unwrap_err()
            .to_string(),
        text::HOSTED_CONSENT
    );
    for date in [
        "2026-02-30",
        "2026-13-01",
        "1999-12-15",
        "2026-12-1",
        "date",
    ] {
        assert_eq!(
            Hosted::new("http://localhost", MODEL, date)
                .unwrap_err()
                .to_string(),
            text::HOSTED_CONSENT_DATE
        );
    }
    let home = Scratch::new("hosted-settings");
    assert_eq!(Hosted::load(&home.0, "wren").unwrap(), None);
    assert!(HostedProvider::load(&home.0, "wren").unwrap().is_none());
    assert!(!home.0.join(".claude").exists());
    let _session = session(&home.0);
    let h = Hosted::new("http://localhost", MODEL, DATE).unwrap();
    h.save(&home.0, "wren").unwrap();
    assert_eq!(Hosted::load(&home.0, "wren").unwrap(), Some(h.clone()));
    assert_eq!(
        HostedProvider::load(&home.0, "wren")
            .unwrap()
            .unwrap()
            .hosted(),
        &h
    );
    assert_eq!(h.consented_on(), DATE);
    assert_eq!(h.model(), MODEL);
    let path = state(&home.0).join(FILE);
    let saved: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(
        saved
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect::<BTreeSet<_>>(),
        BTreeSet::from(["url", "model", "consented_on"])
    );
    assert_eq!(
        fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o600
    );
    for saved in [
        json!({"url":"http://localhost","model":MODEL}),
        json!({"url":"http://localhost","model":MODEL,"consented_on":DATE,"unknown":true}),
        json!({"url":"http://10.0.0.5","model":MODEL,"consented_on":DATE}),
        json!({"url":"http://localhost","model":MODEL,"consented_on":""}),
    ] {
        voice_ingest::private::write_private(
            &home.0,
            "wren",
            FILE,
            &serde_json::to_vec(&saved).unwrap(),
        )
        .unwrap();
        assert_eq!(
            Hosted::load(&home.0, "wren").unwrap_err().to_string(),
            text::hosted_damaged(&path)
        );
    }
    assert!(Hosted::remove(&home.0, "wren").unwrap());
    assert!(!Hosted::remove(&home.0, "wren").unwrap());
    assert_eq!(Hosted::load(&home.0, "wren").unwrap(), None);
}
#[test]
fn keys_are_validated_separate_and_absent_from_debug() {
    let http = HttpServer::replying(200, json!({"data":[{"id":MODEL}]}));
    let home = Scratch::new("hosted-keys");
    assert_eq!(hosted::key_service("wren"), "voice.hosted-api.wren");
    for key in [
        "",
        "a b",
        "has!bang",
        "a\nb",
        "a\tb",
        "a\u{7f}b",
        "é",
        &"x".repeat(1025),
    ] {
        assert_eq!(
            hosted::save_key(&home.0, "wren", &Secret::new(key.into()))
                .unwrap_err()
                .to_string(),
            text::HOSTED_KEY_SHAPE
        );
    }
    hosted::save_key(&home.0, "wren", &Secret::new("Az09._~:+/=-".into())).unwrap();
    let p = provider(&http, &home);
    assert!(!format!("{:?}", p.hosted()).contains(KEY));
    assert!(!format!("{p:?}").contains(KEY));
    hosted::save_key(&home.0, "finch", &Secret::new("test-other-key".into())).unwrap();
    hosted::forget_key(&home.0, "finch").unwrap();
    p.check().unwrap();
    let request = http.request();
    assert!(request.raw.contains(KEY));
    fs::write(home.0.join(".voice-test-hosted-api-key-wren"), "bad key\n").unwrap();
    assert_eq!(
        p.check().unwrap_err().to_string(),
        text::HOSTED_KEY_UNREADABLE
    );
    http.no_request();
    hosted::forget_key(&home.0, "wren").unwrap();
    hosted::forget_key(&home.0, "wren").unwrap();
    assert_eq!(p.check().unwrap_err().to_string(), text::HOSTED_NO_KEY);
    http.no_request();
}
#[test]
fn check_requires_a_key_and_the_saved_model() {
    for (status, body, expected) in [
        (200, json!({"data":[{"id":MODEL}]}), None),
        (
            200,
            json!({"data":[{"id":"other"}]}),
            Some(text::hosted_no_model(MODEL)),
        ),
        (
            401,
            json!({"error":KEY}),
            Some(text::HOSTED_KEY_REFUSED.into()),
        ),
        (
            403,
            json!({"error":KEY}),
            Some(text::HOSTED_KEY_REFUSED.into()),
        ),
        (200, json!({}), Some(text::HOSTED_FAILED.into())),
        (500, json!({}), Some(text::HOSTED_FAILED.into())),
    ] {
        let http = HttpServer::replying(status, body);
        let home = Scratch::new("hosted-check");
        let p = provider(&http, &home);
        match expected {
            None => p.check().unwrap(),
            Some(e) => assert_eq!(p.check().unwrap_err().to_string(), e),
        }
        let request = http.request();
        assert_eq!(request.method, "get");
        assert_eq!(request.path, "/v1/models");
        assert!(
            request
                .raw
                .contains(&format!("authorization: Bearer {KEY}\r\n"))
        );
        hosted::forget_key(&home.0, "wren").unwrap();
        assert_eq!(p.check().unwrap_err().to_string(), text::HOSTED_NO_KEY);
        http.no_request();
    }
}
#[test]
fn stop_and_daily_cap_prevent_requests() {
    let http = HttpServer::replying(200, answer());
    let home = Scratch::new("hosted-stop");
    let p = provider(&http, &home).with_stop(Arc::new(AtomicBool::new(true)));
    assert_eq!(
        ask(&p, &home).unwrap_err().to_string(),
        text::HOSTED_STOPPED
    );
    assert!(ledger_lines(&home.0).is_empty());
    let cap_home = Scratch::new("hosted-cap");
    seed_ledger(
        &cap_home.0,
        &[spent_line(&local_day(fixed_time()), Cap::DEFAULT_DAILY_USD)],
    );
    let p = provider(&http, &cap_home);
    assert_eq!(
        ask(&p, &cap_home).unwrap_err().to_string(),
        text::cap_reached(Cap::DEFAULT_DAILY_USD, Cap::DEFAULT_DAILY_USD)
    );
    assert_eq!(ledger_lines(&cap_home.0).len(), 1);
    http.no_request();
}
#[test]
fn hosted_call_is_refused_past_claude_codes_daily_limit() {
    let http = HttpServer::replying(200, answer());
    let home = Scratch::new("hosted-daily-limit");
    let seeded = spent_line(&local_day(fixed_time()), Cap::DEFAULT_DAILY_USD);
    seed_ledger(&home.0, std::slice::from_ref(&seeded));
    let p = provider(&http, &home);
    assert_eq!(
        ask(&p, &home).unwrap_err().to_string(),
        text::cap_reached(Cap::DEFAULT_DAILY_USD, Cap::DEFAULT_DAILY_USD)
    );
    http.no_request();
    assert_eq!(ledger(&home.0).unwrap(), format!("{seeded}\n"));
}
#[test]
fn transport_and_models_limits_have_fixed_errors() {
    let http = HttpServer::silent();
    let home = Scratch::new("hosted-timeout");
    let p = provider(&http, &home).with_timeout(Duration::from_secs(1));
    assert_eq!(
        ask(&p, &home).unwrap_err().to_string(),
        text::hosted_cut_off(1)
    );
    http.request();
    assert_eq!(ledger_lines(&home.0)[0]["outcome"], "cut-off");
    let http = HttpServer::new(
        200,
        padded_json(json!({"data":[{"id":MODEL}]}), 1024 * 1024 + 1),
        String::new(),
        true,
    );
    assert_eq!(
        provider(&http, &home).check().unwrap_err().to_string(),
        text::HOSTED_FAILED
    );
    http.request();
}

#[test]
fn models_just_under_cap_are_accepted() {
    let http = HttpServer::new(
        200,
        padded_json(json!({"data":[{"id":MODEL}]}), 1024 * 1024 - 1),
        String::new(),
        true,
    );
    let home = Scratch::new("hosted-models-under-cap");
    provider(&http, &home).check().unwrap();
    http.request();
}
