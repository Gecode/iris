//! Choices: the first branch whose pattern spells the next token or line
//! reads its arm of a variant.
//!
//! The branches are tested by spelling alone, without consuming input. The
//! first match commits: its captures are converted and its body read, and a
//! failure there never tries a later branch.
use super::{Execution, OpenRecord, Origin};
use crate::{Failure, record::Column};
use gecode_iris_sema::prepare::{Branch, Choice, ChoiceScope};
use std::ops::Range;

impl<'a> Execution<'a> {
    /// Read `choice` into the variant `column`.
    pub(super) fn choice(&mut self, choice: &'a Choice, column: usize) -> Result<(), Failure> {
        self.select_arm(choice)
            .and_then(|selected| self.read_arm(choice, column, selected))
    }
    /// The arm of `choice` whose pattern matches the next item, with its
    /// captures, where the choice starts and the item.
    #[inline(never)]
    fn select_arm(&mut self, choice: &'a Choice) -> Result<SelectedArm, Failure> {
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
        let arms = self.candidates(choice, item.clone())?;
        let mut selected = None;
        for arm in arms {
            match &choice.branches[arm].pattern {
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
        Ok(SelectedArm {
            arm,
            captures,
            entry,
            item,
        })
    }
    /// The branches of `choice`, in order, that can match `item`: with a
    /// leading index those whose leading text starts it, and otherwise all.
    fn candidates(
        &mut self,
        choice: &Choice,
        item: Range<usize>,
    ) -> Result<impl Iterator<Item = usize> + use<>, Failure> {
        let mut few = 0..0;
        let mut found = Vec::new();
        match &choice.leading {
            None => few = 0..choice.branches.len(),
            Some(leading) => {
                let item = &self.cursor.bytes[item];
                let compared = leading.walk(item, |branch, _| found.push(branch));
                self.charge()?;
                self.charge_bytes(compared)?;
                found.sort_unstable();
            }
        }
        Ok(few.chain(found))
    }
    /// Read the `selected` arm of the variant `column`. Readers nest
    /// through this function, so the work before and after the arm's
    /// statements is in functions of its own.
    fn read_arm(
        &mut self,
        choice: &'a Choice,
        column: usize,
        selected: SelectedArm,
    ) -> Result<(), Failure> {
        let branch = &choice.branches[selected.arm];
        let record = self.open_arm(column, selected.arm);
        let start = selected.item.start;
        // The arm reads the item that selects it.
        self.records.push(OpenRecord::new(start));
        self.note_read(start);
        let read = self.frame(|this| {
            this.arm_pattern(choice, branch, record, selected)
                .and_then(|()| this.statements(&branch.block.statements, record))
        });
        self.close_record();
        read.map(|()| self.close_arm(column, record, start))
    }
    /// Add arm `arm` to the variant `column`, and return its record. The
    /// value exists before its fields, so that a failure inside the arm
    /// has the variant's path.
    #[inline(never)]
    fn open_arm(&mut self, column: usize, arm: usize) -> usize {
        let Column::Variant { arms, .. } = &self.columns[column] else {
            unreachable!("variant column")
        };
        let record = arms[arm];
        let row = self.columns[record].len();
        let Column::Variant { tags, rows, .. } = &mut self.columns[column] else {
            unreachable!("variant column")
        };
        tags.push(arm);
        rows.push(row);
        record
    }
    /// Store the captures of the `selected` arm's pattern in `record`, and
    /// move past its item. A fallback starts before the untouched item.
    #[inline(never)]
    fn arm_pattern(
        &mut self,
        choice: &'a Choice,
        branch: &'a Branch,
        record: usize,
        selected: SelectedArm,
    ) -> Result<(), Failure> {
        match (&branch.pattern, choice.scope) {
            (Some(pattern), ChoiceScope::Token) => {
                self.captures(pattern, selected.captures, record)?;
                self.cursor.offset = selected.item.end;
            }
            (Some(pattern), ChoiceScope::Line) => {
                self.captures(pattern, selected.captures, record)?;
                self.cursor.offset = self.cursor.rest_of_line().end;
                self.end_line(choice.keyword)?;
            }
            (None, ChoiceScope::Token) => self.cursor.offset = selected.entry,
            (None, ChoiceScope::Line) => self.cursor.release_line(),
        }
        Ok(())
    }
    #[inline(never)]
    fn close_arm(&mut self, column: usize, record: usize, start: usize) {
        self.finish_record(record, start);
        self.origins[column].push(Origin::Start(start));
    }
}
/// The arm of a choice that matches an item: its captures, where the choice
/// starts and the item.
struct SelectedArm {
    arm: usize,
    captures: Vec<Range<usize>>,
    entry: usize,
    item: Range<usize>,
}
