use super::{C, Check, K, PResult, Parser, expressions::ExpressionForm};

impl Parser<'_> {
    pub(super) fn read_type(&mut self) -> PResult {
        self.trivia();
        let target = self.raw_position();
        self.start(K::Type);
        let result = self.type_contents();
        self.finish();
        if result.is_ok() {
            self.checkpoint(Check::TypeUse, target);
        }
        result
    }
    fn type_contents(&mut self) -> PResult {
        if self.at("[") {
            self.start(K::ArrayReader);
            self.bump();
            let result = (|| {
                self.expression()?;
                self.require("]")?;
                self.read_type()
            })();
            self.finish();
            return result;
        }
        if self.at("line") {
            self.start(K::LineReader);
            self.bump();
            let result = self.read_type();
            self.finish();
            return result;
        }
        if self.at("{") {
            return self.block(false);
        }
        if matches!(self.text(), "int" | "float" | "word" | "rest") {
            self.start(K::BaseType);
            self.bump();
            self.finish();
            return Ok(());
        }
        let checkpoint = self.builder.checkpoint();
        let lower = if self.at("..") || self.at("..<") {
            None
        } else {
            Some(self.expression()?)
        };
        if !self.at("..") && !self.at("..<") {
            if lower == Some(ExpressionForm::Name) {
                self.builder.start_node_at(checkpoint, K::TypeName.into());
                self.finish();
                return Ok(());
            }
            return self.fail(C::Syntax, "expected a numeric range");
        }
        self.builder.start_node_at(checkpoint, K::Range.into());
        let exclusive = self.at("..<");
        let line = self.line();
        self.bump();
        let result = if self.line() == line && self.upper_bound_ahead() {
            self.expression().map(|_| ())
        } else if exclusive || lower.is_none() {
            self.fail(C::Syntax, "expected an upper bound")
        } else {
            Ok(())
        };
        self.finish();
        result
    }
    fn upper_bound_ahead(&self) -> bool {
        match self.kind() {
            Some(K::Integer | K::Float | K::String) => true,
            Some(K::Punct) => matches!(self.text(), "(" | "-" | "!"),
            Some(K::Ident) => {
                !self.declaration_ahead()
                    && !matches!(
                        self.text(),
                        "comment"
                            | "stop"
                            | "expect"
                            | "tokens"
                            | "separators"
                            | "ignore"
                            | "param"
                            | "list"
                            | "line"
                            | "find"
                            | "skip"
                            | "index"
                            | "repeat"
                            | "each"
                            | "instances"
                            | "sections"
                            | "if"
                            | "let"
                            | "check"
                            | "type"
                            | "layout"
                            | "subtract"
                            | "strict"
                            | "wrapped"
                            | "default"
                            | "until"
                    )
            }
            _ => false,
        }
    }
}
