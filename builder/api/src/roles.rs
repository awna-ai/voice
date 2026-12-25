//! The assistant's roles and their shared taste files.
use crate::{
    assistants::{failure, home, listed, opener_args},
    dto,
    history::{busy, has_compartment_map},
    roles_files::Files,
};
use sha2::{Digest, Sha256};
use std::{
    path::{Path, PathBuf},
    process::Command,
};
use voice_core::{
    error::Error,
    facets::{self, FacetMap},
    member::Member,
};
use voice_ingest::private;
use voice_save::record::{self, Role, SaveRecord};

#[path = "roles_check.rs"]
mod checks;
#[path = "roles_edit.rs"]
mod edit;

type Result<T> = std::result::Result<T, dto::Failure>;
const READ: &str = "Voice couldn't read these roles. Make sure facets.json and the role taste files are plain files, and facets is a plain folder, then try again.";
const WRITE: &str =
    "Voice couldn't save these roles. Check there's space on this computer, then try again.";
const TASTE: &str = "Voice couldn't read that role's taste. Choose a plain UTF-8 file of at most 64 KiB, without NUL characters.";

struct Current {
    member: Member,
    dir: PathBuf,
    files: Files,
    map: Option<FacetMap>,
    kinds: Vec<String>,
    version: String,
    not_editable: Option<String>,
    _lock: private::StateLock,
}
impl Current {
    fn load(home: &Path, slug: &str) -> Result<Self> {
        let found = listed(home, slug)?;
        let lock = private::lock_state(home, &found.member.slug).map_err(|error| match error {
            Error::Invalid(text) if text == private::BUSY => busy(home, &found.member.slug),
            _ => failure(READ),
        })?;
        // Existing assistants may have a linked member folder; descendants are opened relative
        // to this resolved folder without following links.
        let dir = found.dir.canonicalize().map_err(|_| failure(READ))?;
        let files = Files::open(&dir).map_err(|_| failure(READ))?;
        let bytes = files.read_map().map_err(|_| failure(READ))?;
        let map = bytes
            .as_deref()
            .map(facets::parse)
            .transpose()
            .map_err(|_| failure(READ))?;
        let version = bytes
            .as_ref()
            .map(|b| format!("{:x}", Sha256::digest(b)))
            .unwrap_or_else(|| "none".into());
        let ids = map
            .as_ref()
            .map(|m| {
                m.facets
                    .iter()
                    .map(|(id, _)| id.clone())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        files.validate_tastes(&ids).map_err(|_| failure(READ))?;
        let mut kinds = found
            .member
            .codebook
            .as_ref()
            .map(|c| c.categories.clone())
            .unwrap_or_default();
        let text = files.read_decisions().map_err(|_| failure("Voice couldn't read decisions.md. Make sure it is a plain UTF-8 file, then try again."))?;
        kinds.extend(facets::sections(&text).map_err(|_| {
            failure(
                "The decisions file needs a By kind of question section before you can edit roles.",
            )
        })?);
        let mut seen = std::collections::HashSet::new();
        kinds.retain(|c| seen.insert(c.clone()));
        let state = voice_core::member::private_state_dir(&found.member, home)
            .ok_or_else(|| failure(READ))?;
        let not_editable = match record::read_record(&state).map_err(|_| failure(READ))? {
            Some(SaveRecord::Github {
                role: Role::Member,
                builder,
                ..
            }) => Some(voice_save::text::member_computer(
                &found.member.name,
                builder.as_deref(),
            )),
            _ => None,
        };
        Ok(Self {
            member: found.member,
            dir,
            files,
            map,
            kinds,
            version,
            not_editable,
            _lock: lock,
        })
    }

    fn view(&self, home: &Path, map: Option<&FacetMap>) -> Result<dto::Roles> {
        let (check, skills_on_computer) = checks::run(home, &self.member, map, &self.kinds)?;
        let roles = map
            .map(|m| {
                m.facets
                    .iter()
                    .map(|(id, facet)| {
                        let taste = self
                            .files
                            .taste_metadata(id)
                            .map_err(|_| failure(READ))?
                            .map(|metadata| dto::Taste {
                                file: format!("facets/{id}.md"),
                                bytes: metadata.len(),
                                changed_on: voice_agent::ledger::local_day(
                                    metadata.modified().unwrap_or(std::time::UNIX_EPOCH),
                                ),
                            });
                        Ok(dto::Role {
                            id: id.clone(),
                            label: facet.label.clone(),
                            kinds: facet.categories.clone(),
                            skills: facet.skills.clone(),
                            taste,
                        })
                    })
                    .collect::<Result<Vec<_>>>()
            })
            .transpose()?
            .unwrap_or_default();
        Ok(dto::Roles {
            has_map: map.is_some(),
            skills_dir: map.and_then(|m| m.skills_dir.clone()),
            roles,
            shared: map
                .map(|m| {
                    m.exempt_skills
                        .iter()
                        .map(|(skill, reason)| dto::SharedSkill {
                            skill: skill.clone(),
                            reason: reason.clone(),
                        })
                        .collect()
                })
                .unwrap_or_default(),
            check,
            skills_on_computer,
            kinds: self.kinds.clone(),
            version: self.version.clone(),
            editable: self.not_editable.is_none(),
            not_editable: self.not_editable.clone(),
        })
    }
}

pub fn roles_in(home: &Path, request: dto::SlugRequest) -> Result<dto::Roles> {
    let current = Current::load(home, &request.slug)?;
    current.view(home, current.map.as_ref())
}
pub fn suggest_roles_in(home: &Path, request: dto::SlugRequest) -> Result<dto::Roles> {
    let current = Current::load(home, &request.slug)?;
    let skills_dir = current
        .map
        .as_ref()
        .and_then(|m| m.skills_dir.as_deref())
        .or_else(|| {
            facets::expand_home("~/.claude/skills", home)
                .is_dir()
                .then_some("~/.claude/skills")
        });
    // A compartment map suppresses discovery, including the default skills folder.
    let mut skills = if has_compartment_map(&current.member) {
        checks::owned(current.map.as_ref())
    } else {
        let path = facets::expand_home(skills_dir.unwrap_or("~/.claude/skills"), home);
        match facets::skill_folders(&path) {
            Ok(skills) => skills,
            Err(error)
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
                ) =>
            {
                checks::owned(current.map.as_ref())
            }
            Err(_) => return Err(failure(READ)),
        }
    };
    skills.extend(checks::owned(current.map.as_ref()));
    let template = voice_core::template::FILES
        .iter()
        .find(|(name, _)| *name == "facets.json")
        .expect("embedded facet template")
        .1;
    let mut template = facets::parse(template.as_bytes()).expect("valid embedded facet template");
    if let Some(current) = &current.map {
        template.exempt_skills = current.exempt_skills.clone();
    }
    let mut map = facets::suggest(
        &template,
        &current.kinds,
        &skills,
        skills_dir.unwrap_or("~/.claude/skills"),
    );
    map.skills_dir = skills_dir.map(str::to_owned);
    current.view(home, Some(&map))
}
pub fn save_roles_in(home: &Path, request: dto::SaveRolesRequest) -> Result<dto::Roles> {
    let mut current = Current::load(home, &request.slug)?;
    if let Some(message) = &current.not_editable {
        return Err(failure(message));
    }
    if request.version != current.version {
        return Err(failure(&format!(
            "{}'s roles changed since you opened them. Look again.",
            current.member.name
        )));
    }
    let map = edit::build(current.map.as_ref(), &request, &current.files)?;
    let ids = map
        .facets
        .iter()
        .map(|(id, _)| id.clone())
        .collect::<Vec<_>>();
    current
        .files
        .validate_tastes(&ids)
        .map_err(|_| failure(READ))?;
    let (check, _) = checks::run(home, &current.member, Some(&map), &current.kinds)?;
    if !check.passed {
        return Err(failure(&checks::sentences(&check.problems, &map)));
    }
    if let Some(taste) = &request.taste {
        let bytes = current.files.taste(&taste.id).map_err(|_| failure(TASTE))?;
        let version = bytes
            .as_ref()
            .map(|(b, _)| format!("{:x}", Sha256::digest(b)))
            .unwrap_or_default();
        if taste.version != version {
            let label = current
                .map
                .as_ref()
                .and_then(|m| m.facets.iter().find(|(id, _)| id == &taste.id))
                .map(|(_, f)| f.label.as_str())
                .unwrap_or("That role");
            return Err(failure(&format!(
                "{label}'s taste notes changed since you opened them. Open them again, then save."
            )));
        }
    }
    let taste = request
        .taste
        .as_ref()
        .map(|t| (t.id.as_str(), t.text.as_str()));
    let bytes = facets::to_bytes(&map);
    current
        .files
        .write(&bytes, taste)
        .map_err(|_| failure(WRITE))?;
    current.version = format!("{:x}", Sha256::digest(&bytes));
    current.map = Some(map);
    current.view(home, current.map.as_ref())
}
pub fn read_taste_in(home: &Path, request: dto::TasteRequest) -> Result<dto::TasteText> {
    let current = Current::load(home, &request.slug)?;
    require_role(&current, &request.id)?;
    let taste = current
        .files
        .taste(&request.id)
        .map_err(|_| failure(TASTE))?;
    let version = taste
        .as_ref()
        .map(|(bytes, _)| format!("{:x}", Sha256::digest(bytes)))
        .unwrap_or_default();
    let bytes = taste.map(|(bytes, _)| bytes).unwrap_or_default();
    let text = String::from_utf8(bytes).map_err(|_| failure(TASTE))?;
    if text.contains('\0') {
        return Err(failure(TASTE));
    }
    Ok(dto::TasteText { text, version })
}
fn require_role(current: &Current, id: &str) -> Result<()> {
    if !facets::valid_id(id)
        || !current
            .map
            .as_ref()
            .is_some_and(|m| m.facets.iter().any(|(key, _)| key == id))
    {
        return Err(failure("That role is no longer here. Look again."));
    }
    Ok(())
}
pub fn show_taste_file_in(
    home: &Path,
    request: dto::TasteRequest,
    open: impl FnOnce(&Path) -> std::io::Result<()>,
) -> Result<()> {
    let current = Current::load(home, &request.slug)?;
    require_role(&current, &request.id)?;
    current
        .files
        .taste_metadata(&request.id)
        .map_err(|_| failure(TASTE))?
        .ok_or_else(|| failure("That role has no taste file yet."))?;
    open(
        &current
            .dir
            .join("facets")
            .join(format!("{}.md", request.id)),
    )
    .map_err(|_| failure("Voice couldn't show that taste file."))
}

pub fn roles(request: dto::SlugRequest) -> Result<dto::Roles> {
    roles_in(&home(READ)?, request)
}
pub fn suggest_roles(request: dto::SlugRequest) -> Result<dto::Roles> {
    suggest_roles_in(&home(READ)?, request)
}
pub fn save_roles(request: dto::SaveRolesRequest) -> Result<dto::Roles> {
    save_roles_in(&home(READ)?, request)
}
pub fn read_taste(request: dto::TasteRequest) -> Result<dto::TasteText> {
    read_taste_in(&home(READ)?, request)
}
pub fn show_taste_file(request: dto::TasteRequest) -> Result<()> {
    show_taste_file_in(&home(READ)?, request, |path| {
        let (program, args) = opener_args(path);
        awna_run::spawn(Command::new(program).args(args))?
            .wait()
            .map(|_| ())
    })
}

/// The same check sentences used when a save is refused, for terminal views.
pub fn roles_check_text(roles: &dto::Roles) -> String {
    if roles.check.passed {
        return "Every kind and skill has a role or is shared.".into();
    }
    if !roles.has_map {
        return "No roles yet.".into();
    }
    checks::sentences_with_labels(&roles.check.problems, |id| {
        roles
            .roles
            .iter()
            .find(|role| role.id == id)
            .map(|role| role.label.clone())
            .unwrap_or_else(|| "That role".into())
    })
}
