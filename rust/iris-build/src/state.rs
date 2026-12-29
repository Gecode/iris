//! What a builder has recorded: the text as tokens, and the definitions,
//! records and lexical scopes that name its handles.
use crate::error::{BuildErrorKind, Issue};
use crate::expr::Op;
use crate::field::{Field, Origin, intern_path};
use gecode_iris_core::handle::{self, Depth, Leaf, Presence};
use gecode_iris_core::record::Schema;
use gecode_iris_core::{AccessError, CallSite};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};

pub(crate) type Shared = Rc<RefCell<State>>;

/// The precedence an expression is printed at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Level {
    /// Any expression.
    Expr,
    /// A sum or tighter: a comparison operand or a range bound.
    Sum,
    /// An atom: a literal, a path, a call or a parenthesized expression.
    Atom,
    /// The count of `instances`: an atom, but not a path whose first name is
    /// `key`, which would begin the key clause instead.
    Count,
}

/// The text of a reader, before it joins a statement.
#[doc(hidden)]
#[derive(Debug, Clone)]
pub struct Opaque(pub(crate) Vec<Token>);

/// One piece of the emitted text.
#[derive(Debug, Clone)]
pub(crate) enum Token {
    /// A new statement at the current depth, which starts at `site`.
    Statement(CallSite),
    Text(String),
    Expr(Vec<Op>, Level),
    /// ` {`, then one more level of indentation.
    Open,
    /// The end of a block; `{}` when nothing came since its `Open`.
    Close,
    /// Tokens supplied later, such as a branch's pattern.
    Slot(usize),
    /// The start (`true`) or end of a capture's reader inside a pattern
    /// string, whose text is escaped once more, since the reader is read
    /// from the decoded pattern.
    InString(bool),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Field,
    Local,
    Param,
    Type,
    Index,
}

#[derive(Debug)]
pub(crate) struct Definition {
    /// `None` for an index, which is named when printed.
    pub name: Option<&'static str>,
    pub kind: Kind,
    pub scope: usize,
    /// The record a field belongs to.
    pub record: usize,
    /// The record a field opens, when it is a record or an array of them.
    pub own: Option<usize>,
    pub site: CallSite,
}

/// `handle::check` of a value type, depth and presence, which takes the schema,
/// the path and the tags of the arms that define the field.
pub(crate) type HandleCheck = fn(&Schema, &[&str], &[&str]) -> Result<(), AccessError>;

/// A handle of a result field that the builder returned, with the check of
/// its value type, depth and presence.
#[derive(Debug)]
pub(crate) struct Returned {
    pub path: &'static [&'static str],
    pub site: CallSite,
    /// The tags of the choice arms the field is defined in, outermost first.
    pub arms: Vec<&'static str>,
    pub check: HandleCheck,
}

#[derive(Debug)]
pub(crate) struct RecordNode {
    pub parent: Option<usize>,
    /// The field that opens this record, from its parent.
    pub segment: &'static str,
    /// The body of a `type`, whose paths start at the record itself.
    pub detached: bool,
}

#[derive(Debug)]
pub(crate) struct LexicalScope {
    pub parent: Option<usize>,
    pub record: usize,
    /// The tag of the choice arm that the scope is the block of.
    pub tag: Option<&'static str>,
    pub names: Vec<(&'static str, usize)>,
}

#[derive(Debug)]
pub(crate) struct State {
    pub id: u32,
    pub tokens: Vec<Token>,
    pub slots: Vec<Option<Vec<Token>>>,
    pub definitions: Vec<Definition>,
    pub records: Vec<RecordNode>,
    pub scopes: Vec<LexicalScope>,
    /// The scopes whose closures are running, innermost last.
    pub open: Vec<usize>,
    pub issues: Vec<Issue>,
    /// The handles of result fields the builder returned, which `build()`
    /// checks against the schema.
    pub returned: Vec<Returned>,
    /// Readers begun and not finished, by their call sites.
    pub pending: Vec<(u32, usize, CallSite)>,
    /// Captures by definition: the scalar they read, and whether a pattern
    /// holds them yet.
    pub captures: Vec<(usize, Vec<Token>, bool)>,
    next_reader: u32,
}

impl State {
    pub fn new() -> Shared {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        Rc::new(RefCell::new(Self {
            id: NEXT.fetch_add(1, Ordering::Relaxed),
            tokens: Vec::new(),
            slots: Vec::new(),
            definitions: Vec::new(),
            records: vec![RecordNode {
                parent: None,
                segment: "",
                detached: true,
            }],
            scopes: vec![LexicalScope {
                parent: None,
                record: 0,
                tag: None,
                names: Vec::new(),
            }],
            open: vec![0],
            issues: Vec::new(),
            returned: Vec::new(),
            pending: Vec::new(),
            captures: Vec::new(),
            next_reader: 0,
        }))
    }

