//! Every sentence the agent crate shows a person: plain words, no tool words.
use std::path::Path;

pub const SPEND_OWN_SERVER: &str =
    "Your model server runs on your own machines, so this step cost nothing in fees.";
pub const SPEND_OWN_COMMAND: &str =
    "Your own command ran this step, so Voice counted no fees for it.";
pub const SPEND_HOSTED: &str = "Your hosted AI service ran this step. It bills you under its own terms, so Voice counted no fees for it.";

/// Upper-cases the first character, leaving the rest of the words as they are.
pub fn sentence_start(words: &str) -> String {
    let mut chars = words.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

pub const CHOSEN_NO_COMMAND: &str =
    "This assistant is set to use your own command, and none is set up for it yet.";
pub const CHOSEN_NO_HOSTED: &str = "This assistant is set to use a hosted AI service, and none is set up for it yet. Set one up with `voice provider hosted set`, then try again.";
pub const CHOSEN_NO_SERVER: &str = "This assistant is set to use a model server, but none is set up for it. Set one up with `voice self-hosted set`, then try again.";

#[cfg(not(target_os = "macos"))]
pub const NOT_INSTALLED: &str = "Voice works through your own Claude Code, and it isn't on this computer yet. Install it (https://code.claude.com/docs/en/setup), then try again. Voice signs it in with an Anthropic Console account, which is billed for what it uses (API billing).";
#[cfg(all(target_os = "macos", feature = "claude-subscription"))]
pub const NOT_INSTALLED: &str = "Voice works through your own Claude Code, and it isn't on this computer yet. Install it (https://code.claude.com/docs/en/setup), then try again. Voice signs it in with your Claude subscription, so what it does uses your plan.";
#[cfg(all(target_os = "macos", not(feature = "claude-subscription")))]
pub const NOT_INSTALLED: &str = "Voice works through your own Claude Code, and it isn't on this computer yet. Install it (https://code.claude.com/docs/en/setup), then try again. Voice signs it in with an Anthropic Console API key you paste, which is billed for what it uses (API billing).";
pub const DOES_NOT_RUN: &str = "Claude Code is on this computer but didn't start. Open it once on its own to check it works, then try again.";
#[cfg(not(target_os = "macos"))]
pub const SIGNED_OUT: &str = "Claude Code isn't signed in for Voice. Sign in with your Anthropic Console account on Connect Claude, or with `voice claude sign-in`, then try again.";
#[cfg(all(target_os = "macos", feature = "claude-subscription"))]
pub const SIGNED_OUT: &str = "Claude Code isn't signed in for Voice. Sign in with your Claude subscription on Connect Claude, or with `voice claude sign-in --subscription`, then try again.";
#[cfg(all(target_os = "macos", not(feature = "claude-subscription")))]
pub const SIGNED_OUT: &str = "Claude Code isn't signed in for Voice. Paste your Anthropic Console API key on Connect Claude, or run `voice claude sign-in`, then try again.";
#[cfg(not(target_os = "macos"))]
pub const SUBSCRIPTION_REFUSED: &str = "Claude Code is signed in for Voice with a Claude subscription, which this copy of Voice can't use. Sign in again with an Anthropic Console account on Connect Claude, or with `voice claude sign-in`.";
#[cfg(target_os = "macos")]
pub const SUBSCRIPTION_REFUSED: &str = "Claude Code is signed in for Voice with a Claude subscription, which this copy of Voice can't use. Paste an Anthropic Console API key on Connect Claude instead, or run `voice claude sign-in`.";
#[cfg(not(target_os = "macos"))]
pub const SUBSCRIPTION_NOT_OFFERED: &str =
    "This copy of Voice signs in with an Anthropic Console account only.";
#[cfg(target_os = "macos")]
pub const SUBSCRIPTION_NOT_OFFERED: &str =
    "This copy of Voice signs in with an Anthropic Console API key only.";

pub const PLAN_STOPPED: &str = "Your Claude plan is nearly used up, so Voice has stopped for today and left the rest for you. Run the build again tomorrow to carry on.";
pub const FAILED: &str = "Claude Code couldn't finish this step. Open Claude Code and check it answers you, then try again.";

pub fn ready(version: &str) -> String {
    format!("Claude Code {version} is installed and signed in.")
}
pub fn ledger_damaged(path: &Path) -> String {
    format!(
        "Voice's record of what it has spent for this assistant can't be read, so it won't spend anything more. The record is {}.",
        path.display()
    )
}
pub fn cap_reached(spent: f64, cap: f64) -> String {
    format!(
        "Today's spending limit for this assistant is reached: about ${spent:.2} of ${cap:.2}, as Claude Code estimates it. The build can carry on tomorrow, or you can raise the limit."
    )
}
pub fn spend(spent: f64, cap: f64) -> String {
    if cap == 0.0 {
        format!("Today, about ${spent:.2}, with no daily limit, as Claude Code estimates it.")
    } else {
        format!(
            "Today, about ${spent:.2} of the ${cap:.2} daily limit, as Claude Code estimates it."
        )
    }
}
pub fn usage(used: crate::ledger::Used) -> String {
    if used.calls == 0 {
        return "Today, no calls to Claude yet, on your Claude subscription.".into();
    }
    let calls = used.calls;
    let call = if calls == 1 { "call" } else { "calls" };
    let tokens = match used.tokens {
        1 => "1 token".into(),
        n @ 0..=999 => format!("{n} tokens"),
        n @ 1_000..=999_499 => format!("about {} thousand tokens", (n + 500) / 1_000),
        n => {
            // Round half up in tenths of a million, without overflowing at u64::MAX.
            let tenths = n / 100_000 + u64::from(n % 100_000 >= 50_000);
            let whole = tenths / 10;
            let decimal = tenths % 10;
            if decimal == 0 {
                format!("about {whole} million tokens")
            } else {
                format!("about {whole}.{decimal} million tokens")
            }
        }
    };
    format!("Today, {calls} {call} to Claude and {tokens}, on your Claude subscription.")
}

pub fn cut_off(minutes: u64) -> String {
    let unit = if minutes == 1 { "minute" } else { "minutes" };
    format!(
        "Claude Code was still working on this step after {minutes} {unit}, so Voice stopped it. Try again; if it happens again, try a smaller step."
    )
}

pub const STOPPED: &str = "Voice stopped Claude Code, as you asked.";

pub fn limit_damaged(path: &Path) -> String {
    format!(
        "The daily limit saved at {} can't be read, so Voice won't spend anything. Set it again with `voice limit set`, or on Connect Claude in the app.",
        path.display()
    )
}
pub const LIMIT_SUBSCRIPTION: &str = "Signed in with your Claude subscription, Voice has no daily limit: it stops for the day when Claude Code says your plan is nearly used up, and leaves the rest for you. The daily limit is for an Anthropic Console sign-in only.";
pub const LIMIT_SAVED_SUBSCRIPTION: &str = "Saved for an Anthropic Console sign-in. Signed in with your Claude subscription, Voice has no daily limit: it stops for the day when Claude Code says your plan is nearly used up, and leaves the rest for you.";

pub fn limit(cap: crate::ledger::Cap) -> String {
    match (cap.daily_limit(), cap.call_limit()) {
        (Some(daily), Some(call)) => format!(
            "Daily limit: about ${daily:.2} a day, and at most ${call:.2} for one step, as Claude Code estimates it."
        ),
        (None, Some(call)) => format!(
            "No daily limit, and at most ${call:.2} for one step, as Claude Code estimates it."
        ),
        (Some(daily), None) => format!(
            "Daily limit: about ${daily:.2} a day, and no separate limit for one step, as Claude Code estimates it."
        ),
        (None, None) => "No limit: Voice doesn't stop for the day or for one step.".into(),
    }
}

pub const NO_STATE_FOR_LIMIT: &str = "This assistant has no private folder yet, so there's nowhere to keep its limit. Run `voice consent agree` first.";

pub const SIGN_OUT_FILE_LEFT: &str = "Claude Code signed out, but its sign-in file is still in Voice's folder. Try signing out again.";
pub const SIGN_OUT_NOT_INSTALLED_FILE_LEFT: &str = "Claude Code isn't installed, so its sign-in file is still in Voice's folder. Install Claude Code, then sign out again.";
pub const SIGN_OUT_SUCCESS: &str = "Signed out of Claude Code in Voice.";
pub const SIGN_OUT_DURING_SIGN_IN: &str =
    "Wait for the sign-in to finish or cancel it, then sign out.";
pub const SIGN_IN_DURING_SIGN_OUT: &str = "Wait for the sign-out to finish, then sign in.";
pub const SIGN_OUT_BUSY: &str = "Voice is already signing out.";
pub const SIGN_OUT_FAILED: &str = "Claude Code didn't finish signing out. Try again.";
const KEY_HOW_ON_MAC: &str = "Make a key at console.anthropic.com, under API keys. Voice keeps it in this Mac's Keychain and gives it only to Claude Code. What Claude Code does with it is billed to your Console account.";
pub const KEY_HOW: &str = if cfg!(target_os = "macos") {
    KEY_HOW_ON_MAC
} else {
    "Make a key at console.anthropic.com, under API keys. Voice keeps it in this computer's keyring and gives it only to Claude Code. What Claude Code does with it is billed to your Console account."
};

pub const KEY_PROMPT: &str =
    "Paste your Anthropic Console API key, then press Return. It won't show on screen.";

pub const KEY_SHAPE: &str = "That doesn't look like an Anthropic Console API key. Copy it again from console.anthropic.com: it starts with sk-ant-.";

const KEY_NOT_KEPT_ON_MAC: &str = "Voice couldn't keep your key in this Mac's Keychain, so it isn't signed in. If the Keychain is locked, unlock it, then try again.";
pub const KEY_NOT_KEPT: &str = if cfg!(target_os = "macos") {
    KEY_NOT_KEPT_ON_MAC
} else {
    "Voice couldn't keep your key in this computer's keyring, so it isn't signed in. Check the keyring is running and unlocked, then try again."
};

const KEY_UNREADABLE_ON_MAC: &str = "Voice couldn't read your Anthropic Console API key from this Mac's Keychain. If the Keychain is locked, unlock it, then try again.";
pub const KEY_UNREADABLE: &str = if cfg!(target_os = "macos") {
    KEY_UNREADABLE_ON_MAC
} else {
    "Voice couldn't read your Anthropic Console API key from this computer's keyring. Check the keyring is running and unlocked, then try again."
};

const KEY_NOT_FORGOTTEN_ON_MAC: &str = "Voice couldn't remove your Anthropic Console API key from this Mac's Keychain, so it's still signed in. If the Keychain is locked, unlock it, then sign out again.";
pub const KEY_NOT_FORGOTTEN: &str = if cfg!(target_os = "macos") {
    KEY_NOT_FORGOTTEN_ON_MAC
} else {
    "Voice couldn't remove your Anthropic Console API key from this computer's keyring, so it's still signed in. Check the keyring is running and unlocked, then sign out again."
};

pub const KEY_REFUSED: &str = "Claude Code didn't accept that key, so Voice didn't keep it. Check you copied the whole key from console.anthropic.com, then try again.";

pub const KEY_INVALID: &str = "Claude Code says your Anthropic Console API key doesn't work. Sign out on Connect Claude, or run `voice claude sign-out`, then paste a new key.";

pub const CONSOLE_TAKES_KEY: &str = "On a Mac, Voice signs in with an Anthropic Console API key: paste it on Connect Claude, or run `voice claude sign-in`.";

/// The command for the sign-in this build offers on this platform.
pub fn sign_in_cli() -> &'static str {
    if crate::claude::starts(crate::claude::SignIn::Console) {
        "Run voice claude sign-in to sign in."
    } else if crate::claude::SUBSCRIPTION_OFFERED {
        "Run voice claude sign-in --subscription to sign in."
    } else {
        "Run voice claude sign-in to paste your Anthropic Console API key."
    }
}
pub const SIGN_IN_WAITING: &str =
    "Finish signing in on the page that opened in your browser. Voice carries on when you're done.";
