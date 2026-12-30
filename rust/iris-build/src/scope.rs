//! Blocks and their statements, sections, choices and the builder itself.
use crate::error::{BuildError, BuildErrorKind, Issue};
use crate::expr::{Bool, Int, IntoExpr, Op, Operand, Record};
use crate::field::{Field, Local, Origin, Param, Valued, intern};
use crate::pattern::Pattern;
use crate::reader::{Discard, Inline, Named, NamedReader, Raise, Read, Reads, Scalar, Target};
use crate::state::{Kind, Level, Returned, Shared, State, Token};
use crate::text::{name_problem, quoted};
use gecode_iris_core::handle::{D0, Depth, Leaf, Maybe, Presence, Required};
use gecode_iris_core::{AccessError, CallSite, Library, Spec};
use std::marker::PhantomData;
use std::panic::Location;

/// What a block was opened for.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Context {
    /// The slot of the pattern the block's statements must supply.
    pub pattern: Option<usize>,
    pub site: CallSite,
}

/// An open block: its statements become fields of one record. `D` counts
/// the arrays between the root and that record, and `O` says whether the
/// record can be absent.
pub struct Scope<D = D0, O = Required> {
    pub(crate) state: Shared,
    pub(crate) id: usize,
    context: Context,
    marker: PhantomData<fn() -> (D, O)>,
}

/// `name` interned, with a `Printable` issue at `site` unless it is a name.
pub(crate) fn checked_name(state: &mut State, name: &str, site: CallSite) -> &'static str {
    if let Some(problem) = name_problem(name) {
        state.issue(BuildErrorKind::Printable, problem, site);
    }
    intern(name)
}

impl<D: Depth, O: Presence> Scope<D, O> {
    /// Run `body` in a new block of `record`, inside the scope `parent`.
    pub(crate) fn enter<R>(
        state: &Shared,
        parent: usize,
        record: usize,
        context: Context,
        body: impl FnOnce(&Self) -> R,
    ) -> R {
        let id = state.borrow_mut().scope(parent, record);
        Self::run(state, id, context, body)
    }

    fn run<R>(state: &Shared, id: usize, context: Context, body: impl FnOnce(&Self) -> R) -> R {
        state.borrow_mut().open.push(id);
        let scope = Self {
            state: state.clone(),
            id,
            context,
            marker: PhantomData,
        };
        let result = body(&scope);
        let mut state = state.borrow_mut();
        state.open.pop();
        if let Some(slot) = context.pattern
            && state.slots[slot].is_none()
        {
            state.issue(
                BuildErrorKind::Scope,
                "this pattern reader needs its pattern; give it with `pattern`",
                context.site,
            );
        }
        result
    }

    pub(crate) fn open_block(&self) {
        self.state.borrow_mut().tokens.push(Token::Open);
    }

    pub(crate) fn close_block(&self) {
        self.state.borrow_mut().tokens.push(Token::Close);
    }

    /// Begin a statement: check the block and push its first tokens.
    fn statement(&self, site: CallSite, tokens: Vec<Token>) {
        let mut state = self.state.borrow_mut();
        state.check_open(self.id, site);
        state.tokens.push(Token::Statement(site));
        self.push_with(&mut state, tokens, site);
    }

    fn push_with(&self, state: &mut State, tokens: Vec<Token>, site: CallSite) {
        for token in tokens {
            let token = match token {
                Token::Expr(ops, level) => Token::Expr(state.resolve(self.id, ops, site), level),
                other => other,
            };
            state.tokens.push(token);
        }
    }

    /// `name: reader`: a field, finished by its reader.
    #[track_caller]
    pub fn field(&self, name: &str) -> Read<D, O, Named> {
        let site = Location::caller();
        let name = checked_name(&mut self.state.borrow_mut(), name, site);
        Read::begin(&self.state, self.id, Named(name), site, format!("{name}: "))
    }

    /// `_: reader`: a read whose value is not kept.
    #[track_caller]
    pub fn discard(&self) -> Read<D, O, Discard> {
        Read::begin(
            &self.state,
            self.id,
            Discard,
            Location::caller(),
            "_: ".into(),
        )
    }

    fn define(&self, name: &'static str, kind: Kind, site: CallSite) -> Origin {
        let mut state = self.state.borrow_mut();
        let definition = state.define(self.id, Some(name), kind, site);
        state.origin(definition)
    }

    /// `name = expr`: a computed field, whose handle has the depth and
    /// presence of the block. A value with arrays of its own, such as the
    /// projection `xs.x`, or one that can be absent needs
    /// [`Scope::compute_as`]; `build()` reports a handle that does not fit.
    #[track_caller]
    pub fn compute<X: IntoExpr>(&self, name: &str, value: X) -> Field<X::Value, D, O>
    where
        X::Value: Valued,
    {
        self.compute_as::<D, O, X>(name, value)
    }

    /// `name = expr`: a computed field whose handle has depth `E` and
    /// presence `P`, as `b.compute_as::<D1, Required, _>("copy", xs_x)` for
    /// a copy of the projection `xs.x`. `build()` checks them against the
    /// reader spec's schema.
    #[track_caller]
    pub fn compute_as<E: Depth, P: Presence, X: IntoExpr>(
        &self,
        name: &str,
        value: X,
    ) -> Field<X::Value, E, P>
    where
        X::Value: Valued,
    {
        let site = Location::caller();
        let name = checked_name(&mut self.state.borrow_mut(), name, site);
        self.statement(
            site,
            vec![
                Token::Text(format!("{name} = ")),
                Token::Expr(value.into_expr().ops, Level::Expr),
            ],
        );
        let origin = self.define(name, Kind::Field, site);
        let mut state = self.state.borrow_mut();
        let record = state.scopes[self.id].record;
        let path = state.path(record, name);
        state.returned(record, path, origin, site)
    }

