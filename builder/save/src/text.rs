pub const CHOICE_GITHUB: &str = "Save it to a private GitHub repo";
pub const CHOICE_LOCAL: &str = "Keep it on this computer only";
pub fn choice_existing(shown: &str) -> String {
    format!("Save it in {shown}, with the rest of your AI setup")
}
pub const NO_GITHUB_ACCOUNT: &str = "No GitHub account? A free one keeps a backup of your assistant: https://github.com/signup. Or keep it on this computer only.";
pub fn sign_in_prompt(uri: &str, code: &str) -> String {
    format!("Go to {uri} and enter this code: {code}")
}
pub const SIGN_IN_WAITING: &str = "Waiting for you to approve Voice on GitHub…";
pub fn signed_in(login: &str) -> String {
    format!("Signed in to GitHub as {login}.")
}
pub const SIGNED_OUT: &str = "Signed out of GitHub on this computer. To remove Voice's access completely, open Settings on GitHub, then Applications, then Authorized OAuth Apps.";
pub const NOT_SET_UP: &str = "GitHub sign-in isn't set up in this copy of Voice yet. You can keep your assistant on this computer only for now.";
pub const SIGN_IN_CANCELLED: &str = "GitHub sign-in was cancelled. Nothing was changed.";
pub const SIGN_IN_EXPIRED: &str =
    "The GitHub code ran out before it was used. Start signing in again for a new code.";
const SIGN_IN_FAILED: (&str, &str) = (
    "GitHub sign-in didn't work (GitHub said: ",
    "). Try again later, or keep your assistant on this computer only.",
);
pub fn sign_in_failed(code: &str) -> String {
    let (prefix, suffix) = SIGN_IN_FAILED;
    format!("{prefix}{code}{suffix}")
}
pub const SIGN_IN_FIRST: &str = "Sign in to GitHub first.";
pub const NO_REPO_PERMISSION: &str = "GitHub didn't give Voice permission to make private repos, so it can't save there. Sign in again and allow it, or keep your assistant on this computer only.";
const REPO_PUBLIC: (&str, &str) = (
    "",
    " is public, so anyone could read your assistant. Voice won't save it there. Make the repo private on GitHub, or keep your assistant on this computer only.",
);
pub fn repo_public(full: &str) -> String {
    let (prefix, suffix) = REPO_PUBLIC;
    format!("{prefix}{full}{suffix}")
}
const REPO_UNCONFIRMED: (&str, &str) = (
    "Voice couldn't confirm that ",
    " is private, so it didn't save there. Check that you're signed in to the GitHub account that owns it.",
);
pub fn repo_unconfirmed(full: &str) -> String {
    let (prefix, suffix) = REPO_UNCONFIRMED;
    format!("{prefix}{full}{suffix}")
}
pub const NOT_ON_GITHUB: &str = "This repo isn't on GitHub. Voice can only check that GitHub repos are private, so it won't save there. Keep your assistant on this computer only, or save it to a private GitHub repo.";
const REPO_NAME_TAKEN: (&str, &str) = (
    "GitHub wouldn't make a repo called ",
    ". You may already have one with that name: pick another.",
);
pub fn repo_name_taken(name: &str) -> String {
    let (prefix, suffix) = REPO_NAME_TAKEN;
    format!("{prefix}{name}{suffix}")
}
pub const BAD_REPO_NAME: &str =
    "A repo name can use letters, numbers, dots, dashes and underscores, up to 100 characters.";
pub const NOT_OFFERED: &str = "Voice can save only to a GitHub repo it found around your AI setup.";
pub const CHOOSE_FIRST: &str = "Choose where to save your assistant first.";
pub const KEPT_LOCAL: &str =
    "Your assistant is kept on this computer only, so there's nothing to send.";
