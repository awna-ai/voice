//! Role lenses and their deterministic ownership checks.
use serde_json::{Map, Value};

#[derive(Clone, Debug, PartialEq)]
pub struct Facet {
    pub label: String,
    pub categories: Vec<String>,
    pub skills: Vec<String>,
    pub extra: Map<String, Value>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FacetMap {
    pub version: u32,
    pub skills_dir: Option<String>,
    pub facets: Vec<(String, Facet)>,
    pub exempt_skills: Vec<(String, String)>,
    pub extra: Map<String, Value>,
}

#[path = "facets_format.rs"]
mod format;
pub use format::{parse, to_bytes, valid_id};

pub struct Check {
    pub problems: Vec<Problem>,
    pub facets: usize,
    pub categories: usize,
    pub skills: usize,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Problem {
    UnownedCategory(String),
    CategoryOwnedTwice(String, Vec<String>),
    UnknownCategory(String, String),
    SkillOwnedTwice(String, Vec<String>),
    SkillOwnedAndShared(String, Vec<String>),
    ListedTwice(String, String, String),
    UnownedSkill(String),
    NoSkillsFolder(String),
}
impl Check {
    pub fn text(&self) -> String {
        if self.problems.is_empty() {
            return format!(
                "facet check: clean, {} facets, {} categories, {} skills\n",
                self.facets, self.categories, self.skills
            );
        }
        self.problems
            .iter()
            .map(|problem| format!("{problem}\n"))
            .collect()
    }
}
impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnownedCategory(c) => write!(f, "unowned category: {c}"),
            Self::CategoryOwnedTwice(c, ids) => {
                write!(f, "category {c} owned by {}", ids.join(", "))
            }
            Self::UnknownCategory(id, c) => write!(f, "facet {id} names unknown category {c}"),
            Self::SkillOwnedTwice(s, ids) => write!(f, "skill {s} owned by {}", ids.join(", ")),
            Self::SkillOwnedAndShared(s, ids) => {
                write!(f, "skill {s} is both owned ({}) and exempt", ids.join(", "))
            }
            Self::ListedTwice(id, kind, value) => {
                write!(f, "facet {id} lists {kind} {value} twice")
            }
            Self::UnownedSkill(s) => write!(f, "skill folder {s} has no owner and is not exempt"),
            Self::NoSkillsFolder(path) => {
                write!(f, "skills dir {path} does not exist or is not a directory")
            }
        }
    }
}

fn owners(
    map: &FacetMap,
    values: impl Fn(&Facet) -> &[String],
) -> std::collections::BTreeMap<&str, Vec<String>> {
    let mut owners = std::collections::BTreeMap::<&str, Vec<String>>::new();
    for (id, facet) in &map.facets {
        for value in values(facet)
            .iter()
            .collect::<std::collections::BTreeSet<_>>()
        {
            owners.entry(value).or_default().push(id.clone());
        }
    }
    for ids in owners.values_mut() {
        ids.sort();
    }
    owners
}

pub fn check(map: &FacetMap, known: &[String], skills: Option<&[String]>) -> Check {
    use std::collections::{BTreeMap, BTreeSet};
    let categories = owners(map, |f| &f.categories);
    let owned_skills = owners(map, |f| &f.skills);
    let present = known.iter().map(String::as_str).collect::<BTreeSet<_>>();
    let exempt = map
        .exempt_skills
        .iter()
        .map(|(s, _)| s.as_str())
        .collect::<BTreeSet<_>>();
    let mut problems = Vec::new();
    for category in &present {
        if !categories.contains_key(category) {
            problems.push(Problem::UnownedCategory((*category).into()));
        }
    }
    for (category, ids) in &categories {
        if ids.len() > 1 {
            problems.push(Problem::CategoryOwnedTwice((*category).into(), ids.clone()));
        }
    }
    let mut unknown = Vec::new();
    for (category, ids) in &categories {
        if !present.contains(category) {
            for id in ids {
                unknown.push((id.clone(), (*category).to_owned()));
            }
        }
    }
    unknown.sort_by_key(|(id, c)| format!("facet {id} names unknown category {c}"));
    problems.extend(
        unknown
            .into_iter()
            .map(|(id, c)| Problem::UnknownCategory(id, c)),
    );
    for (skill, ids) in &owned_skills {
        if ids.len() > 1 {
            problems.push(Problem::SkillOwnedTwice((*skill).into(), ids.clone()));
        }
    }
    for (skill, ids) in &owned_skills {
        if exempt.contains(skill) {
            problems.push(Problem::SkillOwnedAndShared((*skill).into(), ids.clone()));
        }
    }
    let mut facets = map.facets.iter().collect::<Vec<_>>();
    facets.sort_by_key(|(id, _)| id);
    for (id, facet) in facets {
        for (kind, values) in [("category", &facet.categories), ("skill", &facet.skills)] {
            let mut counts = BTreeMap::<&str, usize>::new();
            for value in values {
                *counts.entry(value).or_default() += 1;
            }
            for (value, count) in counts {
                if count > 1 {
                    problems.push(Problem::ListedTwice(id.clone(), kind.into(), value.into()));
                }
            }
        }
    }
    if let Some(skills) = skills {
        for skill in skills.iter().collect::<BTreeSet<_>>() {
            if !owned_skills.contains_key(skill.as_str()) && !exempt.contains(skill.as_str()) {
                problems.push(Problem::UnownedSkill(skill.clone()));
            }
        }
    } else if let Some(path) = &map.skills_dir {
        problems.push(Problem::NoSkillsFolder(path.clone()));
    }
    Check {
        problems,
        facets: map.facets.len(),
        categories: categories.len(),
        skills: owned_skills.len(),
    }
}