    /// `let name = expr`: a value for later expressions, absent from the
    /// result.
    #[track_caller]
    pub fn let_<X: IntoExpr>(&self, name: &str, value: X) -> Local<X::Value> {
        let site = Location::caller();
        let name = checked_name(&mut self.state.borrow_mut(), name, site);
        self.statement(
            site,
            vec![
                Token::Text(format!("let {name} = ")),
                Token::Expr(value.into_expr().ops, Level::Expr),
            ],
        );
        Local::new(self.define(name, Kind::Local, site))
    }

    /// `type Name = reader`: a reader used by its name later. `body`
    /// finishes the reader and returns its handle, whose value type and
    /// depth the named reader keeps.
    #[track_caller]
    pub fn define_type<V, A: Raise, P>(
        &self,
        name: &str,
        body: impl FnOnce(Read<D0, Required, Inline>) -> Field<V, A, P>,
    ) -> NamedReader<V, A> {
        let site = Location::caller();
        let name = checked_name(&mut self.state.borrow_mut(), name, site);
        let (record, reader) = {
            let mut state = self.state.borrow_mut();
            state.check_open(self.id, site);
            state.tokens.push(Token::Statement(site));
            state.tokens.push(Token::Text(format!("type {name} = ")));
            let parent = state.scopes[self.id].record;
            let record = state.detached_record(parent);
            (record, state.begin_reader(site, self.id))
        };
        let read = Read {
            state: self.state.clone(),
            scope: self.id,
            home: self.id,
            reader,
            site,
            target: Some(Inline {
                path: &[],
                origin: Origin::Declared(&[]),
                record,
            }),
            marker: PhantomData,
        };
        let _ = body(read);
        self.define(name, Kind::Type, site);
        NamedReader::new(name)
    }

    /// `check cond "message"`: fail the read with `message` unless `cond`
    /// holds.
    #[track_caller]
    pub fn check(&self, condition: impl Operand<Bool>, message: &str) {
        self.statement(
            Location::caller(),
            vec![
                Token::Text("check ".into()),
                Token::Expr(condition.operand().ops, Level::Expr),
                Token::Text(format!(" {}", quoted(message))),
            ],
        );
    }

    /// `check cond at path "message"`: as [`Scope::check`], reported at
    /// the field `at`.
    #[track_caller]
    pub fn check_at(&self, condition: impl Operand<Bool>, at: impl IntoExpr, message: &str) {
        self.statement(
            Location::caller(),
            vec![
                Token::Text("check ".into()),
                Token::Expr(condition.operand().ops, Level::Expr),
                Token::Text(" at ".into()),
                Token::Expr(at.into_expr().ops, Level::Atom),
                Token::Text(format!(" {}", quoted(message))),
            ],
        );
    }

    /// `expect "text"`: the next token is `text`.
    #[track_caller]
    pub fn expect(&self, text: &str) {
        self.statement(
            Location::caller(),
            vec![Token::Text(format!("expect {}", quoted(text)))],
        );
    }

    /// `skip blank lines`.
    #[track_caller]
    pub fn skip_blank_lines(&self) {
        self.statement(
            Location::caller(),
            vec![Token::Text("skip blank lines".into())],
        );
    }

    /// `line "pattern"`: one line, whose captures become fields of this
    /// record.
    #[track_caller]
    pub fn line(&self, pattern: Pattern) {
        let site = Location::caller();
        self.statement(site, vec![Token::Text("line ".into())]);
        let mut state = self.state.borrow_mut();
        let tokens = pattern.tokens(&mut state, self.id, site);
        state.tokens.extend(tokens);
    }

    /// `line { ... }`: one line read by a block, whose fields join this
    /// record.
    #[track_caller]
    pub fn line_block<R>(&self, body: impl FnOnce(&Scope<D, O>) -> R) -> R {
        let site = Location::caller();
        self.statement(site, vec![Token::Text("line ".into()), Token::Open]);
        let (id, record) = {
            let mut state = self.state.borrow_mut();
            let record = state.scopes[self.id].record;
            (state.scope(self.id, record), record)
        };
        let _ = record;
        let first = self.state.borrow().definitions.len();
        let result = Scope::<D, O>::run(
            &self.state,
            id,
            Context {
                pattern: None,
                site,
            },
            body,
        );
        let mut state = self.state.borrow_mut();
        let last = state.definitions.len();
        for definition in first..last {
            if state.definitions[definition].scope == id
                && state.definitions[definition].kind == Kind::Field
            {
                state.export(self.id, definition);
            }
        }
        state.tokens.push(Token::Close);
        result
    }

    /// `line of "*"`: a line of copies of one text.
    #[track_caller]
    pub fn line_of(&self, text: &str) {
        self.statement(
            Location::caller(),
            vec![Token::Text(format!("line of {}", quoted(text)))],
        );
    }

