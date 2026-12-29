//! The Java builder backend: a program that calls `dev.gecode.iris.build`.
//!
//! The events are walked with a stack of open blocks and reader chains. A
//! block closes into a lambda, and a chain into nested calls, which become the
//! argument of the statement that reads them. Every few levels a block becomes
//! a method of its own, which takes the local variables that it uses: javac
//! attributes a lambda more than once for each generic call around it, and
//! statements far to the right are hard to read.
use super::expr::{Operand, big_literal, long_literal};
use super::layout::{Node, Statement, field, method};
use super::names::Identifiers;
use super::{HandleType, imports, quoted};
use crate::program::{
    Bound, BranchKind, DefId, DefKind, Event, Expr, Finish, Leaf, MatrixLayout, Modifier, Packing,
    Pattern, Payload, Piece, Prefix, Program, Range, Scalar, Value,
};
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;

/// The blocks in each other before one becomes a method.
const DEEPEST_LAMBDA: usize = 4;

/// The path of a field: from the root of the result, or, in the record of a
/// `type` or of a discarded field, from that record.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct FieldPath {
    names: Vec<String>,
    result: bool,
}

impl FieldPath {
    pub(super) fn child(&self, name: &str) -> Self {
        let mut names = self.names.clone();
        names.push(name.to_owned());
        Self {
            names,
            result: self.result,
        }
    }
}

/// How the program names a definition, once it has been reached.
#[derive(Debug, Clone)]
pub(super) struct Binding {
    /// The constant, variable or parameter; empty before the definition.
    pub(super) name: String,
    /// The type of its expressions in Java.
    pub(super) value: Value,
    /// The field that it is, or whose elements it has.
    pub(super) path: Option<Rc<FieldPath>>,
}

/// What a block of statements becomes when it closes.
#[derive(Debug)]
enum Kind {
    Root,
    Block,
    /// `line "pattern"` as a reader.
    Pattern,
    Keyed {
        count: Node,
        id: Node,
        base: i64,
    },
    Choice,
    Line,
    Sections {
        until: Node,
        skip_other: bool,
    },
    Branch(BranchKind, String),
    Instances(Option<Node>),
    /// The block of an arm, `keyed` over a range or not.
    Arm(Arm, Option<Node>),
}

/// The statements of an open block.
#[derive(Debug)]
struct Block {
    kind: Kind,
    statements: Vec<Statement>,
    /// The record that its fields belong to.
    place: Rc<FieldPath>,
    /// The number of the blocks opened before it.
    number: usize,
    /// The local variables and types defined in it, and those it uses.
    defined: BTreeSet<DefId>,
    used: BTreeSet<DefId>,
    /// The pattern of a branch or a pattern reader, and the key of
    /// instances.
    pattern: Option<Pattern>,
    key: Option<Node>,
}

/// The arguments of `arm` or `discardArm` before the payload.
#[derive(Debug)]
struct Arm {
    /// The handle, or `None` for `_`.
    field: Option<Node>,
    labels: Vec<String>,
    modifier: Option<Node>,
}

/// What a finished reader goes to.
#[derive(Debug)]
enum Sink {
    /// `read`, or `discard` without a handle.
    Read(Option<Node>),
    Type(DefId),
    After(Arm),
    /// An arm of the `if` below it.
    Then,
    Else,
}

/// A reader chain that waits for its reader.
#[derive(Debug)]
struct Chain {
    prefixes: Vec<Wrap>,
    sink: Sink,
    /// The record of the reader's fields, if it reads one.
    place: Rc<FieldPath>,
    /// The type that the reader must have, if it is known.
    want: Value,
}

/// A prefix of a reader chain: the call around the element's reader, whose
/// lambda has the parameter if there is one.
#[derive(Debug)]
struct Wrap {
    call: &'static str,
    argument: Option<Node>,
    parameter: Option<String>,
}

#[derive(Debug)]
enum Frame {
    Block(Block),
    Chain(Chain),
    If {
        condition: Node,
        then: Option<Node>,
        otherwise: Option<Node>,
    },
    /// A construct whose statement is written before its `End`.
    Done,
}

pub(super) struct Writer<'a> {
    pub(super) program: &'a Program,
    pub(super) identifiers: Identifiers,
    pub(super) bindings: Vec<Binding>,
    /// The parameters of the lambdas around, outermost first.
    pub(super) parameters: Vec<String>,
    /// The handle of each result path, and its type.
    results: HashMap<&'a [String], (Operand, HandleType)>,
    /// The fields whose handle is not the result's although their path has
    /// one, each with the number of the branch that it belongs to.
    own: Vec<(usize, DefId)>,
    /// The names of the constants for other handles.
    detached: HashMap<(Vec<String>, HandleType), String>,
    /// The declarations of the constants.
    constants: Vec<String>,
    /// Whether a field or type reads a choice, which is open for a computed
    /// field, and whether a type is one that Java gives the type `Scalar`.
    variants: Vec<Option<bool>>,
    scalars: Vec<bool>,
    captures: HashMap<DefId, Node>,
    frames: Vec<Frame>,
    blocks: usize,
    /// The methods of blocks, with the numbers of the blocks.
    methods: Vec<(usize, String)>,
}

