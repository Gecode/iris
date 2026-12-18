use crate::cancellation::{Cancelled, Control};
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Position {
    pub offset: usize,
    pub line: usize,
    pub column: usize,
}
pub(crate) struct Input<'a> {
    pub control: Control,
    pub bytes: &'a [u8],
    pub origin: &'a str,
    offset: usize,
    line: usize,
    line_start: usize,
}
impl<'a> Input<'a> {
    pub fn new(bytes: &'a [u8], origin: &'a str) -> Self {
        Self {
            control: Control::default(),
            bytes,
            origin,
            offset: 0,
            line: 1,
            line_start: 0,
        }
    }
    pub fn position(&self) -> Position {
        Position {
            offset: self.offset,
            line: self.line,
            column: self.offset - self.line_start + 1,
        }
    }
    pub fn advance_to(&mut self, end: usize) -> Result<(), Cancelled> {
        for offset in self.offset..end {
            if offset % 4096 == 0 {
                self.control.check()?;
            }
            if self.bytes[offset] == b'\n' {
                self.line += 1;
                self.line_start = offset + 1;
            }
        }
        self.offset = end;
        Ok(())
    }
}
