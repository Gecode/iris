use super::{C, Check, K, PResult, Parser, STATEMENT_KEYWORDS, expressions::ExpressionForm};

impl Parser<'_> {
    pub(super) fn read_type(&mut self) -> PResult {
        if self.reader_depth == super::MAX_READER_DEPTH {
            return self.stop("readers are nested too deeply");
        }
        self.trivia();
        let target = self.raw_position();
        self.start(K::Type);
        self.reader_depth += 1;
        let result = self.type_contents();
        self.reader_depth -= 1;
        self.finish();
        if result.is_ok() {
            self.checkpoint(Check::TypeUse, target);
        }
        result
    }
    /// A reader of one scalar, where the grammar takes no other. The name of
    /// a reader is one, whose definition preparation checks.
    pub(super) fn scalar_type(&mut self) -> PResult {
        const OTHERS: &[&str] = &[
            "[", "{", "line", "matrix", "if", "keyed", "choice", "chars", "raw",
        ];
        if OTHERS.iter().any(|other| self.at(other)) {
            return self.fail(C::Syntax, "expected a scalar reader");
        }
        self.read_type()
    }
    fn type_contents(&mut self) -> PResult {
        if self.at("[") {
            self.start(K::ArrayReader);
            let result = self.repetition();
            self.finish();
            return result;
        }
        if self.at("line") {
            self.start(K::LineReader);
            self.bump();
            let result = if self.kind() == Some(K::String) {
                self.pattern()
            } else {
                self.read_type()
            };
            self.finish();
            return result;
        }
        if self.at("{") {
            return self.block();
        }
        if self.at("matrix") {
            self.start(K::Matrix);
            let result = self.matrix();
            self.finish();
            return result;
        }
        if self.at("if") {
            self.start(K::Conditional);
            let result = self.conditional();
            self.finish();
            return result;
        }
        if self.at("keyed") {
            self.start(K::Keyed);
            let result = self.keyed();
            self.finish();
            return result;
        }
        if self.at("decimal") {
            self.start(K::Decimal);
            let result = self.decimal();
            self.finish();
            return result;
        }
        if self.at("layouts") {
            self.start(K::Layouts);
            let result = self.layouts();
            self.finish();
            return result;
        }
        if self.at("choice") {
            self.start(K::Choice);
            let result = self.choice();
            self.finish();
            return result;
        }
        if self.at("one") {
            self.start(K::Vocabulary);
            let result = self.vocabulary();
            self.finish();
            return result;
        }
        if self.at("chars") {
            self.start(K::Alphabet);
            let result = self.characters();
            self.finish();
            return result;
        }
        if matches!(
            self.text(),
            "int" | "bigint" | "float" | "word" | "rest" | "raw"
        ) {
            let adjustable = self.at("int");
            self.start(K::BaseType);
            self.bump();
            self.finish();
            return if adjustable {
                self.adjustment()
            } else {
                Ok(())
            };
        }
        let checkpoint = self.builder.checkpoint();
        let first = self.found();
        let lower = if self.at("..") || self.at("..<") {
            None
        } else {
            Some(self.sum()?)
        };
        if !self.at("..") && !self.at("..<") {
            return match lower {
                Some(ExpressionForm::Name) => {
                    self.builder.start_node_at(checkpoint, K::TypeName.into());
                    self.finish();
                    Ok(())
                }
                // Only a range can start with a string, so the token after
                // it is the unexpected one.
                Some(ExpressionForm::String) => self.fail(
                    C::Syntax,
                    format!(
                        "a string is no reader: {first} can only start a range, so '..' \
                         must follow it, found {} (labels belong in 'sections')",
                        self.found()
                    ),
                ),
                _ => self.fail(C::Syntax, "expected a numeric range"),
            };
        }
        self.builder.start_node_at(checkpoint, K::Range.into());
        let result = self.range_tail(lower.is_some());
        self.finish();
        result?;
        self.adjustment()
    }
    /// The bracketed count and the element reader of a repetition: `[]`,
    /// `[n]`, `[n as i]`, a range such as `[0..]`, `[until blank]`,
    /// `[until blank or eof]` or a sentinel such as `[until 0]`.
    fn repetition(&mut self) -> PResult {
        self.bracketed(|parser| {
            if parser.at("until") {
                parser.start(K::Until);
                parser.bump();
                let result = parser.terminator();
                parser.finish();
                result?;
            } else if !parser.at("]") {
                parser.count()?;
            }
            parser.require("]")
        })?;
        self.read_type()
    }
    /// `n`, `n as i` or a range, inside the brackets of a repetition.
    fn count(&mut self) -> PResult {
        let checkpoint = self.builder.checkpoint();
        let lower = if self.at("..") || self.at("..<") {
            None
        } else {
            Some(self.expression()?)
        };
        // A bound is a sum, so no range follows a condition.
        if lower != Some(ExpressionForm::Condition) && (self.at("..") || self.at("..<")) {
            self.builder.start_node_at(checkpoint, K::Range.into());
            let result = self.range_tail(lower.is_some());
            self.finish();
            return result;
        }
        if self.eat("as") {
            self.described_name("a name for the index")?;
        }
        Ok(())
    }
    /// The dimensions, the scalar element and the row boundary of a matrix:
    /// none, `strict`, `wrapped` or a `layout` path.
    fn matrix(&mut self) -> PResult {
        self.bump();
        self.trivia();
        self.start(K::Dimension);
        let dimensions = if self.at("[") {
            self.bracketed(|parser| {
                parser.expression()?;
                parser.require(",")?;
                parser.expression()?;
                parser.require("]")
            })
        } else {
            self.require("[")
        };
        self.finish();
        dimensions?;
        self.scalar_type()?;
        if self.at("strict") || self.at("wrapped") {
            self.bump();
            return Ok(());
        }
        self.layout_option()
    }
    /// `if EXPR then READER else READER`.
    fn conditional(&mut self) -> PResult {
        self.bump();
        self.expression()?;
        self.require("then")?;
        self.read_type()?;
        self.require("else")?;
        self.read_type()
    }
    /// `keyed ATOM by NAME from INT line BLOCK`: rows placed by their key.
    fn keyed(&mut self) -> PResult {
        self.bump();
        self.postfix()?;
        self.require("by")?;
        self.described_name("the key field")?;
        self.require("from")?;
        self.require_kind(K::Integer)?;
        self.require("line")?;
        self.block()
    }
    /// `decimal places INT`, optionally followed by a comparison or an `in`
    /// range that bounds the stored integer.
    fn decimal(&mut self) -> PResult {
        self.bump();
        self.require("places")?;
        self.require_kind(K::Integer)?;
        let comparison = ["<=", ">=", "<", ">"]
            .iter()
            .any(|operator| self.at(operator));
        if !comparison && !self.at("in") {
            return Ok(());
        }
        self.trivia();
        self.start(K::Bound);
        let result = (|| {
            self.bump();
            if comparison {
                return self.sum().map(|_| ());
            }
            self.trivia();
            let checkpoint = self.builder.checkpoint();
            self.sum()?;
            if !self.at("..") && !self.at("..<") {
                return self.fail(C::Syntax, "expected a range with both ends");
            }
            self.builder.start_node_at(checkpoint, K::Range.into());
            self.bump();
            let upper = self.sum();
            self.finish();
            upper.map(|_| ())
        })();
        self.finish();
        result
    }
    /// `layouts { STRING => ORDER, ... }`: the words that name packed
    /// matrix layouts.
    fn layouts(&mut self) -> PResult {
        self.bump();
        self.require_open("{")?;
        while !self.at("}") {
            if self.eof() {
                return self.fail(C::Syntax, "missing '}'");
            }
            self.trivia();
            self.start(K::Packing);
            let result = self.packing();
            self.finish();
            result?;
            if !self.separated() {
                return self.fail(C::Syntax, "expected a newline or comma between layouts");
            }
        }
        self.require("}")
    }
    /// `choice { BRANCH, ... }`: ordered alternatives that each select a
    /// tagged record.
    fn choice(&mut self) -> PResult {
        self.bump();
        self.require_open("{")?;
        while !self.at("}") {
            if self.eof() {
                return self.fail(C::Syntax, "missing '}'");
            }
            self.trivia();
            self.start(K::Branch);
            let result = self.branch();
            self.finish();
            result?;
            if !self.separated() {
                return self.fail(C::Syntax, "expected a newline or comma between branches");
            }
        }
        self.require("}")
    }
    /// `[line] STRING => NAME BLOCK` or `otherwise => NAME BLOCK`.
    fn branch(&mut self) -> PResult {
        if !self.eat("otherwise") {
            self.eat("line");
            if self.kind() != Some(K::String) {
                return self.fail(C::Syntax, "expected a pattern or 'otherwise'");
            }
            self.pattern()?;
        }
        self.require("=>")?;
        self.require_kind(K::Ident)?;
        self.block()
    }
    /// `STRING => full` or `STRING => lower|upper [diagonal] by rows|columns`.
    fn packing(&mut self) -> PResult {
        self.string("a layout word")?;
        self.require("=>")?;
        if self.eat("full") {
            return Ok(());
        }
        if !self.eat("lower") && !self.eat("upper") {
            return self.fail(C::Syntax, "expected 'full', 'lower' or 'upper'");
        }
        self.eat("diagonal");
        self.require("by")?;
        if self.eat("rows") || self.eat("columns") {
            Ok(())
        } else {
            self.fail(C::Syntax, "expected 'rows' or 'columns'")
        }
    }
    /// `one of LABELS`, optionally `as indices from INT`.
    fn vocabulary(&mut self) -> PResult {
        self.bump();
        self.require("of")?;
        self.labels()?;
        if self.eat("as") {
            self.require_words(&["indices", "from"])?;
            self.require_kind(K::Integer)?;
        }
        Ok(())
    }
    /// `chars`, optionally with an alphabet string and then optionally
    /// `as indices from INT`.
    fn characters(&mut self) -> PResult {
        self.bump();
        if self.kind() == Some(K::String) {
            self.bump();
            if self.eat("as") {
                self.require_words(&["indices", "from"])?;
                self.require_kind(K::Integer)?;
            }
        } else if self.at("as") {
            return self.fail(
                C::Syntax,
                "'chars' needs an alphabet string before 'as indices'",
            );
        }
        Ok(())
    }
    /// What ends an `until` repetition: a blank line, optionally or the end
    /// of input, or a sentinel literal.
    fn terminator(&mut self) -> PResult {
        if self.eat("blank") {
            if self.eat("or") {
                self.require("eof")?;
            }
            return Ok(());
        }
        self.trivia();
        match self.kind() {
            Some(K::String | K::Integer | K::BigInteger) => {
                self.start(K::Literal);
                self.bump();
                self.finish();
                Ok(())
            }
            _ if self.at("-") => {
                self.start(K::Unary);
                self.bump();
                self.trivia();
                let result = if matches!(self.kind(), Some(K::Integer | K::BigInteger)) {
                    self.start(K::Literal);
                    self.bump();
                    self.finish();
                    Ok(())
                } else {
                    self.fail(C::Syntax, "expected an integer sentinel")
                };
                self.finish();
                result
            }
            _ => self.fail(C::Syntax, "expected 'blank' or a sentinel literal"),
        }
    }
    /// After a range operator: the upper bound, which a line break outside
    /// brackets leaves out, and which is required unless the range has a
    /// lower bound and is inclusive.
    fn range_tail(&mut self, has_lower: bool) -> PResult {
        let exclusive = self.at("..<");
        self.bump();
        if self.upper_bound_ahead() {
            self.sum().map(|_| ())
        } else if exclusive || !has_lower {
            self.fail(C::Syntax, "expected an upper bound")
        } else {
            Ok(())
        }
    }
    /// An optional `subtract atom` after an integer reader.
    fn adjustment(&mut self) -> PResult {
        if !self.at("subtract") {
            return Ok(());
        }
        self.trivia();
        self.start(K::Adjustment);
        self.bump();
        let result = self.postfix().map(|_| ());
        self.finish();
        result
    }
    fn upper_bound_ahead(&self) -> bool {
        match self.kind() {
            Some(K::Integer | K::BigInteger | K::Float | K::String) => true,
            Some(K::Punct) => matches!(self.text(), "(" | "-" | "!"),
            Some(K::Ident) => {
                // A declaration that lacks its separator, as in `x: 0.. n: int`
                !(self.next_is(":") || self.next_is("="))
                    && !STATEMENT_KEYWORDS.contains(&self.text())
                    && !matches!(
                        self.text(),
                        "as" | "layout"
                            | "subtract"
                            | "strict"
                            | "wrapped"
                            | "default"
                            | "until"
                            | "then"
                            | "else"
                    )
            }
            _ => false,
        }
    }
}