    /// A capture for a pattern of this block: a field of its record that
    /// the pattern reads with `scalar`.
    #[track_caller]
    pub fn capture<V: Valued>(&self, name: &str, scalar: Scalar<V>) -> Field<V, D, O> {
        let site = Location::caller();
        let mut state = self.state.borrow_mut();
        let name = checked_name(&mut state, name, site);
        let tokens = scalar
            .tokens
            .into_iter()
            .map(|token| match token {
                Token::Expr(ops, level) => Token::Expr(state.resolve(self.id, ops, site), level),
                other => other,
            })
            .collect();
        let definition = state.define(self.id, Some(name), Kind::Field, site);
        state.captures.push((definition, tokens, false));
        let record = state.scopes[self.id].record;
        let path = state.path(record, name);
        let origin = state.origin(definition);
        state.returned(record, path, origin, site)
    }

    /// The pattern of a pattern reader or a choice branch.
    #[track_caller]
    pub fn pattern(&self, pattern: Pattern) {
        let site = Location::caller();
        let mut state = self.state.borrow_mut();
        let Some(slot) = self.context.pattern else {
            state.issue(
                BuildErrorKind::Scope,
                "this block takes no pattern; use `line` for a line statement",
                site,
            );
            return;
        };
        let tokens = pattern.tokens(&mut state, self.id, site);
        state.fill(slot, tokens, site);
    }

    /// The same field, asserted to be present whenever a read succeeds.
    /// `build()` checks the assertion against the reader spec's schema.
    #[track_caller]
    pub fn required<V: Leaf, E: Depth>(&self, field: Field<V, E, Maybe>) -> Field<V, E, Required> {
        let mut state = self.state.borrow_mut();
        let record = match field.origin {
            Origin::Definition {
                builder,
                definition,
            } if builder == state.id => state.definitions[definition as usize].record,
            _ => 0,
        };
        state.returned(record, field.path, field.origin, Location::caller())
    }

    /// `sections until ...`: sections in any order, each starting at one
    /// of its arm's labels.
    #[track_caller]
    pub fn sections(&self, until: Until) -> Sections<'_, D, O> {
        Sections {
            scope: self,
            until,
            skip_other: false,
            site: Location::caller(),
        }
    }
}

/// Where `sections` stop.
pub enum Until {
    /// `until eof`.
    Eof,
    /// `until "pattern"`: a line matching a pattern, whose captures become
    /// fields after the arms.
    Pattern(Pattern),
}

/// `until eof`.
pub fn eof() -> Until {
    Until::Eof
}

/// `until "pattern"`.
pub fn until(pattern: impl Into<Pattern>) -> Until {
    Until::Pattern(pattern.into())
}

impl From<&str> for Pattern {
    fn from(text: &str) -> Self {
        Pattern::new().text(text)
    }
}

/// A `sections` statement being written.
#[must_use = "sections need their arms"]
pub struct Sections<'s, D, O> {
    scope: &'s Scope<D, O>,
    until: Until,
    skip_other: bool,
    site: CallSite,
}

impl<D: Depth, O: Presence> Sections<'_, D, O> {
    /// `skip other`: skip sections whose label no arm has.
    pub fn skip_other(mut self) -> Self {
        self.skip_other = true;
        self
    }

    /// The arms, written by `body`.
    pub fn arms<R>(self, body: impl FnOnce(&Arms<D, O>) -> R) -> R {
        let scope = self.scope;
        scope.statement(self.site, vec![Token::Text("sections until ".into())]);
        let id = {
            let mut state = scope.state.borrow_mut();
            let tokens = match self.until {
                Until::Eof => vec![Token::Text("eof".into())],
                Until::Pattern(pattern) => pattern.tokens(&mut state, scope.id, self.site),
            };
            state.tokens.extend(tokens);
            if self.skip_other {
                state.tokens.push(Token::Text(" skip other".into()));
            }
            state.tokens.push(Token::Open);
            let record = state.scopes[scope.id].record;
            let id = state.scope(scope.id, record);
            state.open.push(id);
            id
        };
        let arms = Arms {
            state: scope.state.clone(),
            id,
            parent: scope.id,
            marker: PhantomData,
        };
        let result = body(&arms);
        let mut state = scope.state.borrow_mut();
        state.open.pop();
        state.tokens.push(Token::Close);
        result
    }
}

/// The arms of a `sections` statement.
pub struct Arms<D, O> {
    state: Shared,
    id: usize,
    parent: usize,
    marker: PhantomData<fn() -> (D, O)>,
}

