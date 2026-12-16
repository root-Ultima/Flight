//! Render public search metadata without executing the page's scripts.
use scraper::{Html, Selector};
use serde_json::Value;
use url::Url;

fn cards(v: &Value, out: &mut Vec<(String, String)>) {
    if out.len() >= 24 {
        return;
    }
    match v {
        Value::Array(a) => {
            for item in a {
                cards(item, out)
            }
        }
        Value::Object(obj) => {
            if let Some(video) = obj.get("videoRenderer") {
                if let (Some(id), Some(title)) = (
                    video["videoId"].as_str(),
                    video["title"]["runs"][0]["text"].as_str(),
                ) && id.len() == 11
                    && id
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
                {
                    out.push((id.into(), title.chars().take(200).collect()))
                }
            } else {
                for child in obj.values() {
                    cards(child, out)
                }
            }
        }
        _ => {}
    }
}
fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
pub fn preview(base: &Url, doc: &Html) -> Option<String> {
    if !matches!(
        base.host_str(),
        Some("www.youtube.com" | "youtube.com" | "m.youtube.com")
    ) || !matches!(base.path(), "/" | "/watch" | "/results")
    {
        return None;
    }
    let mut items = vec![];
    for e in doc.select(&Selector::parse("script").ok()?) {
        for t in e.text() {
            if let Some((_, tail)) = t.split_once("var ytInitialData = ")
                && let Some(Ok(data)) = serde_json::Deserializer::from_str(tail)
                    .into_iter::<Value>()
                    .next()
            {
                cards(&data, &mut items);
                break;
            }
        }
        if !items.is_empty() {
            break;
        }
    }
    let title = doc
        .select(&Selector::parse("title").ok()?)
        .next()
        .map(|n| n.text().collect::<String>())
        .unwrap_or_default();
    let title = escape(&title);
    let mut html = format!(
        r#"<!doctype html><title>{title}</title><style>body{{background:#16181e;color:#eee;font:17px sans-serif;margin:40px}}a{{color:#abcaff}}p{{margin-bottom:24px}}img{{width:240px;height:135px}}</style><h1>{title}</h1><p>Flight text preview · Playback unavailable</p><p>Open Page forms above to search YouTube. Results are limited to public page metadata.</p><form style="display:none" action="/results"><input type="search" name="search_query"></form>"#
    );
    if items.is_empty() {
        html.push_str("<p>No public video list was found on this page.</p>")
    }
    for (id, name) in items {
        html.push_str(&format!(r#"<p><a href="/watch?v={id}"><img src="https://i.ytimg.com/vi/{id}/mqdefault.jpg"><br>{}</a></p>"#,escape(&name)))
    }
    Some(html)
}
#[test]
fn public_metadata() {
    let doc = Html::parse_document(
        r#"<title>YouTube</title><script>var ytInitialData = {"content":[{"videoRenderer":{"videoId":"abc12345678","title":{"runs":[{"text":"Hello <tag>"}]}}}]};</script>"#,
    );
    let html = preview(
        &Url::parse("https://www.youtube.com/results").unwrap(),
        &doc,
    )
    .unwrap();
    assert!(html.contains("Hello &lt;tag&gt;"));
    assert!(html.contains("/watch?v=abc12345678"));
    assert!(preview(&Url::parse("https://other.test/").unwrap(), &doc).is_none())
}
