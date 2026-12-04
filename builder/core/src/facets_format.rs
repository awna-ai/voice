//! Ordered JSON format and validation for role maps.
use super::{Facet, FacetMap};
use serde_json::{Map, Value};

fn error(message: impl std::fmt::Display) -> String {
    format!("facets.json: {message}")
}

pub fn valid_id(id: &str) -> bool {
    let mut bytes = id.bytes();
    bytes.next().is_some_and(|first| first.is_ascii_lowercase())
        && bytes.all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

fn python_whitespace(c: char) -> bool {
    c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c)
}

fn controls(text: &str) -> bool {
    text.chars().any(|c| c < '\u{20}' || c == '\u{7f}')
}

pub fn parse(bytes: &[u8]) -> Result<FacetMap, String> {
    let value: Value = serde_json::from_slice(bytes).map_err(error)?;
    let mut root = value
        .as_object()
        .cloned()
        .ok_or_else(|| error("version must be 1"))?;
    if root.get("version").and_then(Value::as_u64) != Some(1) {
        return Err(error("version must be 1"));
    }
    root.remove("version");
    let values = root
        .remove("facets")
        .and_then(|v| v.as_object().cloned())
        .filter(|v| !v.is_empty())
        .ok_or_else(|| error("facets must be a non-empty object"))?;
    let mut facets = Vec::new();
    for (id, value) in values {
        if !valid_id(&id) {
            return Err(error(format!("invalid facet id '{id}'")));
        }
        let mut fields = value
            .as_object()
            .cloned()
            .ok_or_else(|| error(format!("facet {id} needs a non-empty label")))?;
        let label = fields
            .remove("label")
            .and_then(|v| v.as_str().map(str::to_owned))
            .filter(|v| !v.trim_matches(python_whitespace).is_empty())
            .ok_or_else(|| error(format!("facet {id} needs a non-empty label")))?;
        let mut lists = Vec::new();
        for field in ["categories", "skills"] {
            let values = fields
                .remove(field)
                .and_then(|v| v.as_array().cloned())
                .and_then(|v| {
                    v.into_iter()
                        .map(|v| v.as_str().map(str::to_owned))
                        .collect::<Option<Vec<_>>>()
                })
                .ok_or_else(|| error(format!("facet {id} {field} must be a list of strings")))?;
            lists.push(values);
        }
        for (field, values) in [
            ("label", vec![label.clone()]),
            ("categories", lists[0].clone()),
            ("skills", lists[1].clone()),
        ] {
            if values.iter().any(|v| controls(v)) {
                return Err(error(format!(
                    "facet {id} {field} must not contain control characters"
                )));
            }
        }
        facets.push((
            id,
            Facet {
                label,
                categories: lists.remove(0),
                skills: lists.remove(0),
                extra: fields,
            },
        ));
    }
    let exempt = root
        .remove("exempt_skills")
        .and_then(|v| v.as_object().cloned())
        .and_then(|v| {
            v.into_iter()
                .map(|(key, value)| {
                    value
                        .as_str()
                        .filter(|s| !s.trim_matches(python_whitespace).is_empty())
                        .map(|s| (key, s.to_owned()))
                })
                .collect::<Option<Vec<_>>>()
        })
        .ok_or_else(|| error("exempt_skills must map strings to non-empty strings"))?;
    if exempt.iter().any(|(key, _)| controls(key)) {
        return Err(error(
            "exempt_skills names must not contain control characters",
        ));
    }
    let skills_dir = match root.remove("skills_dir") {
        None => None,
        Some(value) => Some(
            value
                .as_str()
                .filter(|s| !s.is_empty())
                .ok_or_else(|| error("skills_dir must be a non-empty string"))?
                .to_owned(),
        ),
    };
    Ok(FacetMap {
        version: 1,
        skills_dir,
        facets,
        exempt_skills: exempt,
        extra: root,
    })
}

pub fn to_bytes(map: &FacetMap) -> Vec<u8> {
    let mut root = Map::new();
    root.insert("version".into(), Value::from(map.version));
    if let Some(path) = &map.skills_dir {
        root.insert("skills_dir".into(), Value::from(path.clone()));
    }
    let mut facets = Map::new();
    for (id, facet) in &map.facets {
        let mut fields = Map::new();
        fields.insert("label".into(), Value::from(facet.label.clone()));
        fields.insert("categories".into(), Value::from(facet.categories.clone()));
        fields.insert("skills".into(), Value::from(facet.skills.clone()));
        fields.extend(facet.extra.clone());
        facets.insert(id.clone(), Value::Object(fields));
    }
    root.insert("facets".into(), Value::Object(facets));
    root.insert(
        "exempt_skills".into(),
        Value::Object(
            map.exempt_skills
                .iter()
                .map(|(k, v)| (k.clone(), Value::from(v.clone())))
                .collect(),
        ),
    );
    root.extend(map.extra.clone());
    crate::json::to_python_json(&root)
        .expect("JSON values serialize")
        .into_bytes()
}