pub const SIGN_IN_FAILED: &str = "Claude Code didn't finish signing in. Try again. If no sign-in page opened in your browser, check that this computer has a default browser.";
pub const SIGN_IN_TIMED_OUT: &str =
    "Signing in took more than 10 minutes, so Voice stopped waiting. Try again.";
pub const SIGN_IN_STOPPED: &str =
    "You stopped signing in, so Claude Code still isn't signed in for Voice.";
pub const PROFILE_FAILED: &str = "Voice couldn't set up its own Claude Code folder. Check there's space on this computer, then try again.";
/// The sign-in guidance this build can offer on this platform.
fn sign_in_once() -> &'static str {
    if crate::claude::starts(crate::claude::SignIn::Console) {
        ", so sign in once with an Anthropic Console account."
    } else if crate::claude::SUBSCRIPTION_OFFERED {
        ", so sign in once with your Claude subscription."
    } else {
        ", so sign in once with an Anthropic Console API key."
    }
}
/// Explain the separate sign-in for the Claude Code found on this computer.
pub fn signed_out_at(version: &str, program: &str) -> String {
    format!(
        "Claude Code {version} at {program} isn't signed in for Voice yet. Voice keeps a sign-in of its own, separate from the Claude app and from the Claude Code you use yourself{}",
        sign_in_once()
    )
}
pub fn shown_program(program: &Path, home: &Path) -> String {
    match program.strip_prefix(home) {
        Ok(rest) => Path::new("~").join(rest).display().to_string(),
        Err(_) => program.display().to_string(),
    }
}

