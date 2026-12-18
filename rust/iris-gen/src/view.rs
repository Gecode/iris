//! The authoritative ordered result schema, shared with execution.
use crate::ViewError;
use gecode_iris_sema::{Analysis, prepare::Schema};
pub struct View<'a> {
    pub schema: &'a Schema,
}
pub fn view(analysis: &Analysis) -> Result<View<'_>, ViewError> {
    if let Some(error) = analysis.first_error() {
        return Err(error.clone().into());
    }
    Ok(View {
        schema: &analysis
            .prepared
            .as_ref()
            .expect("valid analysis has a prepared reader")
            .schema,
    })
}
