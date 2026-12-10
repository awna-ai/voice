mod common;
use common::Scratch;
use voice_agent::{
    claude::Claude,
    provider::Provider,
    self_hosted::{SelfHosted, Server},
};

#[test]
fn claude_supplies_its_model_default_and_short_name() {
    let home = Scratch::new("claude-defaults");
    let provider = Claude::at(home.0.join("claude"), home.0.join("profile"));
    assert_eq!(provider.short_name(), "Claude");
    assert_eq!(provider.default_model(), "sonnet");
}

#[test]
fn server_supplies_its_model_default_and_short_name() {
    let provider = SelfHosted::new(Server::new("http://127.0.0.1:1", "qwen3:8b", false).unwrap());
    assert_eq!(
        (provider.short_name(), provider.default_model()),
        ("your model server", "qwen3:8b")
    );
}