/// Where a provider sends the data it receives, in words for people.
pub fn reach_words(reach: crate::provider::Reach) -> &'static str {
    match reach {
        crate::provider::Reach::OwnMachines => "your own machines",
        crate::provider::Reach::Anthropic => "Anthropic",
        crate::provider::Reach::ThirdParty => "another company",
    }
}
/// Explain why a source could not be sent to a provider.
pub fn kept_home(
    source: voice_core::ceilings::Source,
    ceiling: voice_core::ceilings::Ceiling,
    provider: &str,
    reach: crate::provider::Reach,
) -> String {
    if reach == crate::provider::Reach::ThirdParty
        && ceiling == voice_core::ceilings::Ceiling::AnyConsented
    {
        return format!(
            "Nothing was sent. This step uses {}, and the provider for this step, {provider}, sends what it's given to another company, which you haven't agreed to.",
            source.name()
        );
    }
    format!(
        "Nothing was sent. This step uses {}, which you keep {}, and the provider for this step, {provider}, sends what it's given to {}. To let it go there, run: voice ceilings set <assistant folder> {} {}",
        source.name(),
        ceiling.words(),
        reach_words(reach),
        source.id(),
        crate::guard::needed(reach).id()
    )
}

pub const SERVER_UNREACHABLE: &str = "Voice couldn't reach your model server. Check it's running and that its address is right (`voice self-hosted show`), then try again.";
pub const SERVER_NOT_THIS_COMPUTER: &str = "Nothing was sent. Your model server's address isn't this computer, and you haven't said to use your network. To use another computer on your own network, set it up again with --network.";
pub const SERVER_NOT_OWN: &str = "Nothing was sent. Your model server's address leads outside this computer and your own network, so Voice won't use it. Give it the address of a computer on your own network.";
pub const SERVER_TURN_FAILED: &str =
    "Your model server couldn't finish this step. Check it's running and answers, then try again.";
