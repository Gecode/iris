//! Deliberately narrow conversion of successful, flat integer-read fixtures.
//! This is not a reader implementation or a general source translator.
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use serde_json::json;

use crate::canonical::{Outcome, ValueToken, ValueType};
use crate::case::{self, Case, Operation};

/// Produce file contents without writing anything. Refuse cases outside the
/// proven subset rather than guessing a new expected result.
pub fn converted_files(source: &Path, id: &str) -> Result<BTreeMap<String, String>, String> {
    case::validate_case_id(id)?;
    let loaded = Case::load(source, "0.1")?;
    if loaded.operation != Operation::Read || !loaded.known_failures.is_empty() {
        return Err("conversion supports read success without annotations only".into());
    }
    let Outcome::Data(expected) = &loaded.expected else {
        return Err("conversion cannot derive this expectation; rewrite the case".into());
    };
    let mut files = BTreeMap::new();
    for entry in fs::read_dir(source).map_err(|error| error.to_string())? {
        let entry = entry.map_err(|error| error.to_string())?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if !matches!(
            name.as_str(),
            "case.toml" | "spec.iris" | "input.txt" | "expected.json"
        ) || !entry.path().is_file()
        {
            return Err(format!("conversion does not support {name:?}"));
        }
        files.insert(
            name,
            fs::read_to_string(entry.path()).map_err(|error| error.to_string())?,
        );
    }
    let names = integer_fields(files.get("spec.iris").ok_or("conversion needs spec.iris")?)?;
    let input = files.get("input.txt").ok_or("conversion needs input.txt")?;
    // Both versions split these bytes alike. In particular, do not treat a
    // lone CR, Unicode whitespace, BOM or numeric suffix as harmless padding.
    if input.contains('\r') || !input.is_ascii() {
        return Err("conversion needs ASCII input without CR".into());
    }
    let values = input
        .split([' ', '\t', '\n'])
        .filter(|token| !token.is_empty())
        .map(|token| {
            let digits = token.strip_prefix(['+', '-']).unwrap_or(token);
            if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
                return Err("conversion needs complete decimal integer tokens".to_string());
            }
            token.parse::<i64>().map_err(|error| error.to_string())
        })
        .collect::<Result<Vec<_>, _>>()?;
    if names.len() != values.len() || names.len() != expected.entries.len() {
        return Err("conversion needs one input value and expected entry per field".into());
    }
    let mut record = Vec::new();
    let mut data = serde_json::Map::new();
    for ((name, value), entry) in names.iter().zip(values).zip(&expected.entries) {
        if entry.name != *name
            || entry.value_type != ValueType::Int
            || entry.depth != 0
            || entry.value != [ValueToken::Int(value)]
        {
            return Err("expectation does not describe the unchanged integer reads".into());
        }
        record.push(json!([name, "int"]));
        data.insert(name.clone(), json!(value));
    }
    let document = json!({"iris":"1.0", "schema":{"record":record}, "data":data});
    files.insert("expected.json".into(), format!("{document}\n"));
    let mut metadata: toml::Table =
        toml::from_str(files.get("case.toml").map_or("", String::as_str))
            .map_err(|error| error.to_string())?;
    metadata.insert("carried_from".into(), id.into());
    metadata.insert(
        "section".into(),
        "spec/1.0/reading.md#scalar-readers".into(),
    );
    metadata.insert(
        "source".into(),
        "spec:spec/1.0/reading.md#scalar-readers".into(),
    );
    files.insert(
        "case.toml".into(),
        toml::to_string(&metadata).map_err(|error| error.to_string())?,
    );
    Ok(files)
}

fn integer_fields(source: &str) -> Result<Vec<String>, String> {
    let mut fields = Vec::new();
    let mut seen = BTreeSet::new();
    for line in source.lines().filter(|line| !line.trim().is_empty()) {
        let (name, reader) = line
            .split_once(':')
            .ok_or("conversion needs name: int lines")?;
        let name = name.trim();
        if reader.trim() != "int"
            || name.is_empty()
            || !name.as_bytes()[0].is_ascii_alphabetic()
            || !name
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
            || is_keyword(name)
            || !seen.insert(name.to_string())
        {
            return Err("conversion needs unique non-keyword names and plain int readers".into());
        }
        fields.push(name.to_string());
    }
    if fields.is_empty()
        || !source
            .bytes()
            .all(|byte| matches!(byte, b'\n' | b'\t' | 32..=126))
    {
        return Err("conversion needs nonempty ASCII name: int lines without CR".into());
    }
    Ok(fields)
}

fn is_keyword(name: &str) -> bool {
    // Reject the union of both grammars' reserved words, including words
    // currently outside the supported subset. No semantic parser is involved.
    const WORDS: &str = "format comment stop ignore blank lines separators tokens trailing param instances key type let check at expect skip line of sections until eof other optional many required when after keyed by from default int float bigint decimal places word rest one as indices layouts full lower upper diagonal rows columns strict wrapped layout choice otherwise if then else true false raw chars subtract repeat list find each store last adjust alphabet num eol matrix index offset base strip iris";
    WORDS.split_whitespace().any(|word| word == name)
}
