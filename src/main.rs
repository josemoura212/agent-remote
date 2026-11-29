use std::io::Write as _;
use std::sync::Arc;

use agent_remote::config::Config;
use agent_remote::http::App;
use agent_remote::{admin, config, http, server, tmux};
use anyhow::{Context, Result, bail};
use tokio::net::TcpListener;

const HELP: &str = "agent-remote             sobe o daemon (RC_HOST obrigatório)
agent-remote init [nome] abre neste terminal uma sessão tmux visível no app (i)
agent-remote pair        gera um link de pareamento (p)
agent-remote devices     lista os aparelhos (d)
agent-remote revoke <id> revoga um aparelho (r)
agent-remote help        mostra esta ajuda
";

async fn daemon() -> Result<()> {
    let config = Config::from_env()?;
    // Bind the port before the socket: a second instance fails without stealing the first one's socket.
    let listener = TcpListener::bind(config.address)
        .await
        .with_context(|| format!("não consegui abrir {}", config.address))?;
    let socket = admin::bind(&config::admin_socket()?)?;
    tracing::info!(address = %config.address, "agent-remote no ar");
    let app = Arc::new(App::new(config)?);
    tokio::spawn(admin::listen(Arc::clone(&app), socket));
    tokio::spawn(http::sample_usage(Arc::clone(&app)));
    tokio::select! {
        () = server::serve(listener, http::router(app)) => {}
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
            let id = words.next().context("use: agent-remote revoke <id>")?;
            admin_command(&format!("revoke {id}"))
        }
        Some("help" | "-h" | "--help") => Ok(std::io::stdout().write_all(HELP.as_bytes())?),
        Some(other) => bail!("Comando desconhecido: {other}. Veja agent-remote help"),
    }
}
