use agent_remote::config::PublicOrigin;

#[test]
fn accepts_a_tailnet_name_and_lowercases_it() {
    let parsed = PublicOrigin::parse("https://Box.Tail1234.TS.net").unwrap();
    assert_eq!(parsed.origin, "https://box.tail1234.ts.net");
    assert_eq!(parsed.host, "box.tail1234.ts.net");
}

#[test]
fn keeps_a_non_default_port_in_both_origin_and_host() {
    let parsed = PublicOrigin::parse("https://box.tail1234.ts.net:8443").unwrap();
    assert_eq!(parsed.origin, "https://box.tail1234.ts.net:8443");
    assert_eq!(parsed.host, "box.tail1234.ts.net:8443");
}

#[test]
fn refuses_what_is_not_https() {
    for text in [
        "http://box.tail1234.ts.net",
        "box.tail1234.ts.net",
        "//box.tail1234.ts.net",
        "HTTPS://box.tail1234.ts.net",
        "",
        "https://",
    ] {
        assert!(PublicOrigin::parse(text).is_err(), "accepted {text:?}");
    }
}

#[test]
fn refuses_ports_the_browser_would_never_send() {
    for text in [
        "https://box.tail1234.ts.net:443",
        "https://box.tail1234.ts.net:0",
        "https://box.tail1234.ts.net:abc",
        "https://box.tail1234.ts.net:",
        "https://box.tail1234.ts.net:65536",
        "https://box.tail1234.ts.net:-1",
    ] {
        assert!(PublicOrigin::parse(text).is_err(), "accepted {text:?}");
    }
}

#[test]
fn refuses_anything_but_a_plain_host_name() {
    for text in [
        "https://localhost",
        "https://127.0.0.1",
        "https://100.64.0.7",
        "https://[::1]",
        "https://box.tail1234.ts.net/",
        "https://box.tail1234.ts.net/path",
        "https://box.tail1234.ts.net?x=1",
        "https://*.tail1234.ts.net",
        "https://box.tail1234.ts.net.",
        "https://.box.tail1234.ts.net",
        "https://box..ts.net",
        "https://-box.ts.net",
        "https://box-.ts.net",
        "https://user@box.tail1234.ts.net",
        "https://box.tail1234.ts.net@evil.example",
        "https://b ox.tail1234.ts.net",
        "https://bóx.tail1234.ts.net",
        "https://box_1.tail1234.ts.net",
    ] {
        assert!(PublicOrigin::parse(text).is_err(), "accepted {text:?}");
    }
}
