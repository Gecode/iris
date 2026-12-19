//! Lower a checked reader spec into a [`Program`].
//!
//! The syntax tree is walked with an explicit stack of work, and every
//! expression with another, so nothing here recurses with the nesting of
//! the spec. Names are resolved lexically as the language resolves them:
//! a reference to a field, local, parameter, type, index or binder becomes
//! a [`Op::Ref`] to its definition, and `.name` after a field that has a
//! record becomes a [`Op::MemberOf`] its member.
use crate::program::{
    Binary, Bound, BranchKind, DefId, DefKind, Definition, Event, Expr, Finish, Function,
    HandleSource, Leaf, MatrixLayout, Modifier, Op, Packing, Pattern, Payload, Piece, Prefix,
    Program, Quantifier, Range, Scalar, Value,
};
use crate::view::HandleSpec;
use gecode_iris_syntax::{DecodedString, SyntaxKind as K, SyntaxNode, SyntaxToken};
use std::collections::HashMap;

/// The significant tokens directly in `node`.
fn tokens(node: &SyntaxNode) -> Vec<SyntaxToken> {
    node.children_with_tokens()
        .filter_map(|element| element.into_token())
        .filter(|token| !matches!(token.kind(), K::Whitespace | K::Comment))
        .collect()
}

fn child(node: &SyntaxNode, kind: K) -> Option<SyntaxNode> {
    node.children().find(|child| child.kind() == kind)
}

fn has_word(node: &SyntaxNode, word: &str) -> bool {
    tokens(node)
        .iter()
        .any(|token| token.kind() == K::Ident && token.text() == word)
}

/// The identifiers directly in `node`.
fn idents(node: &SyntaxNode) -> Vec<String> {
    tokens(node)
        .iter()
        .filter(|token| token.kind() == K::Ident)
        .map(|token| token.text().to_owned())
        .collect()
}

/// The decoded strings directly in `node`.
fn strings(node: &SyntaxNode) -> Vec<String> {
    tokens(node)
        .iter()
        .filter(|token| token.kind() == K::String)
        .map(|token| DecodedString::new(token.text()).text)
        .collect()
}

/// The integer tokens directly in `node`.
fn integers(node: &SyntaxNode) -> Vec<i64> {
    tokens(node)
        .iter()
        .filter(|token| token.kind() == K::Integer)
        .map(|token| token.text().parse().expect("a checked int"))
        .collect()
}

/// Whether `kind` is an expression node.
fn is_expression(kind: K) -> bool {
    matches!(
        kind,
        K::Literal
            | K::Name
            | K::Parenthesized
            | K::Unary
            | K::Binary
            | K::Call
            | K::Comprehension
            | K::IndexExpression
            | K::Field
            | K::TagTest
    )
}

fn expressions(node: &SyntaxNode) -> Vec<SyntaxNode> {
    node.children()
        .filter(|child| is_expression(child.kind()))
        .collect()
}

/// The pieces of a pattern node's literal text, with escapes and doubled
/// braces decoded.
fn literal_text(raw: &str) -> String {
    DecodedString::new(&format!("\"{raw}\""))
        .text
        .replace("{{", "{")
        .replace("}}", "}")
}

/// A block of names: one record, or the binder of a comprehension.
struct Frame {
    names: Vec<(String, DefId)>,
    /// The definition whose record receives the fields, if any.
    owner: Option<DefId>,
    /// The arrays from the root to the record.
    arrays: usize,
    /// Whether the builder types the record as possibly absent.
    maybe: bool,
    /// The result path of the record, or `None` inside a `type`.
    path: Option<Vec<String>>,
}

/// One step of the walk.
enum Work {
    Statement(SyntaxNode),
    /// A reader that finishes `target`, below `arrays` more arrays than
    /// its frame and possibly absent.
    Reader {
        node: SyntaxNode,
        target: Option<DefId>,
        arrays: usize,
        maybe: bool,
    },
    Arm(SyntaxNode),
    Branch(SyntaxNode),
    Key(SyntaxNode),
    Emit(Event),
    Pop,
}

struct Lowering {
    program: Program,
    frames: Vec<Frame>,
    /// The fields of each definition that has a record.
    members: HashMap<DefId, Vec<(String, DefId)>>,
    work: Vec<Work>,
}

/// Lower the tree of a checked reader spec.
pub(crate) fn lower(root: &SyntaxNode, handles: Vec<HandleSpec>) -> Program {
    let mut lowering = Lowering {
        program: Program::default(),
        frames: vec![Frame {
            names: Vec::new(),
            owner: None,
            arrays: 0,
            maybe: false,
            path: Some(Vec::new()),
        }],
        members: HashMap::new(),
        work: Vec::new(),
    };
    lowering.statements(root);
    lowering.run();
    lowering.type_computes(&handles);
    lowering.sources(handles);
    lowering.program.mark_used();
    lowering.program
}

impl Lowering {
    fn run(&mut self) {
        while let Some(work) = self.work.pop() {
            match work {
                Work::Statement(node) => self.statement(&node),
                Work::Reader {
                    node,
                    target,
                    arrays,
                    maybe,
                } => self.reader(&node, target, arrays, maybe),
                Work::Arm(node) => self.arm(&node),
                Work::Branch(node) => self.branch(&node),
                Work::Key(node) => {
                    let path = expressions(&node).pop().expect("a key path");
                    let key = self.expression(&path);
                    self.emit(Event::Key(key));
                }
                Work::Emit(event) => self.emit(event),
                Work::Pop => {
                    self.frames.pop();
                }
            }
        }
    }