/// The builder program of `program`, whose handles have the names `names`.
pub(crate) fn builder_program(program: &Program, names: Vec<String>) -> String {
    let mut writer = Writer::new(program, &names);
    for event in &program.events {
        writer.event(event);
    }
    writer.finish()
}

/// Whether each definition reads a choice, and whether it is a scalar type.
fn readers(program: &Program) -> (Vec<Option<bool>>, Vec<bool>) {
    let mut variants = vec![Some(false); program.definitions.len()];
    let mut scalars = vec![false; program.definitions.len()];
    let mut target = None;
    let mut plain = false;
    for event in &program.events {
        match event {
            Event::Type(def) => {
                target = Some(*def);
                plain = true;
            }
            Event::Field(def) | Event::Else(def) => {
                target = *def;
                plain = false;
            }
            Event::Arm {
                def,
                payload: Payload::After,
                ..
            } => {
                target = Some(*def);
                plain = false;
            }
            Event::Arm {
                def,
                payload: Payload::Read(Leaf::Named(named)),
                ..
            } => variants[*def] = variants[*named],
            Event::Compute { def, .. } => variants[*def] = None,
            Event::Prefix(_) | Event::Finish(Finish::If(_)) => plain = false,
            Event::Finish(finish) => {
                if let Some(def) = target.take() {
                    variants[def] = match finish {
                        Finish::Choice => Some(true),
                        Finish::Read(Leaf::Named(named)) => variants[*named],
                        _ => Some(false),
                    };
                    scalars[def] = plain
                        && match finish {
                            Finish::Read(Leaf::Scalar(_)) => true,
                            Finish::Read(Leaf::Named(named)) => scalars[*named],
                            _ => false,
                        };
                }
            }
            _ => {}
        }
    }
    (variants, scalars)
}

impl<'a> Writer<'a> {
    fn new(program: &'a Program, names: &[String]) -> Self {
        let mut identifiers = Identifiers::new(names);
        let mut constants = Vec::new();
        let mut results = HashMap::new();
        for ((spec, _), name) in program.handles.iter().zip(names) {
            let handle = HandleType::of(spec);
            constants.push(constant("static final", handle, name, &spec.path));
            let path = FieldPath {
                names: spec.path.clone(),
                result: true,
            };
            let mut operand = Operand::new(Node::atom(name.clone()), handle.value.in_expression());
            operand.path = Some(Rc::new(path));
            results.insert(spec.path.as_slice(), (operand, handle));
        }
        // The variables come first, so that no parameter hides one.
        let bindings = program
            .definitions
            .iter()
            .map(|definition| Binding {
                name: match definition.kind {
                    DefKind::Local | DefKind::Type if definition.used => {
                        identifiers.variable(&definition.name, "local", &[])
                    }
                    DefKind::Param => identifiers.variable(&definition.name, "param", &[]),
                    _ => String::new(),
                },
                value: definition.value.in_expression(),
                path: None,
            })
            .collect();
        let (variants, scalars) = readers(program);
        let root = FieldPath {
            names: Vec::new(),
            result: true,
        };
        let mut writer = Self {
            program,
            identifiers,
            bindings,
            parameters: Vec::new(),
            results,
            own: Vec::new(),
            detached: HashMap::new(),
            constants,
            variants,
            scalars,
            captures: HashMap::new(),
            frames: Vec::new(),
            blocks: 0,
            methods: Vec::new(),
        };
        writer.open(Kind::Root, Rc::new(root));
        writer
    }

    fn open(&mut self, kind: Kind, place: Rc<FieldPath>) {
        self.frames.push(Frame::Block(Block {
            kind,
            statements: Vec::new(),
            place,
            number: self.blocks,
            defined: BTreeSet::new(),
            used: BTreeSet::new(),
            pattern: None,
            key: None,
        }));
        self.blocks += 1;
    }

    /// The innermost open block.
    fn block(&mut self) -> &mut Block {
        self.frames
            .iter_mut()
            .rev()
            .find_map(|frame| match frame {
                Frame::Block(block) => Some(block),
                _ => None,
            })
            .expect("the root block stays")
    }

    fn chain(&mut self) -> &mut Chain {
        match self.frames.last_mut() {
            Some(Frame::Chain(chain)) => chain,
            other => unreachable!("a reader outside a chain, in {other:?}"),
        }
    }

    /// The record of the fields of the reader in progress.
    fn chain_place(&mut self) -> Rc<FieldPath> {
        self.chain().place.clone()
    }

    fn statement(&mut self, name: &str, arguments: Vec<Node>) {
        let call = Node::call(name, arguments);
        self.block().statements.push(Statement::Expression(call));
    }

    /// Note that the innermost block uses `def`, which a method would have to
    /// take.
    pub(super) fn touch(&mut self, def: DefId) {
        if matches!(
            self.program.definitions[def].kind,
            DefKind::Local | DefKind::Type | DefKind::Index
        ) {
            self.block().used.insert(def);
        }
    }

