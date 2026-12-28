use std::fmt::Write as _;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use agent_remote::config::{Config, PublicOrigin};
use agent_remote::http::{App, router};
use anyhow::{Context, Result};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{TcpListener, TcpStream};

const PUBLIC: &str = "https://box.tail1234.ts.net";
const PUBLIC_HOST: &str = "box.tail1234.ts.net";
const PAIR_BODY: &str = r#"{"code":"not-a-real-code","name":"phone"}"#;
const REFUSED: u16 = 403;
const PAST_THE_GUARD: u16 = 401;

static COUNTER: AtomicU32 = AtomicU32::new(0);

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        Self(std::env::temp_dir().join(format!("agent-remote-guard-{}-{id}", std::process::id())))
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct Server {
    addr: SocketAddr,
    app: Arc<App>,
    _home: Scratch,
}

struct Reply {
    status: u16,
    head: String,
    body: String,
}

async fn start(public: Option<&str>) -> Result<Server> {
    let home = Scratch::new();
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let addr = listener.local_addr()?;
    let config = Config {
        home: home.path().to_owned(),
        address: addr,
        public: public.map(PublicOrigin::parse).transpose()?,
        machine: "test".to_owned(),
        profiles: Vec::new(),
        transcribe: None,
    };
    let app = Arc::new(App::new(config)?);
    let routes = router(Arc::clone(&app));
    tokio::spawn(async move {
        let _ = axum::serve(listener, routes).await;
    });
    Ok(Server {
        addr,
        app,
        _home: home,
    })
}

async fn exchange(addr: SocketAddr, request: String) -> Result<Reply> {
    let mut stream = TcpStream::connect(addr).await?;
    stream.write_all(request.as_bytes()).await?;
    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).await?;
    let text = String::from_utf8_lossy(&raw).into_owned();
    let (head, body) = text
        .split_once("\r\n\r\n")
        .context("the reply has no header end")?;
    let status = head
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .and_then(|code| code.parse().ok())
        .context("the reply has no status")?;
    Ok(Reply {
        status,
        head: head.to_ascii_lowercase(),
        body: body.to_owned(),
    })
}

async fn send(
    addr: SocketAddr,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: &str,
) -> Result<Reply> {
    let mut request = format!("{method} {path} HTTP/1.1\r\nConnection: close\r\n");
    for (name, value) in headers {
        write!(request, "{name}: {value}\r\n")?;
    }
    if !body.is_empty() {
        write!(
            request,
            "Content-Type: application/json\r\nContent-Length: {}\r\n",
            body.len()
        )?;
    }
    request.push_str("\r\n");
    request.push_str(body);
    tokio::time::timeout(Duration::from_secs(10), exchange(addr, request))
        .await
        .context("the daemon did not answer in 10 seconds")?
}

async fn get(server: &Server, path: &str, headers: &[(&str, &str)]) -> Result<Reply> {
    send(server.addr, "GET", path, headers, "").await
}

async fn post_pair(server: &Server, headers: &[(&str, &str)]) -> Result<Reply> {
    send(server.addr, "POST", "/api/pair", headers, PAIR_BODY).await
}

fn paired_token(server: &Server) -> Result<String> {
    let code = server.app.auth.new_pairing_code()?;
    server
        .app
        .auth
        .pair(&code, "phone")?
        .context("the code was not accepted")
}

#[tokio::test]
async fn the_daemons_own_address_is_served() -> Result<()> {
    let server = start(None).await?;
    let host = server.addr.to_string();
    let reply = get(&server, "/", &[("Host", &host)]).await?;
    assert_eq!(reply.status, 200);
    Ok(())
}

#[tokio::test]
async fn another_host_is_refused() -> Result<()> {
    let server = start(None).await?;
    let suffixed = format!("{}.evil.example", server.addr);
    let prefixed = format!("evil.example.{}", server.addr);
    let other_port = format!("127.0.0.1:{}", server.addr.port().wrapping_add(1));
    for host in [
        "evil.example",
        "localhost",
        suffixed.as_str(),
        prefixed.as_str(),
        other_port.as_str(),
        PUBLIC_HOST,
    ] {
        let reply = get(&server, "/", &[("Host", host)]).await?;
        assert_eq!(reply.status, REFUSED, "Host {host} was not refused");
    }
    Ok(())
}

#[tokio::test]
async fn a_refused_request_never_reaches_the_routes() -> Result<()> {
    let server = start(None).await?;
    let token = paired_token(&server)?;
    let bearer = format!("Bearer {token}");
    let reply = get(
        &server,
        "/api/devices",
        &[("Host", "evil.example"), ("Authorization", &bearer)],
    )
    .await?;
    assert_eq!(reply.status, REFUSED);
    assert!(!reply.body.contains("phone"));
    Ok(())
}

#[tokio::test]
async fn a_write_without_origin_or_with_the_own_origin_passes() -> Result<()> {
    let server = start(None).await?;
    let host = server.addr.to_string();
    let own = format!("http://{host}");
    let without = post_pair(&server, &[("Host", &host)]).await?;
    assert_eq!(without.status, PAST_THE_GUARD);
    let with = post_pair(&server, &[("Host", &host), ("Origin", &own)]).await?;
    assert_eq!(with.status, PAST_THE_GUARD);
    Ok(())
}