    fn emit(&mut self, event: Event) {
        self.program.events.push(event);
    }

    /// Queue the statements of `node` in order.
    fn statements(&mut self, node: &SyntaxNode) {
        let statements: Vec<SyntaxNode> = node.children().collect();
        self.work
            .extend(statements.into_iter().rev().map(Work::Statement));
    }

    fn frame(&self) -> &Frame {
        self.frames.last().expect("the root frame stays")
    }

    /// Open a frame for the record of `owner`.
    fn open(&mut self, owner: Option<DefId>, arrays: usize, maybe: bool) {
        // Only a field of a record with a result path has one.
        let path = owner
            .filter(|def| self.program.definitions[*def].kind == DefKind::Field)
            .filter(|_| self.frame().path.is_some())
            .map(|def| self.program.definitions[def].path.clone());
        self.frames.push(Frame {
            names: Vec::new(),
            owner,
            arrays,
            maybe,
            path,
        });
    }

    fn define(&mut self, name: &str, kind: DefKind, value: Value) -> DefId {
        let frame = self.frame();
        let path = match (&frame.path, kind) {
            (Some(path), DefKind::Field) => {
                let mut path = path.clone();
                path.push(name.to_owned());
                path
            }
            _ => Vec::new(),
        };
        let (arrays, maybe, owner) = (frame.arrays, frame.maybe, frame.owner);
        let def = self.program.definitions.len();
        self.program.definitions.push(Definition {
            name: name.to_owned(),
            kind,
            value,
            arrays,
            maybe,
            path,
            used: false,
        });
        self.frames
            .last_mut()
            .expect("the root frame stays")
            .names
            .push((name.to_owned(), def));
        if kind == DefKind::Field
            && let Some(owner) = owner
        {
            self.members
                .entry(owner)
                .or_default()
                .push((name.to_owned(), def));
        }
        def
    }

    fn lookup(&self, name: &str) -> Option<DefId> {
        self.frames.iter().rev().find_map(|frame| {
            frame
                .names
                .iter()
                .rev()
                .find(|(defined, _)| defined == name)
                .map(|(_, def)| *def)
        })
    }

    fn statement(&mut self, node: &SyntaxNode) {
        match node.kind() {
            K::Format => {
                // The parser also takes an unquoted name.
                let name = strings(node).pop().unwrap_or_else(|| {
                    let words = idents(node).into_iter().filter(|word| word != "format");
                    words.collect::<Vec<_>>().join(" ")
                });
                self.emit(Event::Format(name));
            }
            K::Setting => {
                let words = idents(node);
                let event = match words.first().map(String::as_str) {
                    Some("comment") => Event::Comment(strings(node)),
                    Some("stop") => Event::Stop(strings(node).pop().unwrap_or_default()),
                    Some("separators") => {
                        Event::Separators(strings(node).pop().unwrap_or_default())
                    }
                    _ => Event::IgnoreBlankLines,
                };
                self.emit(event);
            }
            K::Param => {
                let name = idents(node).get(1).cloned().unwrap_or_default();
                let ty = child(node, K::Type).expect("a param type");
                let scalar = self.scalar(&ty);
                let default = expressions(node).pop().map(|e| self.expression(&e));
                let value = self.scalar_value(&scalar);
                let def = self.define(&name, DefKind::Param, value);
                self.emit(Event::Param {
                    def,
                    scalar,
                    default,
                });
            }
            K::Declaration => {
                let name = idents(node).first().cloned().unwrap_or_default();
                if let Some(ty) = child(node, K::Type) {
                    let target =
                        (name != "_").then(|| self.define(&name, DefKind::Field, Value::Dyn));
                    self.emit(Event::Field(target));
                    self.reader(&ty, target, 0, false);
                } else {
                    let value = expressions(node).pop().expect("a computed value");
                    let expr = self.expression(&value);
                    let def =
                        self.define(&name, DefKind::Field, expr.value(&self.program.definitions));
                    self.emit(Event::Compute {
                        def,
                        expr,
                        typed: None,
                    });
                }
            }
            K::Let => {
                let name = idents(node).get(1).cloned().unwrap_or_default();
                let value = expressions(node).pop().expect("a let value");
                let expr = self.expression(&value);
                let def = self.define(&name, DefKind::Local, expr.value(&self.program.definitions));
                self.emit(Event::Let { def, expr });
            }
            K::TypeDefinition => {
                let name = idents(node).get(1).cloned().unwrap_or_default();
                let ty = child(node, K::Type).expect("a type's reader");
                let def = self.define(&name, DefKind::Type, Value::Dyn);
                self.emit(Event::Type(def));
                // A type's record has no result path: it is detached.
                self.frames.push(Frame {
                    names: Vec::new(),
                    owner: None,
                    arrays: 0,
                    maybe: false,
                    path: None,
                });
                self.work.push(Work::Emit(Event::End));
                self.work.push(Work::Pop);
                self.reader(&ty, Some(def), 0, false);
            }
            K::Check => {
                let parts = expressions(node);
                let condition = self.expression(&parts[0]);
                let at = parts.get(1).map(|at| self.expression(at));
                let message = strings(node).pop().unwrap_or_default();
                self.emit(Event::Check {
                    condition,
                    at,
                    message,
                });
            }
            K::Expect => {
                let text = strings(node).pop().unwrap_or_default();
                self.emit(Event::Expect(text));
            }
            K::Skip => self.emit(Event::SkipBlankLines),
            K::Line => {
                if let Some(pattern) = child(node, K::Pattern) {
                    let pattern = self.pattern(&pattern);
                    self.emit(Event::Line(pattern));
                } else if let Some(block) = child(node, K::Block) {
                    // The fields of a line block join the enclosing record.
                    self.emit(Event::LineBlock);
                    self.work.push(Work::Emit(Event::End));
                    self.statements(&block);
                } else {
                    let text = strings(node).pop().unwrap_or_default();
                    self.emit(Event::LineOf(text));
                }
            }
            K::Sections => {
                let until = child(node, K::Pattern).map(|pattern| self.pattern(&pattern));
                let skip_other = has_word(node, "skip");
                self.emit(Event::Sections { until, skip_other });
                self.work.push(Work::Emit(Event::End));
                let arms: Vec<SyntaxNode> = node
                    .children()
                    .filter(|child| child.kind() == K::Arm)
                    .collect();
                self.work.extend(arms.into_iter().rev().map(Work::Arm));
            }
            K::Instances => {
                // The count comes before the key path.
                let parts = expressions(node);
                let keyed = has_word(node, "key");
                let count =
                    (parts.len() == 1 + usize::from(keyed)).then(|| self.expression(&parts[0]));
                self.emit(Event::Instances(count));
                let block = child(node, K::Block).expect("an instance block");
                // An instance's fields are root fields of its data.
                self.frames.push(Frame {
                    names: Vec::new(),
                    owner: None,
                    arrays: 0,
                    maybe: false,
                    path: Some(Vec::new()),
                });
                self.work.push(Work::Emit(Event::End));
                self.work.push(Work::Pop);
                if keyed {
                    self.work.push(Work::Key(node.clone()));
                }
                self.statements(&block);
            }
            _ => {}
        }
    }

