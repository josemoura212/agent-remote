use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use agent_remote::terminal::follow;
use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use tokio::sync::mpsc;

const WAIT: Duration = Duration::from_secs(15);

static COUNTER: AtomicU32 = AtomicU32::new(0);

struct Transcript {
    path: PathBuf,
    events: mpsc::Receiver<Value>,
}

impl Drop for Transcript {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

fn enqueue(text: &str) -> Value {
    json!({ "type": "queue-operation", "operation": "enqueue", "content": text })
}

fn operation(name: &str) -> Value {
    json!({ "type": "queue-operation", "operation": name })
}

fn remove(text: &str) -> Value {
    json!({ "type": "queue-operation", "operation": "remove", "content": text })
}

fn hook(name: &str) -> Value {
    json!({ "type": "attachment", "attachment": { "hookName": name } })
}

fn task_notice() -> String {
    "<task-notification>\n<summary>Done</summary>\n</task-notification>".to_owned()
}

fn append(path: &Path, lines: &[Value]) -> Result<()> {
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?;
    for line in lines {
        writeln!(file, "{line}")?;
    }
    Ok(())
}

impl Transcript {
    fn start(first: &[Value]) -> Result<Self> {
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "agent-remote-queue-{}-{id}.jsonl",
            std::process::id()
        ));
        append(&path, first)?;
        let (sender, events) = mpsc::channel(64);
        tokio::spawn(follow(path.clone(), sender));
        Ok(Self { path, events })
    }

    fn write(&self, lines: &[Value]) -> Result<()> {
        append(&self.path, lines)
    }

    async fn next_queue(&mut self) -> Result<Vec<String>> {
        let wait = async {
            loop {
                let event = self.events.recv().await.context("the follower stopped")?;
                if event.get("type").and_then(Value::as_str) == Some("queue") {
                    let items = event
                        .get("items")
                        .and_then(Value::as_array)
                        .context("the queue event has no items")?;
                    return Ok(items
                        .iter()
                        .filter_map(|item| item.as_str().map(str::to_owned))
                        .collect());
                }
            }
        };
        match tokio::time::timeout(WAIT, wait).await {
            Ok(result) => result,
            Err(_) => bail!("no queue event arrived: the queue did not change as expected"),
        }
    }
}

#[tokio::test]
async fn queued_prompts_show_in_order() -> Result<()> {
    let mut transcript = Transcript::start(&[enqueue("first"), enqueue("second")])?;
    assert_eq!(transcript.next_queue().await?, ["first", "second"]);
    Ok(())
}

#[tokio::test]
async fn dequeue_removes_the_oldest_prompt() -> Result<()> {
    let mut transcript = Transcript::start(&[enqueue("first"), enqueue("second")])?;
    assert_eq!(transcript.next_queue().await?, ["first", "second"]);
    transcript.write(&[operation("dequeue")])?;
    assert_eq!(transcript.next_queue().await?, ["second"]);
    Ok(())
}

#[tokio::test]
async fn dequeue_takes_the_prompt_before_a_task_notice_that_arrived_first() -> Result<()> {
    let mut transcript = Transcript::start(&[enqueue(&task_notice()), enqueue("typed by hand")])?;
    assert_eq!(transcript.next_queue().await?, ["typed by hand"]);
    transcript.write(&[operation("dequeue")])?;
    assert_eq!(transcript.next_queue().await?.len(), 0);
    Ok(())
}

#[tokio::test]
async fn remove_takes_the_matching_prompt_wherever_it_is() -> Result<()> {
    let mut transcript = Transcript::start(&[enqueue("a"), enqueue("b"), enqueue("c")])?;
    assert_eq!(transcript.next_queue().await?, ["a", "b", "c"]);
    transcript.write(&[remove("b")])?;
    assert_eq!(transcript.next_queue().await?, ["a", "c"]);
    Ok(())
}

#[tokio::test]
async fn remove_of_a_prompt_that_is_not_queued_changes_nothing() -> Result<()> {
    let mut transcript = Transcript::start(&[enqueue("a")])?;
    assert_eq!(transcript.next_queue().await?, ["a"]);
    transcript.write(&[remove("zzz"), enqueue("b")])?;
    assert_eq!(transcript.next_queue().await?, ["a", "b"]);
    Ok(())
}

#[tokio::test]
async fn pop_all_empties_the_queue() -> Result<()> {
    let mut transcript = Transcript::start(&[enqueue("a"), enqueue("b")])?;
    assert_eq!(transcript.next_queue().await?, ["a", "b"]);
    transcript.write(&[operation("popAll")])?;
    assert_eq!(transcript.next_queue().await?.len(), 0);
    Ok(())
}

#[tokio::test]
async fn a_new_process_starts_with_an_empty_queue() -> Result<()> {
    for name in ["SessionStart:startup", "SessionStart:resume"] {
        let mut transcript = Transcript::start(&[enqueue("left over")])?;
        assert_eq!(transcript.next_queue().await?, ["left over"]);
        transcript.write(&[hook(name)])?;
        assert!(transcript.next_queue().await?.is_empty(), "{name}");
    }
    Ok(())
}

#[tokio::test]
async fn a_compaction_does_not_empty_the_queue() -> Result<()> {
    let mut transcript = Transcript::start(&[enqueue("a")])?;
    assert_eq!(transcript.next_queue().await?, ["a"]);
    transcript.write(&[hook("SessionStart:compact"), enqueue("b")])?;
    assert_eq!(transcript.next_queue().await?, ["a", "b"]);
    Ok(())
}

#[tokio::test]
async fn hidden_blocks_never_show_as_queued_prompts() -> Result<()> {
    let reminder = "<system-reminder>\nnot for the phone\n</system-reminder>";
    let mut transcript = Transcript::start(&[
        enqueue(reminder),
        enqueue(&task_notice()),
        enqueue("visible"),
    ])?;
    assert_eq!(transcript.next_queue().await?, ["visible"]);
    Ok(())
}
