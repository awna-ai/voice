use clap::{CommandFactory, Subcommand, error::ErrorKind};
use std::process::ExitCode;
use voice_api::{dto, roles};
use voice_core::error::{Error, Result};

#[derive(Subcommand)]
pub enum RolesCommand {
    /// Show the roles, shared skills and their check
    List {
        slug: String,
        #[arg(long)]
        json: bool,
    },
    /// Suggest roles without saving them
    Suggest {
        slug: String,
        #[arg(long)]
        json: bool,
    },
    /// Save one roles request supplied as JSON on stdin, without its slug
    Save {
        slug: String,
        #[arg(long, required = true)]
        stdin: bool,
    },
    /// Read a role's taste (--json includes its version), or reveal its file
    Taste {
        slug: String,
        id: String,
        #[arg(long)]
        show: bool,
        #[arg(long, conflicts_with = "show")]
        json: bool,
    },
}

pub fn run(command: RolesCommand) -> Result<ExitCode> {
    let home = super::home()?;
    let failure = |failure: dto::Failure| Error::Invalid(failure.message);
    let (view, json) = match command {
        RolesCommand::List { slug, json } => (
            roles::roles_in(&home, dto::SlugRequest { slug }).map_err(failure)?,
            json,
        ),
        RolesCommand::Suggest { slug, json } => (
            roles::suggest_roles_in(&home, dto::SlugRequest { slug }).map_err(failure)?,
            json,
        ),
        RolesCommand::Save { slug, stdin: _ } => {
            let cli = super::Cli::command();
            let command = cli
                .find_subcommand("roles")
                .unwrap()
                .find_subcommand("save")
                .unwrap()
                .clone()
                .bin_name("voice roles save");
            let mut input: serde_json::Map<String, serde_json::Value> =
                super::stdin_json::read(&command);
            if input.insert("slug".into(), slug.into()).is_some() {
                command
                    .clone()
                    .error(
                        ErrorKind::ValueValidation,
                        "--stdin must omit slug; pass it as an argument",
                    )
                    .exit();
            }
            let request: dto::SaveRolesRequest = serde_json::from_value(input.into())
                .unwrap_or_else(|error| {
                    command
                        .clone()
                        .error(
                            ErrorKind::ValueValidation,
                            format!("--stdin needs one SaveRolesRequest object: {error}"),
                        )
                        .exit()
                });
            (
                roles::save_roles_in(&home, request).map_err(failure)?,
                false,
            )
        }
        RolesCommand::Taste {
            slug,
            id,
            show,
            json,
        } => {
            let request = dto::TasteRequest { slug, id };
            if show {
                roles::show_taste_file(request).map_err(failure)?;
            } else {
                let taste = roles::read_taste_in(&home, request).map_err(failure)?;
                if json {
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&taste).expect("serializable taste")
                    );
                } else {
                    print!("{}", taste.text);
                }
            }
            return Ok(ExitCode::SUCCESS);
        }
    };
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&view).expect("serializable roles")
        );
    } else {
        for role in &view.roles {
            println!(
                "{}\t{}\t{}\t{}",
                role.id,
                role.label,
                role.kinds.join(", "),
                role.skills.join(", ")
            );
        }
        for shared in &view.shared {
            println!("shared\t{}\t{}", shared.skill, shared.reason);
        }
        println!("{}", roles::roles_check_text(&view));
    }
    Ok(ExitCode::SUCCESS)
}