    /// The handle of a result path, if it has one.
    pub(super) fn result_handle(&self, path: &FieldPath) -> Option<Operand> {
        path.result
            .then(|| self.results.get(path.names.as_slice()))
            .flatten()
            .map(|(operand, _)| operand.clone())
    }

    /// Whether the handle of the result at `path` has the type of the field
    /// `def`. It has not where a check such as `v is a` settles the arm of a
    /// choice: the result then has the type of that arm, and another arm
    /// reads its own.
    fn result_fits(&self, path: &FieldPath, def: DefId) -> bool {
        let Some((_, handle)) = self.results.get(path.names.as_slice()) else {
            return false;
        };
        let definition = &self.program.definitions[def];
        let open = handle.value == Value::Dyn || definition.value == Value::Dyn;
        open || (handle.value == definition.value
            && handle.depth == definition.arrays
            && (handle.value != Value::Record
                || self.variants[def].is_none_or(|variant| handle.variant == variant)))
    }

    /// The constant of a handle that no result path has.
    fn detached_handle(&mut self, path: &FieldPath, handle: HandleType) -> String {
        let key = (path.names.clone(), handle);
        if let Some(name) = self.detached.get(&key) {
            return name.clone();
        }
        // A handle of the result with the same path and type serves too.
        let same = self
            .program
            .handles
            .iter()
            .find(|(spec, _)| spec.path == path.names && HandleType::of(spec) == handle);
        if let Some((spec, _)) = same {
            let (operand, _) = &self.results[spec.path.as_slice()];
            return operand.name();
        }
        let name = self
            .identifiers
            .variable(&path.names.join("_"), "field", &self.parameters);
        self.constants
            .push(constant("private static final", handle, &name, &path.names));
        self.detached.insert(key, name.clone());
        name
    }

    /// Reach the field `def` of the innermost block, and give its handle.
    fn define(&mut self, def: DefId) -> Node {
        let definition = &self.program.definitions[def];
        let path = self.block().place.child(&definition.name);
        if self.result_fits(&path, def)
            && let Some(handle) = self.result_handle(&path)
        {
            self.bindings[def] = Binding {
                name: handle.name(),
                value: handle.value,
                path: handle.path,
            };
        } else {
            if self.results.contains_key(path.names.as_slice()) {
                let branch = self.frames.iter().rev().find_map(|frame| match frame {
                    Frame::Block(block) if matches!(block.kind, Kind::Branch(..)) => {
                        Some(block.number)
                    }
                    _ => None,
                });
                self.own.extend(branch.map(|branch| (branch, def)));
            }
            let handle = HandleType {
                value: definition.value,
                variant: self.variants[def] == Some(true),
                depth: definition.arrays,
                optional: definition.maybe,
            };
            let open = definition.value == Value::Dyn
                || definition.value == Value::Record && self.variants[def].is_none();
            let handle = if open { HandleType::DYNAMIC } else { handle };
            self.bindings[def] = Binding {
                name: self.detached_handle(&path, handle),
                value: handle.value.in_expression(),
                path: Some(Rc::new(path)),
            };
        }
        Node::atom(self.bindings[def].name.clone())
    }

    /// The record that a reader of the field `def` puts its fields in: a
    /// field that is discarded has no path.
    fn record_of(&self, def: Option<DefId>) -> Rc<FieldPath> {
        def.and_then(|def| self.bindings[def].path.clone())
            .unwrap_or_else(|| {
                Rc::new(FieldPath {
                    names: Vec::new(),
                    result: false,
                })
            })
    }

