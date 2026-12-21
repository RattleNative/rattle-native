//! Local commands shared by the CLI and the example desktop application.
pub fn slugify(input: &str) -> Result<String, String> {
    let words = input
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>();
    if words.is_empty() {
        return Err("Enter a title with letters or digits".into());
    }
    Ok(words.join("-").to_lowercase())
}