impl<D: Depth, O: Presence> Arms<D, O> {
    /// `name: "LABEL" | "ALIAS" ...`: an arm, finished by its reader.
    #[track_caller]
    pub fn arm(&self, name: &str, labels: &[&str]) -> Arm<'_, D, O, D, O> {
        let site = Location::caller();
        let name = checked_name(&mut self.state.borrow_mut(), name, site);
        self.labeled(name, labels, site)
    }

    /// `_: "LABEL" | "ALIAS" ...`: an arm whose value is not kept, finished
    /// by its reader.
    #[track_caller]
    pub fn discard(&self, labels: &[&str]) -> DiscardArm<'_, D, O, D, O> {
        DiscardArm(self.labeled("_", labels, Location::caller()))
    }

    fn labeled(&self, name: &'static str, labels: &[&str], site: CallSite) -> Arm<'_, D, O, D, O> {
        Arm {
            arms: self,
            name,
            labels: labels
                .iter()
                .map(|label| quoted(label))
                .collect::<Vec<_>>()
                .join(" | "),
            modifier: Vec::new(),
            site,
            marker: PhantomData,
        }
    }

    fn begin(&self, site: CallSite, tokens: Vec<Token>) {
        let mut state = self.state.borrow_mut();
        state.check_open(self.id, site);
        state.tokens.push(Token::Statement(site));
        for token in tokens {
            let token = match token {
                Token::Expr(ops, level) => Token::Expr(state.resolve(self.id, ops, site), level),
                other => other,
            };
            state.tokens.push(token);
        }
    }

    /// The reader of an arm, which `target` receives.
    fn read<E, P, T: Target>(&self, target: T, site: CallSite) -> Read<E, P, T> {
        let reader = self.state.borrow_mut().begin_reader(site, self.id);
        Read {
            state: self.state.clone(),
            scope: self.id,
            home: self.id,
            reader,
            site,
            target: Some(target),
            marker: PhantomData,
        }
    }

    fn field<V: Leaf, E: Depth, P: Presence>(
        &self,
        name: &'static str,
        opens: bool,
        site: CallSite,
    ) -> (Field<V, E, P>, Option<usize>) {
        let (inline, own) = self.define_field(name, opens, site);
        let mut state = self.state.borrow_mut();
        let parent = state.scopes[self.id].record;
        let field = state.returned(parent, inline.path, inline.origin, site);
        (field, own)
    }

    /// Define the field of an arm, and the record it opens: an inline
    /// target that a reader finishes later.
    fn define_field(
        &self,
        name: &'static str,
        opens: bool,
        site: CallSite,
    ) -> (Inline, Option<usize>) {
        let mut state = self.state.borrow_mut();
        let definition = state.define(self.id, Some(name), Kind::Field, site);
        state.export(self.parent, definition);
        let parent = state.scopes[self.id].record;
        let own = opens.then(|| state.record(parent, name));
        state.definitions[definition].own = own;
        let inline = Inline {
            path: state.path(parent, name),
            origin: state.origin(definition),
            record: own.unwrap_or(parent),
        };
        (inline, own)
    }
}

/// One arm being written. `E` and `P` are the depth and presence of its
/// field so far.
#[must_use = "an arm needs its reader"]
pub struct Arm<'a, D, O, E, P> {
    arms: &'a Arms<D, O>,
    name: &'static str,
    labels: String,
    modifier: Vec<Token>,
    site: CallSite,
    marker: PhantomData<fn() -> (E, P)>,
}

impl<'a, D: Depth, O: Presence, E: Depth, P: Presence> Arm<'a, D, O, E, P> {
    fn modify<F, Q>(self, tokens: Vec<Token>) -> Arm<'a, D, O, F, Q> {
        let mut modifier = self.modifier;
        modifier.extend(tokens);
        Arm {
            arms: self.arms,
            name: self.name,
            labels: self.labels,
            modifier,
            site: self.site,
            marker: PhantomData,
        }
    }

    /// `optional`: the section may be missing.
    pub fn optional(self) -> Arm<'a, D, O, E, Maybe> {
        self.modify(vec![Token::Text("optional ".into())])
    }

    /// `many`: any number of these sections, in order.
    pub fn many(self) -> Arm<'a, D, O, E::Next, P> {
        self.modify(vec![Token::Text("many ".into())])
    }

    /// `required when cond`: the section must be present when `cond`
    /// holds, and may be missing otherwise.
    pub fn required_when(self, condition: impl Operand<Bool>) -> Arm<'a, D, O, E, Maybe> {
        self.modify(vec![
            Token::Text("required when ".into()),
            Token::Expr(condition.operand().ops, Level::Expr),
            Token::Text(" ".into()),
        ])
    }

    fn head(&self, after: bool) -> Vec<Token> {
        let mut tokens = self.modifier.clone();
        let after = if after { "after " } else { "" };
        tokens.push(Token::Text(format!(
            "{}: {after}{} ",
            self.name, self.labels
        )));
        tokens
    }

    /// `name: "LABEL" reader`, with a scalar or another reader written
    /// without a closure.
    pub fn read<R: Reads>(self, reader: R) -> Field<R::Value, <R::Arrays as Raise>::Apply<E>, P> {
        let mut tokens = self.head(false);
        tokens.extend(reader.tokens().0);
        self.arms.begin(self.site, tokens);
        self.arms.field(self.name, false, self.site).0
    }

    /// `name: "LABEL" scalar default value`: the value when the section is
    /// missing. The default makes the field as present as the block of the
    /// sections, so inside a choice arm it is `Maybe`.
    pub fn read_or<V: Valued>(
        self,
        scalar: Scalar<V>,
        default: impl Operand<V::Expr>,
    ) -> Field<V, E, O> {
        let mut tokens = self.head(false);
        tokens.extend(scalar.tokens);
        tokens.push(Token::Text(" default ".into()));
        tokens.push(Token::Expr(default.operand().ops, Level::Atom));
        self.arms.begin(self.site, tokens);
        self.arms.field(self.name, false, self.site).0
    }

    /// `name: "LABEL" { ... }`.
    pub fn block<R>(self, body: impl FnOnce(&Scope<E, P>) -> R) -> (Field<Record, E, P>, R) {
        let mut tokens = self.head(false);
        tokens.push(Token::Open);
        self.arms.begin(self.site, tokens);
        let (field, record) = self.arms.field(self.name, true, self.site);
        let record = record.expect("a block opens a record");
        let result = Scope::<E, P>::enter(
            &self.arms.state,
            self.arms.id,
            record,
            Context {
                pattern: None,
                site: self.site,
            },
            body,
        );
        self.arms.state.borrow_mut().tokens.push(Token::Close);
        (field, result)
    }

    /// `name: "LABEL" reader`, with a reader that takes a closure or a
    /// prefix, such as `[n] int`, a `choice` or an `if`. It reads the rest of
    /// the label's line. `body` finishes the reader it is given.
    pub fn inline<X>(self, body: impl FnOnce(Read<E, P, Inline>) -> X) -> X {
        let tokens = self.head(false);
        self.reader(tokens, body)
    }

    /// `name: after "LABEL" reader`: the section's reader starts after its
    /// label line. `body` finishes the reader it is given.
    pub fn after<X>(self, body: impl FnOnce(Read<E, P, Inline>) -> X) -> X {
        let tokens = self.head(true);
        self.reader(tokens, body)
    }

    fn reader<X>(self, tokens: Vec<Token>, body: impl FnOnce(Read<E, P, Inline>) -> X) -> X {
        self.arms.begin(self.site, tokens);
        let (inline, _) = self.arms.define_field(self.name, true, self.site);
        body(self.arms.read(inline, self.site))
    }

    /// `name: "LABEL" keyed lo..hi of ...`: sections keyed by a number in
    /// the label's line, one element per key.
    pub fn keyed(
        self,
        low: impl Operand<Int>,
        high: impl Operand<Int>,
    ) -> KeyedArm<'a, D, O, E::Next> {
        KeyedArm {
            arm: self.keyed_by(low, high),
        }
    }

    /// The arm of one key's element: the text before it is all modifier.
    fn keyed_by<Q>(
        self,
        low: impl Operand<Int>,
        high: impl Operand<Int>,
    ) -> Arm<'a, D, O, E::Next, Q> {
        let mut tokens = self.head(false);
        tokens.push(Token::Text("keyed ".into()));
        tokens.push(Token::Expr(low.operand().ops, Level::Sum));
        tokens.push(Token::Text("..".into()));
        tokens.push(Token::Expr(high.operand().ops, Level::Sum));
        tokens.push(Token::Text(" of ".into()));
        Arm {
            arms: self.arms,
            name: self.name,
            labels: String::new(),
            modifier: tokens,
            site: self.site,
            marker: PhantomData,
        }
    }
}