    /// The value type of a scalar.
    fn scalar_value(&self, scalar: &Scalar) -> Value {
        match scalar {
            Scalar::Int | Scalar::Subtract(..) | Scalar::Decimal { .. } => Value::Int,
            // A builder's range reads the type of its ends.
            Scalar::Range(range) => range.value(&self.program.definitions),
            Scalar::Float => Value::Float,
            Scalar::BigInt => Value::BigInt,
            Scalar::Word | Scalar::Rest | Scalar::Layouts(_) => Value::Str,
            Scalar::OneOf { base, .. } => {
                if base.is_some() {
                    Value::Int
                } else {
                    Value::Str
                }
            }
            Scalar::Named(def) => self.program.definitions[*def].value,
        }
    }

    fn range(&mut self, node: &SyntaxNode) -> Range {
        let mut low = None;
        let mut high = None;
        let mut exclusive = false;
        let mut seen = false;
        for element in node.children_with_tokens() {
            if let Some(token) = element.as_token() {
                if token.kind() == K::Punct && token.text().starts_with("..") {
                    seen = true;
                    exclusive = token.text() == "..<";
                }
                continue;
            }
            let child = element.into_node().expect("a node");
            if !is_expression(child.kind()) {
                continue;
            }
            let expr = self.expression(&child);
            if seen {
                high = Some(expr);
            } else {
                low = Some(expr);
            }
        }
        Range {
            low,
            high,
            exclusive,
        }
    }

    /// The scalar of a `Type` node that holds one.
    fn scalar(&mut self, ty: &SyntaxNode) -> Scalar {
        let node = ty
            .children()
            .find(|child| child.kind() != K::Adjustment)
            .expect("a scalar");
        let scalar = match node.kind() {
            K::Range => {
                let range = self.range(&node);
                let scalar = Scalar::Range(range);
                match child(&node, K::Adjustment) {
                    Some(adjustment) => self.subtract(scalar, &adjustment),
                    None => scalar,
                }
            }
            K::BaseType => match idents(&node).first().map(String::as_str) {
                Some("float") => Scalar::Float,
                Some("bigint") => Scalar::BigInt,
                Some("word") => Scalar::Word,
                Some("rest") => Scalar::Rest,
                _ => Scalar::Int,
            },
            K::TypeName => {
                let name = node
                    .descendants_with_tokens()
                    .filter_map(|e| e.into_token())
                    .find(|t| t.kind() == K::Ident)
                    .map(|t| t.text().to_owned())
                    .unwrap_or_default();
                match self.lookup(&name) {
                    Some(def) => Scalar::Named(def),
                    None => Scalar::Int,
                }
            }
            K::Decimal => {
                let places = integers(&node).first().copied().unwrap_or(0) as u32;
                let bound = child(&node, K::Bound).map(|bound| {
                    if let Some(range) = child(&bound, K::Range) {
                        Bound::Within(self.range(&range))
                    } else {
                        let op = tokens(&bound)
                            .iter()
                            .find(|t| t.kind() == K::Punct)
                            .map(|t| match t.text() {
                                "<" => "<",
                                "<=" => "<=",
                                ">" => ">",
                                _ => ">=",
                            })
                            .unwrap_or(">=");
                        let limit = expressions(&bound).pop().expect("a bound");
                        Bound::Compare(op, self.expression(&limit))
                    }
                });
                Scalar::Decimal { places, bound }
            }
            K::Vocabulary => {
                let labels = child(&node, K::Labels)
                    .map(|labels| strings(&labels))
                    .unwrap_or_default();
                let base = integers(&node).first().copied();
                Scalar::OneOf { labels, base }
            }
            K::Layouts => {
                let packings = node
                    .children()
                    .filter(|child| child.kind() == K::Packing)
                    .map(|packing| {
                        let name = strings(&packing).pop().unwrap_or_default();
                        let words = idents(&packing);
                        let has = |word: &str| words.iter().any(|w| w == word);
                        let diagonal = has("diagonal");
                        let by_rows = has("rows");
                        let shape = if has("lower") {
                            Packing::Lower { diagonal, by_rows }
                        } else if has("upper") {
                            Packing::Upper { diagonal, by_rows }
                        } else {
                            Packing::Full
                        };
                        (name, shape)
                    })
                    .collect();
                Scalar::Layouts(packings)
            }
            _ => Scalar::Int,
        };
        match child(ty, K::Adjustment) {
            Some(adjustment) => self.subtract(scalar, &adjustment),
            None => scalar,
        }
    }

