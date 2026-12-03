use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::session::validate_home;
use crate::terminal::Registry;
use crate::tmux;

use super::messages::{Message, images_of, refuse_control_characters};
use super::{App, Failure, Shared};

#[derive(Debug, Deserialize)]
pub(super) struct NewPane {
    cwd: String,
    #[serde(default)]
    name: String,
}

pub(super) async fn open_pane(
    State(app): Shared,
    Json(body): Json<NewPane>,
) -> Result<Json<Value>, Failure> {
    let cwd = validate_home(&app.config, &body.cwd)?;
    let number = tmux::open(&cwd, &body.name).await?;
    Ok(Json(json!({ "pane": number })))
}

fn reachable(number: u32) -> Result<u32, Failure> {
    if tmux::own_pane() == Some(number) {
        return Err(Failure(
            StatusCode::FORBIDDEN,
            "This is the server's own pane".into(),
        ));
    }
    Ok(number)
}

pub(super) async fn pane_screen(Path(number): Path<u32>) -> Result<Json<Value>, Failure> {
    Ok(Json(
        json!({ "text": tmux::screen(reachable(number)?).await? }),
    ))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Target {
    Claude,
    Shell,
    // Another CLI: the app cannot recognise its dialogs.
    Other,
}

// With a request open, the text or its final Enter would answer the dialog blindly.
async fn writable_target(app: &App, number: u32) -> Result<Target, Failure> {
    let refused = |reason: &str| Failure(StatusCode::CONFLICT, reason.to_owned());
    let pane = tmux::panes()
        .await
        .into_iter()
        .find(|pane| pane.number == number)
        .ok_or_else(|| Failure(StatusCode::NOT_FOUND, "Pane not found".into()))?;
    let registered: Vec<Registry> = app
        .terminals()
        .into_iter()
        .filter(|entry| entry.pane() == Some(number))
        .collect();
    if registered.iter().any(Registry::is_waiting)
        || tmux::shows_dialog(&tmux::screen(number).await?)
    {
        return Err(refused("A request is open: answer it from the Screen view"));
    }
    if !registered.is_empty() {
        Ok(Target::Claude)
    } else if pane.may_be_claude() {
        Err(refused(
            "Unknown state for this Claude: use the keys in the Screen view",
        ))
    } else if pane.is_shell() {
        Ok(Target::Shell)
    } else if pane.accepts_paste {
        Ok(Target::Other)
    } else {
        // Without bracketed paste text arrives as keystrokes, and a "y" or "1" answers a menu.
        Err(refused(
            "This program does not accept pasted text: use the keys in the Screen view",
        ))
    }
}

pub(super) async fn pane_input(
    State(app): Shared,
    Path(number): Path<u32>,
    Json(body): Json<Message>,
) -> Result<StatusCode, Failure> {
    let number = reachable(number)?;
    let images = images_of(&app, &body)?;
    refuse_control_characters(&body.text)?;
    let target = writable_target(&app, number).await?;
    // In a shell the image path would become a command.
    if target == Target::Shell && !images.is_empty() {
        return Err(Failure(
            StatusCode::BAD_REQUEST,
            "Images can only be sent to an agent".into(),
        ));
    }
    let is_other = target == Target::Other;
    // If the program leaves bracketed paste after the check, each newline would arrive as Enter.
    if is_other && body.text.contains('\n') {
        return Err(Failure(
            StatusCode::BAD_REQUEST,
            "Send one line at a time to this program".into(),
        ));
    }
    // Pasted alone the path becomes an attachment in Claude; typed, it would be plain text.
    for image in &images {
        same_target(&app, number, target).await?;
        tmux::type_text(number, &image.path.display().to_string(), true).await?;
    }
    if !body.text.trim().is_empty() {
        let text = if images.is_empty() {
            body.text.clone()
        } else {
            format!(" {}", body.text)
        };
        // Text is pasted into Claude: as keystrokes, a "1" or "y" would answer a request just opened.
        // Slash commands and "!" only work when typed.
        let is_typed =
            target == Target::Shell || (target == Target::Claude && text.starts_with(['/', '!']));
        same_target(&app, number, target).await?;
        tmux::type_text(number, &text, !is_typed).await?;
    }
    // In other CLIs text is only pasted; the user presses Enter while watching the screen.
    if !is_other {
        same_target(&app, number, target).await?;
        tmux::send_key(number, "Enter").await?;
    }
    Ok(StatusCode::ACCEPTED)
}

// If Claude exited and the pane became a shell, a message would turn into a command.
async fn same_target(app: &App, number: u32, expected: Target) -> Result<(), Failure> {
    if writable_target(app, number).await? == expected {
        return Ok(());
    }
    Err(Failure(
        StatusCode::CONFLICT,
        "The screen changed while sending: check the Screen view".into(),
    ))
}

#[derive(Debug, Deserialize)]
pub(super) struct Key {
    key: String,
}

pub(super) async fn pane_key(
    Path(number): Path<u32>,
    Json(body): Json<Key>,
) -> Result<StatusCode, Failure> {
    tmux::send_key(reachable(number)?, &body.key).await?;
    Ok(StatusCode::OK)
}

const MAX_QUESTIONS: usize = 4;
const MAX_OPTIONS: usize = 4;
const MAX_OTHER: usize = 500;
const DIGITS: [&str; MAX_OPTIONS + 1] = ["1", "2", "3", "4", "5"];

#[derive(Debug, Deserialize)]
pub(super) struct Answered {
    question: String,
    options: usize,
    #[serde(default)]
    multi: bool,
    #[serde(default)]
    chosen: Vec<usize>,
    #[serde(default)]
    other: String,
}

#[derive(Debug, Deserialize)]
pub(super) struct Answers {
    questions: Vec<Answered>,
}

fn bad(reason: &str) -> Failure {
    Failure(StatusCode::BAD_REQUEST, reason.to_owned())
}

fn digit(index: usize) -> Result<&'static str, Failure> {
    DIGITS
        .get(index)
        .copied()
        .ok_or_else(|| bad("Too many options"))
}