pub fn sections(text: &str) -> Result<Vec<String>, String> {
    let mut lines = text
        .split_inclusive([
            '\n', '\r', '\u{b}', '\u{c}', '\u{1c}', '\u{1d}', '\u{1e}', '\u{85}', '\u{2028}',
            '\u{2029}',
        ])
        .map(|line| line.trim_end_matches(['\r', '\n']));
    if !lines.by_ref().any(|line| line == "## By kind of question") {
        return Err("decisions.md: missing ## By kind of question".into());
    }
    Ok(lines
        .take_while(|line| !line.starts_with("## "))
        .filter_map(|line| line.strip_prefix("### ").map(str::to_owned))
        .collect())
}

pub fn skill_folders(dir: &std::path::Path) -> std::io::Result<Vec<String>> {
    let mut names = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.starts_with('.') && entry.path().is_dir() {
            names.push(name);
        }
    }
    names.sort();
    Ok(names)
}

pub fn expand_home(path: &str, home: &std::path::Path) -> std::path::PathBuf {
    if path == "~" {
        home.to_path_buf()
    } else if let Some(tail) = path.strip_prefix("~/") {
        home.join(tail)
    } else {
        path.into()
    }
}

fn fallback(map: &FacetMap) -> usize {
    map.facets
        .iter()
        .position(|(_, f)| f.categories.iter().any(|c| c == "other"))
        .unwrap_or_else(|| map.facets.len().saturating_sub(1))
}
fn words(text: &str) -> Vec<String> {
    text.split(['-', '_', '.', ' '])
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect()
}
fn matches(a: &str, b: &str) -> bool {
    a == b
        || (a.chars().count() >= 5
            && b.chars().count() >= 5
            && a.chars().take(5).eq(b.chars().take(5)))
}

pub fn suggest(template: &FacetMap, known: &[String], skills: &[String], dir: &str) -> FacetMap {
    let mut map = template.clone();
    map.skills_dir = Some(dir.into());
    for (_, facet) in &mut map.facets {
        facet.categories.retain(|c| known.contains(c));
        facet.skills.clear();
    }
    let fallback_index = fallback(&map);
    for category in known {
        if !map
            .facets
            .iter()
            .any(|(_, f)| f.categories.contains(category))
        {
            map.facets[fallback_index]
                .1
                .categories
                .push(category.clone());
        }
    }
    map.facets.retain(|(_, f)| !f.categories.is_empty());
    if map.facets.is_empty() {
        // A codebook without categories still needs a role to own its skills.
        if let Some(last) = template.facets.last() {
            let mut facet = last.clone();
            facet.1.categories.clear();
            facet.1.skills.clear();
            map.facets.push(facet);
        }
    }
    let mut sorted = skills.to_vec();
    sorted.extend(
        template
            .facets
            .iter()
            .flat_map(|(_, f)| f.skills.iter())
            .cloned(),
    );
    sorted.sort();
    sorted.dedup();
    for skill in sorted {
        if map.exempt_skills.iter().any(|(shared, _)| shared == &skill) {
            continue;
        }
        let skill_words = words(&skill);
        let mut best = fallback(&map);
        let mut best_score = 0;
        for (index, (_, facet)) in map.facets.iter().enumerate() {
            let facet_words = std::iter::once(&facet.label)
                .chain(facet.categories.iter())
                .flat_map(|s| words(s))
                .collect::<std::collections::BTreeSet<_>>();
            let score = skill_words
                .iter()
                .filter(|s| facet_words.iter().any(|f| matches(s, f)))
                .count();
            if score > best_score {
                best = index;
                best_score = score;
            }
        }
        if let Some((_, facet)) = map.facets.get_mut(best) {
            facet.skills.push(skill);
        }
    }
    map
}

#[cfg(test)]
#[path = "facets_tests.rs"]
mod tests;