pub const SERVER_FAILED: &str = "Your model server couldn't finish this step. Check it answers you and has the model loaded, then try again.";
pub const SERVER_STOPPED: &str = "Voice stopped before asking your model server, as you asked.";
pub const BAD_SERVER_URL: &str = "A model server's address looks like http://192.168.1.20:11434 or http://localhost:1234: http or https, a computer's name or address, and a port, with nothing after it.";
pub const BAD_SERVER_MODEL: &str = "A model's name is letters and digits, and may have . _ - : / or @ in it, up to 128 in all, like qwen3:8b.";
pub const NO_STATE_FOR_SERVER: &str = "This assistant has no private folder yet, so there's nowhere to keep its model server. Run `voice consent agree` first.";
pub const NO_SERVER: &str = "No model server is set up for this assistant, so a step with data you keep on your own machines doesn't run.";
pub const SET_UP_SERVER_FIRST: &str = "No model server is set up for this assistant yet. Set one up with `voice self-hosted set`, then choose it.";
pub const NO_PROVIDER_CHOSEN: &str =
    "You haven't chosen, and this assistant has neither Claude Code nor a model server to use.";

pub fn provider_name(choice: voice_core::member::ProviderChoice) -> &'static str {
    match choice {
        voice_core::member::ProviderChoice::ClaudeCode => "Claude Code",
        voice_core::member::ProviderChoice::SelfHosted => "your model server",
        voice_core::member::ProviderChoice::Command => "your own command",
        voice_core::member::ProviderChoice::Hosted => "your hosted AI service",
    }
}

pub fn provider_shown(
    chosen: Option<voice_core::member::ProviderChoice>,
    in_use: Option<voice_core::member::ProviderChoice>,
) -> String {
    match (chosen, in_use) {
        (Some(_), Some(in_use)) => {
            format!(
                "This assistant uses {}, as you chose.",
                provider_name(in_use)
            )
        }
        (None, Some(in_use)) => format!(
            "You haven't chosen, so this assistant uses {}: Claude Code when it's on this computer, else your model server.",
            provider_name(in_use)
        ),
        (None, None) => NO_PROVIDER_CHOSEN.into(),
        (Some(chosen), None) => format!(
            "This assistant is set to use {}, but it isn't available.",
            provider_name(chosen)
        ),
    }
}

pub fn provider_saved(choice: voice_core::member::ProviderChoice) -> String {
    format!("Saved. This assistant now uses {}.", provider_name(choice))
}

pub const SELF_HOSTED_HINT: &str = "To run it without the data leaving your machines, set up a model server with `voice self-hosted set`.";
/// Every fixed sentence a model-server call can fail with, for callers that pass only known
/// sentences on to a person.
pub const SERVER_MESSAGES: [&str; 5] = [
    SERVER_UNREACHABLE,
    SERVER_NOT_OWN,
    SERVER_NOT_THIS_COMPUTER,
    SERVER_FAILED,
    SERVER_STOPPED,
];
pub const SERVER_CUT_OFF_START: &str = "Your model server was still working on this step after ";
pub fn server_cut_off(minutes: u64) -> String {
    let unit = if minutes == 1 { "minute" } else { "minutes" };
    format!(
        "Your model server was still working on this step after {minutes} {unit}, so Voice stopped waiting. Try again; if it happens again, try a smaller model or a smaller step."
    )
}
pub fn server_damaged(path: &Path) -> String {
    format!(
        "The model server settings saved at {} can't be read, so Voice won't use them. Set them again with `voice self-hosted set`, or remove them with `voice self-hosted off`.",
        path.display()
    )
}
pub fn no_model(model: &str) -> String {
    format!(
        "Your model server answers, but it doesn't list the model {model}. Load it on the server, or give the name the server lists."
    )
}
pub fn server(server: &crate::self_hosted::Server) -> String {
    if server.network() {
        format!(
            "Model server: {}, model {}, on your network. Steps with data you keep on your own machines go to it. Before each step Voice checks the address is on a private network, but it can't tell your network from someone else's: on other Wi-Fi, a stranger's computer could answer at the same address. Before you use other Wi-Fi, turn it off with voice self-hosted off.",
            server.url(),
            server.model()
        )
    } else {
        format!(
            "Model server: {}, model {}, on this computer. Steps with data you keep on your own machines go to it, and before each step Voice checks the address still leads to this computer.",
            server.url(),
            server.model()
        )
    }
}