// The keys Claude Code's question dialog takes, found by answering it in tmux.
fn strokes_of(answers: &Answers) -> Result<Vec<tmux::Stroke>, Failure> {
    use tmux::Stroke::{Key, Text};
    let count = answers.questions.len();
    if count == 0 || count > MAX_QUESTIONS {
        return Err(bad("Wrong number of questions"));
    }
    let mut strokes = Vec::new();
    for item in &answers.questions {
        let other = item.other.trim();
        refuse_control_characters(other)?;
        if other.contains('\n') || other.chars().count() > MAX_OTHER {
            return Err(bad("The other answer must be one short line"));
        }
        let mut chosen = item.chosen.clone();
        chosen.sort_unstable();
        chosen.dedup();
        if item.options == 0
            || item.options > MAX_OPTIONS
            || chosen.iter().any(|index| *index >= item.options)
            || (chosen.is_empty() && other.is_empty())
        {
            return Err(bad("Invalid answer"));
        }
        let other_row = digit(item.options)?;
        if !item.multi {
            match (chosen.as_slice(), other.is_empty()) {
                ([index], true) => strokes.push(Key(digit(*index)?)),
                ([], false) => {
                    strokes.extend([Key(other_row), Text(other.to_owned()), Key("Enter")]);
                }
                _ => return Err(bad("Pick one answer")),
            }
            continue;
        }
        for index in &chosen {
            strokes.push(Key(digit(*index)?));
        }
        if other.is_empty() {
            strokes.push(Key("Right"));
        } else {
            // A digit only ticks the row; the cursor must sit on it for the text to land there.
            strokes.push(Key(other_row));
            strokes.extend((0..item.options).map(|_| Key("Down")));
            strokes.extend([Text(other.to_owned()), Key("Tab"), Key("Enter")]);
        }
    }
    if count > 1 || answers.questions.iter().any(|item| item.multi) {
        strokes.push(Key("1"));
    }
    Ok(strokes)
}

pub(super) async fn pane_answers(
    Path(number): Path<u32>,
    Json(body): Json<Answers>,
) -> Result<StatusCode, Failure> {
    let number = reachable(number)?;
    let strokes = strokes_of(&body)?;
    let first = body
        .questions
        .first()
        .map_or("", |item| item.question.as_str());
    if !tmux::shows_question(&tmux::screen(number).await?, first) {
        return Err(Failure(
            StatusCode::CONFLICT,
            "The question is no longer on screen".into(),
        ));
    }
    tmux::strokes(number, &strokes).await?;
    Ok(StatusCode::ACCEPTED)
}

pub(super) async fn pane_close(Path(number): Path<u32>) -> Result<StatusCode, Failure> {
    tmux::close(reachable(number)?).await?;
    Ok(StatusCode::OK)
}
