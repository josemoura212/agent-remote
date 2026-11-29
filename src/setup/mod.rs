mod checks;
mod probe;
mod service;

use std::io::{BufRead as _, IsTerminal as _, Write as _};

use anyhow::{Context, Result, bail};

use crate::config;
use probe::{Host, Step};
use service::Launch;

const USAGE: &str = "usage: agent-remote setup [--check]";

#[derive(Debug)]
pub(crate) struct Problem {
    what: String,
    why: String,
    steps: Vec<Step>,
}

#[derive(Debug)]
pub(crate) enum Checked {
    Ready(String),
    Missing(Problem),
}

#[derive(Debug)]
pub(crate) struct Ui {
    interactive: bool,
}

pub(crate) fn say(text: &str) -> Result<()> {
    writeln!(std::io::stdout(), "{text}")?;
    Ok(())
}

impl Ui {
    // The default answer is no: only an explicit "y" or "yes" runs anything.
    pub(crate) fn confirm(&self, question: &str) -> Result<bool> {
        if !self.interactive {
            return Ok(false);
        }
        write!(std::io::stdout(), "{question} [y/N] ")?;
        std::io::stdout().flush()?;
        let mut answer = String::new();
        std::io::stdin().lock().read_line(&mut answer)?;
        Ok(matches!(answer.trim().to_lowercase().as_str(), "y" | "yes"))
    }

    fn settle(&self, label: &str, check: &dyn Fn() -> Checked) -> Result<bool> {
        let problem = match check() {
            Checked::Ready(detail) => {
                say(&format!("[ok]      {label}: {detail}"))?;
                return Ok(true);
            }
            Checked::Missing(problem) => problem,
        };
        say(&format!("[missing] {}", problem.what))?;
        for line in problem.why.lines() {
            say(&format!("          {line}"))?;
        }
        if problem.steps.is_empty() {
            say("          I cannot fix this one for you: do it by hand, then run setup again.")?;
            return Ok(false);
        }
        say("          Exact command(s):")?;
        for step in &problem.steps {
            say(&format!("            {}", step.shown()))?;
        }
        if !self.interactive {
            return Ok(false);
        }
        if problem.steps.iter().any(|step| !step.is_runnable()) {
            say("          sudo is not installed: run it as root yourself, then run setup again.")?;
            return Ok(false);
        }
        if !self.confirm("          Run it now?")? {
            return Ok(false);
        }
        for step in &problem.steps {
            if !step.run()? {
                say(&format!("          That command failed: {}", step.shown()))?;
                return Ok(false);
            }
        }
        match check() {
            Checked::Ready(detail) => {
                say(&format!("[ok]      {label}: {detail}"))?;
                Ok(true)
            }
            Checked::Missing(still) => {
                say(&format!("[missing] Still not ready: {}", still.what))?;
                Ok(false)
            }
        }
    }
}

fn explicit_port() -> Option<u16> {
    std::env::var("RC_PORT")
        .ok()
        .and_then(|text| text.parse().ok())
}

pub fn run(arguments: &[&str]) -> Result<()> {
    let is_check_only = match arguments {
        [] => false,
        ["--check"] => true,
        _ => bail!("{USAGE}"),
    };
    if std::env::consts::OS != "linux" {
        bail!("AgentRemote runs on Linux only for now");
    }
    let host = Host::detect(config::home_dir()?);
    let interactive =
        !is_check_only && std::io::stdin().is_terminal() && std::io::stdout().is_terminal();
    let ui = Ui { interactive };
    say("AgentRemote setup")?;
    if !interactive {
        say("No interactive terminal (or --check): nothing will be changed or run.")?;
    }
    let mut problems = 0_usize;
    let mut tally = |ready: bool| problems = problems.saturating_add(usize::from(!ready));

    tally(ui.settle("tmux", &|| checks::tmux(&host))?);
    let has_tailscale = ui.settle("Tailscale", &|| checks::tailscale_installed(&host))?;
    tally(has_tailscale);
    let is_connected = has_tailscale
        && ui.settle("Tailscale connection", &|| {
            checks::tailscale_connected(&host)
        })?;
    if has_tailscale {
        tally(is_connected);
    }
    tally(ui.settle("runtime directory", &checks::runtime_dir)?);
    let has_claude = ui.settle("Claude Code", &|| checks::claude_installed(&host))?;
    tally(has_claude);
    if has_claude {
        tally(ui.settle("Claude Code login", &|| checks::claude_signed_in(&host))?);
    }
    let ip = if is_connected {
        checks::tailscale_ip()
    } else {
        None
    };
    if let Some(ip) = ip {
        tally(ui.settle("port", &|| checks::port_free(ip))?);
    }

    if problems > 0 {
        say("")?;
        say(&format!(
            "{problems} item(s) need attention. Fix them and run `agent-remote setup` again."
        ))?;
        bail!("setup is incomplete");
    }
    let Some(ip) = ip else {
        bail!("setup could not find this computer's Tailscale address");
    };
    say("")?;
    say("Everything is ready.")?;
    let launch = Launch {
        exe: std::env::current_exe().context("could not find this program's own path")?,
        ip,
        port: explicit_port(),
        https: None,
    };
    if !ui.interactive {
        say(&format!("Start the daemon with: RC_HOST={ip} agent-remote"))?;
        say("Then run `agent-remote pair` for the pairing link.")?;
        return Ok(());
    }
    service::finish(&ui, &host, &launch)
}