    fn subtract(&mut self, scalar: Scalar, adjustment: &SyntaxNode) -> Scalar {
        let amount = expressions(adjustment).pop().expect("an adjustment");
        let amount = self.expression(&amount);
        Scalar::Subtract(Box::new(scalar), amount)
    }

    /// Lower the reader of `ty`, which finishes `target`: its prefixes,
    /// then its reader. A reader with statements queues them.
    fn reader(&mut self, ty: &SyntaxNode, target: Option<DefId>, mut arrays: usize, maybe: bool) {
        let mut ty = ty.clone();
        loop {
            let node = ty
                .children()
                .find(|child| child.kind() != K::Adjustment)
                .expect("a reader");
            match node.kind() {
                K::ArrayReader => {
                    self.array_prefix(&node);
                    arrays += 1;
                    ty = child(&node, K::Type).expect("an element reader");
                }
                K::LineReader => {
                    if let Some(pattern) = child(&node, K::Pattern) {
                        self.finish(target, Value::Record, arrays, maybe);
                        self.emit(Event::Finish(Finish::Pattern));
                        self.open(
                            target,
                            self.frame().arrays + arrays,
                            self.frame().maybe || maybe,
                        );
                        let pattern = self.pattern(&pattern);
                        self.emit(Event::SetPattern(pattern));
                        self.emit(Event::End);
                        self.frames.pop();
                        return;
                    }
                    self.emit(Event::Prefix(Prefix::Line));
                    ty = child(&node, K::Type).expect("a line's reader");
                }
                K::Block => {
                    self.finish(target, Value::Record, arrays, maybe);
                    self.emit(Event::Finish(Finish::Block));
                    self.open(
                        target,
                        self.frame().arrays + arrays,
                        self.frame().maybe || maybe,
                    );
                    self.work.push(Work::Emit(Event::End));
                    self.work.push(Work::Pop);
                    self.statements(&node);
                    return;
                }
                K::Keyed => {
                    let count = expressions(&node).first().cloned().expect("a keyed count");
                    let count = self.expression(&count);
                    let words = idents(&node);
                    let by = words
                        .iter()
                        .skip_while(|w| *w != "by")
                        .nth(1)
                        .cloned()
                        .unwrap_or_default();
                    let base = integers(&node).last().copied().unwrap_or(0);
                    arrays += 1;
                    self.finish(target, Value::Record, arrays, maybe);
                    self.emit(Event::Finish(Finish::Keyed { count, by, base }));
                    self.open(
                        target,
                        self.frame().arrays + arrays,
                        self.frame().maybe || maybe,
                    );
                    self.work.push(Work::Emit(Event::End));
                    self.work.push(Work::Pop);
                    let block = child(&node, K::Block).expect("a keyed block");
                    self.statements(&block);
                    return;
                }
                K::Choice => {
                    self.finish(target, Value::Record, arrays, maybe);
                    self.emit(Event::Finish(Finish::Choice));
                    self.open(target, self.frame().arrays + arrays, true);
                    self.work.push(Work::Emit(Event::End));
                    self.work.push(Work::Pop);
                    let branches: Vec<SyntaxNode> = node
                        .children()
                        .filter(|child| child.kind() == K::Branch)
                        .collect();
                    self.work
                        .extend(branches.into_iter().rev().map(Work::Branch));
                    return;
                }
                K::Conditional => {
                    let condition = expressions(&node).first().cloned().expect("a condition");
                    let condition = self.expression(&condition);
                    let arms: Vec<SyntaxNode> = node
                        .children()
                        .filter(|child| child.kind() == K::Type)
                        .collect();
                    // Each arm finishes its own handle of the same field.
                    let otherwise = target.map(|def| {
                        let definition = self.program.definitions[def].clone();
                        let other = self.program.definitions.len();
                        self.program.definitions.push(definition);
                        other
                    });
                    self.emit(Event::Finish(Finish::If(condition)));
                    self.work.push(Work::Emit(Event::End));
                    self.work.push(Work::Reader {
                        node: arms[1].clone(),
                        target: otherwise,
                        arrays,
                        maybe,
                    });
                    self.work.push(Work::Emit(Event::Else(otherwise)));
                    self.work.push(Work::Reader {
                        node: arms[0].clone(),
                        target,
                        arrays,
                        maybe,
                    });
                    return;
                }
                K::Matrix => {
                    let dimension = child(&node, K::Dimension).expect("a dimension");
                    let sizes = expressions(&dimension);
                    let rows = self.expression(&sizes[0]);
                    let columns = self.expression(&sizes[1]);
                    let cell_type = child(&node, K::Type).expect("a cell reader");
                    let cell = self.scalar(&cell_type);
                    let layout = if let Some(layout) = child(&node, K::Layout) {
                        let path = expressions(&layout).pop().expect("a layout path");
                        MatrixLayout::Layout(self.expression(&path))
                    } else if has_word(&node, "strict") {
                        MatrixLayout::Strict
                    } else if has_word(&node, "wrapped") {
                        MatrixLayout::Wrapped
                    } else {
                        MatrixLayout::Rows
                    };
                    let value = match self.scalar_value(&cell) {
                        Value::Float => Value::Matrix(crate::program::Cell::Float),
                        Value::BigInt => Value::Matrix(crate::program::Cell::BigInt),
                        _ => Value::Matrix(crate::program::Cell::Int),
                    };
                    self.finish(target, value, arrays, maybe);
                    self.emit(Event::Finish(Finish::Read(Leaf::Matrix {
                        rows,
                        columns,
                        cell,
                        layout,
                    })));
                    return;
                }
                K::Alphabet => {
                    let alphabet = strings(&node).pop();
                    let base = integers(&node).first().copied();
                    let value = if base.is_some() {
                        Value::Int
                    } else {
                        Value::Str
                    };
                    self.finish(target, value, arrays + 1, maybe);
                    self.emit(Event::Finish(Finish::Read(Leaf::Chars { alphabet, base })));
                    return;
                }
                K::BaseType if idents(&node).first().is_some_and(|w| w == "raw") => {
                    self.finish(target, Value::Str, arrays, maybe);
                    self.emit(Event::Finish(Finish::Read(Leaf::Raw)));
                    return;
                }
                K::TypeName => {
                    let scalar = self.scalar(&ty);
                    let Scalar::Named(def) = scalar else {
                        self.finish(target, Value::Int, arrays, maybe);
                        self.emit(Event::Finish(Finish::Read(Leaf::Scalar(scalar))));
                        return;
                    };
                    let named = &self.program.definitions[def];
                    let (value, own) = (named.value, named.arrays);
                    self.finish(target, value, arrays + own, maybe);
                    self.emit(Event::Finish(Finish::Read(Leaf::Named(def))));
                    return;
                }
                _ => {
                    let scalar = self.scalar(&ty);
                    let value = self.scalar_value(&scalar);
                    self.finish(target, value, arrays, maybe);
                    self.emit(Event::Finish(Finish::Read(Leaf::Scalar(scalar))));
                    return;
                }
            }
        }
    }

