use voice_agent::text;

#[test]
fn the_wording_says_this_computer_never_this_mac() {
    let source = include_str!("../src/text.rs");
    for line in source
        .lines()
        .filter(|line| !(line.contains("const KEY_") && line.contains("_ON_MAC: &str")))
    {
        assert!(!line.contains("this Mac"), "{line}");
    }
    assert!(!source.contains("your Mac"), "a line still says your Mac");
    for line in [text::NOT_INSTALLED, text::DOES_NOT_RUN, text::PROXY_FAILED] {
        assert!(line.contains("this computer"), "{line}");
    }
}

#[test]
fn console_sign_in_uses_the_approved_words() {
    let (not_installed, signed_out) = if !cfg!(target_os = "macos") {
        (
            "Voice works through your own Claude Code, and it isn't on this computer yet. Install it (https://code.claude.com/docs/en/setup), then try again. Voice signs it in with an Anthropic Console account, which is billed for what it uses (API billing).",
            "Claude Code isn't signed in for Voice. Sign in with your Anthropic Console account on Connect Claude, or with `voice claude sign-in`, then try again.",
        )
    } else if voice_agent::claude::SUBSCRIPTION_OFFERED {
        (
            "Voice works through your own Claude Code, and it isn't on this computer yet. Install it (https://code.claude.com/docs/en/setup), then try again. Voice signs it in with your Claude subscription, so what it does uses your plan.",
            "Claude Code isn't signed in for Voice. Sign in with your Claude subscription on Connect Claude, or with `voice claude sign-in --subscription`, then try again.",
        )
    } else {
        (
            "Voice works through your own Claude Code, and it isn't on this computer yet. Install it (https://code.claude.com/docs/en/setup), then try again. Voice signs it in with an Anthropic Console API key you paste, which is billed for what it uses (API billing).",
            "Claude Code isn't signed in for Voice. Paste your Anthropic Console API key on Connect Claude, or run `voice claude sign-in`, then try again.",
        )
    };
    assert_eq!(text::NOT_INSTALLED, not_installed);
    assert_eq!(text::SIGNED_OUT, signed_out);
    assert_eq!(
        text::SIGN_IN_WAITING,
        "Finish signing in on the page that opened in your browser. Voice carries on when you're done."
    );
    assert_eq!(
        text::SIGN_IN_FAILED,
        "Claude Code didn't finish signing in. Try again. If no sign-in page opened in your browser, check that this computer has a default browser."
    );
}

#[test]
fn the_signed_out_text_names_the_sign_in_this_build_can_start() {
    let (expected, cli) = if !cfg!(target_os = "macos") {
        (
            "Claude Code 2.1.292 at ~/bin/claude isn't signed in for Voice yet. Voice keeps a sign-in of its own, separate from the Claude app and from the Claude Code you use yourself, so sign in once with an Anthropic Console account.",
            "Run voice claude sign-in to sign in.",
        )
    } else if voice_agent::claude::SUBSCRIPTION_OFFERED {
        (
            "Claude Code 2.1.292 at ~/bin/claude isn't signed in for Voice yet. Voice keeps a sign-in of its own, separate from the Claude app and from the Claude Code you use yourself, so sign in once with your Claude subscription.",
            "Run voice claude sign-in --subscription to sign in.",
        )
    } else {
        (
            "Claude Code 2.1.292 at ~/bin/claude isn't signed in for Voice yet. Voice keeps a sign-in of its own, separate from the Claude app and from the Claude Code you use yourself, so sign in once with an Anthropic Console API key.",
            "Run voice claude sign-in to paste your Anthropic Console API key.",
        )
    };
    assert_eq!(text::signed_out_at("2.1.292", "~/bin/claude"), expected);
    assert_eq!(text::sign_in_cli(), cli);
}

