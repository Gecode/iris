//! Choices: the first branch whose pattern spells the next token or line
//! reads its arm of a variant.
//!
//! The branches are tested by spelling alone, without consuming input. The
//! first match commits: its captures are converted and its body read, and a
//! failure there never tries a later branch.
use super::{Execution, Origin};
use crate::{Failure, record::Column};
use gecode_iris_sema::prepare::{Choice, ChoiceScope};
use std::ops::Range;

impl<'a> Execution<'a> {
    /// Read `choice` into the variant `column`.
    pub(super) fn choice(&mut self, choice: &'a Choice, column: usize) -> Result<(), Failure> {
        let entry = self.cursor.offset;
        let item = match choice.scope {
            ChoiceScope::Token => self.cursor.next_token()?,
            ChoiceScope::Line => {
                self.finish_line(choice.keyword)?;
                if self.cursor.enter_line()? {
                    Some(self.cursor.trimmed_rest())
                } else {
                    None
                }
            }
        };
        let Some(item) = item else {
            return Err(self.cursor_error("E-INPUT-MISSING", "expected an item", choice.keyword));
        };
        let mut selected = None;
        for (arm, branch) in choice.branches.iter().enumerate() {
            match &branch.pattern {
                Some(pattern) => {
                    if let Some(captures) = self.spelled(pattern, item.clone())? {
                        selected = Some((arm, captures));
                        break;
                    }
                }
                None => {
                    selected = Some((arm, Vec::new()));
                    break;
                }
            }
        }
        let Some((arm, captures)) = selected else {
            return Err(self.input_error(
                "E-STRUCTURE-UNKNOWN",
                "no branch of the choice matches",
                choice.keyword,
                item,
            ));
        };
        self.read_arm(choice, column, arm, captures, entry, item)
    }
    /// Read arm `arm` of the variant `column` with its branch, whose
    /// pattern matched `item` with `captures`. A fallback starts at
    /// `entry`, before the untouched item.
    fn read_arm(
        &mut self,
        choice: &'a Choice,
        column: usize,
        arm: usize,
        captures: Vec<Range<usize>>,
        entry: usize,
        item: Range<usize>,
    ) -> Result<(), Failure> {
        let branch = &choice.branches[arm];
        let Column::Variant { arms, .. } = &self.columns[column] else {
            unreachable!("variant column")
        };
        let record = arms[arm];
        let row = self.columns[record].len();
        // The value exists before its fields, so that a failure inside the
        // arm has the variant's path.
        let Column::Variant { tags, rows, .. } = &mut self.columns[column] else {
            unreachable!("variant column")
        };
        tags.push(arm);
        rows.push(row);
        let start = item.start;
        self.entries.push(start);
        let read = self.frame(|this| {
            match (&branch.pattern, choice.scope) {
                (Some(pattern), ChoiceScope::Token) => {
                    this.captures(pattern, captures, record)?;
                    this.cursor.offset = item.end;
                }
                (Some(pattern), ChoiceScope::Line) => {
                    this.captures(pattern, captures, record)?;
                    this.cursor.offset = this.cursor.rest_of_line().end;
                    this.end_line(choice.keyword)?;
                }
                (None, ChoiceScope::Token) => this.cursor.offset = entry,
                (None, ChoiceScope::Line) => this.cursor.release_line(),
            }
            this.statements(&branch.block.statements, record)
        });
        self.entries.pop();
        read?;
        self.finish_record(record, start);
        self.origins[column].push(Origin::Start(start));
        Ok(())
    }
}