    fn event(&mut self, event: &Event) {
        match event {
            Event::Format(name) => self.statement("format", vec![string(name)]),
            Event::Comment(prefixes) => {
                self.statement(
                    "comment",
                    prefixes.iter().map(|text| string(text)).collect(),
                );
            }
            Event::Stop(line) => self.statement("stop", vec![string(line)]),
            Event::IgnoreBlankLines => self.statement("ignoreBlankLines", vec![]),
            Event::Separators(characters) => self.statement("separators", vec![string(characters)]),
            Event::Param {
                def,
                scalar,
                default,
            } => self.param(*def, scalar, default.as_ref()),
            Event::Field(def) => {
                let handle = def.map(|def| self.define(def));
                let chain = Chain {
                    prefixes: Vec::new(),
                    sink: Sink::Read(handle),
                    place: self.record_of(*def),
                    want: def.map_or(Value::Dyn, |def| self.bindings[def].value),
                };
                self.frames.push(Frame::Chain(chain));
            }
            Event::Type(def) => {
                let chain = Chain {
                    prefixes: Vec::new(),
                    sink: Sink::Type(*def),
                    place: self.record_of(None),
                    want: self.bindings[*def].value,
                };
                self.frames.push(Frame::Chain(chain));
            }
            Event::Prefix(prefix) => self.prefix(prefix),
            Event::Finish(finish) => self.finish_reader(finish),
            Event::Else(_) => {
                let chain = self.arm_chain(Sink::Else);
                self.frames.push(Frame::Chain(chain));
            }
            Event::Compute { def, expr, .. } => {
                let value = self.render(expr);
                let handle = self.define(*def);
                let want = self.bindings[*def].value;
                self.statement("compute", vec![handle, value.converted(want)]);
            }
            Event::Let { def, expr } => {
                let value = self.render(expr);
                self.bindings[*def].value = value.value;
                self.bindings[*def].path = value.path.clone();
                let arguments = vec![
                    string(&self.program.definitions[*def].name),
                    value.expression(),
                ];
                self.local(*def, Node::call("let", arguments));
            }
            Event::Check {
                condition,
                at,
                message,
            } => {
                let condition = self.render(condition).typed(Value::Bool);
                match at {
                    None => self.statement("check", vec![condition, string(message)]),
                    Some(at) => {
                        let at = self.render(at).expression();
                        self.statement("checkAt", vec![condition, at, string(message)]);
                    }
                }
            }
            Event::Expect(text) => self.statement("expect", vec![string(text)]),
            Event::SkipBlankLines => self.statement("skipBlankLines", vec![]),
            Event::Capture { def, scalar } => {
                let handle = self.define(*def);
                let scalar = self.scalar(scalar, self.bindings[*def].value);
                self.captures
                    .insert(*def, Node::call("capture", vec![handle, scalar]));
            }
            Event::Line(pattern) => {
                let arguments = self.pattern(pattern);
                self.statement("readLine", arguments);
            }
            Event::LineBlock => {
                let place = self.block().place.clone();
                self.open(Kind::Line, place);
            }
            Event::LineOf(text) => self.statement("lineOf", vec![string(text)]),
            Event::SetPattern(pattern) => self.block().pattern = Some(pattern.clone()),
            Event::Sections { until, skip_other } => {
                let until = match until {
                    Some(pattern) => Node::call("until", self.pattern(pattern)),
                    None => Node::call("untilEof", vec![]),
                };
                let place = self.block().place.clone();
                let kind = Kind::Sections {
                    until,
                    skip_other: *skip_other,
                };
                self.open(kind, place);
            }
            Event::Arm {
                def,
                labels,
                modifier,
                payload,
            } => self.arm(*def, labels, modifier, payload),
            Event::Branch { kind, tag } => {
                let place = self.block().place.clone();
                self.open(Kind::Branch(*kind, tag.clone()), place);
            }
            Event::Instances(count) => {
                let count = count
                    .as_ref()
                    .map(|count| self.render(count).typed(Value::Int));
                let place = self.block().place.clone();
                self.open(Kind::Instances(count), place);
            }
            Event::Key(path) => {
                let path = self.render(path).expression();
                self.block().key = Some(path);
            }
            Event::End => match self.frames.pop().expect("an open construct") {
                Frame::Block(block) => self.close(block),
                Frame::If {
                    condition,
                    then,
                    otherwise,
                } => {
                    let arms = then.into_iter().chain(otherwise);
                    let arguments = std::iter::once(condition).chain(arms).collect();
                    self.read(Node::call("ifThenElse", arguments));
                }
                Frame::Done => {}
                Frame::Chain(chain) => unreachable!("{chain:?} has no reader"),
            },
        }
    }

    /// `call`, whose value the variable of `def` holds if anything uses it.
    fn local(&mut self, def: DefId, call: Node) {
        let name = self.bindings[def].name.clone();
        let block = self.block();
        block.defined.insert(def);
        block.statements.push(if name.is_empty() {
            Statement::Expression(call)
        } else {
            Statement::Local(name, call)
        });
    }

    fn param(&mut self, def: DefId, scalar: &Scalar, default: Option<&Expr>) {
        let definition = &self.program.definitions[def];
        let value = self.bindings[def].value;
        let (factory, class) = match value {
            Value::BigInt => ("bigintParam", "BigIntParam"),
            Value::Float => ("floatParam", "FloatParam"),
            Value::Str => ("stringParam", "StringParam"),
            _ => ("intParam", "IntParam"),
        };
        let name = self.bindings[def].name.clone();
        let factory = Node::call(factory, vec![string(&definition.name)]);
        self.constants
            .push(field("private static final", class, &name, &factory));
        let mut reader = self.scalar(scalar, value);
        if let Some(default) = default {
            reader = self.with_default(reader, default, value);
        }
        self.statement("param", vec![Node::Atom(name), reader]);
    }

    fn with_default(&mut self, reader: Node, default: &Expr, want: Value) -> Node {
        let default = self.render(default);
        let default = match &default.literal {
            // `withDefault` takes any literal, a `long` for a bigint too.
            Some(literal) if default.value == want && want != Value::Bool => literal.argument(),
            _ => {
                let value = default.value;
                default.argument(value)
            }
        };
        reader.method("withDefault", vec![default])
    }

