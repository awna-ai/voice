use crate::text;
use serde_json::Value;
use std::{
    fs,
    path::{Component, Path},
};
use voice_core::error::{Error, Result};

fn compartment_value(path: &Path) -> Option<Value> {
    let bytes = fs::read(path).ok()?;
    let config: Value = serde_json::from_slice(&bytes).ok()?;
    config.as_object()?.get("compartments").cloned()
}

pub fn check(folder: &Path) -> Result<()> {
    let home = std::env::var_os("HOME").filter(|home| !home.is_empty());
    check_with_home(folder, home.as_deref().map(Path::new))
}

pub fn check_with_home(folder: &Path, home: Option<&Path>) -> Result<()> {
    let member = compartment_value(&folder.join("member.json"));
    let private = compartment_value(&folder.join("private.json"));
    if private.is_some() && member.is_none() {
        return Err(Error::Invalid(text::COMPARTMENTS_ONLY_HERE.into()));
    }
    if member.as_ref().is_some_and(Value::is_object) {
        return Err(Error::Invalid(text::COMPARTMENTS_IN_MEMBER.into()));
    }
    for value in [private.as_ref(), member.as_ref()]
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|s| !s.is_empty())
    {
        check_path(folder, value, home)?;
    }
    Ok(())
}

fn check_path(folder: &Path, value: &str, home: Option<&Path>) -> Result<()> {
    let mut components = Path::new(value)
        .components()
        .skip_while(|part| *part == Component::CurDir);
    let path = match components.next() {
        Some(Component::Normal(part)) if part == "~" => {
            let home = home
                .filter(|home| !home.as_os_str().is_empty())
                .ok_or_else(|| Error::Invalid(text::COMPARTMENTS_PATH_UNCLEAR.into()))?;
            let mut path = home.to_path_buf();
            for part in components {
                path.push(part);
            }
            path
        }
        Some(Component::Normal(part)) if part.to_string_lossy().starts_with('~') => {
            return Err(Error::Invalid(text::COMPARTMENTS_PATH_UNCLEAR.into()));
        }
        _ => folder.join(value),
    };
    if let (Ok(map), Ok(root)) = (fs::canonicalize(path), fs::canonicalize(folder))
        && let Ok(relative) = map.strip_prefix(root)
    {
        let rel = relative
            .components()
            .map(|part| part.as_os_str().to_string_lossy())
            .collect::<Vec<_>>()
            .join("/");
        return Err(Error::Invalid(text::compartment_map_in_folder(&rel)));
    }
    Ok(())
}
