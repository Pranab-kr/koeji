use serde::Deserialize;
use std::collections::HashMap;
use unicode_segmentation::UnicodeSegmentation;

pub const KEY: &str = "phrase_rules";

#[derive(Deserialize, serde::Serialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Snippet,
    Dictionary,
}

#[derive(Deserialize, serde::Serialize, Clone, Debug, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub trigger: String,
    pub replacement: String,
    pub kind: Kind,
}

#[derive(Default)]
pub struct Rules(HashMap<String, Vec<(Vec<String>, Rule)>>);

fn normalize(token: &str) -> String {
    if token.trim().is_empty() {
        " ".into()
    } else {
        token.to_lowercase()
    }
}

impl Rules {
    pub fn parse(json: &str) -> Result<Self, String> {
        let rows: Vec<Rule> = serde_json::from_str(json).map_err(|e| e.to_string())?;
        let mut rules = Self::default();
        for row in rows {
            let words: Vec<_> = row
                .trigger
                .trim()
                .split_word_bounds()
                .map(normalize)
                .collect();
            if words.is_empty() || row.replacement.trim().is_empty() {
                return Err("Trigger and replacement must contain text".into());
            }
            let group = rules.0.entry(words[0].clone()).or_default();
            if group.iter().any(|(key, _)| key == &words) {
                return Err(format!("Duplicate trigger {:?}", row.trigger));
            }
            group.push((words, row));
        }
        for group in rules.0.values_mut() {
            group.sort_by_key(|(words, _)| std::cmp::Reverse(words.len()));
        }
        Ok(rules)
    }

    pub fn expand(&self, raw: &str) -> Expansion {
        let mut result = Expansion::default();
        let tokens: Vec<_> = raw.split_word_bounds().collect();
        let keys: Vec<_> = tokens.iter().map(|s| normalize(s)).collect();
        let mut i = 0;
        while i < tokens.len() {
            let matched = self
                .0
                .get(&keys[i])
                .and_then(|group| group.iter().find(|(words, _)| keys[i..].starts_with(words)));
            let (value, literal) = if let Some((words, row)) = matched {
                i += words.len();
                (row.replacement.as_str(), matches!(row.kind, Kind::Snippet))
            } else {
                i += 1;
                (tokens[i - 1], false)
            };
            result.text.push_str(value);
            if literal {
                result
                    .masked
                    .push_str(&format!("[[KOEJI_{}]]", result.literals.len()));
                result.literals.push(value.to_owned());
            } else {
                result.masked.push_str(value);
            }
        }
        result
    }
}

#[derive(Default)]
pub struct Expansion {
    pub text: String,
    pub masked: String,
    literals: Vec<String>,
}
impl Expansion {
    // Require every marker exactly once and in order. Never scan inserted text.
    pub fn restore(&self, mut edited: &str) -> Option<String> {
        let mut out = String::new();
        for (index, literal) in self.literals.iter().enumerate() {
            let (before, after) = edited.split_once(&format!("[[KOEJI_{index}]]"))?;
            if before.contains("[[KOEJI_") {
                return None;
            }
            out.push_str(before);
            out.push_str(literal);
            edited = after;
        }
        if edited.contains("[[KOEJI_") {
            return None;
        }
        out.push_str(edited);
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const DATA: &str = r#"[
        {"kind":"dictionary","trigger":"my","replacement":"Koeji"},
        {"kind":"snippet","trigger":"my sign","replacement":"my\nÉlodie"},
        {"kind":"dictionary","trigger":"café","replacement":"Cafe"}
    ]"#;
    #[test]
    fn whole_phrases_and_literals() {
        let output = Rules::parse(DATA)
            .unwrap()
            .expand("Myth, CAFÉ! MY   sign, my sign.");
        assert_eq!(output.text, "Myth, Cafe! my\nÉlodie, my\nÉlodie.");
        assert_eq!(output.masked, "Myth, Cafe! [[KOEJI_0]], [[KOEJI_1]].");
        assert_eq!(output.restore(&output.masked), Some(output.text.clone()));
        for bad in [
            "",
            "[[KOEJI_0]]",
            "[[KOEJI_1]][[KOEJI_0]]",
            "[[KOEJI_0]][[KOEJI_1]][[KOEJI_1]]",
        ] {
            assert_eq!(output.restore(bad), None);
        }
    }
    #[test]
    fn rejects_invented_markers() {
        let plain = Rules::default().expand("original");
        assert_eq!(plain.restore("original [[KOEJI_1]]"), None);
        assert_eq!(plain.restore("Original."), Some("Original.".into()));
    }
    #[test]
    fn invalid_rules() {
        for trigger in [" MY ", "   ", "MY  SIGN"] {
            assert!(Rules::parse(&DATA.replace("café", trigger)).is_err());
        }
    }
}
