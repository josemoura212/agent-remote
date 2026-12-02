use std::io::Write as _;
use std::sync::Arc;

use agent_remote::config::Config;
use agent_remote::http::App;
use agent_remote::{admin, config, http, launcher, push, server, setup, tmux};
use anyhow::{Context, Result, bail};
use tokio::net::TcpListener;

const HELP: &str = "agent-remote             start the daemon (RC_HOST required)
agent-remote init [name] open here a tmux session visible in the app (i)
agent-remote pair        create a pairing link (p)
agent-remote devices     list paired devices (d)
agent-remote revoke <id> revoke a device (r)
agent-remote notify <message>  send a push notification to your devices (n)
agent-remote setup       check what is missing, offer to install it, then start (--check only reports)
agent-remote help        show this help
";

async fn daemon() -> Result<()> {
    let config = Config::from_env()?;
    // Bind the port before the socket: a second instance fails without stealing the first one's socket.
    let listener = TcpListener::bind(config.address)
        .await
        .with_context(|| format!("could not bind {}", config.address))?;
    let socket = admin::bind(&config::admin_socket()?)?;
    launcher::sweep();
    tracing::info!(address = %config.address, "agent-remote is up");
    let behind_proxy = config.public.is_some();
    let app = Arc::new(App::new(config)?);
    tokio::spawn(admin::listen(Arc::clone(&app), socket));
    tokio::spawn(http::sample_usage(Arc::clone(&app)));
    if app.push.is_available() {
        tokio::spawn(push::watch(Arc::clone(&app)));
    }
    tokio::select! {
        () = server::serve(listener, http::router(app), behind_proxy) => {}
        result = tokio::signal::ctrl_c() => result?,
    }
    Ok(())
}

fn admin_command(command: &str) -> Result<()> {
    admin::call(&config::admin_socket()?, command)
}

fn main() -> Result<()> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let mut words = arguments.iter().map(String::as_str);
    match words.next() {
        None => {
            tracing_subscriber::fmt().with_target(false).init();
            tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()?
                .block_on(daemon())
        }
        Some("init" | "i") => tmux::attach(words.next()),
        Some("pair" | "p") => admin_command("pair"),
        Some("devices" | "d") => admin_command("devices"),
        Some("revoke" | "r") => {
            let id = words.next().context("usage: agent-remote revoke <id>")?;
            admin_command(&format!("revoke {id}"))
        }
        Some("notify" | "n") => {
            let text = words.collect::<Vec<_>>().join(" ");
            if text.trim().is_empty() {
                bail!("usage: agent-remote notify <message>");
            }
            admin_command(&admin::notify_command(&text)?)
        }
        Some("setup") => setup::run(&words.collect::<Vec<_>>()),
        Some("help" | "-h" | "--help") => Ok(std::io::stdout().write_all(HELP.as_bytes())?),
        Some(other) => bail!("Unknown command: {other}. See agent-remote help"),
    }
}
