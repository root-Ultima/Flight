use scraper::{Html, Node, Selector};
use std::time::Duration;
use ureq::ResponseExt;
use url::Url;
pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
#[derive(Default)]
pub struct Page {
    pub title: String,
    pub html: String,
    pub rows: Vec<(String, Option<String>, bool)>,
}

pub fn web(s: &str) -> Option<Url> {
    Url::parse(s).ok().filter(|u| {
        matches!(u.scheme(), "http" | "https")
            && u.has_host()
            && u.username().is_empty()
            && u.password().is_none()
    })
}
pub fn address(s: &str) -> Option<String> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    if s.contains("://") {
        return web(s).map(Into::into);
    }
    if !s.contains(char::is_whitespace)
        && (s.contains('.') || s.starts_with("localhost") || s.starts_with('['))
    {
        let scheme = if s.starts_with("localhost") || s.starts_with("127.") {
            "http"
        } else {
            "https"
        };
        return web(&format!("{scheme}://{s}")).map(Into::into);
    }
    if s.starts_with("javascript:") || s.starts_with("data:") {
        return None;
    }
    let mut u = Url::parse("https://www.google.com/search").unwrap();
    u.query_pairs_mut().append_pair("q", s);
    Some(u.into())
}
fn parse(base: &Url, html: &str) -> Page {
    let doc = Html::parse_document(html);
    let first = |s| doc.select(&Selector::parse(s).unwrap()).next();
    let mut p = Page {
        title: first("title")
            .map(|t| t.text().collect::<String>())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| base.host_str().unwrap_or_default().into()),
        rows: vec![],
        html: html.into(),
    };
    let base = first("base[href]")
        .and_then(|e| base.join(e.attr("href")?).ok())
        .unwrap_or_else(|| base.clone());
    let mut last = None;
    for n in doc.root_element().descendants() {
        let Node::Text(t) = n.value() else { continue };
        let text = t.split_whitespace().collect::<Vec<_>>().join(" ");
        if text.is_empty() {
            continue;
        }
        let mut link = None;
        let mut heading = false;
        let mut block = None;
        let mut skip = false;
        for a in n.ancestors() {
            if let Node::Element(e) = a.value() {
                if e.attr("hidden").is_some()
                    || matches!(e.name(), "head" | "script" | "style" | "template" | "svg")
                {
                    skip = true;
                    break;
                }
                if matches!(e.name(), "h1" | "h2" | "h3") {
                    heading = true
                }
                if matches!(
                    e.name(),
                    "p" | "div" | "li" | "h1" | "h2" | "h3" | "section" | "td" | "pre"
                ) {
                    block.get_or_insert(a.id());
                }
                if e.name() == "a" {
                    link = e
                        .attr("href")
                        .and_then(|h| base.join(h).ok())
                        .and_then(|u| web(u.as_str()))
                        .map(String::from)
                }
            }
        }
        if skip {
            continue;
        }
        if last == block
            && let Some(row) = p.rows.last_mut()
            && row.1 == link
            && row.2 == heading
            && row.0.len() < 1200
        {
            row.0.push(' ');
            row.0.push_str(&text);
        } else {
            p.rows.push((text, link, heading));
        }
        last = block;
        if p.rows.len() >= 3000 {
            break;
        }
    }
    p
}

pub fn fetch(s: &str) -> Result<(String, Page)> {
    let mut r = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(20)))
        .build()
        .new_agent()
        .get(s)
        .call()?;
    let base = web(&r.get_uri().to_string()).ok_or("Unsupported destination")?;
    let mime = r.body().mime_type().unwrap_or("text/html");
    if mime.starts_with("image/") {
        let src = base.as_str().replace('&', "&amp;").replace('"', "&quot;");
        let html = format!(
            r#"<!doctype html><body style="margin:0;background:#16181e;display:grid;place-items:center;min-height:100vh"><img style="max-width:100%;height:auto" src="{src}">"#
        );
        return Ok((base.to_string(), parse(&base, &html)));
    }
    let plain = mime == "text/plain";
    if !matches!(mime, "text/html" | "text/plain" | "application/xhtml+xml") {
        return Err(format!("Unsupported content type {mime}").into());
    }
    let html = r
        .body_mut()
        .with_config()
        .limit(4_000_000)
        .read_to_string()?;
    let html = if plain {
        format!(
            "<pre style='white-space:pre-wrap'>{}</pre>",
            html.replace('&', "&amp;").replace('<', "&lt;")
        )
    } else {
        html
    };
    let page = parse(&base, &html);
    Ok((base.into(), page))
}
pub fn ask(model: &str, prompt: &str) -> Result<String> {
    let body = serde_json::json!({"model":model,"prompt":prompt,"stream":false});
    let mut r = ureq::Agent::config_builder()
        .proxy(None)
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(120)))
        .build()
        .new_agent()
        .post("http://127.0.0.1:11434/api/generate")
        .header("Content-Type", "application/json")
        .send(body.to_string())?;
    let v: serde_json::Value =
        serde_json::from_str(&r.body_mut().with_config().limit(1000000).read_to_string()?)?;
    Ok(v["response"].as_str().ok_or("No model response")?.into())
}
#[test]
fn links() {
    let p = parse(
        &web("https://example.org/a").unwrap(),
        "<title>Hello</title><script>bad</script><h1>Hi</h1><a href='/b'>B</a><a href='javascript:bad'>C</a>",
    );
    assert_eq!(p.title, "Hello");
    assert_eq!(p.rows.len(), 3);
    assert_eq!(p.rows[1].1.as_deref(), Some("https://example.org/b"));
    assert!(p.rows[2].1.is_none());
}
#[test]
fn urls() {
    assert_eq!(
        address("a & b").unwrap(),
        "https://www.google.com/search?q=a+%26+b"
    );
    assert!(address("file:///secret").is_none());
    assert!(address("https://u:p@test.org").is_none());
    assert_eq!(address("localhost:8080").unwrap(), "http://localhost:8080/");
}
#[test]
fn local_page() {
    use std::io::{Read, Write};
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/", l.local_addr().unwrap());
    let server = std::thread::spawn(move || {
        let (mut s, _) = l.accept().unwrap();
        let mut buf = [0; 4096];
        s.read(&mut buf).unwrap();
        s.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nConnection: close\r\n\r\n<title>Local test</title><h1>Flight</h1><a href='/next'>Next</a>").unwrap();
    });
    let (_, p) = fetch(&url).unwrap();
    assert_eq!(p.title, "Local test");
    assert_eq!(p.rows[1].1, Some(format!("{url}next")));
    server.join().unwrap();
}
#[test]
fn compatibility_baseline() {
    let p = parse(
        &web("http://localhost/").unwrap(),
        include_str!("../tests/compat.html"),
    );
    assert!(
        p.rows
            .iter()
            .any(|row| row.0.starts_with("JavaScript did not run"))
    );
    assert!(!p.rows.iter().any(|row| row.0.contains("gl.clearColor")));
}
