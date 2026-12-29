//! The whole-file loop: the prefix once, then the body of `instances` once
//! per instance. Read, read-all and catalog share it and differ only in what
//! they keep of each completed instance.
use super::{Evaluated, Execution};
use crate::{
    CatalogEntry, Data, Error, Failure, InstanceKey, Selector,
    record::{Column, RecordData},
};
use gecode_iris_sema::prepare::{Instances, Prepared, Statement};

/// What a whole-file operation keeps.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Collect<'s> {
    /// The record of the instance the selector names, or of the only
    /// instance.
    Select(Option<&'s Selector>),
    /// Every record, in file order.
    All,
    /// The index, key and first failed check of every instance.
    Catalog,
}
/// The result of a whole-file operation.
pub(crate) enum Outcome {
    Selected(RecordData),
    All(Vec<Data>),
    Catalog(Vec<CatalogEntry>),
}
impl Collect<'_> {
    /// The outcome for a file without `instances`, which is one instance at
    /// index 0 without a key.
    pub(crate) fn single(self, record: RecordData) -> Result<Outcome, Failure> {
        match self {
            Self::Select(None | Some(Selector::Index(0))) => Ok(Outcome::Selected(record)),
            Self::Select(Some(selector)) => Err(no_match(selector).into()),
            Self::All => Ok(Outcome::All(vec![Data::from_record(record)])),
            Self::Catalog => Ok(Outcome::Catalog(vec![CatalogEntry {
                index: 0,
                key: None,
                rejection: None,
            }])),
        }
    }
}
/// What an operation has kept of the instances completed so far.
pub(super) struct Sink<'p> {
    collect: Collect<'p>,
    prepared: &'p Prepared,
    /// The number of completed instances.
    count: u64,
    /// The number of instances that match the selector.
    matches: u64,
    /// The columns and rejection of the first match.
    selected: Option<(Vec<Column>, Option<Error>)>,
    all: Vec<Data>,
    first_rejection: Option<Error>,
    catalog: Vec<CatalogEntry>,
}
impl<'p> Sink<'p> {
    pub(super) fn new(collect: Collect<'p>, prepared: &'p Prepared) -> Self {
        Self {
            collect,
            prepared,
            count: 0,
            matches: 0,
            selected: None,
            all: Vec::new(),
            first_rejection: None,
            catalog: Vec::new(),
        }
    }
    /// Keep what the operation needs of instance `index`, whose fields and
    /// the prefix's are in `columns`.
    fn accept(
        &mut self,
        index: u64,
        key: Option<InstanceKey>,
        rejection: Option<Error>,
        columns: &[Column],
    ) {
        self.count += 1;
        match self.collect {
            Collect::Select(selector) => {
                let matches = match selector {
                    None => true,
                    Some(Selector::Index(wanted)) => *wanted == index,
                    Some(Selector::Key(wanted)) => key.as_ref() == Some(wanted),
                };
                if matches {
                    self.matches += 1;
                    if self.selected.is_none() {
                        self.selected = Some((columns.to_vec(), rejection));
                    }
                }
            }
            Collect::All => {
                if self.first_rejection.is_some() {
                    return;
                }
                match rejection {
                    Some(rejection) => {
                        self.first_rejection = Some(rejection);
                        self.all = Vec::new();
                    }
                    None => {
                        let record = record(self.prepared, columns.to_vec());
                        self.all.push(Data::from_record(record));
                    }
                }
            }
            Collect::Catalog => self.catalog.push(CatalogEntry {
                index,
                key,
                rejection,
            }),
        }
        #[cfg(test)]
        tests::observe(columns, self.selected.as_ref().map(|(kept, _)| &kept[..]));
    }
    /// After the file has been validated, resolve the selection and then
    /// report a relevant rejection.
    pub(super) fn finish(self) -> Result<Outcome, Failure> {
        match self.collect {
            Collect::Select(selector) => {
                let unique = match selector {
                    None => self.count == 1,
                    Some(_) => self.matches == 1,
                };
                if !unique {
                    return Err(match selector {
                        None => Error::caller(
                            "E-CALL-SELECTION",
                            format!(
                                "the file has {} instances, so a read needs a selector",
                                self.count
                            ),
                        ),
                        Some(Selector::Key(key)) if self.matches > 1 => Error::caller(
                            "E-CALL-SELECTION",
                            format!(
                                "{} instances have the key {}; select one by index",
                                self.matches,
                                shown(key)
                            ),
                        ),
                        Some(selector) => no_match(selector),
                    }
                    .into());
                }
                let (columns, rejection) = self.selected.expect("a unique match");
                match rejection {
                    Some(rejection) => Err(rejection.into()),
                    None => Ok(Outcome::Selected(record(self.prepared, columns))),
                }
            }
            Collect::All => match self.first_rejection {
                Some(rejection) => Err(rejection.into()),
                None => Ok(Outcome::All(self.all)),
            },
            Collect::Catalog => Ok(Outcome::Catalog(self.catalog)),
        }
    }
}
/// The public record of an instance's columns.
fn record(prepared: &Prepared, mut columns: Vec<Column>) -> RecordData {
    Column::relink(&mut columns, &prepared.storage, &prepared.schema, 0);
    RecordData {
        schema: prepared.schema.clone(),
        columns,
    }
}
/// The failure of a selector that matches no instance.
fn no_match(selector: &Selector) -> Error {
    Error::caller(
        "E-CALL-SELECTION",
        match selector {
            Selector::Index(index) => format!("the file has no instance at index {index}"),
            Selector::Key(key) => format!("no instance has the key {}", shown(key)),
        },
    )
}
/// A key as a message shows it.
fn shown(key: &InstanceKey) -> String {
    match key {
        InstanceKey::Int(value) => value.to_string(),
        InstanceKey::String(text) => format!("\"{}\"", gecode_iris_syntax::shown_text(text)),
    }
}
/// `failure` with `index` as its instance, unless it already has one.
fn in_instance(failure: Failure, index: u64) -> Failure {
    match failure {
        Failure::Language(mut error) => {
            error.details.instance.get_or_insert(index);
            Failure::Language(error)
        }
        failure => failure,
    }
}
impl<'a> Execution<'a> {
    /// Read the prefix, then each instance, handing every completed instance
    /// to `sink` and then removing its values.
    pub(super) fn instances(
        &mut self,
        prefix: &'a [Statement],
        instances: &'a Instances,
        sink: &mut Sink<'_>,
    ) -> Result<(), Failure> {
        let entry = self.cursor.offset;
        self.entered(entry, 0, |this| {
            this.instances_from(entry, prefix, instances, sink)
        })
    }
    /// [`instances`](Self::instances) from the prefix entered at `entry`.
    fn instances_from(
        &mut self,
        entry: usize,
        prefix: &'a [Statement],
        instances: &'a Instances,
        sink: &mut Sink<'_>,
    ) -> Result<(), Failure> {
        self.frames.push(self.bindings.len());
        self.statements(prefix, 0)?;
        let count = match &instances.count {
            Some(count) => {
                let value = self.eval_int(count)?;
                Some(u64::try_from(value).map_err(|_| {
                    self.evaluation_error("E-EVAL-COUNT", "count is negative", count.span)
                })?)
            }
            None => None,
        };
        let Column::Record { fields, .. } = &self.columns[0] else {
            unreachable!("root record")
        };
        // The body's fields and everything below them follow the prefix's.
        let first = fields
            .get(instances.first_field)
            .copied()
            .unwrap_or(self.columns.len());
        let prefix_computed = self
            .records
            .last()
            .map_or(0, |record| record.computed.len());
        let mut index = 0;
        loop {
            let more = match (count, instances.start) {
                (Some(count), _) => index < count,
                (None, Some(start)) => self.has_next(start)?,
                (None, None) => unreachable!("an uncounted body has a start"),
            };
            if !more {
                break;
            }
            self.instance = Some(index);
            let key = self
                .instance_body(instances, count.is_none())
                .map_err(|failure| in_instance(failure, index))?;
            let rejection = self.rejection.take();
            self.instance = None;
            self.finish_record(0, entry);
            sink.accept(index, key, rejection, &self.columns);
            // Only the prefix stays for the next instance.
            if let Column::Record { len, .. } = &mut self.columns[0] {
                *len = 0;
            }
            self.origins[0].pop();
            if let Some(record) = self.records.last_mut() {
                record.computed.truncate(prefix_computed);
            }
            for column in first..self.columns.len() {
                self.columns[column].clear();
                self.origins[column].clear();
            }
            index += 1;
        }
        self.bindings
            .truncate(self.frames.pop().expect("the root frame"));
        Ok(())
    }
    /// Read one instance's body in a scope inside the prefix's and return
    /// its key. An uncounted body must read input.
    fn instance_body(
        &mut self,
        instances: &'a Instances,
        uncounted: bool,
    ) -> Result<Option<InstanceKey>, Failure> {
        let entry = self.cursor.offset;
        self.frame(|this| {
            this.statements(&instances.statements, 0)?;
            if uncounted && this.cursor.offset == entry {
                return Err(this.cursor_error(
                    "E-NO-PROGRESS",
                    "an instance read no input",
                    instances.keyword,
                ));
            }
            let Some(key) = &instances.key else {
                return Ok(None);
            };
            Ok(match this.compute(key)? {
                Evaluated::Absent(_) => None,
                value => Some(match this.scalar_value(&value)? {
                    super::scalar::Scalar::Int(value) => InstanceKey::Int(value),
                    super::scalar::Scalar::String(text) => InstanceKey::String(text),
                    _ => unreachable!("a prepared key is an int or a string"),
                }),
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::{InstanceKey, Params, ReadOptions, Selector, Spec, record::Column};
    use std::cell::Cell;

    thread_local! {
        /// The most values a selection has held at once: those of the
        /// prefix and the instance being read, and those of its match.
        static PEAK_VALUES: Cell<usize> = const { Cell::new(0) };
    }

    pub(super) fn observe(live: &[Column], kept: Option<&[Column]>) {
        let values = |columns: &[Column]| columns.iter().map(Column::len).sum::<usize>();
        let held = values(live) + kept.map_or(0, values);
        PEAK_VALUES.with(|peak| peak.set(peak.get().max(held)));
    }

    /// The peak values of selecting `selector` from `count` instances.
    fn peak(spec: &Spec, count: usize, selector: &Selector) -> usize {
        let input: String = (0..count)
            .map(|index| format!("i{index}\n1 2 3 4 5 6 7 8\n"))
            .collect();
        PEAK_VALUES.with(|peak| peak.set(0));
        let options = ReadOptions::default();
        spec.read_instance(
            input.as_bytes(),
            "input",
            &Params::new(),
            selector,
            &options,
        )
        .unwrap();
        PEAK_VALUES.with(Cell::get)
    }

    #[test]
    fn selecting_one_instance_holds_as_many_values_whatever_the_file_length() {
        let spec = Spec::parse(
            b"instances key name {\n  line \"{name:word}\"\n  values: line [] int\n}\n",
            "spec",
        )
        .unwrap();
        let first = Selector::Key(InstanceKey::String("i0".into()));
        for selector in [Selector::Index(0), first, Selector::Index(9)] {
            let small = peak(&spec, 10, &selector);
            let large = peak(&spec, 20_000, &selector);
            println!("{selector:?}: at most {small} values of 10 instances, {large} of 20000");
            assert_eq!(small, large, "{selector:?}");
        }
    }
}