    /// The chain of an arm of the `if` on top, which reads what the chain
    /// below it does.
    fn arm_chain(&self, sink: Sink) -> Chain {
        let outer = self.frames.iter().rev().find_map(|frame| match frame {
            Frame::Chain(chain) => Some(chain),
            _ => None,
        });
        let outer = outer.expect("an if is in a chain");
        Chain {
            prefixes: Vec::new(),
            sink,
            place: outer.place.clone(),
            want: outer.want,
        }
    }

    fn prefix(&mut self, prefix: &Prefix) {
        let mut parameter = None;
        let (call, argument) = match prefix {
            Prefix::Each(count) => ("array", Some(self.render(count).argument(Value::Int))),
            Prefix::EachAs(count, index) => {
                let count = self.render(count).argument(Value::Int);
                let definition = &self.program.definitions[*index];
                let name = if definition.used {
                    self.identifiers
                        .parameter(&definition.name, self.parameters.iter())
                } else {
                    "_".to_owned()
                };
                self.bindings[*index].name = name.clone();
                self.block().defined.insert(*index);
                self.parameters.push(name.clone());
                parameter = Some(name);
                ("array", Some(count))
            }
            Prefix::Count(range) => ("array", Some(self.range(range, Value::Int))),
            Prefix::Open => ("openArray", None),
            Prefix::UntilBlank => ("arrayUntilBlank", None),
            Prefix::UntilBlankOrEof => ("arrayUntilBlankOrEof", None),
            Prefix::UntilString(end) => ("arrayUntil", Some(string(end))),
            Prefix::UntilNumber(end) => ("arrayUntil", Some(long_literal(*end))),
            Prefix::UntilBigInt(digits) => ("arrayUntil", Some(big_literal(digits))),
            Prefix::Line => ("line", None),
        };
        self.chain().prefixes.push(Wrap {
            call,
            argument,
            parameter,
        });
    }

    fn finish_reader(&mut self, finish: &Finish) {
        match finish {
            Finish::Read(leaf) => {
                let want = self.chain().want;
                let reader = self.leaf(leaf, want);
                self.read(reader);
            }
            Finish::Block => {
                let place = self.chain_place();
                self.open(Kind::Block, place);
            }
            Finish::Pattern => {
                let place = self.chain_place();
                self.open(Kind::Pattern, place);
            }
            Finish::Keyed { count, by, base } => {
                let count = self.render(count).argument(Value::Int);
                let place = self.chain_place();
                let id = self.key_handle(&place, by);
                let base = *base;
                self.open(Kind::Keyed { count, id, base }, place);
            }
            Finish::Choice => {
                let place = self.chain_place();
                self.open(Kind::Choice, place);
            }
            Finish::If(condition) => {
                let condition = self.render(condition).typed(Value::Bool);
                self.frames.push(Frame::If {
                    condition,
                    then: None,
                    otherwise: None,
                });
                let chain = self.arm_chain(Sink::Then);
                self.frames.push(Frame::Chain(chain));
            }
        }
    }

    /// The handle of the key field of `keyed`, which is a handle of ints
    /// even where the result's is dynamic.
    fn key_handle(&mut self, place: &Rc<FieldPath>, name: &str) -> Node {
        let path = place.child(name);
        if let Some(handle) = self.result_handle(&path)
            && handle.value == Value::Int
        {
            return handle.expression();
        }
        // The definition comes inside the block: its depth is the record's.
        let definition = self.program.definitions.iter().find(|definition| {
            definition.kind == DefKind::Field
                && definition.name == name
                && (definition.path.is_empty() || definition.path == path.names)
        });
        let handle = HandleType {
            value: Value::Int,
            variant: false,
            depth: definition.map_or(1, |definition| definition.arrays),
            optional: definition.is_some_and(|definition| definition.maybe),
        };
        Node::Atom(self.detached_handle(&path, handle))
    }

    /// Give a finished reader to the chain in progress.
    fn read(&mut self, reader: Node) {
        let Some(Frame::Chain(chain)) = self.frames.pop() else {
            unreachable!("a reader outside a chain");
        };
        let mut reader = reader;
        for prefix in chain.prefixes.into_iter().rev() {
            if let Some(parameter) = prefix.parameter {
                self.parameters.pop();
                reader = Node::Lambda(parameter, Box::new(reader));
            }
            let arguments = prefix.argument.into_iter().chain([reader]).collect();
            reader = Node::call(prefix.call, arguments);
        }
        match chain.sink {
            Sink::Read(Some(handle)) => self.statement("read", vec![handle, reader]),
            Sink::Read(None) => self.statement("discard", vec![reader]),
            Sink::Type(def) => {
                let name = string(&self.program.definitions[def].name);
                self.local(def, Node::call("defineType", vec![name, reader]));
                self.frames.push(Frame::Done);
            }
            Sink::After(arm) => {
                self.arm_statement(arm, Node::call("after", vec![reader]));
                self.frames.push(Frame::Done);
            }
            Sink::Then => {
                if let Some(Frame::If { then, .. }) = self.frames.last_mut() {
                    *then = Some(reader);
                }
            }
            Sink::Else => {
                if let Some(Frame::If { otherwise, .. }) = self.frames.last_mut() {
                    *otherwise = Some(reader);
                }
            }
        }
    }