#[tokio::test]
async fn a_write_from_another_origin_is_refused() -> Result<()> {
    let server = start(None).await?;
    let host = server.addr.to_string();
    let other_port = format!("http://127.0.0.1:{}", server.addr.port().wrapping_add(1));
    let secure = format!("https://{host}");
    let suffixed = format!("http://{host}.evil.example");
    let slashed = format!("http://{host}/");
    for origin in [
        "http://evil.example",
        "null",
        "",
        other_port.as_str(),
        secure.as_str(),
        suffixed.as_str(),
        slashed.as_str(),
        PUBLIC,
    ] {
        let reply = post_pair(&server, &[("Host", &host), ("Origin", origin)]).await?;
        assert_eq!(reply.status, REFUSED, "Origin {origin:?} was not refused");
    }
    Ok(())
}

#[tokio::test]
async fn behind_the_proxy_the_public_host_and_origin_are_accepted() -> Result<()> {
    let server = start(Some(PUBLIC)).await?;
    let own = server.addr.to_string();
    let plain = format!("http://{own}");
    let page = get(&server, "/", &[("Host", PUBLIC_HOST)]).await?;
    assert_eq!(page.status, 200);
    let public = post_pair(&server, &[("Host", PUBLIC_HOST), ("Origin", PUBLIC)]).await?;
    assert_eq!(public.status, PAST_THE_GUARD);
    let local = post_pair(&server, &[("Host", &own), ("Origin", &plain)]).await?;
    assert_eq!(local.status, PAST_THE_GUARD);
    Ok(())
}

#[tokio::test]
async fn behind_the_proxy_other_names_and_schemes_stay_refused() -> Result<()> {
    let server = start(Some(PUBLIC)).await?;
    let get_host = get(&server, "/", &[("Host", "other.tail1234.ts.net")]).await?;
    assert_eq!(get_host.status, REFUSED);
    for origin in [
        "https://other.tail1234.ts.net",
        "http://box.tail1234.ts.net",
        "https://box.tail1234.ts.net:8443",
        "https://box.tail1234.ts.net.evil.example",
    ] {
        let reply = post_pair(&server, &[("Host", PUBLIC_HOST), ("Origin", origin)]).await?;
        assert_eq!(reply.status, REFUSED, "Origin {origin} was not refused");
    }
    Ok(())
}

#[tokio::test]
async fn without_a_public_origin_the_public_name_is_refused() -> Result<()> {
    let server = start(None).await?;
    let own = server.addr.to_string();
    let host = get(&server, "/", &[("Host", PUBLIC_HOST)]).await?;
    assert_eq!(host.status, REFUSED);
    let origin = post_pair(&server, &[("Host", &own), ("Origin", PUBLIC)]).await?;
    assert_eq!(origin.status, REFUSED);
    Ok(())
}

#[tokio::test]
async fn pages_carry_the_security_headers() -> Result<()> {
    let server = start(None).await?;
    let host = server.addr.to_string();
    let reply = get(&server, "/", &[("Host", &host)]).await?;
    assert!(reply.head.contains("content-security-policy:"));
    assert!(reply.head.contains("script-src 'self'"));
    assert!(reply.head.contains("frame-ancestors 'none'"));
    assert!(reply.head.contains("cache-control: no-store"));
    assert!(reply.head.contains("referrer-policy: no-referrer"));
    Ok(())
}

#[tokio::test]
async fn private_routes_need_the_bearer_token_and_nothing_else() -> Result<()> {
    let server = start(None).await?;
    let host = server.addr.to_string();
    let token = paired_token(&server)?;
    let bearer = format!("Bearer {token}");
    let cookie = format!("rc_device={token}");
    let basic = format!("Basic {token}");
    let wrong = format!("Bearer {token}x");

    let none = get(&server, "/api/devices", &[("Host", &host)]).await?;
    assert_eq!(none.status, 401);
    for (name, value) in [
        ("Cookie", cookie.as_str()),
        ("Authorization", basic.as_str()),
        ("Authorization", wrong.as_str()),
        ("Authorization", "Bearer "),
    ] {
        let reply = get(&server, "/api/devices", &[("Host", &host), (name, value)]).await?;
        assert_eq!(reply.status, 401, "{name}: {value} was accepted");
    }
    let accepted = get(
        &server,
        "/api/devices",
        &[("Host", &host), ("Authorization", &bearer)],
    )
    .await?;
    assert_eq!(accepted.status, 200);
    assert!(accepted.body.contains("phone"));
    Ok(())
}

#[tokio::test]
async fn a_revoked_token_stops_working_at_once() -> Result<()> {
    let server = start(None).await?;
    let host = server.addr.to_string();
    let token = paired_token(&server)?;
    let bearer = format!("Bearer {token}");
    let id = server
        .app
        .auth
        .device_for(&token)
        .context("the device is not paired")?
        .id;
    assert!(server.app.auth.revoke(&id)?);
    let reply = get(
        &server,
        "/api/devices",
        &[("Host", &host), ("Authorization", &bearer)],
    )
    .await?;
    assert_eq!(reply.status, 401);
    Ok(())
}

#[tokio::test]
async fn pairing_over_http_works_once() -> Result<()> {
    let server = start(None).await?;
    let host = server.addr.to_string();
    let code = server.app.auth.new_pairing_code()?;
    let body = format!(r#"{{"code":"{code}","name":"phone"}}"#);
    let headers = [("Host", host.as_str())];
    let first = send(server.addr, "POST", "/api/pair", &headers, &body).await?;
    assert_eq!(first.status, 200);
    assert!(first.body.contains("\"token\""));
    let second = send(server.addr, "POST", "/api/pair", &headers, &body).await?;
    assert_eq!(second.status, 401);
    assert!(!second.body.contains("\"token\""));
    Ok(())
}
