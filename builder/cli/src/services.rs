//! List Voice's background services and control its app host.
use clap::Subcommand;
use std::{fs, path::PathBuf, process::ExitCode, time::Duration};
use voice_api::{
    dto::Failure,
    services::{self, Started, Stopped, System},
};
use voice_core::error::Result;

#[derive(Subcommand)]
pub(crate) enum ServicesCommand {
    /// Write the file that lets other apps list Voice's background services
    Install,
    /// Remove that file
    Uninstall,
}
#[derive(Subcommand)]
pub(crate) enum ServiceCommand {
    /// Open Voice without showing its window
    Start,
    /// Quit Voice
    Stop,
}
fn voice() -> std::result::Result<PathBuf, Failure> {
    std::env::current_exe()
        .and_then(fs::canonicalize)
        .map_err(|_| Failure {
            message: "Voice couldn't find its own command. Install Voice again, then try again."
                .into(),
        })
}
fn home() -> std::result::Result<PathBuf, Failure> {
    std::env::var_os("HOME")
        .filter(|home| !home.is_empty())
        .map(PathBuf::from)
        .ok_or_else(|| Failure {
            message: "Voice couldn't find your home folder.".into(),
        })
}
fn finish(result: std::result::Result<(), Failure>) -> Result<ExitCode> {
    match result {
        Ok(()) => Ok(ExitCode::SUCCESS),
        Err(error) => {
            eprintln!("{}", error.message);
            Ok(ExitCode::FAILURE)
        }
    }
}
pub(crate) fn run(json: bool, command: Option<ServicesCommand>) -> Result<ExitCode> {
    finish((|| {
        let voice = voice()?;
        let home = home()?;
        match command {
            Some(ServicesCommand::Install) => {
                let path = services::install_in(&home, &voice)?;
                let shown = path.strip_prefix(&home).unwrap_or(&path);
                println!(
                    "Other apps can now list Voice's background services: ~/{}",
                    shown.display()
                );
            }
            Some(ServicesCommand::Uninstall) => {
                if services::uninstall_in(&home)? {
                    println!("Removed Voice's services file.");
                } else {
                    println!("Voice's services file wasn't there.");
                }
            }
            None => {
                let app = services::app_of(&voice);
                let rows = services::rows(
                    &voice,
                    services::host_running(&System, app.as_ref()),
                    voice_api::weekly::paused_in(&home),
                );
                if json {
                    let text = serde_json::to_string(&rows).map_err(|_| Failure {
                        message: "Voice couldn't list its background services. Try again.".into(),
                    })?;
                    println!("{text}");
                } else {
                    for row in rows.services {
                        println!("{}: {}", row.name, row.state);
                    }
                }
            }
        }
        Ok(())
    })())
}
pub(crate) fn service(command: ServiceCommand) -> Result<ExitCode> {
    finish((|| {
        let app = services::app_of(&voice()?).ok_or_else(|| Failure {
            message: "This voice isn't inside Voice's app, so it can't start or stop Voice. Use the one in Voice.app/Contents/MacOS.".into(),
        })?;
        let sentence = match command {
            ServiceCommand::Start => match services::start_with(&System, &app)? {
                Started::AlreadyRunning => "Voice is already running.",
                Started::Started => "Voice is running in the background.",
            },
            ServiceCommand::Stop => match services::stop_with(
                &System,
                &app,
                Duration::from_secs(10),
                Duration::from_millis(100),
            )? {
                Stopped::NotRunning => "Voice isn't running.",
                Stopped::Stopped => "Voice has quit.",
            },
        };
        println!("{sentence}");
        Ok(())
    })())
}
