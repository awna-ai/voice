use crate::text;
use serde_json::Value;
use std::{fs, path::Path};
use voice_core::error::{Error, Result};

fn compartment_value(path: &Path) -> Option<Value> {
    let bytes = fs::read(path).ok()?;
    let config: Value = serde_json::from_slice(&bytes).ok()?;
    config.as_object()?.get("compartments").cloned()
}

pub fn check(folder: &Path) -> Result<()> {
    let member = compartment_value(&folder.join("member.json"));
    let private = compartment_value(&folder.join("private.json"));
    if private.is_some() && member.is_none() {
        return Err(Error::Invalid(text::COMPARTMENTS_ONLY_HERE.into()));
    }
    if member.as_ref().is_some_and(Value::is_object) {
        return Err(Error::Invalid(text::COMPARTMENTS_IN_MEMBER.into()));
    }
    let merged = private.or(member);
    let Some(value) = merged
        .as_ref()
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
    else {
        return Ok(());
    };
    let path = if let Some(rest) = value.strip_prefix("~/") {
        let Some(home) = std::env::var_os("HOME").filter(|home| !home.is_empty()) else {
            return Ok(());
        };
        Path::new(&home).join(rest)
    } else {
        folder.join(value)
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
