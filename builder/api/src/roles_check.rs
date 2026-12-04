//! Translate ownership checks into the app's structured result and plain sentences.
use super::{READ, Result, failure};
use crate::{
    dto,
    history::{count, has_compartment_map},
};
use std::{collections::BTreeSet, path::Path};
use voice_core::{
    facets::{self, FacetMap, Problem},
    member::Member,
};

pub(super) fn owned(map: Option<&FacetMap>) -> Vec<String> {
    map.into_iter()
        .flat_map(|m| {
            m.facets
                .iter()
                .flat_map(|(_, f)| f.skills.iter())
                .chain(m.exempt_skills.iter().map(|(s, _)| s))
        })
        .cloned()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}
pub(super) fn run(
    home: &Path,
    member: &Member,
    map: Option<&FacetMap>,
    kinds: &[String],
) -> Result<(dto::RolesCheck, Vec<String>)> {
    let Some(map) = map else {
        return Ok((
            dto::RolesCheck {
                passed: false,
                problems: vec![],
                kinds: count(kinds.len()),
                skills: 0,
                shared: 0,
                skills_folder: if has_compartment_map(member) {
                    dto::SkillsFolder::NotChecked
                } else {
                    dto::SkillsFolder::None
                },
            },
            vec![],
        ));
    };
    let mut checking = map.clone();
    let (folder, skills) = if has_compartment_map(member) {
        checking.skills_dir = None;
        (dto::SkillsFolder::NotChecked, None)
    } else if let Some(path) = &map.skills_dir {
        let path = facets::expand_home(path, home);
        checking.skills_dir = Some(path.to_string_lossy().into_owned());
        match facets::skill_folders(&path) {
            Ok(skills) => (dto::SkillsFolder::Checked, Some(skills)),
            Err(error)
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
                ) =>
            {
                (dto::SkillsFolder::None, None)
            }
            Err(_) => return Err(failure(READ)),
        }
    } else {
        (dto::SkillsFolder::None, None)
    };
    let checked = facets::check(&checking, kinds, skills.as_deref());
    let problems = checked
        .problems
        .into_iter()
        .map(|p| problem(p, &member.name))
        .collect::<Vec<_>>();
    let found = skills.unwrap_or_else(|| owned(Some(map)));
    Ok((
        dto::RolesCheck {
            passed: problems.is_empty(),
            problems,
            kinds: count(checked.categories),
            skills: count(checked.skills),
            shared: count(map.exempt_skills.len()),
            skills_folder: folder,
        },
        found,
    ))
}
fn problem(problem: Problem, name: &str) -> dto::RolesProblem {
    use dto::RolesProblem as P;
    match problem {
        Problem::UnownedCategory(category) => P::UnownedCategory { category },
        Problem::CategoryOwnedTwice(category, ids) => P::CategoryOwnedTwice { category, ids },
        Problem::UnknownCategory(id, category) => P::UnknownCategory { id, category },
        Problem::SkillOwnedTwice(skill, ids) => P::SkillOwnedTwice { skill, ids },
        Problem::SkillOwnedAndShared(skill, ids) => P::SkillOwnedAndShared { skill, ids },
        Problem::ListedTwice(id, field, value) => P::ListedTwice { id, field, value },
        Problem::UnownedSkill(skill) => P::UnownedSkill { skill },
        Problem::NoSkillsFolder(path) => P::NoSkillsFolder {
            path,
            name: name.into(),
        },
    }
}
pub(super) fn sentences(problems: &[dto::RolesProblem], map: &FacetMap) -> String {
    let label = |id: &str| {
        map.facets
            .iter()
            .find(|(key, _)| key == id)
            .map(|(_, f)| f.label.as_str())
            .unwrap_or("That role")
            .to_owned()
    };
    sentences_with_labels(problems, label)
}
pub(super) fn sentences_with_labels(
    problems: &[dto::RolesProblem],
    label: impl Fn(&str) -> String,
) -> String {
    use dto::RolesProblem as P;
    let labels = |ids: &[String]| {
        ids.iter()
            .map(|id| label(id))
            .collect::<Vec<_>>()
            .join(" and ")
    };
    problems
        .iter()
        .map(|problem| match problem {
            P::UnownedCategory { category } => format!("{category} has no role."),
            P::CategoryOwnedTwice { category, ids } => format!("{category} is in {}.", labels(ids)),
            P::UnknownCategory { id, category } => {
                format!("{} names an unknown kind, {category}.", label(id))
            }
            P::SkillOwnedTwice { skill, ids } => format!("{skill} is in {}.", labels(ids)),
            P::SkillOwnedAndShared { skill, ids } => {
                format!("{skill} is in {} and shared with every role.", labels(ids))
            }
            P::ListedTwice { id, field, value } => {
                format!("{} lists the {field} {value} twice.", label(id))
            }
            P::UnownedSkill { skill } => {
                format!("{skill} needs a role, or share it with every role.")
            }
            P::NoSkillsFolder { name, .. } => format!("The skills folder {name}'s roles name is missing. Make that folder again, or ask whoever set it up, then save."),
        })
        .collect::<Vec<_>>()
        .join(" ")
}