pub const BAD_HOSTED_URL: &str = "A hosted AI service's address looks like https://api.example.com or https://api.example.com/openai: https, a computer's name, and an optional path, with nothing after it.";
pub const BAD_HOSTED_MODEL: &str = "A hosted model's name starts with a letter or digit, may contain . _ - : / or @, and is at most 128 characters; give the name your service lists.";
pub const HOSTED_NOT_HTTPS: &str = "Nothing was sent. A hosted AI service's address must start with https://, unless it's on this computer.";
pub const HOSTED_CONSENT: &str =
    "A hosted AI service gets your records, so Voice needs the date you agreed to send them there.";
pub const HOSTED_CONSENT_DATE: &str = "Voice couldn't read the date you agreed to use your hosted AI service; give a real date as YYYY-MM-DD.";
pub const HOSTED_NO_KEY: &str = "No key is saved for this assistant's hosted AI service. Save one with `voice provider hosted set`, then try again.";
pub const HOSTED_KEY_SHAPE: &str = "That key must be 1 to 1024 ASCII letters, digits or . _ ~ : + / = - characters; copy your hosted AI service's key again.";
pub const HOSTED_KEY_REFUSED: &str = "Your hosted AI service didn't accept the saved key. Check the key, save it again, then try again.";
pub const HOSTED_KEY_NOT_KEPT: &str = if cfg!(target_os = "macos") {
    "Voice couldn't keep your hosted AI service's key in this computer's Keychain; unlock the Keychain, then try again."
} else {
    "Voice couldn't keep your hosted AI service's key in this computer's keyring; check the keyring is running and unlocked, then try again."
};
pub const HOSTED_KEY_UNREADABLE: &str = if cfg!(target_os = "macos") {
    "Voice couldn't read your hosted AI service's key from this computer's Keychain; unlock the Keychain, then try again."
} else {
    "Voice couldn't read your hosted AI service's key from this computer's keyring; check the keyring is running and unlocked, then try again."
};
pub const HOSTED_KEY_NOT_FORGOTTEN: &str = if cfg!(target_os = "macos") {
    "Voice couldn't remove your hosted AI service's key from this computer's Keychain; unlock the Keychain, then try removing it again."
} else {
    "Voice couldn't remove your hosted AI service's key from this computer's keyring; check the keyring is running and unlocked, then try removing it again."
};
pub const HOSTED_UNREACHABLE: &str = "Voice couldn't reach your hosted AI service; check its address and your connection, then try again.";
pub const HOSTED_FAILED: &str = "Your hosted AI service couldn't finish this step; check it answers you and has the model available, then try again.";
pub const HOSTED_STOPPED: &str =
    "Voice stopped before asking your hosted AI service, as you asked.";
pub fn hosted_cut_off(minutes: u64) -> String {
    let unit = if minutes == 1 { "minute" } else { "minutes" };
    format!(
        "Your hosted AI service was still working on this step after {minutes} {unit}, so Voice stopped waiting; try again with a smaller step."
    )
}
pub fn hosted_no_model(model: &str) -> String {
    format!(
        "Your hosted AI service answers but doesn't list the model {model}; give the name the service lists."
    )
}
pub fn hosted_damaged(path: &Path) -> String {
    format!(
        "The hosted AI service settings saved at {} can't be read, so Voice won't use them; set them again with `voice provider hosted set`, or remove them with `voice provider hosted remove`.",
        path.display()
    )
}

pub const COMMAND_NOT_FOUND: &str = "Voice couldn't find an executable file for your command; check its path and permission to run.";
pub const COMMAND_PROGRAM_UNSAFE: &str = "Voice won't run your command from a place other people on this computer can change; move it somewhere only you can write to.";
pub const COMMAND_DOES_NOT_RUN: &str =
    "Voice couldn't start your command; check that it runs on this computer and try again.";
pub const COMMAND_STOPPED: &str =
    "Voice stopped your command as you asked; try again when you are ready.";
pub const COMMAND_TIMEOUT: &str =
    "Your command ran out of time; try a smaller step and run it again.";
pub const COMMAND_TOO_LONG: &str =
    "Your command's reply was too long; have it return a smaller answer and try again.";
pub const COMMAND_REFUSED: &str =
    "Your command refused this step; check what it can answer and try again.";
