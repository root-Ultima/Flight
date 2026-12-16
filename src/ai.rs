use super::{Pending, task};
use crate::engine::{Page, Result, web};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use eframe::egui::*;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    io::{Read, Write},
    net::TcpListener,
    time::{Duration, Instant},
};

const PROVIDERS: [&str; 4] = ["Ollama", "OpenAI", "OpenRouter", "Chat Completions"];
#[derive(Clone)]
struct Settings {
    provider: usize,
    key: String,
    model: String,
    endpoint: String,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            provider: 0,
            key: String::new(),
            model: "llama3.2".into(),
            endpoint: "http://127.0.0.1:1234/v1/chat/completions".into(),
        }
    }
}
fn post(url: &str, key: &str, body: Value) -> Result<Value> {
    let target = web(url).ok_or("Invalid endpoint")?;
    if target.scheme() != "https"
        && !matches!(target.host_str(), Some("127.0.0.1" | "localhost" | "[::1]"))
    {
        return Err("Use HTTPS or a loopback server".into());
    }
    let mut req = ureq::Agent::config_builder()
        .proxy(None)
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(120)))
        .build()
        .new_agent()
        .post(target.as_str())
        .header("Content-Type", "application/json");
    if !key.is_empty() {
        req = req.header("Authorization", format!("Bearer {key}"))
    }
    let mut response = req.send(body.to_string()).map_err(|e| match e {
        ureq::Error::StatusCode(n) => format!("Provider returned HTTP {n}"),
        _ => "Could not connect to provider".into(),
    })?;
    if !response.status().is_success() {
        return Err("Provider redirected or rejected request".into());
    }
    Ok(serde_json::from_str(
        &response
            .body_mut()
            .with_config()
            .limit(1_000_000)
            .read_to_string()?,
    )?)
}
fn ask(s: Settings, draft: String) -> Result<String> {
    let model = s.model.trim();
    let (url, body) = match s.provider {
        0 => (
            "http://127.0.0.1:11434/api/generate",
            json!({"model":model,"prompt":draft,"stream":false}),
        ),
        1 => (
            "https://api.openai.com/v1/responses",
            json!({"model":model,"input":draft,"store":false}),
        ),
        _ => (
            if s.provider == 2 {
                "https://openrouter.ai/api/v1/chat/completions"
            } else {
                s.endpoint.as_str()
            },
            json!({"model":model,"messages":[{"role":"user","content":draft}]}),
        ),
    };
    extract(&post(url, &s.key, body)?)
}
fn extract(v: &Value) -> Result<String> {
    if let Some(s) = v["response"]
        .as_str()
        .or_else(|| v["choices"][0]["message"]["content"].as_str())
    {
        return Ok(s.into());
    }
    for item in v["output"].as_array().into_iter().flatten() {
        for part in item["content"].as_array().into_iter().flatten() {
            if part["type"] == "output_text"
                && let Some(text) = part["text"].as_str()
            {
                return Ok(text.into());
            }
        }
    }
    Err("No text returned".into())
}
fn sign_in(c: &Context) -> Result<Pending<String>> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    listener.set_nonblocking(true)?;
    let mut random = [0u8; 48];
    getrandom::fill(&mut random).map_err(|_| "Randomness unavailable")?;
    let verifier = URL_SAFE_NO_PAD.encode(&random[..32]);
    let nonce = URL_SAFE_NO_PAD.encode(&random[32..]);
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    let callback = format!("http://{}/{nonce}", listener.local_addr()?);
    let mut url = url::Url::parse("https://openrouter.ai/auth")?;
    url.query_pairs_mut()
        .append_pair("callback_url", &callback)
        .append_pair("code_challenge", &challenge)
        .append_pair("code_challenge_method", "S256");
    c.copy_text(url.to_string());
    Ok(Some(task(c, move || {
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(180) {
            let Ok((mut stream, _)) = listener.accept() else {
                std::thread::sleep(Duration::from_millis(150));
                continue;
            };
            stream.set_read_timeout(Some(Duration::from_secs(2)))?;
            let mut raw = [0; 8192];
            let Ok(n) = stream.read(&mut raw) else {
                continue;
            };
            let req = String::from_utf8_lossy(&raw[..n]);
            let Some(path) = req
                .strip_prefix("GET ")
                .and_then(|r| r.split_whitespace().next())
            else {
                continue;
            };
            if !path.starts_with(&format!("/{nonce}?")) {
                continue;
            }
            let u = url::Url::parse("http://localhost")?.join(path)?;
            let Some((_, code)) = u.query_pairs().find(|(k, _)| k == "code") else {
                continue;
            };
            let _=stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nCache-Control: no-store\r\nConnection: close\r\n\r\nReturn to Flight to check sign-in.");
            drop(stream);
            let v = post(
                "https://openrouter.ai/api/v1/auth/keys",
                "",
                json!({"code":code,"code_verifier":verifier,"code_challenge_method":"S256"}),
            )?;
            return Ok(v["key"].as_str().ok_or("Authorization failed")?.to_owned());
        }
        Err("Sign-in timed out".into())
    })))
}
#[derive(Default)]
pub struct Assistant {
    settings: Settings,
    draft: String,
    answer: String,
    pending: Pending<String>,
    auth: Pending<String>,
    step: bool,
    proposal: Option<String>,
}
impl Assistant {
    pub fn show(&mut self, c: &Context, page: &Page) -> Option<String> {
        let mut dest = None;
        SidePanel::right("assistant").default_width(350.).show(c,|u|{
 ScrollArea::vertical().show(u,|u|{
 u.heading("Flight AI");
 let prev=self.settings.provider;
 ComboBox::from_id_salt("provider").selected_text(PROVIDERS[prev]).show_ui(u,|u|{for (i,name) in PROVIDERS.iter().enumerate(){u.selectable_value(&mut self.settings.provider,i,*name);}});
 let id=self.settings.provider;
 if prev!=id{*self=Self::default();self.settings.provider=id;self.settings.model=["llama3.2","gpt-4.1-mini","openai/gpt-4.1-mini",""][id].into();}
 if id==3{u.label("Full Chat Completions URL");if u.text_edit_singleline(&mut self.settings.endpoint).changed(){self.settings.key.clear()}}
 if id!=0{u.label("Session API key");u.add(TextEdit::singleline(&mut self.settings.key).password(true));}
 if id==2&&self.auth.is_none()&&u.button("Copy OpenRouter sign-in URL").clicked(){
 match sign_in(c){Ok(p)=>{self.auth=p;self.answer="Open the copied link in a trusted browser within three minutes.".into()},Err(_)=>self.answer="Could not start sign-in.".into()}
 }
 if let Some(result)=self.auth.as_ref().and_then(|p|p.try_recv().ok()){self.auth=None; match result{Ok(key)=>{self.settings.key=key;self.answer="Connected.".into()},Err(e)=>self.answer=e}}
 u.label("Model");u.text_edit_singleline(&mut self.settings.model);
 u.small("Review text before sending. Cloud requests may cost money.");
 if u.button("Preview page text in draft").clicked(){
 self.draft=page.rows.iter().flat_map(|(text,_,_)|text.chars().chain(['\n'])).take(6000).collect()
 }
 u.add(TextEdit::multiline(&mut self.draft).desired_width(f32::INFINITY).desired_rows(7).hint_text("Ask a question"));
 u.checkbox(&mut self.step,"Suggest one URL for approval");
 let enabled=self.pending.is_none()&&!self.draft.trim().is_empty()&&!self.settings.model.trim().is_empty()&&(!matches!(id,1|2)||!self.settings.key.is_empty());
 if u.add_enabled(enabled,Button::new("Send draft")).clicked(){
 let mut p=self.draft.clone();let s=self.settings.clone();let step=self.step;
 if step{p.push_str("\nSuggest a single destination. Reply only with one absolute HTTPS URL.")}
 self.answer.clear();self.proposal=None;
 self.pending=Some(task(c,move||ask(s,p).map(|a|if step{format!("URL {a}")}else{format!("TEXT {a}")})));
 }
 if u.button("Clear session").clicked(){*self=Self::default()}
 if let Some(res)=self.pending.as_ref().and_then(|r|r.try_recv().ok()){
 self.pending=None;self.answer=match res{
 Ok(a)=>{if let Some(s)=a.strip_prefix("URL "){self.proposal=web(s.trim()).filter(|u|u.scheme()=="https"&&!s.trim().contains(char::is_whitespace)).map(Into::into);s.to_string()}else{a.trim_start_matches("TEXT ").to_string()}},Err(e)=>e};
 }
 if self.pending.is_some()||self.auth.is_some(){u.spinner();}
 u.label(&self.answer);
 if let Some(url)=&self.proposal{u.separator();u.label(url);if u.button("Approve and open URL").clicked(){dest=self.proposal.take()}}
 });
 });
        dest
    }
}
#[test]
fn responses() {
    assert_eq!(extract(&json!({"response":"local"})).unwrap(), "local");
    assert_eq!(
        extract(&json!({"choices":[{"message":{"content":"chat"}}]})).unwrap(),
        "chat"
    );
    assert_eq!(
        extract(&json!({"output":[{"content":[{"type":"output_text","text":"ok"}]}]})).unwrap(),
        "ok"
    );
    assert!(post("http://example.com/", "test", json!({})).is_err());
}
