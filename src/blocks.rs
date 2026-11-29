// Blocks Claude Code injects into user messages: hidden from the chat or shown as one line.
const NOTE_LEN: usize = 120;
const TAGS: [&str; 16] = [
    "system-reminder",
    "task-notification",
    "command-name",
    "command-message",
    "command-args",
    "local-command-caveat",
    "local-command-stdout",
    "local-command-stderr",
    "bash-input",
    "bash-stdout",
    "bash-stderr",
    "teammate-message",
    "agent-message",
    "cross-session-message",
    "ide_opened_file",
    "ide_selection",
];

struct Block<'a> {
    tag: &'static str,
    body: &'a str,
    rest: &'a str,
}

// An unclosed tag is remembered: searching again on every line would take quadratic time.
fn block_at<'a>(text: &'a str, unclosed: &mut Vec<&'static str>) -> Option<Block<'a>> {
    TAGS.iter().find_map(|tag| {
        let after = text.strip_prefix('<')?.strip_prefix(tag)?;
        if unclosed.contains(tag) {
            return None;
        }
        if !after.starts_with(|c: char| c == '>' || c.is_whitespace()) {
            return None;
        }
        let Some((_, inside)) = after.split_once('>') else {
            unclosed.push(tag);
            return None;
        };
        let Some((body, rest)) = inside.split_once(&format!("</{tag}>")) else {
            unclosed.push(tag);
            return None;
        };
        Some(Block { tag, body, rest })
    })
}

fn first_line(text: &str) -> String {
    let mut chars = text.chars();
    let mut plain = String::new();
    while let Some(c) = chars.next() {
        // ANSI sequence: dropped up to the letter that ends it.
        if c == '\u{1b}' {
            chars.by_ref().find(char::is_ascii_alphabetic);
        } else {
            plain.push(c);
        }
    }
    let line = plain
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or_default();
    line.chars().take(NOTE_LEN).collect()
}

fn add_note(notes: &mut Vec<String>, tag: &str, body: &str) {
    let line = first_line(body);
    match tag {
        "command-name" => notes.push(line),
        "command-args" => {
            if line.is_empty() {
            } else if let Some(command) = notes.last_mut() {
                command.push(' ');
                command.push_str(&line);
            } else {
                notes.push(format!("Bloco oculto: {tag}"));
            }
        }
        "bash-input" => notes.push(format!("! {line}")),
        "local-command-stdout" | "local-command-stderr" | "bash-stdout" | "bash-stderr"
            if !line.is_empty() =>
        {
            notes.push(format!("Saída: {line}"));
        }
        "task-notification" => {
            let summary = body
                .split_once("<summary>")
                .and_then(|(_, rest)| rest.split_once("</summary>"))
                .map(|(summary, _)| first_line(summary));
            notes.push(summary.map_or_else(
                || "Aviso de tarefa".to_owned(),
                |summary| format!("Aviso de tarefa: {summary}"),
            ));
        }
        "teammate-message" | "agent-message" | "cross-session-message" => {
            notes.push(format!("Recado de outro agente: {line}"));
        }
        "command-message" => {}
        // The model reads the block: the person on the phone must know something was left out.
        _ => notes.push(format!("Bloco oculto: {tag}")),
    }
}

// Only at the start of a line and outside code fences: a tag quoted mid-text stays visible.
pub(crate) fn split(text: &str) -> (String, Vec<String>) {
    let mut kept = String::new();
    let mut notes = Vec::new();
    let mut rest = text;
    let mut is_fenced = false;
    let mut unclosed = Vec::new();
    while !rest.is_empty() {
        // Only when the line starts with "<": trimming on every blank line would take quadratic time.
        let opens = rest.trim_start_matches([' ', '\t']).starts_with('<');
        if !is_fenced
            && opens
            && let Some(block) = block_at(rest.trim_start(), &mut unclosed)
        {
            add_note(&mut notes, block.tag, block.body);
            rest = block.rest;
            continue;
        }
        let end = rest
            .find('\n')
            .map_or(rest.len(), |at| at.saturating_add(1));
        let (line, tail) = rest.split_at_checked(end).unwrap_or((rest, ""));
        if line.trim_start().starts_with("```") {
            is_fenced = !is_fenced;
        }
        kept.push_str(line);
        rest = tail;
    }
    let shown = kept.trim_matches(['\n', '\r']).to_owned();
    // A lone block that produced no note would vanish without the phone knowing.
    if notes.is_empty() && shown.trim().is_empty() && !text.trim().is_empty() {
        notes.push("Bloco oculto".to_owned());
    }
    (shown, notes)
}
