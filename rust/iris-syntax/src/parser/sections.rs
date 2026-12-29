//! `sections until (STRING | eof) [skip other] { arm, ... }` and its arms.
//!
//! An arm is `[optional | many | required when EXPR] NAME: ...` followed by
//! labels and a scalar with an optional default, a block, a sparse
//! `keyed LOWER..UPPER of PAYLOAD`, or `after LABELS READER`. The modifiers
//! are contextual, so a field may still be named `optional` or `many`.
use super::{C, K, PResult, Parser};

impl Parser<'_> {
    /// After the `sections` keyword: the terminator, `skip other` and the
    /// arms.
    pub(super) fn sections(&mut self) -> PResult {
        self.require("until")?;
        if !self.eat("eof") {
            self.pattern()?;
        }
        if self.eat("skip") {
            self.require("other")?;
        }
        self.require_open("{")?;
        while !self.eof() && !self.at("}") {
            self.arm();
            self.separator();
        }
        if self.eof() {
            self.fail(C::Syntax, "missing '}'")
        } else {
            self.require("}")
        }
    }
    /// One arm, in its own node. A failed arm skips to the next line, comma
    /// or closing brace outside any brackets.
    fn arm(&mut self) {
        self.trivia();
        self.start(K::Arm);
        let before = self.position();
        if self.owning(Self::arm_contents).is_err() {
            self.start(K::Error);
            let mut depth = 0usize;
            while !self.eof() {
                let at_break = self.position() > before && self.at_break();
                if depth == 0 && (at_break || self.at("}") || self.at(",")) {
                    break;
                }
                self.across_breaks(|parser| {
                    if parser.at("{") || parser.at("[") || parser.at("(") {
                        depth += 1;
                    }
                    if parser.at("}") || parser.at("]") || parser.at(")") {
                        depth = depth.saturating_sub(1);
                    }
                    parser.bump();
                });
            }
            self.finish();
        }
        self.finish();
    }
    fn arm_contents(&mut self) -> PResult {
        if (self.at("optional") || self.at("many")) && self.next_kind_is(K::Ident) {
            self.bump();
        } else if self.at("required") && self.next_is("when") {
            self.bump();
            self.bump();
            self.expression()?;
        }
        self.name()?;
        self.require(":")?;
        if self.at("after") {
            self.bump();
            self.labels()?;
            self.pass_break();
            return self.read_type();
        }
        self.labels()?;
        if self.at("keyed") {
            return self.sparse_keyed();
        }
        self.arm_reader()
    }
    /// A block, or a scalar with an optional default.
    fn arm_reader(&mut self) -> PResult {
        if self.at("{") {
            return self.read_type();
        }
        self.scalar_type()?;
        self.default()
    }
    /// `keyed LOWER..UPPER of PAYLOAD`, where the payload is a scalar with
    /// an optional default or a block.
    fn sparse_keyed(&mut self) -> PResult {
        self.trivia();
        self.start(K::SparseKeyed);
        let result = (|| {
            self.bump();
            self.sum()?;
            self.require("..")?;
            self.sum()?;
            self.require("of")?;
            self.arm_reader()
        })();
        self.finish();
        result
    }
    /// An optional `default ATOM` after a scalar.
    fn default(&mut self) -> PResult {
        if !self.at("default") {
            return Ok(());
        }
        self.trivia();
        self.start(K::Default);
        self.bump();
        let result = self.postfix().map(|_| ());
        self.finish();
        result
    }
    /// One or more strings separated by `|`.
    pub(super) fn labels(&mut self) -> PResult {
        self.trivia();
        self.start(K::Labels);
        let result = (|| {
            self.string("a label")?;
            while self.eat("|") {
                self.pass_break();
                self.string("a label")?;
            }
            Ok(())
        })();
        self.finish();
        result
    }
    /// Whether the significant token after the current one is spelled `text`.
    pub(super) fn next_is(&self, text: &str) -> bool {
        self.following()
            .is_some_and(|next| self.token_at(next, text))
    }
    fn next_kind_is(&self, kind: K) -> bool {
        self.following()
            .is_some_and(|next| self.stream.tokens[next].kind == kind)
    }
}
