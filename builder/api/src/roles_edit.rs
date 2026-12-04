//! Validate a requested role map while preserving keys the app does not edit.
use super::{Files, READ, Result, checks, dto, failure};
use std::collections::HashSet;
use voice_core::facets::{self, Facet, FacetMap};

pub(super) fn build(
    current: Option<&FacetMap>,
    request: &dto::SaveRolesRequest,
    files: &Files,
) -> Result<FacetMap> {
    let mut map = current.cloned().unwrap_or_else(|| FacetMap {
        version: 1,
        skills_dir: None,
        facets: vec![],
        exempt_skills: vec![],
        extra: Default::default(),
    });
    if let Some(path) = &request.skills_dir {
        if Some(path) != map.skills_dir.as_ref() && path != "~/.claude/skills" {
            return Err(failure(
                "Keep the current skills folder, or use the usual skills folder on this computer.",
            ));
        }
        map.skills_dir = Some(path.clone());
    }
    if request.roles.is_empty() {
        return Err(failure("Give at least one role a kind of question."));
    }
    let mut used = HashSet::new();
    for role in &request.roles {
        if role
            .id
            .as_ref()
            .is_some_and(|id| id.len() > 64 && !map.facets.iter().any(|(current, _)| current == id))
        {
            return Err(failure("A role's id can be at most 64 characters."));
        }
        if let Some(id) = &role.id
            && (!facets::valid_id(id) || !used.insert(id.clone()))
        {
            return Err(failure("Each role needs its own valid id."));
        }
    }
    used.extend(map.facets.iter().map(|(id, _)| id.clone()));
    let mut roles = Vec::new();
    for role in &request.roles {
        let label = role.label.trim();
        if !(1..=40).contains(&label.chars().count())
            || role
                .label
                .chars()
                .any(|c| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}'))
        {
            return Err(failure(
                "A role's name needs 1 to 40 characters on one line, without control characters.",
            ));
        }
        let id = match &role.id {
            Some(id) => id.clone(),
            None => new_id(label, &mut used, files)?,
        };
        let extra = map
            .facets
            .iter()
            .find(|(key, _)| key == &id)
            .map(|(_, f)| f.extra.clone())
            .unwrap_or_default();
        roles.push((
            id,
            Facet {
                label: label.into(),
                categories: role.kinds.clone(),
                skills: role.skills.clone(),
                extra,
            },
        ));
    }
    map.facets = roles;
    let mut shared = HashSet::new();
    if request
        .shared
        .iter()
        .any(|s| !shared.insert(s.skill.clone()))
    {
        return Err(failure("List each shared skill only once."));
    }
    map.exempt_skills = request
        .shared
        .iter()
        .map(|s| (s.skill.clone(), s.reason.clone()))
        .collect();
    // Apply the core parser's validation to strings the editor does not otherwise constrain.
    facets::parse(&facets::to_bytes(&map)).map_err(|_| failure("Give every role a name, list its kinds and skills without control characters, and give every shared skill a reason."))?;
    let after = checks::owned(Some(&map));
    for skill in checks::owned(current) {
        if !after.contains(&skill) {
            return Err(failure(&format!(
                "{skill} needs a role, or share it with every role."
            )));
        }
    }
    if let Some(taste) = &request.taste {
        if !map.facets.iter().any(|(id, _)| id == &taste.id) {
            return Err(failure("Choose a saved role for this taste."));
        }
        if taste.text.len() > 65536 || taste.text.contains('\0') {
            return Err(failure(
                "A role's taste can be at most 64 KiB, without NUL characters.",
            ));
        }
    }
    Ok(map)
}
fn new_id(label: &str, used: &mut HashSet<String>, files: &Files) -> Result<String> {
    let mut base = String::new();
    let mut separator = false;
    for c in label.chars() {
        if c.is_ascii_alphanumeric() {
            if separator && !base.is_empty() {
                base.push('-');
            }
            base.push(c.to_ascii_lowercase());
            separator = false;
        } else {
            separator = true;
        }
    }
    if !facets::valid_id(&base) {
        base = "role".into();
    }
    for suffix in 1..=1000 {
        let id = if suffix == 1 {
            base.clone()
        } else {
            format!("{base}-{suffix}")
        };
        if used.contains(&id) {
            continue;
        }
        match files.taste_metadata(&id) {
            Ok(None) => {
                used.insert(id.clone());
                return Ok(id);
            }
            Ok(Some(_)) => {}
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(_) => return Err(failure(READ)),
        }
    }
    Err(failure(READ))
}
