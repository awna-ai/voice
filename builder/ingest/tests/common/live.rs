use super::common::Scratch;
use serde_json::{Value, json};
use std::fs;
use voice_core::member::{Member, read_member};
use voice_ingest::filters::Filters;

pub fn setup() -> (Scratch, Member, Filters) {
    let s = Scratch::new("live");
    let config = s.0.join("member.json");
    let value = json!({"name":"Ari","slug":"ari","pronouns":"they/them","principal":"Robin","principal_slug":"robin","state_dir":s.0.join(".claude/state/ari"),"mark_word":"Ari","filters":{"excluded_folders":"hoa-board","personal":"my doctor","secret":r"\b\d{7,}\b","pasted_prefixes":["Pasted: "]}});
    fs::write(&config, value.to_string()).unwrap();
    let m = read_member(&config).unwrap();
    let f = Filters::compile(&m.filters).unwrap();
    (s, m, f)
}

pub fn line(fields: Value) -> String {
    let mut row =
        json!({"timestamp":"2026-01-01","question":"Ship?","ari_pick":" Go ","robin_answer":"Go"});
    row.as_object_mut()
        .unwrap()
        .extend(fields.as_object().unwrap().clone());
    row.to_string()
}
