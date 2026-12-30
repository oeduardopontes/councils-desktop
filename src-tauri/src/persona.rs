//! A councillor is one `persona.md` file: fields at the top for the app, then sections
//! of plain writing for the model.

use serde::Serialize;

const ACCENTS: [&str; 6] = ["cobalt", "moss", "clay", "brass", "plum", "slate"];
const KINDS: [&str; 3] = ["historical", "archetype", "fictional"];
const SECTIONS: [&str; 5] = ["Thinks", "Pushes back when", "Speaks", "Blind spots", "Quotes"];

#[derive(Debug, Clone, Serialize)]
pub struct Quote {
    pub text: String,
    pub source: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Persona {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub headline: String,
    pub one_liner: String,
    pub domains: Vec<String>,
    pub accent: String,
    pub basis: Vec<String>,
    pub thinks: String,
    pub pushes_back_when: String,
    pub speaks: String,
    pub blind_spots: String,
    pub quotes: Vec<Quote>,
}

/// The list items in a section, without their dashes.
pub fn points(section: &str) -> Vec<&str> {
    section
        .lines()
        .filter_map(|line| line.trim().strip_prefix("- "))
        .collect()
}

impl Persona {
    /// Reads a file, or says in plain words what is wrong with it.
    pub fn parse(file: &str) -> Result<Self, String> {
        let file = file.trim_start_matches('\u{feff}').replace("\r\n", "\n");
        let (fields, body) = file
            .trim_start()
            .strip_prefix("---\n")
            .and_then(|rest| rest.split_once("\n---\n"))
            .ok_or("the fields at the top must sit between two lines of \"---\"")?;
        let fields = read_fields(fields)?;
        let sections = read_sections(body)?;

        let field = |name: &str| {
            fields
                .iter()
                .find(|(key, value)| key == name && !value.is_empty())
                .map(|(_, value)| value.clone())
                .ok_or(format!("the field \"{name}\" is missing"))
        };
        let list = |name: &str| {
            let value = field(name)?;
            let items: Vec<String> = value
                .strip_prefix('[')
                .and_then(|value| value.strip_suffix(']'))
                .ok_or(format!("\"{name}\" must be a list, like [one, two]"))?
                .split(',')
                .map(|item| unquote(item).to_string())
                .filter(|item| !item.is_empty())
                .collect();
            if items.is_empty() {
                return Err(format!("the list \"{name}\" is empty"));
            }
            Ok(items)
        };
        let choice = |name: &str, allowed: &[&str]| {
            let value = field(name)?;
            if allowed.contains(&value.as_str()) {
                Ok(value)
            } else {
                Err(format!(
                    "\"{name}\" is \"{value}\", but must be one of: {}",
                    allowed.join(", ")
                ))
            }
        };
        let section = |name: &str| {
            sections
                .iter()
                .find(|(title, text)| title == name && !text.is_empty())
                .map(|(_, text)| text.clone())
                .ok_or(format!("the section \"## {name}\" is missing or empty"))
        };

        let id = field("id")?;
        if !id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        {
            return Err(format!(
                "\"id\" is \"{id}\", but can only have lowercase letters, numbers and dashes"
            ));
        }

        Ok(Self {
            id,
            name: field("name")?,
            kind: choice("kind", &KINDS)?,
            headline: field("headline")?,
            one_liner: field("one_liner")?,
            domains: list("domains")?,
            accent: choice("accent", &ACCENTS)?,
            basis: list("basis")?,
            thinks: section("Thinks")?,
            pushes_back_when: section("Pushes back when")?,
            speaks: section("Speaks")?,
            blind_spots: section("Blind spots")?,
            // Optional: only people and characters with written sources have quotes.
            quotes: read_quotes(&section("Quotes").unwrap_or_default())?,
        })
    }
}

fn unquote(value: &str) -> &str {
    let value = value.trim();
    value
        .strip_prefix('"')
        .and_then(|value| value.strip_suffix('"'))
        .unwrap_or(value)
}

fn read_fields(text: &str) -> Result<Vec<(String, String)>, String> {
    let mut fields: Vec<(String, String)> = Vec::new();
    for line in text.lines() {
        let line = line.split(" #").next().unwrap_or_default().trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (key, value) = line
            .split_once(':')
            .ok_or(format!("the line \"{line}\" must look like \"field: value\""))?;
        let key = key.trim().to_string();
        if fields.iter().any(|(other, _)| *other == key) {
            return Err(format!("the field \"{key}\" appears twice"));
        }
        fields.push((key, unquote(value).to_string()));
    }
    Ok(fields)
}

fn read_sections(body: &str) -> Result<Vec<(String, String)>, String> {
    let mut sections: Vec<(String, String)> = Vec::new();
    for line in body.lines() {
        if let Some(title) = line.strip_prefix("## ") {
            let title = title.trim();
            // An unknown title is usually a typo, and its text would be lost silently.
            if !SECTIONS.contains(&title) {
                return Err(format!(
                    "the section \"## {title}\" is not one of: {}",
                    SECTIONS.join(", ")
                ));
            }
            if sections.iter().any(|(other, _)| other == title) {
                return Err(format!("the section \"## {title}\" appears twice"));
            }
            sections.push((title.to_string(), String::new()));
        } else if let Some((_, text)) = sections.last_mut() {
            text.push_str(line);
            text.push('\n');
        } else if !line.trim().is_empty() {
            return Err(format!("\"{}\" comes before the first section", line.trim()));
        }
    }
    for (_, text) in &mut sections {
        *text = text.trim().to_string();
    }
    Ok(sections)
}

fn read_quotes(section: &str) -> Result<Vec<Quote>, String> {
    section
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(|line| {
            line.strip_prefix("- \"")
                .and_then(|line| line.split_once("\" — "))
                .filter(|(text, source)| !text.trim().is_empty() && !source.trim().is_empty())
                .map(|(text, source)| Quote {
                    text: text.trim().to_string(),
                    source: source.trim().to_string(),
                })
                .ok_or(format!("the quote {line} must look like: - \"Text\" — Source"))
        })
        .collect()
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub const FILE: &str = r#"---
id: test-ada
name: Ada Lovelace
kind: historical   # historical | archetype | fictional
headline: Mathematician: wrote the first algorithm
one_liner: Model it first.
domains: [computing, analysis]
accent: cobalt
basis: [Notes on the Analytical Engine]
---

## Thinks
Machines execute.

- Model the thing before you debate it.

## Pushes back when
Someone sells hype.

## Speaks
Precisely.

## Blind spots
- Trusts clean models too much.

## Quotes
- "The science of operations is a science of itself." — Notes, 1843
"#;

    #[test]
    fn reads_every_part_of_a_file() {
        for file in [FILE.to_string(), FILE.replace('\n', "\r\n")] {
            let ada = Persona::parse(&file).unwrap();
            assert_eq!(ada.id, "test-ada");
            assert_eq!(ada.kind, "historical");
            assert_eq!(ada.headline, "Mathematician: wrote the first algorithm");
            assert_eq!(ada.domains, ["computing", "analysis"]);
            assert_eq!(points(&ada.thinks), ["Model the thing before you debate it."]);
            assert_eq!(ada.speaks, "Precisely.");
            assert_eq!(ada.quotes[0].source, "Notes, 1843");
        }
    }

    #[test]
    fn quotes_are_optional() {
        let file = FILE.split("## Quotes").next().unwrap();
        assert!(Persona::parse(file).unwrap().quotes.is_empty());
    }

    #[test]
    fn says_what_is_wrong_with_a_file() {
        for (from, to, problem) in [
            ("headline: M", "headlin: M", "\"headline\" is missing"),
            ("name: Ada Lovelace", "name:", "\"name\" is missing"),
            ("accent: cobalt", "accent: pink", "must be one of: cobalt"),
            ("id: test-ada", "id: Ada L", "lowercase"),
            ("[computing, analysis]", "computing", "must be a list"),
            ("basis: [Notes on the Analytical Engine]", "basis: []", "is empty"),
            ("accent: cobalt", "accent cobalt", "field: value"),
            ("accent: cobalt", "name: Ada", "appears twice"),
            ("## Speaks", "## Speeks", "\"## Speeks\" is not one of"),
            ("Precisely.", "", "\"## Speaks\" is missing or empty"),
            ("## Speaks", "## Thinks", "appears twice"),
            ("\" — Notes, 1843", "\"", "must look like"),
            ("---\nid", "id", "between two lines"),
        ] {
            let broken = FILE.replacen(from, to, 1);
            assert_ne!(broken, FILE, "{from}");
            let error = Persona::parse(&broken).unwrap_err();
            assert!(error.contains(problem), "{error}");
        }
    }
}