#[test]
fn the_claude_code_messages_name_the_sign_in_this_build_can_start() {
    let (not_installed, signed_out, subscription_refused, subscription_not_offered) = if !cfg!(
        target_os = "macos"
    ) {
        (
            "Voice works through your own Claude Code, and it isn't on this computer yet. Install it (https://code.claude.com/docs/en/setup), then try again. Voice signs it in with an Anthropic Console account, which is billed for what it uses (API billing).",
            "Claude Code isn't signed in for Voice. Sign in with your Anthropic Console account on Connect Claude, or with `voice claude sign-in`, then try again.",
            "Claude Code is signed in for Voice with a Claude subscription, which this copy of Voice can't use. Sign in again with an Anthropic Console account on Connect Claude, or with `voice claude sign-in`.",
            "This copy of Voice signs in with an Anthropic Console account only.",
        )
    } else if voice_agent::claude::SUBSCRIPTION_OFFERED {
        (
            "Voice works through your own Claude Code, and it isn't on this computer yet. Install it (https://code.claude.com/docs/en/setup), then try again. Voice signs it in with your Claude subscription, so what it does uses your plan.",
            "Claude Code isn't signed in for Voice. Sign in with your Claude subscription on Connect Claude, or with `voice claude sign-in --subscription`, then try again.",
            "Claude Code is signed in for Voice with a Claude subscription, which this copy of Voice can't use. Paste an Anthropic Console API key on Connect Claude instead, or run `voice claude sign-in`.",
            "This copy of Voice signs in with an Anthropic Console API key only.",
        )
    } else {
        (
            "Voice works through your own Claude Code, and it isn't on this computer yet. Install it (https://code.claude.com/docs/en/setup), then try again. Voice signs it in with an Anthropic Console API key you paste, which is billed for what it uses (API billing).",
            "Claude Code isn't signed in for Voice. Paste your Anthropic Console API key on Connect Claude, or run `voice claude sign-in`, then try again.",
            "Claude Code is signed in for Voice with a Claude subscription, which this copy of Voice can't use. Paste an Anthropic Console API key on Connect Claude instead, or run `voice claude sign-in`.",
            "This copy of Voice signs in with an Anthropic Console API key only.",
        )
    };
    assert_eq!(text::NOT_INSTALLED, not_installed);
    assert_eq!(text::SIGNED_OUT, signed_out);
    assert_eq!(text::SUBSCRIPTION_REFUSED, subscription_refused);
    assert_eq!(text::SUBSCRIPTION_NOT_OFFERED, subscription_not_offered);
}

#[test]
fn the_keychain_words_name_this_computers_keyring_off_a_mac() {
    let expected = if cfg!(target_os = "macos") {
        [
            "Make a key at console.anthropic.com, under API keys. Voice keeps it in this Mac's Keychain and gives it only to Claude Code. What Claude Code does with it is billed to your Console account.",
            "Voice couldn't keep your key in this Mac's Keychain, so it isn't signed in. If the Keychain is locked, unlock it, then try again.",
            "Voice couldn't read your Anthropic Console API key from this Mac's Keychain. If the Keychain is locked, unlock it, then try again.",
            "Voice couldn't remove your Anthropic Console API key from this Mac's Keychain, so it's still signed in. If the Keychain is locked, unlock it, then sign out again.",
        ]
    } else {
        [
            "Make a key at console.anthropic.com, under API keys. Voice keeps it in this computer's keyring and gives it only to Claude Code. What Claude Code does with it is billed to your Console account.",
            "Voice couldn't keep your key in this computer's keyring, so it isn't signed in. Check the keyring is running and unlocked, then try again.",
            "Voice couldn't read your Anthropic Console API key from this computer's keyring. Check the keyring is running and unlocked, then try again.",
            "Voice couldn't remove your Anthropic Console API key from this computer's keyring, so it's still signed in. Check the keyring is running and unlocked, then sign out again.",
        ]
    };
    assert_eq!(
        [
            text::KEY_HOW,
            text::KEY_NOT_KEPT,
            text::KEY_UNREADABLE,
            text::KEY_NOT_FORGOTTEN,
        ],
        expected
    );
}

#[test]
fn the_mac_only_words_say_what_linux_is_missing() {
    let expected = if cfg!(target_os = "linux") {
        "Voice runs Claude Code only inside a sandbox, and its sandbox for Linux isn't ready yet, so for now it works on a Mac only."
    } else {
        "Voice runs Claude Code inside the Mac's own sandbox, so for now it works on a Mac only."
    };
    assert_eq!(text::MAC_ONLY, expected);
}
