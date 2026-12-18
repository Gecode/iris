mod names;
pub(crate) mod view;
fn quoted(text: &str) -> String {
    let mut literal = String::with_capacity(text.len() + 2);
    for character in format!("{text:?}").chars() {
        if character.is_ascii() {
            literal.push(character);
        } else {
            literal.extend(character.escape_unicode());
        }
    }
    literal
}
