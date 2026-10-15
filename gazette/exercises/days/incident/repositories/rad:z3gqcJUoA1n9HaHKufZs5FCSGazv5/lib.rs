/// Pads a label to a minimum character width.
pub fn pad(label: &str, width: usize) -> String {
    let spaces = width.saturating_sub(label.chars().count());
    format!("{label}{}", " ".repeat(spaces))
}
