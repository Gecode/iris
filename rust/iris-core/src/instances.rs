//! Whole-file results: the selector of one instance, every instance of a
//! file, and the catalog of its instances.
use crate::{Data, Error, record::schema_json};
use gecode_iris_sema::prepare::Schema;
use serde_json::{Value as Json, json};
use std::{fmt, io::Write};

/// The key of an instance: the value of the key path of `instances`.
///
/// It displays as `iris list` writes it: an int as its digits and a string
/// as it is.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum InstanceKey {
    Int(i64),
    String(String),
}
impl fmt::Display for InstanceKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Int(key) => key.fmt(f),
            Self::String(key) => f.write_str(key),
        }
    }
}
impl From<i64> for InstanceKey {
    fn from(key: i64) -> Self {
        Self::Int(key)
    }
}
impl From<&str> for InstanceKey {
    fn from(key: &str) -> Self {
        Self::String(key.into())
    }
}
impl From<String> for InstanceKey {
    fn from(key: String) -> Self {
        Self::String(key)
    }
}
impl InstanceKey {
    /// `{"type":"int","value":i}` or `{"type":"string","value":s}`.
    fn document(&self) -> Json {
        match self {
            Self::Int(value) => json!({"type": "int", "value": value}),
            Self::String(value) => json!({"type": "string", "value": value}),
        }
    }
}
/// Which instance of a file a read returns: the one at a zero-based index,
/// or the only one with a key. A key never selects by position, so the
/// string `"2"` is no index.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Selector {
    Index(u64),
    Key(InstanceKey),
}
impl Selector {
    /// The instance whose key is `key`, an int or a string:
    /// `Selector::key(7)` or `Selector::key("ta01")`. A position is always
    /// `Selector::Index`.
    pub fn key(key: impl Into<InstanceKey>) -> Self {
        Self::Key(key.into())
    }
}
/// Every instance of a file, in file order, as [`Spec::read_all`] returns
/// them. Each is a complete record with the shared prefix fields.
///
/// [`Spec::read_all`]: crate::Spec::read_all
#[derive(Debug, Clone)]
pub struct Instances {
    pub(crate) schema: Schema,
    pub(crate) items: Vec<Data>,
}
impl Instances {
    /// The record schema of each instance, which exists without instances.
    pub fn schema(&self) -> &Schema {
        &self.schema
    }
    pub fn len(&self) -> usize {
        self.items.len()
    }
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
    /// The instance at the zero-based `index`.
    pub fn get(&self, index: usize) -> Option<&Data> {
        self.items.get(index)
    }
    pub fn iter(&self) -> std::slice::Iter<'_, Data> {
        self.items.iter()
    }
    /// The instances, each owning its data.
    pub fn into_vec(self) -> Vec<Data> {
        self.items
    }
    /// The canonical document `{"iris":"1.0","schema":{"array":S},"data":[...]}`,
    /// followed by a newline.
    pub fn to_json(&self) -> Result<Vec<u8>, serde_json::Error> {
        let mut out = Vec::new();
        self.write_json(&mut out)?;
        Ok(out)
    }
    /// Write [`to_json`](Self::to_json).
    pub fn write_json(&self, out: &mut impl Write) -> Result<(), serde_json::Error> {
        let data: Vec<Json> = self
            .items
            .iter()
            .map(|item| {
                item.record()
                    .expect("an instance is a record")
                    .canonical_data()
            })
            .collect();
        let document = json!({
            "iris": "1.0",
            "schema": {"array": schema_json(&self.schema)},
            "data": data,
        });
        serde_json::to_writer(&mut *out, &document)?;
        out.write_all(b"\n").map_err(serde_json::Error::io)
    }
}
impl<'a> IntoIterator for &'a Instances {
    type Item = &'a Data;
    type IntoIter = std::slice::Iter<'a, Data>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
/// The instances of a file in input order, with their keys and first failed
/// checks, as [`Spec::catalog`] lists them. It holds no instance data.
///
/// [`Spec::catalog`]: crate::Spec::catalog
#[derive(Debug, Clone, Default)]
pub struct Catalog {
    pub(crate) entries: Vec<CatalogEntry>,
}
/// One instance of a [`Catalog`].
#[derive(Debug, Clone)]
pub struct CatalogEntry {
    pub(crate) index: u64,
    pub(crate) key: Option<InstanceKey>,
    pub(crate) rejection: Option<Error>,
}
impl Catalog {
    pub fn entries(&self) -> &[CatalogEntry] {
        &self.entries
    }
    pub fn len(&self) -> usize {
        self.entries.len()
    }
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
    /// The canonical document `{"iris":"1.0","catalog":[...]}`, followed by
    /// a newline.
    pub fn to_json(&self) -> Result<Vec<u8>, serde_json::Error> {
        let mut out = Vec::new();
        self.write_json(&mut out)?;
        Ok(out)
    }
    /// Write [`to_json`](Self::to_json).
    pub fn write_json(&self, out: &mut impl Write) -> Result<(), serde_json::Error> {
        let entries: Vec<Json> = self.entries.iter().map(CatalogEntry::document).collect();
        serde_json::to_writer(&mut *out, &json!({"iris": "1.0", "catalog": entries}))?;
        out.write_all(b"\n").map_err(serde_json::Error::io)
    }
}
impl CatalogEntry {
    /// The zero-based index of the instance.
    pub fn index(&self) -> u64 {
        self.index
    }
    /// The instance's key, or `None` without a key path or when the key's
    /// optional value is absent.
    pub fn key(&self) -> Option<&InstanceKey> {
        self.key.as_ref()
    }
    /// The instance's first failed check, or `None` when every check held.
    pub fn rejection(&self) -> Option<&Error> {
        self.rejection.as_ref()
    }
    fn document(&self) -> Json {
        let mut entry = serde_json::Map::new();
        entry.insert("index".into(), json!(self.index));
        if let Some(key) = &self.key {
            entry.insert("key".into(), key.document());
        }
        entry.insert(
            "rejection".into(),
            self.rejection.as_ref().map_or(Json::Null, Error::document),
        );
        Json::Object(entry)
    }
}