    fn arm(&mut self, def: DefId, labels: &[String], modifier: &Modifier, payload: &Payload) {
        let discarded = self.program.definitions[def].name == "_";
        let modifier = match modifier {
            Modifier::None => None,
            Modifier::Optional => Some(Node::call("optional", vec![])),
            Modifier::Many => Some(Node::call("many", vec![])),
            Modifier::RequiredWhen(condition) => {
                let condition = self.render(condition).typed(Value::Bool);
                Some(Node::call("requiredWhen", vec![condition]))
            }
        };
        let field = (!discarded).then(|| self.define(def));
        let want = if discarded {
            Value::Dyn
        } else {
            self.bindings[def].value
        };
        let arm = Arm {
            field,
            labels: labels.to_vec(),
            modifier,
        };
        let place = self.record_of((!discarded).then_some(def));
        let (keys, payload) = match payload {
            Payload::Keyed { low, high, payload } => {
                let range = Range {
                    low: Some(low.clone()),
                    high: Some(high.clone()),
                    exclusive: false,
                };
                (Some(self.range(&range, Value::Int)), &**payload)
            }
            other => (None, other),
        };
        let payload = match payload {
            Payload::Block => {
                self.open(Kind::Arm(arm, keys), place);
                return;
            }
            Payload::After => {
                self.frames.push(Frame::Chain(Chain {
                    prefixes: Vec::new(),
                    sink: Sink::After(arm),
                    place,
                    want,
                }));
                return;
            }
            Payload::Read(leaf) => self.leaf(leaf, want),
            Payload::ReadOr(scalar, default) => {
                let reader = self.scalar(scalar, want);
                let want = if want == Value::Dyn {
                    self.program.definitions[def].value
                } else {
                    want
                };
                self.with_default(reader, default, want)
            }
            Payload::Keyed { .. } => unreachable!("a keyed payload is no key range"),
        };
        let payload = match keys {
            Some(keys) => Node::call("keyed", vec![keys, payload]),
            None => payload,
        };
        self.arm_statement(arm, payload);
    }

    fn arm_statement(&mut self, arm: Arm, payload: Node) {
        let name = if arm.field.is_some() {
            "arm"
        } else {
            "discardArm"
        };
        let labels = match arm.labels.as_slice() {
            [label] => string(label),
            labels => Node::call("labels", labels.iter().map(|label| string(label)).collect()),
        };
        let mut arguments: Vec<Node> = arm.field.into_iter().chain([labels]).collect();
        arguments.extend(arm.modifier);
        arguments.push(payload);
        self.statement(name, arguments);
    }

    /// Close a block into the statement or the reader that it belongs to.
    fn close(&mut self, block: Block) {
        // After its branch, a path means the field of the result.
        while let Some((_, def)) = self.own.pop_if(|(branch, _)| *branch == block.number) {
            let path = self.bindings[def].path.clone();
            if let Some(handle) = path.and_then(|path| self.result_handle(&path)) {
                self.bindings[def] = Binding {
                    name: handle.name(),
                    value: handle.value,
                    path: handle.path,
                };
            }
        }
        let depth = self
            .frames
            .iter()
            .filter(|frame| matches!(frame, Frame::Block(_)))
            .count();
        let outer: Vec<DefId> = block.used.difference(&block.defined).copied().collect();
        self.block().used.extend(&outer);
        let place = block.place;
        let body = if depth.is_multiple_of(DEEPEST_LAMBDA) && !block.statements.is_empty() {
            let name = place.names.last().map_or("", String::as_str);
            let name = self.identifiers.method(name);
            let parameters: Vec<String> = outer
                .iter()
                .map(|def| format!("{} {}", self.variable_type(*def), self.bindings[*def].name))
                .collect();
            let head = format!("private static void {name}");
            self.methods
                .push((block.number, method(&head, &parameters, &block.statements)));
            if outer.is_empty() {
                Node::Atom(format!("SpecBuilder::{name}"))
            } else {
                let arguments = outer
                    .iter()
                    .map(|def| Node::atom(self.bindings[*def].name.clone()))
                    .collect();
                Node::Lambda("()".into(), Box::new(Node::call(&name, arguments)))
            }
        } else {
            Node::Block(block.statements)
        };
        match block.kind {
            Kind::Root => unreachable!("the root block stays"),
            Kind::Block => self.read(Node::call("block", vec![body])),
            Kind::Pattern => {
                let arguments = self.pattern(&block.pattern.unwrap_or_default());
                self.read(Node::call("line", arguments));
            }
            Kind::Keyed { count, id, base } => {
                let arguments = vec![count, id, long_literal(base), body];
                self.read(Node::call("keyed", arguments));
            }
            Kind::Choice => self.read(Node::call("choice", vec![body])),
            Kind::Line => self.statement("readLine", vec![body]),
            Kind::Sections { until, skip_other } => {
                let skip = skip_other.then(|| Node::call("skipOther", vec![]));
                let arguments = std::iter::once(until).chain(skip).chain([body]).collect();
                self.statement("sections", arguments);
            }
            Kind::Branch(kind, tag) => {
                let name = match kind {
                    BranchKind::Token => "when",
                    BranchKind::Line => "whenLine",
                    BranchKind::Otherwise => "otherwise",
                };
                let pattern = block.pattern.map(|pattern| {
                    let mut arguments = self.pattern(&pattern);
                    if arguments.len() == 1 {
                        arguments.remove(0)
                    } else {
                        Node::call("pattern", arguments)
                    }
                });
                let arguments = pattern.into_iter().chain([string(&tag), body]).collect();
                self.statement(name, arguments);
            }
            Kind::Instances(count) => {
                let key = block.key.map(|path| Node::call("key", vec![path]));
                let arguments = count.into_iter().chain(key).chain([body]).collect();
                self.statement("instances", arguments);
            }
            Kind::Arm(arm, keys) => {
                let payload = match keys {
                    Some(keys) => Node::call("keyed", vec![keys, body]),
                    None => Node::call("block", vec![body]),
                };
                self.arm_statement(arm, payload);
            }
        }
    }

