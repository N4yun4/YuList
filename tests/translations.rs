use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// A source string: its context, text and plural form.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Message {
    context: Option<String>,
    text: String,
    plural: Option<String>,
}

fn files(folder: &str, extension: &str) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut folders = vec![Path::new(env!("CARGO_MANIFEST_DIR")).join(folder)];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|e| e == extension) {
                found.push(path);
            }
        }
    }
    found
}

/// Reads a quoted string at the start of `text`; returns it still escaped, and the rest.
fn quoted(text: &str) -> Option<(String, &str)> {
    let body = text.trim_start().strip_prefix('"')?;
    let mut escaped = false;
    for (i, c) in body.char_indices() {
        match c {
            '"' if !escaped => return Some((body[..i].to_owned(), &body[i + 1..])),
            '\\' => escaped = !escaped,
            _ => escaped = false,
        }
    }
    None
}

fn messages(slint: &str) -> Vec<Message> {
    slint
        .split("@tr(")
        .skip(1)
        .map(|call| {
            let (mut text, mut rest) = quoted(call).expect("@tr needs a literal");
            let mut context = None;
            if let Some(after) = rest.trim_start().strip_prefix("=>") {
                context = Some(text);
                (text, rest) = quoted(after).unwrap();
            }
            let plural = rest
                .trim_start()
                .strip_prefix('|')
                .map(|after| quoted(after).unwrap().0);
            Message {
                context,
                text,
                plural,
            }
        })
        .collect()
}

fn translations(po: &str) -> HashMap<Message, Vec<String>> {
    let mut found = HashMap::new();
    for entry in po.replace("\r\n", "\n").split("\n\n") {
        let mut fields: Vec<(String, String)> = Vec::new();
        for line in entry.lines().filter(|line| !line.starts_with('#')) {
            let (name, rest) = line.split_once('"').unwrap_or((line, ""));
            let value = quoted(&format!("\"{rest}")).map_or(String::new(), |(text, _)| text);
            match name.trim() {
                "" => {
                    if let Some(last) = fields.last_mut() {
                        last.1.push_str(&value);
                    }
                }
                name => fields.push((name.to_owned(), value)),
            }
        }
        let field = |wanted: &str| {
            let found = fields.iter().find(|(name, _)| name == wanted);
            found.map(|(_, value)| value.clone())
        };
        let Some(text) = field("msgid") else { continue };
        let message = Message {
            context: field("msgctxt"),
            text,
            plural: field("msgid_plural"),
        };
        let translated = fields
            .iter()
            .filter(|(name, _)| name.starts_with("msgstr"))
            .map(|(_, value)| value.clone())
            .collect();
        found.insert(message, translated);
    }
    found
}

/// Counts `{}`, `{0}` and `{n}`.
fn placeholders(text: &str) -> usize {
    text.matches('{').count()
}

#[test]
fn every_string_is_translated() {
    let mut wanted = Vec::new();
    for file in files("ui", "slint") {
        wanted.extend(messages(&std::fs::read_to_string(file).unwrap()));
    }
    assert!(wanted.len() > 20, "only {} strings found", wanted.len());

    let languages = files("lang", "po");
    assert!(!languages.is_empty());
    for file in languages {
        let known = translations(&std::fs::read_to_string(&file).unwrap());
        for message in &wanted {
            let name = file.display();
            let translated = known
                .get(message)
                .unwrap_or_else(|| panic!("{name} lacks {message:?}"));
            assert!(!translated.is_empty(), "{name}: {message:?}");
            for text in translated {
                assert!(!text.trim().is_empty(), "{name}: {message:?} is empty");
                assert_eq!(
                    placeholders(text),
                    placeholders(&message.text),
                    "{name}: {message:?} -> {text:?}"
                );
            }
        }
    }
}

#[test]
fn the_check_itself_reads_contexts_plurals_and_escapes() {
    let found = messages(r#"a: @tr("x" => "say \"{}\"", n); b: @tr("{n} task" | "{n} tasks" % 3)"#);
    let context = Message {
        context: Some("x".into()),
        text: r#"say \"{}\""#.into(),
        plural: None,
    };
    let plural = Message {
        context: None,
        text: "{n} task".into(),
        plural: Some("{n} tasks".into()),
    };
    assert_eq!(found, [context.clone(), plural.clone()]);
    let po = "# c\nmsgctxt \"x\"\nmsgid \"say \\\"{}\\\"\"\nmsgstr \"\"\n\"kata {}\"\n\n\
              msgid \"{n} task\"\nmsgid_plural \"{n} tasks\"\nmsgstr[0] \"{n} tugas\"\n";
    let known = translations(po);
    assert_eq!(known[&context], ["kata {}"]);
    assert_eq!(known[&plural], ["{n} tugas"]);
}