/// An arm whose value is not kept, `_: "LABEL" reader`, being written. It
/// defines no field, so its readers return no handle.
#[must_use = "an arm needs its reader"]
pub struct DiscardArm<'a, D, O, E, P>(Arm<'a, D, O, E, P>);

impl<'a, D: Depth, O: Presence, E: Depth, P: Presence> DiscardArm<'a, D, O, E, P> {
    /// `optional`: the section may be missing.
    pub fn optional(self) -> DiscardArm<'a, D, O, E, Maybe> {
        DiscardArm(self.0.optional())
    }

    /// `many`: any number of these sections, in order.
    pub fn many(self) -> DiscardArm<'a, D, O, E::Next, P> {
        DiscardArm(self.0.many())
    }

    /// `required when cond`: the section must be present when `cond`
    /// holds, and may be missing otherwise.
    pub fn required_when(self, condition: impl Operand<Bool>) -> DiscardArm<'a, D, O, E, Maybe> {
        DiscardArm(self.0.required_when(condition))
    }

    /// `_: "LABEL" reader`.
    pub fn read<R: Reads>(self, reader: R) {
        let tokens = self.0.head(false);
        self.0.discard_read(tokens, reader);
    }

    /// `_: "LABEL" scalar default value`.
    pub fn read_or<V: Valued>(self, scalar: Scalar<V>, default: impl Operand<V::Expr>) {
        let tokens = self.0.head(false);
        self.0.discard_read_or(tokens, scalar, default);
    }

    /// `_: "LABEL" { ... }`.
    pub fn block<R>(self, body: impl FnOnce(&Scope<E, P>) -> R) -> R {
        let tokens = self.0.head(false);
        self.0.discard_block(tokens, body)
    }

    /// `_: "LABEL" reader`, with a reader that takes a closure or a prefix.
    pub fn inline<X>(self, body: impl FnOnce(Read<E, P, Discard>) -> X) -> X {
        let tokens = self.0.head(false);
        self.0.discard_reader(tokens, body)
    }

    /// `_: after "LABEL" reader`.
    pub fn after<X>(self, body: impl FnOnce(Read<E, P, Discard>) -> X) -> X {
        let tokens = self.0.head(true);
        self.0.discard_reader(tokens, body)
    }

    /// `_: "LABEL" keyed lo..hi of ...`.
    pub fn keyed(
        self,
        low: impl Operand<Int>,
        high: impl Operand<Int>,
    ) -> KeyedDiscardArm<'a, D, O, E::Next> {
        KeyedDiscardArm(self.0.keyed_by(low, high))
    }
}

/// A keyed arm whose value is not kept, `_: "LABEL" keyed lo..hi of ...`,
/// being written.
#[must_use = "a keyed arm needs its reader"]
pub struct KeyedDiscardArm<'a, D, O, E>(Arm<'a, D, O, E, Maybe>);

impl<D: Depth, O: Presence, E: Depth> KeyedDiscardArm<'_, D, O, E> {
    /// `... of reader`.
    pub fn read<R: Reads>(self, reader: R) {
        let tokens = self.0.modifier.clone();
        self.0.discard_read(tokens, reader);
    }

    /// `... of scalar default value`.
    pub fn read_or<V: Valued>(self, scalar: Scalar<V>, default: impl Operand<V::Expr>) {
        let tokens = self.0.modifier.clone();
        self.0.discard_read_or(tokens, scalar, default);
    }

    /// `... of { ... }`.
    pub fn block<R>(self, body: impl FnOnce(&Scope<E, Maybe>) -> R) -> R {
        let tokens = self.0.modifier.clone();
        self.0.discard_block(tokens, body)
    }

    /// `... of reader`, with a reader that takes a closure or a prefix.
    pub fn inline<X>(self, body: impl FnOnce(Read<E, Maybe, Discard>) -> X) -> X {
        let tokens = self.0.modifier.clone();
        self.0.discard_reader(tokens, body)
    }
}