pub const COMMAND_FAILED: &str =
    "Your command couldn't finish this step; check that it works and try again.";
pub const COMMAND_BAD_REPLY: &str =
    "Voice couldn't read your command's reply; have it return the required JSON and try again.";
pub const COMMAND_THIRD_PARTY_CONSENT: &str = "A command that sends your records to another company needs the date you agreed to that, so Voice knows you chose it.";
pub const COMMAND_CONSENT_DATE: &str =
    "The date you agreed is a calendar date written like 2026-12-01.";
pub const COMMAND_CONSENT_OWN_MACHINES: &str = "A command that stays on your own machines doesn't take an agreement date. Remove it, or say the command sends to another company.";
pub const COMMAND_ARGV_COUNT: &str =
    "Give your command between 1 and 64 arguments, including its path.";
pub const COMMAND_PROGRAM_PATH: &str = "Give your command an absolute file path of at most 4096 bytes, without control characters, empty parts, dot parts or a trailing slash.";
pub const COMMAND_ARGUMENT: &str =
    "Keep each command argument within 4096 bytes and remove any null character.";
pub const COMMAND_ARGV_SIZE: &str =
    "Keep your command's path and arguments within 65536 bytes together.";
pub const COMMAND_ENV_COUNT: &str = "List at most 32 environment variable names for your command.";
pub const COMMAND_ENV_NAME: &str = "Use environment names of 1 to 128 uppercase letters, digits or underscores, starting with a letter or underscore.";
pub const COMMAND_ENV_DUPLICATE: &str = "List each environment variable name only once.";
pub const COMMAND_ENV_BASE: &str = "Leave HOME, PATH, USER, LOGNAME, LANG and TMPDIR out of your list because Voice passes HOME, PATH, USER, LOGNAME and LANG when set, and sets TMPDIR itself.";
pub const COMMAND_MODEL: &str = "Give your command a model name starting with a letter or digit, using only letters, digits or . _ - : / @, up to 128 bytes.";
pub const COMMAND_REACH: &str = "Set your command's reach to own-machines or third-party.";
pub const NO_COMMAND: &str = "No command is set up for this assistant.";
pub const NO_STATE_FOR_COMMAND: &str = "This assistant has no private folder yet, so there's nowhere to keep its command. Run `voice consent agree` first.";
pub const SET_UP_HOSTED_FIRST: &str = "No hosted AI service is set up for this assistant yet. Set one up with `voice provider hosted set`, then choose it.";
pub const SET_UP_COMMAND_FIRST: &str = "No command is set up for this assistant yet. Set one up with `voice provider command set`, then choose it.";
pub const COMMAND_AGREE_NEEDED: &str = "A command that sends your records to another company needs your agreement. Add --agree to say you chose that; Voice saves today's date with it.";
pub const COMMAND_CHOOSE_IT: &str =
    "This assistant doesn't use it yet. Choose it with `voice provider set`.";
pub const COMMAND_REMOVED: &str = "Removed. No command is set up for this assistant.";
pub const COMMAND_REMOVED_STILL_CHOSEN: &str = "This assistant is still set to use your own command, so its steps won't run until you set one up again or choose another AI with `voice provider set`.";
pub const COMMAND_NOT_TOOL_LESS: &str = "Voice can't make your command tool-less. It runs as you, with your files, so if it starts an AI agent that can use tools, what a step's records say could lead that agent to read or change your files. Use a command that only answers, or one that keeps its agent to a read-only sandbox.";
pub const COMMAND_HINT: &str =
    "To run it, choose an AI that keeps that data on your own machines with `voice provider set`.";
/// Every fixed sentence a command call can fail with, for callers that pass only known sentences on.
pub const COMMAND_MESSAGES: [&str; 9] = [
    COMMAND_NOT_FOUND,
    COMMAND_PROGRAM_UNSAFE,
    COMMAND_DOES_NOT_RUN,
    COMMAND_STOPPED,
    COMMAND_TIMEOUT,
    COMMAND_TOO_LONG,
    COMMAND_REFUSED,
    COMMAND_FAILED,
    COMMAND_BAD_REPLY,
];
/// A saved command in plain words: its argv, its reach, the variable names it gets, and the warning.
pub fn command(command: &crate::command::OwnCommand) -> String {
    let argv = serde_json::to_string(command.argv()).expect("strings serialize");
    let mut lines = vec![format!("Your command: {argv}, model {}.", command.model())];
    lines.push(match (command.reach(), command.consented_on()) {
        (crate::provider::Reach::ThirdParty, Some(date)) => format!("You said it sends records to another company, and you agreed on {date}, so only steps with data you allow to go to other companies go to it."),
        _ => "You said it stays on your own machines, so steps with data you keep on your own machines can go to it. Voice can't check where it sends things: if it reaches any company's service, set it again with --reach third-party.".into(),
    });
    if !command.env().is_empty() {
        lines.push(format!(
            "Voice passes it these environment variables when they're set: {}. Keep secrets there, never in its arguments, which other programs on this computer can see while it runs.",
            command.env().join(", ")
        ));
    }
    lines.push(COMMAND_NOT_TOOL_LESS.into());
    lines.join("\n")
}
pub fn command_damaged(path: &Path) -> String {
    format!(
        "The command settings saved at {} can't be read; set them again or remove that settings file.",
        path.display()
    )
}

