#[derive(Clone, Debug, PartialEq)]
pub enum Part {
    Text(String),
    Field(String),
}

pub fn parts(text: &str) -> Vec<Part> {
    let mut result = Vec::new();
    let mut literal = String::new();
    let mut chars = text.chars().peekable();
    let mut index = 0;
    while let Some(character) = chars.next() {
        if character == '{' && chars.peek() == Some(&'{') {
            chars.next();
            literal.push('{');
            continue;
        }
        if character == '}' && chars.peek() == Some(&'}') {
            chars.next();
            literal.push('}');
            continue;
        }
        if character == '{' {
            let mut field = String::new();
            let mut closed = false;
            for character in chars.by_ref() {
                if character == '}' {
                    closed = true;
                    break;
                }
                field.push(character);
            }
            if closed {
                result.push(Part::Text(std::mem::take(&mut literal)));
                let name = field.split(':').next().unwrap_or_default();
                let name = if name.is_empty() {
                    let name = index.to_string();
                    index += 1;
                    name
                } else {
                    name.to_owned()
                };
                result.push(Part::Field(name));
            } else {
                literal.push('{');
                literal.push_str(&field);
            }
        } else {
            literal.push(character);
        }
    }
    result.push(Part::Text(literal));
    result
}

pub fn fields(text: &str) -> Vec<String> {
    let mut fields: Vec<_> = parts(text)
        .into_iter()
        .filter_map(|part| match part {
            Part::Field(field) => Some(field),
            _ => None,
        })
        .collect();
    fields.sort();
    fields
}

pub fn normalize(text: &str) -> String {
    parts(text)
        .into_iter()
        .map(|part| match part {
            Part::Text(text) => text,
            Part::Field(field) => format!("{{{field}}}"),
        })
        .collect()
}

pub fn translate_rendered(source: &[Part], translation: &str, input: &str) -> Option<String> {
    let mut values = std::collections::BTreeMap::new();
    let mut remaining = input;
    for (index, part) in source.iter().enumerate() {
        match part {
            Part::Text(text) => {
                remaining = remaining.strip_prefix(text)?;
            }
            Part::Field(name) => {
                let delimiter = source[index + 1..].iter().find_map(|part| match part {
                    Part::Text(text) if !text.is_empty() => Some(text.as_str()),
                    _ => None,
                });
                let length =
                    delimiter.map_or(Some(remaining.len()), |text| remaining.find(text))?;
                let value = &remaining[..length];
                if values.get(name).is_some_and(|previous| *previous != value) {
                    return None;
                }
                values.insert(name.clone(), value);
                remaining = &remaining[length..];
            }
        }
    }
    if !remaining.is_empty() {
        return None;
    }
    let mut result = String::new();
    for part in parts(translation) {
        match part {
            Part::Text(text) => result.push_str(&text),
            Part::Field(name) => result.push_str(values.get(&name)?),
        }
    }
    Some(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn formatted_values_can_be_reordered_without_losing_unicode() {
        let source = parts("Version {} · Build {number}");
        assert_eq!(
            translate_rendered(
                &source,
                "Build {number} · Version {0}",
                "Version 0.5.0 · Build 7"
            ),
            Some("Build 7 · Version 0.5.0".into())
        );
        assert_eq!(
            translate_rendered(
                &parts("Could not load: {error}"),
                "Laden fehlgeschlagen: {error}",
                "Could not load: Grüße"
            ),
            Some("Laden fehlgeschlagen: Grüße".into())
        );
        assert!(translate_rendered(&source, "{0}", "Unrelated").is_none());
    }
}