/// The readers of an arm whose value is not kept, after `tokens`.
impl<D: Depth, O: Presence, E: Depth, P: Presence> Arm<'_, D, O, E, P> {
    fn discard_read<R: Reads>(self, mut tokens: Vec<Token>, reader: R) {
        tokens.extend(reader.tokens().0);
        self.arms.begin(self.site, tokens);
    }

    fn discard_read_or<V: Valued>(
        self,
        mut tokens: Vec<Token>,
        scalar: Scalar<V>,
        default: impl Operand<V::Expr>,
    ) {
        tokens.extend(scalar.tokens);
        tokens.push(Token::Text(" default ".into()));
        tokens.push(Token::Expr(default.operand().ops, Level::Atom));
        self.arms.begin(self.site, tokens);
    }

    fn discard_reader<X>(
        self,
        tokens: Vec<Token>,
        body: impl FnOnce(Read<E, P, Discard>) -> X,
    ) -> X {
        self.arms.begin(self.site, tokens);
        body(self.arms.read(Discard, self.site))
    }

    fn discard_block<R>(self, mut tokens: Vec<Token>, body: impl FnOnce(&Scope<E, P>) -> R) -> R {
        tokens.push(Token::Open);
        self.arms.begin(self.site, tokens);
        let record = {
            let mut state = self.arms.state.borrow_mut();
            let parent = state.scopes[self.arms.id].record;
            state.record(parent, "_")
        };
        let result = Scope::<E, P>::enter(
            &self.arms.state,
            self.arms.id,
            record,
            Context {
                pattern: None,
                site: self.site,
            },
            body,
        );
        self.arms.state.borrow_mut().tokens.push(Token::Close);
        result
    }
}

/// A keyed arm being written: a slot without a section is absent unless
/// the arm has a default.
#[must_use = "a keyed arm needs its reader"]
pub struct KeyedArm<'a, D, O, E> {
    arm: Arm<'a, D, O, E, Maybe>,
}

impl<D: Depth, O: Presence, E: Depth> KeyedArm<'_, D, O, E> {
    /// `... of reader`, with a scalar or another reader written without a
    /// closure.
    pub fn read<R: Reads>(
        self,
        reader: R,
    ) -> Field<R::Value, <R::Arrays as Raise>::Apply<E>, Maybe> {
        let mut tokens = self.arm.modifier;
        tokens.extend(reader.tokens().0);
        self.arm.arms.begin(self.arm.site, tokens);
        self.arm.arms.field(self.arm.name, false, self.arm.site).0
    }

    /// `... of scalar default value`, as present as the block of the
    /// sections.
    pub fn read_or<V: Valued>(
        self,
        scalar: Scalar<V>,
        default: impl Operand<V::Expr>,
    ) -> Field<V, E, O> {
        let mut tokens = self.arm.modifier;
        tokens.extend(scalar.tokens);
        tokens.push(Token::Text(" default ".into()));
        tokens.push(Token::Expr(default.operand().ops, Level::Atom));
        self.arm.arms.begin(self.arm.site, tokens);
        self.arm.arms.field(self.arm.name, false, self.arm.site).0
    }

    /// `... of reader`, with a reader that takes a closure or a prefix, such
    /// as `[n] int`. `body` finishes the reader it is given.
    pub fn inline<X>(self, body: impl FnOnce(Read<E, Maybe, Inline>) -> X) -> X {
        let tokens = self.arm.modifier.clone();
        self.arm.reader(tokens, body)
    }

    /// `... of { ... }`.
    pub fn block<R>(
        self,
        body: impl FnOnce(&Scope<E, Maybe>) -> R,
    ) -> (Field<Record, E, Maybe>, R) {
        let arm = Arm {
            modifier: self.arm.modifier,
            ..self.arm
        };
        let mut tokens = arm.modifier.clone();
        tokens.push(Token::Open);
        arm.arms.begin(arm.site, tokens);
        let (field, record) = arm.arms.field(arm.name, true, arm.site);
        let result = Scope::<E, Maybe>::enter(
            &arm.arms.state,
            arm.arms.id,
            record.expect("a block opens a record"),
            Context {
                pattern: None,
                site: arm.site,
            },
            body,
        );
        arm.arms.state.borrow_mut().tokens.push(Token::Close);
        (field, result)
    }
}

/// The branches of a `choice`.
pub struct Choice<D> {
    state: Shared,
    id: usize,
    record: usize,
    marker: PhantomData<fn() -> D>,
}

impl<D: Depth> Choice<D> {
    pub(crate) fn enter<R>(
        state: &Shared,
        scope: usize,
        record: usize,
        _: CallSite,
        body: impl FnOnce(&Self) -> R,
    ) -> R {
        let id = {
            let mut borrowed = state.borrow_mut();
            borrowed.tokens.push(Token::Open);
            let id = borrowed.scope(scope, record);
            borrowed.open.push(id);
            id
        };
        let choice = Self {
            state: state.clone(),
            id,
            record,
            marker: PhantomData,
        };
        let result = body(&choice);
        let mut borrowed = state.borrow_mut();
        borrowed.open.pop();
        borrowed.tokens.push(Token::Close);
        result
    }