pub const WINDOW_RANGE: &str =
    "The calendar window goes from 0 to 31 days back and from 1 to 92 days ahead.";
pub const AUDIT_LAST: &str = "Show between 1 and 1,000 entries.";
pub const AUDIT_STEP: &str = "A step name starts with a lowercase letter and uses only lowercase letters, digits and dashes, from 1 to 32 characters.";
pub const NO_STATE_FOR_GRANTS: &str =
    "This assistant has no private state yet. Build it once, then give permission.";
pub const GRANT_NOT_LOGGED: &str = "Voice couldn't log this, so it took back every permission for this assistant. Give permission again once there's space on this computer.";
pub const AUDIT_OLDER: &str = "Older entries aren't shown.";
pub fn grants_damaged(path: &Path) -> String {
    format!(
        "{} is damaged, so Voice reads nothing it needs permission for. Delete it and give permission again.",
        path.display()
    )
}
pub fn no_grant(capability: crate::grants::Capability) -> String {
    format!(
        "Voice doesn't have your permission to {} for this assistant.",
        capability.words()
    )
}
pub fn typed_name(name: &str) -> String {
    let mut chars = name.chars();
    let mut shown: String = chars
        .by_ref()
        .take(64)
        .map(|c| {
            if voice_ingest::text::hidden(c) {
                ' '
            } else {
                c
            }
        })
        .collect();
    if chars.next().is_some() {
        shown.push('…');
    }
    shown
}
pub fn unknown_capability(id: &str) -> String {
    let id = typed_name(id);
    let ids = crate::grants::Capability::ALL
        .map(|cap| cap.id())
        .join(", ");
    format!("{id} isn't something Voice can be given permission for. It can be given: {ids}.")
}
pub fn grant_window(window: crate::grants::Window) -> String {
    let past = match window.past_days() {
        0 => "from today".into(),
        1 => "from 1 day back".into(),
        n => format!("from {n} days back"),
    };
    let next = window.next_days();
    let unit = if next == 1 { "day" } else { "days" };
    format!("{past} to {next} {unit} ahead")
}
pub fn grant_shown(
    capability: crate::grants::Capability,
    grant: Option<&crate::grants::Grant>,
) -> String {
    let id = capability.id();
    let words = capability.words();
    match grant {
        Some(grant) => format!(
            "{id}\ton\t{words}, {}, given {}",
            grant_window(grant.window),
            grant.given_on
        ),
        None => format!("{id}\toff\t{words}"),
    }
}
pub fn grant_given(name: &str, grant: &crate::grants::Grant) -> String {
    format!(
        "Voice may now {} for {name}, {}.",
        grant.capability.words(),
        grant_window(grant.window)
    )
}
pub fn grant_revoked(name: &str, capability: crate::grants::Capability, changed: bool) -> String {
    let words = capability.words();
    if changed {
        format!("Voice may no longer {words} for {name}.")
    } else {
        format!("Voice didn't have permission to {words} for {name}, so nothing changed.")
    }
}
pub fn audit_entry(entry: &crate::grants::Entry) -> String {
    use crate::grants::{Event, Reason};
    let what = match &entry.event {
        Event::Grant { capability, window } => {
            format!("given: {}, {}", capability.words(), grant_window(*window))
        }
        Event::Revoke { capability } => format!("taken back: {}", capability.words()),
        Event::Read {
            capability,
            step,
            items,
        } => {
            let unit = if *items == 1 { "item" } else { "items" };
            format!("read: {}, {items} {unit}, for {step}", capability.words())
        }
        Event::Refused {
            capability,
            step,
            reason,
        } => {
            let reason = match reason {
                Reason::NoGrant => "no permission",
                Reason::Damaged => "the permissions file is damaged",
            };
            format!("refused: {}, for {step}, {reason}", capability.words())
        }
    };
    format!("{} UTC  {what}", entry.at[..16].replace('T', " "))
}
pub fn audit_unreadable(count: usize) -> String {
    let unit = if count == 1 { "entry" } else { "entries" };
    format!("{count} {unit} couldn't be read.")
}
pub fn audit_empty(name: &str) -> String {
    format!("Nothing has been logged for {name} yet.")
}

