//! PG3a's tests are declared before the adapter exists; each placeholder must fail.

#[test]
fn done_reply_sends_only_the_brief_and_bearer_key() {
    todo!("assert the reply, request, usage and one private ledger line");
}
#[test]
fn refused_keys_never_echo_the_response_or_key() {
    todo!("assert 401 and 403 are refused without leaking the key");
}
#[test]
fn missing_key_never_connects_or_spends() {
    todo!("assert no key means no connection and no ledger line");
}
#[test]
fn addresses_require_https_except_on_this_computer() {
    todo!("assert URL shape, loopback rule and normalisation");
}
#[test]
fn redirects_are_never_followed() {
    todo!("assert a second listener receives nothing");
}
#[test]
fn oversized_body_is_refused() {
    todo!("assert a body over 16 MiB fails");
}
#[test]
fn tool_calls_and_unfinished_replies_are_refused() {
    todo!("assert tool calls and length finishes fail");
}
#[test]
fn source_ceilings_are_checked_before_sending_or_spending() {
    todo!("assert only any-consented sources reach the service");
}
#[test]
fn settings_require_consent_and_round_trip_privately() {
    todo!("assert consent, private settings, damaged files and removal");
}
#[test]
fn keys_are_validated_separate_and_absent_from_debug() {
    todo!("assert key round trips, shape, assistant isolation and debug privacy");
}
#[test]
fn check_requires_a_key_and_the_saved_model() {
    todo!("assert model listing, bearer header, refusal and missing key");
}
#[test]
fn stop_and_daily_cap_prevent_requests() {
    todo!("assert neither stopping nor the cap permits a request");
}