    fn branch<R>(
        &self,
        site: CallSite,
        line: Option<bool>,
        tag: &str,
        body: impl FnOnce(&Scope<D, Maybe>) -> R,
    ) -> R {
        let (id, pattern) = {
            let mut state = self.state.borrow_mut();
            let tag = checked_name(&mut state, tag, site);
            state.check_open(self.id, site);
            state.tokens.push(Token::Statement(site));
            let pattern = match line {
                None => {
                    state.tokens.push(Token::Text("otherwise".into()));
                    None
                }
                Some(line) => {
                    if line {
                        state.tokens.push(Token::Text("line ".into()));
                    }
                    let slot = state.slot();
                    state.tokens.push(Token::Slot(slot));
                    Some(slot)
                }
            };
            state.tokens.push(Token::Text(format!(" => {tag}")));
            state.tokens.push(Token::Open);
            (state.arm_scope(self.id, self.record, tag), pattern)
        };
        let result = Scope::<D, Maybe>::run(&self.state, id, Context { pattern, site }, body);
        self.state.borrow_mut().tokens.push(Token::Close);
        result
    }

    /// `"pattern" => tag { ... }`: a branch that matches one token. Give
    /// the pattern with [`Scope::pattern`].
    #[track_caller]
    pub fn token<R>(&self, tag: &str, body: impl FnOnce(&Scope<D, Maybe>) -> R) -> R {
        self.branch(Location::caller(), Some(false), tag, body)
    }

    /// `line "pattern" => tag { ... }`: a branch that matches a whole line.
    #[track_caller]
    pub fn line<R>(&self, tag: &str, body: impl FnOnce(&Scope<D, Maybe>) -> R) -> R {
        self.branch(Location::caller(), Some(true), tag, body)
    }

    /// `otherwise => tag { ... }`: the branch when no other matches.
    #[track_caller]
    pub fn otherwise<R>(&self, tag: &str, body: impl FnOnce(&Scope<D, Maybe>) -> R) -> R {
        self.branch(Location::caller(), None, tag, body)
    }
}

/// The block of `instances`, whose fields belong to each instance.
pub struct Instances {
    scope: Scope<D0, Required>,
    count: usize,
    key: usize,
}

impl std::ops::Deref for Instances {
    type Target = Scope<D0, Required>;
    fn deref(&self) -> &Scope<D0, Required> {
        &self.scope
    }
}

impl Instances {
    /// `instances n { ... }`: exactly `n` instances. A count that is a path
    /// whose first name is `key` prints in parentheses, `instances (key)`,
    /// since a bare `key` there begins the key clause.
    #[track_caller]
    pub fn count(&self, count: impl Operand<Int>) {
        let site = Location::caller();
        let mut state = self.scope.state.borrow_mut();
        let ops = state.resolve(self.scope.id, count.operand().ops, site);
        state.fill(
            self.count,
            vec![Token::Text(" ".into()), Token::Expr(ops, Level::Count)],
            site,
        );
    }

    /// `instances key path { ... }`: instances selected by the field that
    /// the path `key` names.
    #[track_caller]
    pub fn key(&self, key: impl IntoExpr) {
        let site = Location::caller();
        let mut state = self.scope.state.borrow_mut();
        let ops = state.resolve(self.scope.id, key.into_expr().ops, site);
        state.fill(
            self.key,
            vec![Token::Text(" key ".into()), Token::Expr(ops, Level::Atom)],
            site,
        );
    }
}

/// A reader spec being built. It dereferences to its root block, whose
/// statements it records; the settings are its own methods.
pub struct SpecBuilder {
    root: Scope<D0, Required>,
    origin: String,
}

impl Default for SpecBuilder {
    fn default() -> Self {
        Self::new()
    }
}

impl std::ops::Deref for SpecBuilder {
    type Target = Scope<D0, Required>;
    fn deref(&self) -> &Scope<D0, Required> {
        &self.root
    }
}

impl SpecBuilder {
    /// An empty reader spec, whose errors name the origin `builder`.
    #[track_caller]
    pub fn new() -> Self {
        Self {
            root: Scope {
                state: State::new(),
                id: 0,
                context: Context {
                    pattern: None,
                    site: Location::caller(),
                },
                marker: PhantomData,
            },
            origin: "builder".into(),
        }
    }

    /// The origin that errors of the built spec name.
    pub fn origin(mut self, origin: &str) -> Self {
        self.origin = origin.into();
        self
    }

    fn setting(&self, site: CallSite, text: String) {
        self.root.statement(site, vec![Token::Text(text)]);
    }

    /// `format "name"`.
    #[track_caller]
    pub fn format(&self, name: &str) -> &Self {
        self.setting(Location::caller(), format!("format {}", quoted(name)));
        self
    }

    /// `comment "#" "%"`: lines that start with one of `prefixes` are
    /// comments.
    #[track_caller]
    pub fn comment(&self, prefixes: &[&str]) -> &Self {
        let prefixes: Vec<String> = prefixes.iter().map(|prefix| quoted(prefix)).collect();
        self.setting(
            Location::caller(),
            format!("comment {}", prefixes.join(" ")),
        );
        self
    }

    /// `stop "text"`: reading stops at a line that is `text`.
    #[track_caller]
    pub fn stop(&self, text: &str) -> &Self {
        self.setting(Location::caller(), format!("stop {}", quoted(text)));
        self
    }

    /// `ignore blank lines`.
    #[track_caller]
    pub fn ignore_blank_lines(&self) -> &Self {
        self.setting(Location::caller(), "ignore blank lines".into());
        self
    }

