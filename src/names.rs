pub(crate) const fn is_plain_char(letter: char) -> bool {
    letter.is_ascii_alphanumeric() || matches!(letter, '-' | '_')
}

// Ids and names that become a folder, a file name or a tmux socket: no separators, no "..", never empty.
pub(crate) fn is_plain_name(text: &str) -> bool {
    !text.is_empty() && text.chars().all(is_plain_char)
}
