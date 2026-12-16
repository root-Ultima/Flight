use crate::engine::web;
use scraper::{Html, Node, Selector};
use serde_json::{Value, json};
use std::{
    io::{Read, Write},
    process::{Command, Stdio},
    time::{Duration, Instant},
};
use url::Url;

#[derive(Default)]
pub struct Form {
    pub target: String,
    pub fields: Vec<(String, String)>,
}
impl Form {
    pub fn submit(&self) -> Option<String> {
        let mut u = web(&self.target)?;
        u.set_query(None);
        u.query_pairs_mut()
            .extend_pairs(self.fields.iter().map(|(k, v)| (k, v)));
        Some(u.into())
    }
}
pub fn forms(doc: &Html, base: &Url) -> Vec<Form> {
    let inputs = Selector::parse("input[name]").unwrap();
    doc.select(&Selector::parse("form").unwrap())
        .filter_map(|f| {
            if !f
                .attr("method")
                .unwrap_or("get")
                .eq_ignore_ascii_case("get")
            {
                return None;
            }
            let target = base.join(f.attr("action").unwrap_or("")).ok()?;
            if target.origin() != base.origin() || web(target.as_str()).is_none() {
                return None;
            }
            let mut fields = Vec::new();
            for el in f.select(&inputs) {
                if el.attr("disabled").is_some() {
                    continue;
                }
                match el
                    .attr("type")
                    .unwrap_or("text")
                    .to_ascii_lowercase()
                    .as_str()
                {
                    "text" | "search" | "email" | "number" | "url" | "hidden" => fields.push((
                        el.attr("name")?.into(),
                        el.attr("value").unwrap_or("").into(),
                    )),
                    "submit" | "button" => continue,
                    _ => return None,
                }
                if fields.len() > 24 {
                    return None;
                }
            }
            if fields.is_empty() {
                return None;
            }
            Some(Form {
                target: target.into(),
                fields,
            })
        })
        .take(8)
        .collect()
}

fn invoke(input: Vec<u8>) -> Option<Value> {
    if input.len() > 256 * 1024 {
        return None;
    }
    let dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    let file = format!("flight-script{}", std::env::consts::EXE_SUFFIX);
    let worker = dir.join(&file);
    let mut cmd = Command::new(worker);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let mut child = cmd
        .env_clear()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut stdin = child.stdin.take()?;
    let mut stdout = child.stdout.take()?;
    let writer = std::thread::spawn(move || stdin.write_all(&input));
    let reader = std::thread::spawn(move || {
        let mut out = Vec::new();
        stdout
            .by_ref()
            .take(256 * 1024)
            .read_to_end(&mut out)
            .ok()?;
        Some(out)
    });
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if start.elapsed() < Duration::from_millis(750) => {
                std::thread::sleep(Duration::from_millis(5))
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
    writer.join().ok()?.ok()?;
    serde_json::from_slice(&reader.join().ok()??).ok()
}
pub fn scripts(doc: &mut Html, base: &Url) -> Option<String> {
    if !matches!(base.host_str(), Some("127.0.0.1" | "[::1]"))
        || !std::env::args().any(|a| a == "--local-scripts")
    {
        return None;
    }
    apply(doc, invoke)
}
fn apply(doc: &mut Html, run: impl FnOnce(Vec<u8>) -> Option<Value>) -> Option<String> {
    let scripts = doc
        .select(&Selector::parse("script:not([src])").ok()?)
        .filter(|e| {
            matches!(
                e.attr("type"),
                None | Some("text/javascript" | "application/javascript")
            )
        })
        .take(24)
        .map(|s| s.text().collect::<String>())
        .collect::<Vec<_>>();
    if scripts.is_empty() {
        return None;
    }
    let mut items = serde_json::Map::new();
    let mut targets = vec![];
    for el in doc.select(&Selector::parse("body [id]").ok()?).take(256) {
        if el.children().count() != 1 {
            continue;
        }
        let child = el.first_child()?;
        if let Node::Text(text) = child.value() {
            let id = el.attr("id")?.to_owned();
            items.insert(id.clone(), json!(text.to_string()));
            targets.push((id, child.id()));
        }
    }
    let title = doc
        .select(&Selector::parse("title").ok()?)
        .next()
        .map(|t| t.text().collect::<String>())
        .unwrap_or_default();
    let res =
        run(serde_json::to_vec(&json!({"scripts":scripts,"items":items,"title":title})).ok()?)?;
    for (name, id) in targets {
        if let Some(s) = res["result"]["items"][&name]["textContent"].as_str()
            && let Node::Text(t) = doc.tree.get_mut(id)?.value()
        {
            t.text = s.into()
        }
    }
    Some(res["result"]["title"].as_str()?.into())
}
#[test]
fn browser_forms() {
    let d = Html::parse_document(
        "<form action='/find'><input name=q value='a &amp; b'></form><form method=post><input name=x></form><form action='https://other.test/'><input name=k></form>",
    );
    let f = forms(&d, &web("https://example.com/").unwrap());
    assert_eq!(f.len(), 1);
    assert_eq!(f[0].submit().unwrap(), "https://example.com/find?q=a+%26+b");
}
#[test]
fn escaped_dom_update() {
    let mut doc = Html::parse_document("<body><div id=a>old</div><script>1</script>");
    apply(&mut doc, |_| {
        Some(json!({"result":{"items":{"a":{"textContent":"<b>test</b>"}},"title":"new"}}))
    });
    assert!(doc.html().contains("&lt;b&gt;test&lt;/b&gt;"))
}
#[test]
#[ignore = "requires adjacent compiled script worker"]
fn real_script() {
    let mut doc = Html::parse_document(
        "<div id=a>old</div><script>document.getElementById('a').textContent=String(40+2)</script>",
    );
    apply(&mut doc, invoke).expect("worker failed");
    assert!(doc.html().contains(">42</div>"))
}