    pub fn issue(&mut self, kind: BuildErrorKind, message: impl Into<String>, site: CallSite) {
        self.issues.push(Issue::new(kind, message, site));
    }

    /// Record a scope problem unless `scope` is the innermost open scope and
    /// no reader is half written.
    pub fn check_open(&mut self, scope: usize, site: CallSite) {
        if self.open.last() != Some(&scope) {
            self.issue(
                BuildErrorKind::Scope,
                "this statement goes to a block that is not the innermost open one",
                site,
            );
        }
        if let Some(&(_, _, begun)) = self
            .pending
            .iter()
            .rev()
            .find(|(_, owner, _)| *owner == scope)
        {
            let mut issue = Issue::new(
                BuildErrorKind::Scope,
                "this statement starts before the reader begun at the other call site is finished",
                site,
            );
            issue.other = Some(begun);
            self.issues.push(issue);
            self.pending.retain(|(_, owner, _)| *owner != scope);
        }
    }

    pub fn begin_reader(&mut self, site: CallSite, scope: usize) -> u32 {
        self.next_reader += 1;
        self.pending.push((self.next_reader, scope, site));
        self.next_reader
    }

    pub fn finish_reader(&mut self, reader: u32) {
        self.pending.retain(|&(id, _, _)| id != reader);
    }

    pub fn slot(&mut self) -> usize {
        self.slots.push(None);
        self.slots.len() - 1
    }

    pub fn fill(&mut self, slot: usize, tokens: Vec<Token>, site: CallSite) {
        if self.slots[slot].is_some() {
            self.issue(
                BuildErrorKind::Scope,
                "this block already has its pattern",
                site,
            );
        } else {
            self.slots[slot] = Some(tokens);
        }
    }

    pub fn record(&mut self, parent: usize, segment: &'static str) -> usize {
        self.records.push(RecordNode {
            parent: Some(parent),
            segment,
            detached: false,
        });
        self.records.len() - 1
    }

    /// The record of a type body: named from the enclosing block, with
    /// paths that start at itself.
    pub fn detached_record(&mut self, parent: usize) -> usize {
        let record = self.record(parent, "");
        self.records[record].detached = true;
        record
    }

    pub fn scope(&mut self, parent: usize, record: usize) -> usize {
        self.scopes.push(LexicalScope {
            parent: Some(parent),
            record,
            tag: None,
            names: Vec::new(),
        });
        self.scopes.len() - 1
    }

    /// The block of the choice arm `tag`, whose fields join `record`.
    pub fn arm_scope(&mut self, parent: usize, record: usize, tag: &'static str) -> usize {
        let scope = self.scope(parent, record);
        self.scopes[scope].tag = Some(tag);
        scope
    }

    /// The tags of the choice arms that `origin` is defined in, outermost
    /// first.
    fn arms(&self, origin: Origin) -> Vec<&'static str> {
        let mut tags = Vec::new();
        let mut scope = match origin {
            Origin::Definition {
                builder,
                definition,
            } if builder == self.id => Some(self.definitions[definition as usize].scope),
            _ => None,
        };
        while let Some(id) = scope {
            tags.extend(self.scopes[id].tag);
            scope = self.scopes[id].parent;
        }
        tags.reverse();
        tags
    }

    pub fn define(
        &mut self,
        scope: usize,
        name: Option<&'static str>,
        kind: Kind,
        site: CallSite,
    ) -> usize {
        let record = self.scopes[scope].record;
        self.definitions.push(Definition {
            name,
            kind,
            scope,
            record,
            own: None,
            site,
        });
        let definition = self.definitions.len() - 1;
        if let Some(name) = name {
            self.scopes[scope].names.push((name, definition));
        }
        definition
    }

    /// Also make `definition` visible by name in `scope`, as the fields of
    /// a `line { ... }` are in the enclosing block.
    pub fn export(&mut self, scope: usize, definition: usize) {
        if let Some(name) = self.definitions[definition].name {
            self.scopes[scope].names.push((name, definition));
        }
    }

    pub fn origin(&self, definition: usize) -> Origin {
        Origin::Definition {
            builder: self.id,
            definition: u32::try_from(definition).expect("fewer than 2^32 definitions"),
        }
    }

