//! Driver JSON transport. No language decision is made by serialization.
use gecode_iris_sema::Error;
use serde::{
    Deserialize,
    de::{self, MapAccess, Visitor},
};
use std::{collections::HashSet, fmt};

pub fn error_json(error: &Error) -> Result<Vec<u8>, serde_json::Error> {
    gecode_iris_core::Error::from_spec(error).to_json()
}
pub fn parse_success() -> Vec<u8> {
    format!(
        "{{\"iris\":\"{}\",\"parsed\":true}}\n",
        gecode_iris_syntax::LanguageVersion::SUPPORTED.as_str()
    )
    .into_bytes()
}

struct Parameters(gecode_iris_core::Params);
impl<'de> Deserialize<'de> for Parameters {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct ParameterVisitor;
        impl<'de> Visitor<'de> for ParameterVisitor {
            type Value = Parameters;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a string-to-string parameter object")
            }
            fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Parameters, M::Error> {
                let mut names = HashSet::new();
                let mut params = gecode_iris_core::Params::new();
                while let Some((name, value)) = map.next_entry::<String, String>()? {
                    if !names.insert(name.clone()) {
                        return Err(de::Error::custom("duplicate parameter"));
                    }
                    params.set(name, value);
                }
                Ok(Parameters(params))
            }
        }
        deserializer.deserialize_map(ParameterVisitor)
    }
}
pub fn parse_params(text: &str) -> Result<gecode_iris_core::Params, serde_json::Error> {
    serde_json::from_str::<Parameters>(text).map(|params| params.0)
}
pub fn validate_parse_params(text: &str) -> Result<(), serde_json::Error> {
    let params = parse_params(text)?;
    if params.pairs().is_empty() {
        Ok(())
    } else {
        Err(<serde_json::Error as de::Error>::custom(
            "parse does not accept caller parameters",
        ))
    }
}

/// The selector document of the driver protocol.
#[derive(Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
enum SelectorDocument {
    Index(u64),
    KeyInt(i64),
    KeyString(String),
}
/// A selector document: an object with exactly one of `index`, a
/// nonnegative signed 64-bit int, `key_int`, an int, or `key_string`, a
/// string.
pub fn parse_selector(text: &str) -> Result<gecode_iris_core::Selector, serde_json::Error> {
    use gecode_iris_core::{InstanceKey, Selector};
    Ok(match serde_json::from_str(text)? {
        SelectorDocument::Index(index) if i64::try_from(index).is_ok() => Selector::Index(index),
        SelectorDocument::Index(_) => {
            return Err(de::Error::custom(
                "index is outside the signed 64-bit range",
            ));
        }
        SelectorDocument::KeyInt(key) => Selector::Key(InstanceKey::Int(key)),
        SelectorDocument::KeyString(key) => Selector::Key(InstanceKey::String(key)),
    })
}