    /// Type the definition a reader finishes.
    fn finish(&mut self, target: Option<DefId>, value: Value, arrays: usize, maybe: bool) {
        let Some(def) = target else { return };
        let definition = &mut self.program.definitions[def];
        definition.value = value;
        if definition.kind == DefKind::Type {
            definition.arrays = arrays;
        } else {
            definition.arrays += arrays;
            definition.maybe |= maybe;
        }
    }

    fn array_prefix(&mut self, node: &SyntaxNode) {
        let prefix = if let Some(until) = child(node, K::Until) {
            let words = idents(&until);
            if words.iter().any(|w| w == "blank") {
                if words.iter().any(|w| w == "eof") {
                    Prefix::UntilBlankOrEof
                } else {
                    Prefix::UntilBlank
                }
            } else if let Some(token) = until
                .descendants_with_tokens()
                .filter_map(|element| element.into_token())
                .find(|token| token.kind() == K::String)
            {
                Prefix::UntilString(DecodedString::new(token.text()).text)
            } else {
                let sentinel = until
                    .descendants_with_tokens()
                    .filter_map(|e| e.into_token())
                    .filter(|t| !matches!(t.kind(), K::Whitespace | K::Comment))
                    .map(|t| t.text().to_owned())
                    .skip(1)
                    .collect::<String>();
                match sentinel.strip_suffix('n') {
                    Some(digits) => Prefix::UntilBigInt(digits.to_owned()),
                    None => Prefix::UntilNumber(sentinel.parse().unwrap_or(0)),
                }
            }
        } else if let Some(range) = child(node, K::Range) {
            Prefix::Count(self.range(&range))
        } else if let Some(count) = expressions(node).pop() {
            let count = self.expression(&count);
            if has_word(node, "as") {
                let name = idents(node).last().cloned().unwrap_or_default();
                // The index is in scope in the element reader.
                let def = self.program.definitions.len();
                self.program.definitions.push(Definition {
                    name: name.clone(),
                    kind: DefKind::Index,
                    value: Value::Int,
                    arrays: 0,
                    maybe: false,
                    path: Vec::new(),
                    used: false,
                });
                self.frames
                    .last_mut()
                    .expect("the root frame stays")
                    .names
                    .push((name, def));
                Prefix::EachAs(count, def)
            } else {
                Prefix::Each(count)
            }
        } else {
            Prefix::Open
        };
        self.emit(Event::Prefix(prefix));
    }

