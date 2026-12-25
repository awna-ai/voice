//! Runs first inside Voice's Linux sandbox (VL1.3c): closes every inherited descriptor from 3 up,
//! lets only the named programs start, then becomes the program. See `sandbox::start`.
#![cfg_attr(not(test), deny(clippy::disallowed_methods))]

fn main() {
    #[cfg(target_os = "linux")]
    {
        let arguments: Vec<_> = std::env::args_os().skip(1).collect();
        let error = voice_agent::sandbox::start(&arguments);
        eprintln!("voice-sandbox-start: {error}");
    }
    #[cfg(not(target_os = "linux"))]
    eprintln!("voice-sandbox-start: Voice's sandbox starter runs only on Linux");
    std::process::exit(126);
}
