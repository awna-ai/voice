//! What Voice does when its window closes and when its Dock icon is clicked (RU2.1): on macOS the main window
//! hides and Voice keeps running; elsewhere closing it quits, since nothing would bring it back.

pub const MAIN_WINDOW: &str = "main";
pub const BACKGROUND_ARG: &str = "--background";

/// Voice opens without its window only when it keeps running in the background, since elsewhere
/// nothing could show the window again.
pub fn shows_window_at_launch<I, S>(args: I, keeps_running: bool) -> bool
where
    I: IntoIterator<Item = S>,
    S: AsRef<std::ffi::OsStr>,
{
    !keeps_running
        || !args
            .into_iter()
            .skip(1)
            .any(|arg| arg.as_ref() == BACKGROUND_ARG)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseAction {
    Hide,
    Close,
}

pub fn on_close_requested(label: &str, keeps_running: bool) -> CloseAction {
    if keeps_running && label == MAIN_WINDOW {
        CloseAction::Hide
    } else {
        CloseAction::Close
    }
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn show_main_on_reopen(has_visible_windows: bool) -> bool {
    !has_visible_windows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn launch_without_args_shows_window() {
        assert!(shows_window_at_launch(std::iter::empty::<&str>(), true));
    }

    #[test]
    fn background_launch_hides_window_when_voice_keeps_running() {
        assert!(!shows_window_at_launch(["voice", "--background"], true));
    }

    #[test]
    fn background_launch_shows_window_when_voice_cannot_keep_running() {
        assert!(shows_window_at_launch(["voice", "--background"], false));
    }

    #[test]
    fn program_name_is_not_a_background_arg() {
        assert!(shows_window_at_launch(["--background"], true));
    }

    #[test]
    fn near_misses_are_not_background_args() {
        for arg in ["--background=1", "--BACKGROUND"] {
            assert!(shows_window_at_launch(["voice", arg], true));
        }
    }

    #[test]
    fn main_hides_when_voice_keeps_running() {
        assert_eq!(on_close_requested(MAIN_WINDOW, true), CloseAction::Hide);
    }

    #[test]
    fn main_closes_when_voice_does_not_keep_running() {
        assert_eq!(on_close_requested(MAIN_WINDOW, false), CloseAction::Close);
    }

    #[test]
    fn other_windows_close_even_when_voice_keeps_running() {
        assert_eq!(on_close_requested("other", true), CloseAction::Close);
        assert_eq!(on_close_requested("other", false), CloseAction::Close);
    }

    #[test]
    fn reopen_shows_main_when_no_window_is_visible() {
        assert!(show_main_on_reopen(false));
    }

    #[test]
    fn reopen_leaves_visible_windows_alone() {
        assert!(!show_main_on_reopen(true));
    }
}
