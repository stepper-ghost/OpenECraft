use super::*;
use crate::chat::Message;
use openecraft_api::params::{param, Kind as ParamKind};
use openecraft_api::Effect;

fn tool() -> ToolInfo {
    ToolInfo { name: "list_pages".into(), help: "Lists the pages".into(), params: vec![param("work_area", ParamKind::Str, "Area")], effect: Effect::Read, open_world: false }
}

#[test]
fn every_kind_has_an_address_but_the_custom_one() {
    for kind in Kind::ALL {
        let p = Provider::new(kind, "p1");
        assert_eq!(p.url.is_empty(), kind == Kind::Custom || kind.program().is_some());
        assert_eq!(p.problem().is_none(), kind.program().is_some() || !kind.default_model().is_empty());
        assert_eq!(kind.wire() == Wire::Anthropic, kind == Kind::Anthropic);
    }
    let mut p = Provider::new(Kind::Anthropic, "p1");
    assert_eq!(p.model, "claude-opus-5-5");
    assert!(p.problem().is_none());
    p.url = "api.example.com".into();
    assert!(p.problem().is_some());
    assert!(Provider::new(Kind::OpenAi, "p2").problem().is_some(), "no model chosen");
}

#[test]
fn requests_carry_the_key_in_the_header_of_their_format() {
    let p = Provider::new(Kind::Anthropic, "a");
    let tools = [tool()];
    let messages = [Message::user("Hi")];
    let r = p.chat_request("sk-1", &Request { model: &p.model, system: "Be brief", tools: &tools, messages: &messages });
    assert_eq!(r.url, "https://api.anthropic.com/v1/messages");
    assert!(r.headers.contains(&("x-api-key".into(), "sk-1".into())));
    assert!(r.headers.iter().any(|(k, v)| k == "anthropic-beta" && v == crate::anthropic::FALLBACK_BETA));
    let mut o = Provider::new(Kind::Ollama, "o");
    o.model = "qwen3".into();
    o.url = "http://localhost:11434/v1/".into();
    let r = o.chat_request("", &Request { model: &o.model, system: "", tools: &tools, messages: &messages });
    assert_eq!(r.url, "http://localhost:11434/v1/chat/completions");
    assert!(!r.headers.iter().any(|(k, _)| k == "authorization"), "a local service gets no key");
    let r = o.models_request("k");
    assert_eq!((r.method, r.url.as_str()), (Method::Get, "http://localhost:11434/v1/models"));
    assert!(r.headers.contains(&("authorization".into(), "Bearer k".into())));
}

#[test]
fn models_and_errors_are_read_from_the_answers() {
    let p = Provider::new(Kind::Gemini, "g");
    let models = p.parse_models(br#"{"data":[{"id":"models/gemini-x"},{"id":"a-model"}]}"#).unwrap();
    assert_eq!(models, vec!["a-model".to_string(), "gemini-x".to_string()]);
    assert!(p.parse_models(b"<html>").is_err());
    let e = p.error_message(401, br#"[{"error":{"message":"API key not valid"}}]"#);
    assert!(e.contains("API key not valid") && e.contains("401"), "{e}");
    assert!(p.error_message(500, b"oops").contains("oops"));
}

#[test]
fn a_request_that_is_too_large_is_told_with_what_to_do() {
    let p = Provider::new(Kind::Custom, "c");
    // A server before the service answers with a page of its own.
    let page = b"<html>\r\n<head><title>413 Request Entity Too Large</title></head>\r\n<body><hr><center>gate</center></body></html>";
    let e = p.error_message(413, page);
    assert!(e.contains("too large for the service (413)") && e.ends_with("413 Request Entity Too Large gate"), "{e}");
    let e = p.error_message(413, br#"{"error":{"message":"Request exceeds the maximum size"}}"#);
    assert!(e.contains("Choose another service or model") && e.ends_with("Request exceeds the maximum size"), "{e}");
    assert_eq!(plain("a < b"), "a < b");
}

#[test]
fn only_a_public_service_at_its_own_address_needs_a_key() {
    let needs: Vec<Kind> = Kind::ALL.into_iter().filter(|k| Provider::new(*k, "p").needs_key()).collect();
    assert_eq!(needs, [Kind::Anthropic, Kind::OpenAi, Kind::Gemini, Kind::Mistral, Kind::OpenRouter]);
    let mut p = Provider::new(Kind::OpenAi, "p");
    p.url += "/";
    assert!(p.needs_key());
    p.url = "https://gate.example.com/v1".into();
    assert!(!p.needs_key());
}