const PRIVACY_HITS: (&str, &str) = (
    "The privacy check found something private, so nothing was sent. Look at: ",
    "",
);
pub fn privacy_hits(places: &str) -> String {
    let (prefix, suffix) = PRIVACY_HITS;
    format!("{prefix}{places}{suffix}")
}
const LINKS_IN_FOLDER: (&str, &str) = (
    "Voice won't save a folder that holds links to other places: ",
    "",
);
pub fn links_in_folder(rel: &str) -> String {
    let (prefix, suffix) = LINKS_IN_FOLDER;
    format!("{prefix}{rel}{suffix}")
}
pub const COMPARTMENTS_ONLY_HERE: &str = "This assistant's compartment map is set only in private.json on this computer, so your other computers would still send their history. Add \"compartments\": true to member.json, then save again.";
pub const COMPARTMENTS_IN_MEMBER: &str = "member.json holds this assistant's compartment map itself, and saving it would put the names of its fenced folders in the saved copy, so Voice won't save this folder. Move the map into its own file outside the assistant's folder, point private.json at it, and put \"compartments\": true in member.json.";
pub const COMPARTMENTS_PATH_UNCLEAR: &str = "Voice can't tell where this assistant's compartment map is, so it won't save this folder. Write the map's path in private.json starting with / or ~/, then save again.";
const COMPARTMENT_MAP_IN_FOLDER: (&str, &str) = (
    "",
    " is this assistant's compartment map, and saving it would put the names of its fenced folders in the saved copy, so Voice won't save this folder. Move it out of the assistant's folder, point private.json at it, put \"compartments\": true in member.json, then save again.",
);
pub fn compartment_map_in_folder(rel: &str) -> String {
    let (prefix, suffix) = COMPARTMENT_MAP_IN_FOLDER;
    format!("{prefix}{rel}{suffix}")
}
pub fn saved_github(full: &str) -> String {
    format!("Saved to {full} on GitHub.")
}
pub fn saved_existing(shown: &str, branch: &str) -> String {
    format!("Saved to {shown}, on the branch {branch}.")
}
pub const UP_TO_DATE: &str = "Nothing had changed, so the saved copy was already up to date.";
pub const NEEDS_GIT: &str = needs_git(cfg!(target_os = "macos"));
pub const fn needs_git(macos: bool) -> &'static str {
    if macos {
        "Voice needs Git, which this computer doesn't have yet. To get it, open the Terminal app and type: xcode-select --install"
    } else {
        "Voice needs Git, which this computer doesn't have yet. You can get it from https://git-scm.com/downloads, then try again."
    }
}
pub const GIT_TOO_OLD: &str = "Voice needs Git 2.32 or later. Update Git, then try again.";
const PUSH_FAILED: (&str, &str) = ("GitHub didn't take the save: ", "");
pub fn push_failed(detail: &str) -> String {
    let (prefix, suffix) = PUSH_FAILED;
    format!("{prefix}{detail}{suffix}")
}
pub const NO_SAFE_STORE: &str = "Voice couldn't find a safe place on this computer to keep your GitHub sign-in, so it can't save to GitHub here. On Linux, that safe place is a keyring app such as GNOME Keyring or KDE Wallet: start one, then try again. Or keep your assistant on this computer only.";
pub const KEYCHAIN_FAILED: &str = "Voice couldn't use this computer's password store, so it didn't keep your GitHub sign-in. If the store is locked, unlock it, then try again. Or keep your assistant on this computer only.";
pub const GITHUB_UNREACHABLE: &str =
    "Voice couldn't reach GitHub. Check the internet connection, then try again.";
pub const CHOSE_LOCAL: &str = "Your assistant will be kept on this computer only.";
pub fn chose_existing(shown: &str) -> String {
    format!("Your assistant will be saved in {shown}.")
}
pub fn chose_github(full: &str) -> String {
    format!("Your assistant will be saved to {full} on GitHub, a private repo.")
}

const BRANCH_IN_USE: (&str, &str) = (
    "The branch ",
    " is open in your repo right now, so Voice didn't save. Switch to another branch, then try again.",
);
pub fn branch_in_use(branch: &str) -> String {
    let (prefix, suffix) = BRANCH_IN_USE;
    format!("{prefix}{branch}{suffix}")
}

