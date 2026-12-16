use boa_engine::{Context, Source};
use serde_json::{Value, json};
use std::io::{self, Read};

fn run(packet: Value) -> Option<Value> {
    let mut ctx = Context::default();
    ctx.runtime_limits_mut().set_loop_iteration_limit(25_000);
    ctx.runtime_limits_mut().set_recursion_limit(128);
    let bootstrap = format!(
        r#"
 "use strict";
 const items=Object.create(null);
 for(const [id,text] of Object.entries({}))items[id]={{textContent:text}};
 const document={{
   title:{},
   getElementById:id=>items[id]??null,
   querySelector:s=>s.startsWith('#')?items[s.slice(1)]??null:null
 }};
 const window=globalThis;
 window.document=document;
 "#,
        packet["items"], packet["title"]
    );
    ctx.eval(Source::from_bytes(&bootstrap)).ok()?;
    let mut count = 0;
    for s in packet["scripts"].as_array()?.iter().take(24) {
        if ctx.eval(Source::from_bytes(s.as_str()?)).is_ok() {
            count += 1;
        }
    }
    let out = ctx
        .eval(Source::from_bytes(
            "JSON.stringify({title:document.title,items})",
        ))
        .ok()?
        .as_string()?
        .to_std_string_escaped();
    if out.len() > 128 * 1024 {
        return None;
    }
    let value: Value = serde_json::from_str(&out).ok()?;
    Some(json!({"result":value,"completed":count}))
}
fn main() {
    let mut input = String::new();
    if io::stdin()
        .take(512 * 1024)
        .read_to_string(&mut input)
        .is_ok()
        && let Ok(v) = serde_json::from_str(&input)
        && let Some(output) = run(v)
    {
        println!("{output}")
    }
}
#[test]
fn arithmetic_and_dom() {
    let v=run(json!({"items":{"label":"old"},"title":"a","scripts":["document.querySelector('#label').textContent=String(6*7); document.title='done'"]})).unwrap();
    assert_eq!(v["result"]["items"]["label"]["textContent"], "42");
    assert_eq!(v["result"]["title"], "done");
}
#[test]
fn runaway() {
    let v = run(json!({"items":{},"title":"","scripts":["while(true){}"]}));
    assert!(v.is_none() || v.unwrap()["completed"] == 0)
}
#[test]
fn no_host_bindings() {
    let v=run(json!({"items":{},"title":"","scripts":["document.title=[typeof fetch,typeof process,typeof require].join(',')"]})).unwrap();
    assert_eq!(v["result"]["title"], "undefined,undefined,undefined")
}
