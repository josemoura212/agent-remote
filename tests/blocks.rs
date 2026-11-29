use agent_remote::events::normalize;
use serde_json::{Value, json};

fn user(text: &str) -> Vec<Value> {
    normalize(&json!({ "type": "user", "message": { "content": text } }))
}

fn note(text: &str) -> Value {
    json!({ "type": "note", "text": text })
}

fn said(role: &str, text: &str) -> Value {
    json!({ "type": role, "text": text })
}

#[test]
fn a_system_reminder_is_hidden_and_the_phone_is_told() {
    let events = user("<system-reminder>\nsecret instruction\n</system-reminder>\nhello");
    assert_eq!(
        events,
        [note("Hidden block: system-reminder"), said("user", "hello")]
    );
}

#[test]
fn a_message_made_only_of_a_reminder_leaves_just_the_note() {
    let events = user("<system-reminder>\nonly this\n</system-reminder>\n");
    assert_eq!(events, [note("Hidden block: system-reminder")]);
}

#[test]
fn a_slash_command_becomes_one_line_with_its_arguments() {
    let events = user(
        "<command-name>/model</command-name>\n<command-message>model</command-message>\n<command-args>opus</command-args>",
    );
    assert_eq!(events, [note("/model opus")]);
}

#[test]
fn shell_input_and_output_become_notes() {
    let events =
        user("<bash-input>ls -la</bash-input>\n<bash-stdout>total 0\nsecond line</bash-stdout>");
    assert_eq!(events, [note("! ls -la"), note("Output: total 0")]);
}

#[test]
fn ansi_codes_are_dropped_from_notes() {
    let events = user("<bash-stdout>\u{1b}[31mred\u{1b}[0m text</bash-stdout>");
    assert_eq!(events, [note("Output: red text")]);
}

#[test]
fn a_task_notification_shows_only_its_summary() {
    let events = user(
        "<task-notification>\n<task-id>abc</task-id>\n<summary>Build finished</summary>\n</task-notification>",
    );
    assert_eq!(events, [note("Task notice: Build finished")]);
}

#[test]
fn a_task_notification_without_summary_gets_a_generic_note() {
    let events = user("<task-notification>\n<task-id>abc</task-id>\n</task-notification>");
    assert_eq!(events, [note("Task notice")]);
}

#[test]
fn a_message_from_another_agent_is_labeled() {
    let events = user("<teammate-message>please review</teammate-message>");
    assert_eq!(events, [note("Message from another agent: please review")]);
}

#[test]
fn a_note_is_capped_at_120_characters() {
    let long = "a".repeat(300);
    let events = user(&format!("<command-name>{long}</command-name>"));
    assert_eq!(events, [note(&"a".repeat(120))]);
}

#[test]
fn a_block_that_adds_no_note_still_tells_the_phone() {
    let events = user("<command-message>model</command-message>");
    assert_eq!(events, [note("Hidden block")]);
}

#[test]
fn a_tag_quoted_inside_a_code_fence_stays_visible() {
    let text = "look:\n```\n<system-reminder>x</system-reminder>\n```\nbye";
    assert_eq!(user(text), [said("user", text)]);
}

#[test]
fn a_tag_in_the_middle_of_a_line_stays_visible() {
    let text = "the tag <system-reminder>x</system-reminder> is a block";
    assert_eq!(user(text), [said("user", text)]);
}

#[test]
fn an_unclosed_tag_stays_visible_instead_of_swallowing_the_message() {
    let text = "<system-reminder>never closed\nhello";
    assert_eq!(user(text), [said("user", text)]);
}

#[test]
fn a_tag_with_a_longer_name_is_not_taken_for_a_known_one() {
    let text = "<system-reminders>x</system-reminders>";
    assert_eq!(user(text), [said("user", text)]);
}

#[test]
fn assistant_text_is_never_split() {
    let text = "<system-reminder>x</system-reminder>\nhello";
    let events = normalize(&json!({ "type": "assistant", "message": { "content": text } }));
    assert_eq!(events, [said("assistant", text)]);
}

#[test]
fn blocks_are_split_inside_content_arrays_too() {
    let events = normalize(&json!({
        "type": "user",
        "message": { "content": [
            { "type": "text", "text": "<system-reminder>x</system-reminder>" },
            { "type": "text", "text": "hello" },
        ] },
    }));
    assert_eq!(
        events,
        [note("Hidden block: system-reminder"), said("user", "hello")]
    );
}

#[test]
fn a_huge_block_is_split_before_truncating_so_the_text_after_it_survives() {
    let huge = "a".repeat(6000);
    let events = user(&format!(
        "<system-reminder>{huge}</system-reminder>\nafter it"
    ));
    assert_eq!(
        events,
        [
            note("Hidden block: system-reminder"),
            said("user", "after it")
        ]
    );
}

#[test]
fn long_visible_text_is_truncated_and_marked() {
    let events = user(&"x".repeat(6000));
    let text = events
        .first()
        .and_then(|event| event.get("text"))
        .and_then(Value::as_str)
        .unwrap_or_default();
    assert!(text.starts_with(&"x".repeat(4000)));
    assert!(text.ends_with("(truncated)"));
    assert!(text.chars().count() < 4100);
}

#[test]
fn short_text_is_left_alone() {
    let text = "x".repeat(4000);
    assert_eq!(user(&text), [said("user", &text)]);
}

#[test]
fn subagent_and_meta_messages_are_not_shown() {
    let base = json!({ "type": "user", "message": { "content": "hello" } });
    assert_eq!(normalize(&base), [said("user", "hello")]);
    for flag in ["isSidechain", "isMeta"] {
        let mut message = base.clone();
        message[flag] = json!(true);
        assert!(normalize(&message).is_empty(), "{flag} was shown");
    }
    let mut child = base;
    child["parent_tool_use_id"] = json!("toolu_1");
    assert_eq!(normalize(&child).len(), 0);
}