/// Whether a failure is one of the save crate's sentences.
pub fn is_said(message: &str) -> bool {
    if message.contains(['\n', '\r']) {
        return false;
    }
    [
        NOT_SET_UP,
        SIGN_IN_CANCELLED,
        SIGN_IN_EXPIRED,
        SIGN_IN_FIRST,
        NO_REPO_PERMISSION,
        NOT_ON_GITHUB,
        BAD_REPO_NAME,
        NOT_OFFERED,
        CHOOSE_FIRST,
        NEEDS_GIT,
        GIT_TOO_OLD,
        NO_SAFE_STORE,
        KEYCHAIN_FAILED,
        GITHUB_UNREACHABLE,
        COMPARTMENTS_ONLY_HERE,
        COMPARTMENTS_IN_MEMBER,
        COMPARTMENTS_PATH_UNCLEAR,
    ]
    .contains(&message)
        || (message.starts_with("Voice saves ")
            && message.ends_with(". This computer takes each new version instead."))
        || (message.starts_with("The saved copy in ")
            && (message.ends_with(", so Voice opened nothing.")
                || message.ends_with(", so it opened nothing.")))
        || (message.starts_with("~/.claude/state/")
            && message.ends_with("Move that folder somewhere else, then try again."))
        || (message.starts_with("Voice found no assistant called ")
            && message.ends_with(", so it opened nothing."))
        || (message.starts_with("This computer saves ") && message.ends_with(", so there's no newer version to take here."))
        || (message.contains(" in ") && message.ends_with("'s folder changed on this computer, so Voice took nothing. Put it back as it was, or move it somewhere else, then try again."))
        || (message.starts_with("The copy saved in ") && message.ends_with(" doesn't build on the version on this computer, so Voice took nothing."))
        || message.starts_with("Voice couldn't fetch the saved copy: ")
        || [
            SIGN_IN_FAILED,
            REPO_PUBLIC,
            REPO_UNCONFIRMED,
            REPO_NAME_TAKEN,
            PRIVACY_HITS,
            LINKS_IN_FOLDER,
            COMPARTMENT_MAP_IN_FOLDER,
            PUSH_FAILED,
            BRANCH_IN_USE,
        ]
        .iter()
        .any(|(prefix, suffix)| {
            message.len() > prefix.len() + suffix.len()
                && message.starts_with(prefix)
                && message.ends_with(suffix)
        })
}

pub fn denied_in_folder(rel: &str) -> String {
    format!(
        "{rel} is a kind of file that holds passwords or keys, so Voice won't save this folder. Move it out of the assistant's folder, then save again."
    )
}

pub fn member_computer(name: &str, builder: Option<&str>) -> String {
    match builder {
        Some(builder) => format!(
            "Voice saves {name} only from {builder}, the computer that builds {name}. This computer takes each new version instead."
        ),
        None => format!(
            "Voice saves {name} only from the computer that builds {name}, the one that first saved {name} to GitHub. This computer takes each new version instead."
        ),
    }
}
pub fn fetch_failed(detail: &str) -> String {
    format!("Voice couldn't fetch the saved copy: {detail}")
}
pub fn saved_copy_refused(full: &str, rel: &str) -> String {
    format!(
        "The saved copy in {full} holds {rel}, which Voice doesn't open (a link, a private file or something that isn't a plain file), so it opened nothing."
    )
}
pub fn saved_copy_large(full: &str) -> String {
    format!(
        "The saved copy in {full} is bigger than an assistant should be, so Voice opened nothing."
    )
}
pub fn saved_copy_private(full: &str, places: &str) -> String {
    format!(
        "The saved copy in {full} holds things that look private ({places}), so Voice opened nothing."
    )
}
pub fn state_in_use(slug: &str) -> String {
    format!(
        "~/.claude/state/{slug}/ already holds a saved copy's files, so Voice opened nothing. Move that folder somewhere else, then try again."
    )
}

pub fn saved_copy_missing(full: &str, slug: &str) -> String {
    format!("Voice found no assistant called {slug} in {full}, so it opened nothing.")
}
pub fn saved_copy_unusable(full: &str) -> String {
    format!("The saved copy in {full} has a member.json Voice can't use, so it opened nothing.")
}

fn plain(value: &str) -> String {
    value.chars().filter(|c| !c.is_control()).collect()
}
pub fn not_a_member(name: &str) -> String {
    format!(
        "This computer saves {}, so there's no newer version to take here.",
        plain(name)
    )
}
pub fn changed_here(name: &str, rel: &str) -> String {
    format!(
        "{} in {}'s folder changed on this computer, so Voice took nothing. Put it back as it was, or move it somewhere else, then try again.",
        plain(rel),
        plain(name)
    )
}
pub fn not_newer(full: &str) -> String {
    format!(
        "The copy saved in {} doesn't build on the version on this computer, so Voice took nothing.",
        plain(full)
    )
}