    /// The handle of the field at `path`, defined in `record`, kept for
    /// `build()` to check when the field is part of the result.
    pub fn returned<V: Leaf, D: Depth, O: Presence>(
        &mut self,
        record: usize,
        path: &'static [&'static str],
        origin: Origin,
        site: CallSite,
    ) -> Field<V, D, O> {
        if self.in_result(record) {
            self.returned.push(Returned {
                path,
                site,
                arms: self.arms(origin),
                check: handle::check::<V, D, O>,
            });
        }
        Field::new(path, origin)
    }

    /// Whether the fields of `record` are part of the result: neither in
    /// the body of a type nor below a discarded read.
    fn in_result(&self, mut record: usize) -> bool {
        while let Some(parent) = self.records[record].parent {
            if self.records[record].detached || self.records[record].segment == "_" {
                return false;
            }
            record = parent;
        }
        true
    }

    /// The result path of a field defined in `record`.
    pub fn path(&self, record: usize, name: &str) -> &'static [&'static str] {
        let mut segments = vec![name];
        let mut node = record;
        while !self.records[node].detached {
            segments.push(self.records[node].segment);
            node = self.records[node].parent.expect("the root is detached");
        }
        segments.reverse();
        intern_path(&segments)
    }

    fn lookup(&self, mut scope: usize, name: &str) -> Option<usize> {
        loop {
            let names = &self.scopes[scope].names;
            if let Some(&(_, definition)) = names.iter().rev().find(|(n, _)| *n == name) {
                return Some(definition);
            }
            scope = self.scopes[scope].parent?;
        }
    }

    fn ancestors(&self, mut record: usize) -> Vec<usize> {
        let mut chain = vec![record];
        while let Some(parent) = self.records[record].parent {
            chain.push(parent);
            record = parent;
        }
        chain
    }

    fn definition(&self, origin: Origin, site: CallSite) -> Result<usize, Issue> {
        match origin {
            Origin::Definition {
                builder,
                definition,
            } if builder == self.id => Ok(definition as usize),
            Origin::Definition { .. } => Err(Issue::new(
                BuildErrorKind::Provenance,
                "this handle belongs to another builder",
                site,
            )),
            Origin::Declared(path) => Err(Issue::new(
                BuildErrorKind::Provenance,
                format!(
                    "the declared field '{}' is not a handle of this builder",
                    path.join(".")
                ),
                site,
            )),
        }
    }

    /// The text that names `origin` from `scope`.
    fn name_from(&self, scope: usize, origin: Origin, site: CallSite) -> Result<Op, Issue> {
        let definition = self.definition(origin, site)?;
        let target = &self.definitions[definition];
        let Some(name) = target.name else {
            return if self.reaches(scope, target.scope) {
                Ok(Op::Index(definition as u32))
            } else {
                Err(self.unreachable(definition, site))
            };
        };
        if target.kind != Kind::Field {
            return match self.lookup(scope, name) {
                Some(found) if found == definition => Ok(Op::Path(name.into())),
                Some(found) => Err(self.shadowed(name, found, site)),
                None => Err(self.unreachable(definition, site)),
            };
        }
        // Name a field from the nearest record that encloses both.
        let use_chain = self.ancestors(self.scopes[scope].record);
        let target_chain = self.ancestors(target.record);
        let common = target_chain
            .iter()
            .position(|record| use_chain.contains(record))
            .expect("the root encloses every record");
        let mut segments: Vec<&str> = target_chain[..common]
            .iter()
            .rev()
            .map(|&record| self.records[record].segment)
            .collect();
        segments.push(name);
        let first = segments[0];
        let expected = if common == 0 {
            definition
        } else {
            // The field that opens the outermost record on the way down.
            let outer = target_chain[common - 1];
            match self.opener(outer) {
                Some(opener) => opener,
                None => return Ok(Op::Path(segments.join("."))),
            }
        };
        match self.lookup(scope, first) {
            Some(found) if found == expected || self.same_field(found, expected) => {
                Ok(Op::Path(segments.join(".")))
            }
            Some(found) => Err(self.shadowed(first, found, site)),
            None => Err(self.unreachable(definition, site)),
        }
    }

    /// The field that opens `record`.
    fn opener(&self, record: usize) -> Option<usize> {
        self.definitions
            .iter()
            .position(|definition| definition.own == Some(record))
    }

    fn same_field(&self, left: usize, right: usize) -> bool {
        let (left, right) = (&self.definitions[left], &self.definitions[right]);
        left.kind == Kind::Field && left.name == right.name && left.record == right.record
    }

    fn reaches(&self, mut scope: usize, target: usize) -> bool {
        loop {
            if scope == target {
                return true;
            }
            match self.scopes[scope].parent {
                Some(parent) => scope = parent,
                None => return false,
            }
        }
    }

    fn unreachable(&self, definition: usize, site: CallSite) -> Issue {
        let target = &self.definitions[definition];
        let mut issue = Issue::new(
            BuildErrorKind::Reference,
            format!(
                "'{}' is out of reach here; it is defined at the other call site",
                target.name.unwrap_or("the index")
            ),
            site,
        );
        issue.other = Some(target.site);
        issue
    }

    fn shadowed(&self, name: &str, found: usize, site: CallSite) -> Issue {
        let mut issue = Issue::new(
            BuildErrorKind::Reference,
            format!("'{name}' here names the definition at the other call site"),
            site,
        );
        issue.other = Some(self.definitions[found].site);
        issue
    }

    /// The path from the record of `base` to the field `target`.
    fn member_path(
        &self,
        base: Option<Origin>,
        target: Origin,
        site: CallSite,
    ) -> Result<String, Issue> {
        if let Origin::Declared(path) = target {
            if let Some(Origin::Declared(prefix)) = base
                && path.starts_with(prefix)
                && path.len() > prefix.len()
            {
                return Ok(path[prefix.len()..].join("."));
            }
            return Ok(path.join("."));
        }
        let definition = self.definition(target, site)?;
        let target_definition = &self.definitions[definition];
        let chain = self.ancestors(target_definition.record);
        let base_record = match base {
            Some(origin @ Origin::Definition { .. }) => {
                let base = self.definition(origin, site)?;
                self.definitions[base].own
            }
            _ => None,
        };
        let stop = base_record
            .and_then(|record| chain.iter().position(|&r| r == record))
            .unwrap_or(chain.len() - 1);
        let mut segments: Vec<&str> = chain[..stop]
            .iter()
            .rev()
            .map(|&record| self.records[record].segment)
            .collect();
        segments.push(target_definition.name.unwrap_or("_"));
        Ok(segments.join("."))
    }

    /// `ops` with every handle named from `scope`. Problems become issues,
    /// and their handles print as `_`.
    pub fn resolve(&mut self, scope: usize, ops: Vec<Op>, site: CallSite) -> Vec<Op> {
        let mut bases: Vec<Option<Origin>> = Vec::new();
        let mut resolved = Vec::with_capacity(ops.len());
        for op in ops {
            let (pops, base) = match &op {
                Op::Ref(origin) => (0, Some(*origin)),
                Op::Binder(_, domain) => (0, *domain),
                Op::At => (2, None),
                Op::MemberOf(origin) => (1, Some(*origin)),
                Op::Unary(_) | Op::Is(_) | Op::Member(_) | Op::Call(_) => (1, None),
                Op::Binary(_) => (2, None),
                Op::Comprehension { filter, .. } => (2 + usize::from(*filter), None),
                _ => (0, None),
            };
            let operand = (pops > 0)
                .then(|| bases.len().checked_sub(pops).map(|at| bases[at]))
                .flatten();
            bases.truncate(bases.len().saturating_sub(pops));
            let op = match op {
                Op::Ref(origin) => match self.name_from(scope, origin, site) {
                    Ok(op) => op,
                    Err(issue) => self.failed(issue),
                },
                Op::MemberOf(target) => match self.member_path(operand.flatten(), target, site) {
                    Ok(path) => Op::Member(crate::field::intern(&path)),
                    Err(issue) => self.failed(issue),
                },
                other => other,
            };
            // An element keeps the base of its array.
            bases.push(if matches!(op, Op::At) {
                operand.flatten()
            } else {
                base
            });
            resolved.push(op);
        }
        resolved
    }

    /// Bind the capture `origin` into a pattern: its name and scalar.
    pub fn bind_capture(
        &mut self,
        origin: Origin,
        site: CallSite,
    ) -> Option<(&'static str, Vec<Token>)> {
        let definition = match self.definition(origin, site) {
            Ok(definition) => definition,
            Err(issue) => {
                self.issues.push(issue);
                return None;
            }
        };
        let Some(entry) = self.captures.iter_mut().find(|(d, ..)| *d == definition) else {
            self.issue(
                BuildErrorKind::Reference,
                "this handle is not a capture; make one with `capture`",
                site,
            );
            return None;
        };
        if entry.2 {
            let mut issue = Issue::new(
                BuildErrorKind::Reference,
                "this capture is already bound in another pattern",
                site,
            );
            issue.other = Some(self.definitions[definition].site);
            self.issues.push(issue);
            return None;
        }
        entry.2 = true;
        let scalar = entry.1.clone();
        Some((self.definitions[definition].name.unwrap_or("_"), scalar))
    }

    fn failed(&mut self, issue: Issue) -> Op {
        self.issues.push(issue);
        Op::Path("_".into())
    }
}