    fn arm(&mut self, node: &SyntaxNode) {
        let words = idents(node);
        let mut position = 0;
        let mut modifier = Modifier::None;
        match words.first().map(String::as_str) {
            Some("optional") => {
                modifier = Modifier::Optional;
                position = 1;
            }
            Some("many") => {
                modifier = Modifier::Many;
                position = 1;
            }
            Some("required") => {
                let condition = expressions(node).first().cloned().expect("a condition");
                modifier = Modifier::RequiredWhen(self.expression(&condition));
                position = 2;
            }
            _ => {}
        }
        let name = words.get(position).cloned().unwrap_or_default();
        let after = words.get(position + 1).is_some_and(|w| w == "after");
        let labels = child(node, K::Labels)
            .map(|labels| strings(&labels))
            .unwrap_or_default();
        let (extra, maybe) = match modifier {
            Modifier::Many => (1, false),
            Modifier::Optional | Modifier::RequiredWhen(_) => (0, true),
            Modifier::None => (0, false),
        };
        let def = self.define(&name, DefKind::Field, Value::Dyn);
        let default = child(node, K::Default).map(|default| {
            let value = expressions(&default).pop().expect("a default");
            self.expression(&value)
        });
        if after {
            self.emit(Event::Arm {
                def,
                labels,
                modifier,
                payload: Payload::After,
            });
            let ty = child(node, K::Type).expect("an after reader");
            self.work.push(Work::Emit(Event::End));
            self.work.push(Work::Reader {
                node: ty,
                target: Some(def),
                arrays: extra,
                maybe,
            });
            return;
        }
        if let Some(keyed) = child(node, K::SparseKeyed) {
            let bounds = expressions(&keyed);
            let low = self.expression(&bounds[0]);
            let high = self.expression(&bounds[1]);
            let ty = child(&keyed, K::Type).expect("a keyed payload");
            let default = child(&keyed, K::Default).map(|default| {
                let value = expressions(&default).pop().expect("a default");
                self.expression(&value)
            });
            let block = child(&ty, K::Block);
            let inner = if block.is_some() {
                Payload::Block
            } else {
                let scalar = self.scalar(&ty);
                match default.clone() {
                    Some(default) => Payload::ReadOr(scalar, default),
                    None => Payload::Read(Leaf::Scalar(scalar)),
                }
            };
            let value = match &inner {
                Payload::Read(Leaf::Scalar(scalar)) | Payload::ReadOr(scalar, _) => {
                    self.scalar_value(scalar)
                }
                _ => Value::Record,
            };
            self.finish(Some(def), value, 1, default.is_none());
            self.emit(Event::Arm {
                def,
                labels,
                modifier,
                payload: Payload::Keyed {
                    low,
                    high,
                    payload: Box::new(inner),
                },
            });
            if let Some(block) = block {
                let definition = &self.program.definitions[def];
                let (arrays, maybe) = (definition.arrays, definition.maybe);
                self.open(Some(def), arrays, maybe);
                self.work.push(Work::Emit(Event::End));
                self.work.push(Work::Pop);
                self.statements(&block);
            }
            return;
        }
        let ty = child(node, K::Type).expect("an arm reader");
        if let Some(block) = child(&ty, K::Block) {
            self.finish(Some(def), Value::Record, extra, maybe);
            self.emit(Event::Arm {
                def,
                labels,
                modifier,
                payload: Payload::Block,
            });
            let definition = &self.program.definitions[def];
            let (arrays, maybe) = (definition.arrays, definition.maybe);
            self.open(Some(def), arrays, maybe);
            self.work.push(Work::Emit(Event::End));
            self.work.push(Work::Pop);
            self.statements(&block);
            return;
        }
        let scalar = self.scalar(&ty);
        let (value, own) = match &scalar {
            Scalar::Named(named) => {
                let named = &self.program.definitions[*named];
                (named.value, named.arrays)
            }
            other => (self.scalar_value(other), 0),
        };
        let payload = match default {
            Some(default) => {
                self.finish(Some(def), value, extra + own, false);
                Payload::ReadOr(scalar, default)
            }
            None => {
                self.finish(Some(def), value, extra + own, maybe);
                Payload::Read(match scalar {
                    Scalar::Named(named) => Leaf::Named(named),
                    scalar => Leaf::Scalar(scalar),
                })
            }
        };
        self.emit(Event::Arm {
            def,
            labels,
            modifier,
            payload,
        });
    }

    fn branch(&mut self, node: &SyntaxNode) {
        let words = idents(node);
        let (kind, tag) = if words.first().is_some_and(|w| w == "otherwise") {
            (
                BranchKind::Otherwise,
                words.get(1).cloned().unwrap_or_default(),
            )
        } else if words.first().is_some_and(|w| w == "line") {
            (BranchKind::Line, words.get(1).cloned().unwrap_or_default())
        } else {
            (
                BranchKind::Token,
                words.first().cloned().unwrap_or_default(),
            )
        };
        self.emit(Event::Branch {
            kind,
            tag: tag.clone(),
        });
        // A branch's fields belong to the choice's record.
        if let Some(pattern) = child(node, K::Pattern) {
            let pattern = self.pattern(&pattern);
            self.emit(Event::SetPattern(pattern));
        }
        self.work.push(Work::Emit(Event::End));
        if let Some(block) = child(node, K::Block) {
            self.statements(&block);
        }
    }