pub const MAC_ONLY: &str = if cfg!(target_os = "linux") {
    "Voice runs Claude Code only inside a sandbox, and its sandbox for Linux isn't ready yet, so for now it works on a Mac only."
} else {
    "Voice runs Claude Code inside the Mac's own sandbox, so for now it works on a Mac only."
};
pub const BWRAP_MISSING: &str = "Voice runs Claude Code inside a sandbox, and the program it uses for that on Linux, bubblewrap, isn't installed on this computer. Install it (on Ubuntu, run: sudo apt install bubblewrap), then try again.";
pub const NOT_NATIVE: &str = "This Claude Code is an older kind that runs as a script, which Voice can't run inside its sandbox. Install the current Claude Code (https://code.claude.com/docs/en/setup), then try again.";
pub const MASKS_FAILED: &str = "Voice couldn't check its Claude Code folders for password and key files, so it didn't start Claude Code. Try again.";
pub const DENIED_LINK: &str = "Voice found a link named like a password or key file in its Claude Code folders, so it didn't start Claude Code. Nothing was opened through the link.";
pub const DENIED_FOLDER: &str = "Voice won't run Claude Code in a folder whose name is kept for passwords or keys. Choose another folder.";
pub const LANDLOCK_MISSING: &str = "Voice keeps Claude Code from starting other programs with a Linux feature called Landlock, and it is turned off or missing on this computer, so Voice didn't start Claude Code. Ubuntu 24.04 and newer have it turned on.";
pub const STARTER_MISSING: &str = "Part of Voice is missing (voice-sandbox-start, which starts Claude Code inside its sandbox), so Voice didn't start Claude Code. Install Voice again, then try again.";
pub const RUN_FOLDER_FAILED: &str = "Voice couldn't set up a folder for Claude Code to work in. Check there's space on this computer, then try again.";
pub const PROXY_FAILED: &str = "Voice couldn't open the private connection Claude Code uses to reach Claude. Try again; if it keeps happening, restart this computer.";

pub const READER_SOURCE: &str = "Voice can't read one of the places you chose. Check it's still there and isn't a password or key file, then try again.";
pub const READER_FOLDER: &str =
    "Voice couldn't open this assistant's own folders. Close Voice and open it again.";

#[cfg(test)]
mod calendar_text_tests {
    #[test]
    fn typed_names_replace_hidden_characters() {
        for c in [
            '\u{061c}', '\u{200b}', '\u{200c}', '\u{200d}', '\u{2060}', '\u{2061}', '\u{2062}',
            '\u{2063}', '\u{2064}', '\u{206a}', '\u{206b}', '\u{206c}', '\u{206d}', '\u{206e}',
            '\u{206f}', '\u{feff}',
        ] {
            assert_eq!(
                super::typed_name(&format!("Team{c}planning")),
                "Team planning",
                "{c:?}"
            );
        }
    }
}

#[cfg(test)]
mod usage_tests {
    #[test]
    fn usage_reports_calls_and_rounded_tokens_without_dollars() {
        for (calls, tokens, expected) in [
            (
                0,
                0,
                "Today, no calls to Claude yet, on your Claude subscription.",
            ),
            (
                1,
                1,
                "Today, 1 call to Claude and 1 token, on your Claude subscription.",
            ),
            (
                2,
                850,
                "Today, 2 calls to Claude and 850 tokens, on your Claude subscription.",
            ),
            (
                3,
                1000,
                "Today, 3 calls to Claude and about 1 thousand tokens, on your Claude subscription.",
            ),
            (
                11,
                342_310,
                "Today, 11 calls to Claude and about 342 thousand tokens, on your Claude subscription.",
            ),
            (
                4,
                999_499,
                "Today, 4 calls to Claude and about 999 thousand tokens, on your Claude subscription.",
            ),
            (
                5,
                999_600,
                "Today, 5 calls to Claude and about 1 million tokens, on your Claude subscription.",
            ),
            (
                40,
                1_240_000,
                "Today, 40 calls to Claude and about 1.2 million tokens, on your Claude subscription.",
            ),
            (
                41,
                1_250_000,
                "Today, 41 calls to Claude and about 1.3 million tokens, on your Claude subscription.",
            ),
            (
                60,
                12_000_000,
                "Today, 60 calls to Claude and about 12 million tokens, on your Claude subscription.",
            ),
            (
                1,
                0,
                "Today, 1 call to Claude and 0 tokens, on your Claude subscription.",
            ),
            (
                1,
                999_500,
                "Today, 1 call to Claude and about 1 million tokens, on your Claude subscription.",
            ),
        ] {
            assert_eq!(
                super::usage(crate::ledger::Used { calls, tokens }),
                expected
            );
        }
    }
}

#[cfg(test)]
mod sentence_tests {
    #[test]
    fn sentence_start_uppercases_only_the_first_character() {
        assert_eq!(
            super::sentence_start("your model server"),
            "Your model server"
        );
        assert_eq!(super::sentence_start("Claude"), "Claude");
        assert_eq!(super::sentence_start("écho MODEL"), "Écho MODEL");
        assert_eq!(super::sentence_start(""), "");
    }
}