    /// The Java type of a local variable, for a method that takes it.
    fn variable_type(&self, def: DefId) -> String {
        let definition = &self.program.definitions[def];
        if definition.kind == DefKind::Type {
            let class = if self.scalars[def] {
                "Scalar"
            } else {
                "Reader"
            };
            let kind = match definition.value {
                Value::Int => "ValueKind.Int",
                Value::BigInt => "ValueKind.BigInt",
                Value::Float => "ValueKind.Float",
                Value::Bool => "ValueKind.Bool",
                Value::Str => "ValueKind.Text",
                Value::Record => "ValueKind.Record",
                Value::Matrix(crate::program::Cell::Int) => "ValueKind.IntMatrix",
                Value::Matrix(crate::program::Cell::BigInt) => "ValueKind.BigIntMatrix",
                Value::Matrix(crate::program::Cell::Float) => "ValueKind.FloatMatrix",
                Value::Dyn => "? extends ValueKind",
            };
            return format!("{class}<{kind}>");
        }
        match self.bindings[def].value {
            Value::Int => "IntExpr",
            Value::BigInt => "BigIntExpr",
            Value::Float => "FloatExpr",
            Value::Bool => "BoolExpr",
            Value::Str => "StringExpr",
            Value::Record => "RecordExpr",
            Value::Dyn | Value::Matrix(_) => "DynExpr",
        }
        .into()
    }

    /// The arguments of a line pattern: its template, then its captures.
    fn pattern(&mut self, pattern: &Pattern) -> Vec<Node> {
        let mut template = String::new();
        let mut captures = Vec::new();
        for piece in &pattern.pieces {
            match piece {
                Piece::Text(text) => {
                    template.push_str(&text.replace('{', "{{").replace('}', "}}"));
                    continue;
                }
                Piece::Capture(def) => {
                    captures.push(self.captures.remove(def).expect("a capture before its use"));
                }
                Piece::Discard(scalar) => {
                    let scalar = self.scalar(scalar, Value::Dyn);
                    captures.push(Node::call("ignored", vec![scalar]));
                }
            }
            template.push_str("{}");
        }
        captures.insert(0, string(&template));
        captures
    }

    fn named(&mut self, def: DefId) -> Node {
        self.touch(def);
        Node::atom(self.bindings[def].name.clone())
    }

    fn leaf(&mut self, leaf: &Leaf, want: Value) -> Node {
        match leaf {
            Leaf::Scalar(scalar) => self.scalar(scalar, want),
            Leaf::Matrix {
                rows,
                columns,
                cell,
                layout,
            } => {
                let (rows, columns) = (self.render(rows), self.render(columns));
                let (rows, columns) = if rows.is_int() && columns.is_int() {
                    (rows.argument(Value::Int), columns.argument(Value::Int))
                } else {
                    (rows.typed(Value::Int), columns.typed(Value::Int))
                };
                let cell = self.scalar(cell, want);
                let matrix = Node::call("matrix", vec![rows, columns, cell]);
                match layout {
                    MatrixLayout::Rows => matrix,
                    MatrixLayout::Strict => matrix.method("strict", vec![]),
                    MatrixLayout::Wrapped => matrix.method("wrapped", vec![]),
                    MatrixLayout::Layout(path) => {
                        let path = self.render(path).typed(Value::Str);
                        matrix.method("layout", vec![path])
                    }
                }
            }
            Leaf::Raw => Node::call("raw", vec![]),
            Leaf::Chars { alphabet, base } => {
                let chars = Node::call("chars", alphabet.iter().map(|text| string(text)).collect());
                indexed(chars, *base)
            }
            Leaf::Named(def) => self.named(*def),
        }
    }