    /// A pattern: its captures become fields of the current record, each
    /// defined by a `Capture` event before the pattern.
    fn pattern(&mut self, node: &SyntaxNode) -> Pattern {
        let mut pieces = Vec::new();
        for part in node.children() {
            match part.kind() {
                K::PatternText | K::PatternBlank => {
                    let raw = part.to_string();
                    let text = if part.kind() == K::PatternText {
                        literal_text(&raw)
                    } else {
                        raw
                    };
                    if let Some(Piece::Text(previous)) = pieces.last_mut() {
                        previous.push_str(&text);
                    } else {
                        pieces.push(Piece::Text(text));
                    }
                }
                K::Capture => {
                    let name = idents(&part).first().cloned().unwrap_or_default();
                    let ty = child(&part, K::Type).expect("a capture reader");
                    let scalar = self.scalar(&ty);
                    if name == "_" {
                        pieces.push(Piece::Discard(scalar));
                        continue;
                    }
                    let value = self.scalar_value(&scalar);
                    let def = self.define(&name, DefKind::Field, value);
                    self.emit(Event::Capture { def, scalar });
                    pieces.push(Piece::Capture(def));
                }
                _ => {}
            }
        }
        Pattern { pieces }
    }

    /// Lower an expression to postfix form without recursion.
    fn expression(&mut self, node: &SyntaxNode) -> Expr {
        enum Step {
            Visit(SyntaxNode),
            Leave(SyntaxNode),
            /// Finish a comprehension with its binder.
            Quantify(SyntaxNode, DefId),
            /// Bind a comprehension's binder over the domain just lowered.
            Bind(String, DefId),
            /// Unbind it after the body.
            Unbind,
        }
        let mut ops = Vec::new();
        // For each operand on the stack, the definition whose record its
        // `.name` members are, if known.
        let mut records: Vec<Option<DefId>> = Vec::new();
        let mut steps = vec![Step::Visit(node.clone())];
        while let Some(step) = steps.pop() {
            match step {
                Step::Visit(node) => match node.kind() {
                    K::Comprehension => {
                        let parts = expressions(&node);
                        let words = idents(&node);
                        let binder = words.get(1).cloned().unwrap_or_default();
                        let def = self.program.definitions.len();
                        self.program.definitions.push(Definition {
                            name: binder.clone(),
                            kind: DefKind::Binder,
                            value: Value::Dyn,
                            arrays: 0,
                            maybe: false,
                            path: Vec::new(),
                            used: false,
                        });
                        steps.push(Step::Quantify(node.clone(), def));
                        steps.push(Step::Unbind);
                        steps.push(Step::Visit(parts.last().expect("a body").clone()));
                        if let Some(filter) = child(&node, K::Filter) {
                            let filter = expressions(&filter).pop().expect("a filter");
                            steps.push(Step::Visit(filter));
                        }
                        steps.push(Step::Bind(binder, def));
                        steps.push(Step::Visit(parts[0].clone()));
                    }
                    _ => {
                        steps.push(Step::Leave(node.clone()));
                        let children = expressions(&node);
                        steps.extend(children.into_iter().rev().map(Step::Visit));
                    }
                },
                Step::Bind(name, def) => {
                    let domain = records.last().copied().flatten();
                    // The binder ranges over the elements of the domain,
                    // the operand on top of the stack.
                    let element = Expr { ops: ops.clone() }.value(&self.program.definitions);
                    self.program.definitions[def].value = element;
                    if let Some(domain) = domain
                        && let Some(fields) = self.members.get(&domain).cloned()
                    {
                        self.members.insert(def, fields);
                    }
                    self.frames.push(Frame {
                        names: vec![(name, def)],
                        owner: None,
                        arrays: 0,
                        maybe: false,
                        path: None,
                    });
                }
                Step::Unbind => {
                    self.frames.pop();
                }
                Step::Leave(node) => self.leave(&node, &mut ops, &mut records),
                Step::Quantify(node, binder) => {
                    let quantifier = match idents(&node).first().map(String::as_str) {
                        Some("all") => Quantifier::All,
                        Some("any") => Quantifier::Any,
                        _ => Quantifier::Sum,
                    };
                    let filter = child(&node, K::Filter).is_some();
                    ops.push(Op::Comprehension {
                        quantifier,
                        binder,
                        filter,
                    });
                    records.truncate(records.len() - 2 - usize::from(filter));
                    records.push(None);
                }
            }
        }
        Expr { ops }
    }