    /// `separators ",;"`: extra characters that separate tokens.
    #[track_caller]
    pub fn separators(&self, characters: &str) -> &Self {
        self.setting(
            Location::caller(),
            format!("separators {}", quoted(characters)),
        );
        self
    }

    /// `param name: scalar`: a value the caller sets for each read.
    #[track_caller]
    pub fn param<V: Valued>(&self, name: &str, scalar: Scalar<V>) -> Param<V::Expr> {
        self.param_tokens(Location::caller(), name, scalar.tokens, None)
    }

    /// `param name: scalar = default`.
    #[track_caller]
    pub fn param_or<V: Valued>(
        &self,
        name: &str,
        scalar: Scalar<V>,
        default: impl Operand<V::Expr>,
    ) -> Param<V::Expr> {
        self.param_tokens(
            Location::caller(),
            name,
            scalar.tokens,
            Some(default.operand().ops),
        )
    }

    fn param_tokens<T>(
        &self,
        site: CallSite,
        name: &str,
        scalar: Vec<Token>,
        default: Option<Vec<Op>>,
    ) -> Param<T> {
        let name = checked_name(&mut self.root.state.borrow_mut(), name, site);
        let mut tokens = vec![Token::Text(format!("param {name}: "))];
        tokens.extend(scalar);
        if let Some(default) = default {
            tokens.push(Token::Text(" = ".into()));
            tokens.push(Token::Expr(default, Level::Expr));
        }
        self.root.statement(site, tokens);
        Param::new(self.root.define(name, Kind::Param, site))
    }

    /// `instances { ... }`: the input holds instances, each read by the
    /// block. Set a count and a key with [`Instances::count`] and
    /// [`Instances::key`].
    #[track_caller]
    pub fn instances<R>(&self, body: impl FnOnce(&Instances) -> R) -> R {
        let site = Location::caller();
        self.root
            .statement(site, vec![Token::Text("instances".into())]);
        let (id, count, key) = {
            let mut state = self.root.state.borrow_mut();
            let count = state.slot();
            let key = state.slot();
            state.tokens.push(Token::Slot(count));
            state.tokens.push(Token::Slot(key));
            state.tokens.push(Token::Open);
            (state.scope(0, 0), count, key)
        };
        self.root.state.borrow_mut().open.push(id);
        let instances = Instances {
            scope: Scope {
                state: self.root.state.clone(),
                id,
                context: Context {
                    pattern: None,
                    site,
                },
                marker: PhantomData,
            },
            count,
            key,
        };
        let result = body(&instances);
        let mut state = self.root.state.borrow_mut();
        state.open.pop();
        for slot in [count, key] {
            if state.slots[slot].is_none() {
                state.slots[slot] = Some(Vec::new());
            }
        }
        state.tokens.push(Token::Close);
        result
    }

    /// The text of the reader spec so far.
    pub fn source(&self) -> String {
        crate::print::render(&self.root.state.borrow()).text
    }

    /// Check the builder, print the reader spec and parse it.
    pub fn build(&self) -> Result<Spec, BuildError> {
        self.build_with_libraries(&[])
    }

    /// As [`SpecBuilder::build`], with host libraries for qualified names.
    pub fn build_with_libraries(&self, libraries: &[Library]) -> Result<Spec, BuildError> {
        let state = self.root.state.borrow();
        let rendered = crate::print::render(&state);
        let mut issues: Vec<Issue> = state.issues.clone();
        issues.extend(rendered.issues);
        for &(definition, _, bound) in &state.captures {
            if !bound {
                issues.push(Issue::new(
                    BuildErrorKind::Reference,
                    format!(
                        "the capture '{}' is in no pattern",
                        state.definitions[definition].name.unwrap_or("_")
                    ),
                    state.definitions[definition].site,
                ));
            }
        }
        if let Some(issue) = issues.into_iter().next() {
            return Err(BuildError::from(issue).with_text(rendered.text));
        }
        let spec = Spec::parse_with_libraries(rendered.text.as_bytes(), &self.origin, libraries)
            .map_err(|failure| {
                BuildError::from_failure(failure, rendered.text.clone(), &rendered.sites)
            })?;
        if let Some(issue) = state
            .returned
            .iter()
            .find_map(|returned| mismatch(spec.schema(), returned))
        {
            return Err(BuildError::from(issue).with_text(rendered.text));
        }
        Ok(spec.with_call_sites(rendered.sites))
    }
}

/// Why a returned handle does not fit its field in `schema`, if it does not.
fn mismatch(schema: &gecode_iris_core::record::Schema, returned: &Returned) -> Option<Issue> {
    let path = returned.path.join(".");
    let (kind, message) = match (returned.check)(schema, returned.path, &returned.arms).err()? {
        AccessError::Absent => (
            BuildErrorKind::Presence,
            format!("'{path}' is not present on every successful read, so its handle is `Maybe`"),
        ),
        AccessError::Depth => (
            BuildErrorKind::Handle,
            format!(
                "the handle of '{path}' has another depth than the arrays its path crosses; \
                 give a computed field its depth with `compute_as`"
            ),
        ),
        AccessError::ValueType => (
            BuildErrorKind::Handle,
            format!("the handle of '{path}' has another value type than its field"),
        ),
        error => (
            BuildErrorKind::Handle,
            format!("the handle of '{path}' names no field of the result: {error}"),
        ),
    };
    Some(Issue::new(kind, message, returned.site))
}