    /// A scalar reader. The ends of a range can leave its type open, which
    /// `want` then gives.
    fn scalar(&mut self, scalar: &Scalar, want: Value) -> Node {
        match scalar {
            Scalar::Int => Node::call("intType", vec![]),
            Scalar::Float => Node::call("floatType", vec![]),
            Scalar::BigInt => Node::call("bigintType", vec![]),
            Scalar::Word => Node::call("word", vec![]),
            Scalar::Rest => Node::call("rest", vec![]),
            Scalar::Range(range) => {
                let value = match want {
                    Value::Int | Value::BigInt | Value::Float => want,
                    _ => range.value(&self.program.definitions),
                };
                self.range(range, value)
            }
            Scalar::Subtract(inner, amount) => {
                let inner = self.scalar(inner, Value::Int);
                let amount = self.render(amount).argument(Value::Int);
                inner.method("subtract", vec![amount])
            }
            Scalar::Decimal { places, bound } => {
                let decimal = Node::call("decimal", vec![Node::Atom(places.to_string())]);
                match bound {
                    None => decimal,
                    Some(Bound::Within(range)) => {
                        let range = self.range(range, Value::Int);
                        decimal.method("within", vec![range])
                    }
                    Some(Bound::Compare(operator, limit)) => {
                        let method = match *operator {
                            "<" => "lt",
                            "<=" => "le",
                            ">" => "gt",
                            _ => "ge",
                        };
                        let limit = self.render(limit).argument(Value::Int);
                        decimal.method(method, vec![limit])
                    }
                }
            }
            Scalar::OneOf { labels, base } => {
                let labels = labels.iter().map(|label| string(label)).collect();
                indexed(Node::call("oneOf", labels), *base)
            }
            Scalar::Layouts(layouts) => {
                let layouts = layouts
                    .iter()
                    .map(|(word, packing)| {
                        let packing =
                            Node::Atom(format!("Layout.Packing.{}", packing_name(*packing)));
                        Node::call("layout", vec![string(word), packing])
                    })
                    .collect();
                Node::call("layouts", layouts)
            }
            Scalar::Named(def) => self.named(*def),
        }
    }

    fn range(&mut self, range: &Range, value: Value) -> Node {
        let names = match value {
            Value::BigInt => [
                "bigintAtLeast",
                "bigintAtMost",
                "bigintBelow",
                "bigintRange",
            ],
            Value::Float => ["floatAtLeast", "floatAtMost", "floatBelow", "floatRange"],
            _ => ["atLeast", "atMost", "below", "range"],
        };
        let mut end = |end: &Option<Expr>| end.as_ref().map(|end| self.render(end).argument(value));
        let (low, high) = (end(&range.low), end(&range.high));
        match (low, high) {
            (Some(low), None) => Node::call(names[0], vec![low]),
            (None, Some(high)) => {
                Node::call(names[if range.exclusive { 2 } else { 1 }], vec![high])
            }
            (Some(low), Some(high)) if range.exclusive => {
                Node::call(names[0], vec![low]).method("below", vec![high])
            }
            (Some(low), Some(high)) => Node::call(names[3], vec![low, high]),
            (None, None) => Node::call("intType", vec![]),
        }
    }

    /// The program around the statements.
    fn finish(mut self) -> String {
        let Some(Frame::Block(root)) = self.frames.pop() else {
            unreachable!("the root block stays");
        };
        self.methods.sort_by_key(|(number, _)| *number);
        let builder =
            Statement::Return(Node::call("builder", vec![Node::atom("SpecBuilder::body")]));
        let mut members = vec![
            "  private SpecBuilder() {}\n".to_owned(),
            method("static Builder specBuilder", &[], &[builder]),
            method("private static void body", &[], &root.statements),
        ];
        if !self.constants.is_empty() {
            members.insert(0, self.constants.concat());
        }
        members.extend(self.methods.into_iter().map(|(_, text)| text));
        members.push(
            "  public static void main(String[] args) {\n    \
             System.out.print(specBuilder().source());\n  }\n"
                .into(),
        );
        let class = format!("final class SpecBuilder {{\n{}}}\n", members.join("\n"));
        format!("{}\n{class}", imports(&class))
    }
}

/// The declaration of a handle.
fn constant(modifiers: &str, handle: HandleType, name: &str, path: &[String]) -> String {
    let java_type = handle.java_type(false);
    field(modifiers, &java_type, name, &handle.factory(path))
}

fn string(text: &str) -> Node {
    Node::Atom(quoted(text))
}

fn indexed(reader: Node, base: Option<i64>) -> Node {
    match base {
        Some(base) => reader.method("asIndicesFrom", vec![long_literal(base)]),
        None => reader,
    }
}

fn packing_name(packing: Packing) -> String {
    let (side, diagonal, by_rows) = match packing {
        Packing::Full => return "FULL".into(),
        Packing::Lower { diagonal, by_rows } => ("LOWER", diagonal, by_rows),
        Packing::Upper { diagonal, by_rows } => ("UPPER", diagonal, by_rows),
    };
    let diagonal = if diagonal { "_DIAGONAL" } else { "" };
    let order = if by_rows { "ROWS" } else { "COLUMNS" };
    format!("{side}{diagonal}_BY_{order}")
}