    fn leave(&mut self, node: &SyntaxNode, ops: &mut Vec<Op>, records: &mut Vec<Option<DefId>>) {
        match node.kind() {
            K::Literal => {
                let token = tokens(node).into_iter().next().expect("a literal token");
                let text = token.text();
                ops.push(match token.kind() {
                    // 9223372036854775808 is only read negated.
                    K::Integer => Op::Int(text.parse::<i128>().map_or(i64::MIN, |v| v as i64)),
                    K::BigInteger => Op::BigInt(text.trim_end_matches('n').to_owned()),
                    K::Float => Op::Float(text.parse().unwrap_or(0.0)),
                    K::String => Op::Str(DecodedString::new(text).text),
                    _ => Op::Bool(text == "true"),
                });
                records.push(None);
            }
            K::Name => {
                let name = idents(node).pop().unwrap_or_default();
                match self.lookup(&name) {
                    Some(def) => {
                        ops.push(Op::Ref(def));
                        records.push(Some(def));
                    }
                    None if name == "true" || name == "false" => {
                        ops.push(Op::Bool(name == "true"));
                        records.push(None);
                    }
                    None => {
                        ops.push(Op::Name(name));
                        records.push(None);
                    }
                }
            }
            K::Parenthesized => {}
            K::Unary => {
                let negative = tokens(node).iter().any(|t| t.text() == "-");
                match (negative, ops.last_mut()) {
                    // `-9223372036854775808` is one literal.
                    (true, Some(Op::Int(value))) if is_literal(node) => {
                        *value = value.wrapping_neg();
                    }
                    (true, Some(Op::BigInt(digits))) if is_literal(node) => {
                        digits.insert(0, '-');
                    }
                    (true, Some(Op::Float(value))) if is_literal(node) => {
                        *value = -*value;
                    }
                    (true, _) => ops.push(Op::Neg),
                    (false, _) => ops.push(Op::Not),
                }
                records.pop();
                records.push(None);
            }
            K::Binary => {
                let op = tokens(node)
                    .iter()
                    .find(|t| t.kind() == K::Punct)
                    .map(|t| binary(t.text()))
                    .expect("an operator");
                ops.push(Op::Binary(op));
                records.pop();
                records.pop();
                records.push(None);
            }
            K::TagTest => {
                let tag = idents(node).pop().unwrap_or_default();
                ops.push(Op::Is(tag));
                records.pop();
                records.push(None);
            }
            K::Call => {
                let name = idents(node).first().cloned().unwrap_or_default();
                let function = Function::from_name(&name).unwrap_or(Function::Size);
                ops.push(Op::Call(function));
                let operand = records.pop().flatten();
                // `flatten` keeps the record of its elements.
                records.push(if function == Function::Flatten {
                    operand
                } else {
                    None
                });
            }
            K::IndexExpression => {
                ops.push(Op::At);
                records.pop();
            }
            K::Field => {
                let name = idents(node).pop().unwrap_or_default();
                let receiver = records.pop().flatten();
                let member = receiver.and_then(|owner| {
                    self.members.get(&owner).and_then(|fields| {
                        fields
                            .iter()
                            .rev()
                            .find(|(field, _)| *field == name)
                            .map(|(_, def)| *def)
                    })
                });
                match member {
                    Some(def) => {
                        // A field of a field prints as its path from the
                        // nearest common record, which is what was written.
                        let collapse = matches!(ops.last(), Some(Op::Ref(owner))
                            if Some(*owner) == receiver
                                && self.program.definitions[*owner].kind == DefKind::Field);
                        if collapse {
                            ops.pop();
                            ops.push(Op::Ref(def));
                        } else {
                            ops.push(Op::MemberOf(def));
                        }
                        records.push(Some(def));
                    }
                    None => {
                        ops.push(Op::Member(name));
                        records.push(None);
                    }
                }
            }
            _ => {}
        }
    }

    /// Give each computed field the depth and presence of its handle, which
    /// its value decides rather than its block.
    fn type_computes(&mut self, handles: &[HandleSpec]) {
        let definitions = &mut self.program.definitions;
        for event in &mut self.program.events {
            let Event::Compute { def, typed, .. } = event else {
                continue;
            };
            let definition = &mut definitions[*def];
            let Some(handle) = handles.iter().find(|handle| handle.path == definition.path) else {
                continue;
            };
            if handle.depth == Some(definition.arrays) && handle.maybe == definition.maybe {
                continue;
            }
            *typed = Some((handle.depth, handle.maybe));
            definition.arrays = handle.depth.unwrap_or(definition.arrays);
            definition.maybe = handle.maybe;
        }
    }

    /// Choose how each handle comes from the program.
    fn sources(&mut self, handles: Vec<HandleSpec>) {
        let definitions = &self.program.definitions;
        for handle in handles {
            let candidates = definitions.iter().enumerate().filter(|(_, d)| {
                d.kind == DefKind::Field
                    && d.path == handle.path
                    && d.value == handle.value
                    && Some(d.arrays) == handle.depth
            });
            let mut source = HandleSource::Declared;
            for (def, definition) in candidates {
                if definition.maybe == handle.maybe {
                    source = HandleSource::Same(def);
                    break;
                }
                if source == HandleSource::Declared {
                    source = if definition.maybe {
                        HandleSource::Required(def)
                    } else {
                        HandleSource::Maybe(def)
                    };
                }
            }
            self.program.handles.push((handle, source));
        }
    }
}

/// Whether a unary node negates a literal directly.
fn is_literal(node: &SyntaxNode) -> bool {
    expressions(node)
        .first()
        .is_some_and(|operand| operand.kind() == K::Literal)
}

fn binary(spelling: &str) -> Binary {
    match spelling {
        "||" => Binary::Or,
        "&&" => Binary::And,
        "==" => Binary::Eq,
        "!=" => Binary::Ne,
        "<" => Binary::Lt,
        "<=" => Binary::Le,
        ">" => Binary::Gt,
        ">=" => Binary::Ge,
        "+" => Binary::Add,
        "-" => Binary::Sub,
        "*" => Binary::Mul,
        "/" => Binary::Div,
        _ => Binary::Rem,
    }
}
