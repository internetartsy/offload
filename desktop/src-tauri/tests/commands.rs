//! The contract between the screens and the engine: every `invoke("name",
//! {args})` in `src/lib/native.js` must reach a registered Tauri command in
//! `src/lib.rs`, with argument names it accepts, and every required argument
//! must be sent. Tauri matches arguments by name (camelCase in JavaScript,
//! snake_case in Rust) and a mismatch only fails at run time, on the screen,
//! so this reads both files and compares them.

use std::collections::{BTreeMap, BTreeSet};

/// Parameters Tauri fills in itself; the window never sends them.
const INJECTED: [&str; 4] = ["State", "Shared", "AppHandle", "Window"];

fn read(rel: &str) -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(rel);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn camel(snake: &str) -> String {
    let mut out = String::new();
    let mut upper = false;
    for c in snake.chars() {
        if c == '_' {
            upper = true;
        } else if upper {
            out.extend(c.to_uppercase());
            upper = false;
        } else {
            out.push(c);
        }
    }
    out
}

/// Each `#[tauri::command]`: name → (argument (camelCase) → required).
fn commands(lib: &str) -> BTreeMap<String, BTreeMap<String, bool>> {
    let mut out = BTreeMap::new();
    let mut rest = lib;
    while let Some(at) = rest.find("#[tauri::command]") {
        rest = &rest[at + "#[tauri::command]".len()..];
        let fn_at = rest.find("fn ").unwrap();
        let sig = &rest[fn_at + 3..];
        let name = sig[..sig.find('(').unwrap()].trim().to_string();
        let open = sig.find('(').unwrap();
        // The parameter list ends at the parenthesis that closes the first one.
        let mut depth = 0;
        let mut close = open;
        for (i, c) in sig[open..].char_indices() {
            match c {
                '(' | '<' => depth += 1,
                ')' | '>' => {
                    depth -= 1;
                    if depth == 0 && c == ')' {
                        close = open + i;
                        break;
                    }
                }
                _ => {}
            }
        }
        let mut args = BTreeMap::new();
        let params = &sig[open + 1..close];
        let mut depth = 0;
        let mut start = 0;
        let mut pieces = Vec::new();
        for (i, c) in params.char_indices() {
            match c {
                '<' | '(' => depth += 1,
                '>' | ')' => depth -= 1,
                ',' if depth == 0 => {
                    pieces.push(&params[start..i]);
                    start = i + 1;
                }
                _ => {}
            }
        }
        pieces.push(&params[start..]);
        for piece in pieces.into_iter().map(str::trim).filter(|p| !p.is_empty()) {
            let (arg, ty) = piece.split_once(':').unwrap();
            let arg = arg.trim().trim_start_matches("mut ").trim();
            let ty = ty.trim();
            if INJECTED.iter().any(|t| ty.starts_with(t) || ty.starts_with(&format!("tauri::{t}"))) {
                continue;
            }
            args.insert(camel(arg), !ty.starts_with("Option<"));
        }
        out.insert(name, args);
    }
    out
}

/// Names inside `tauri::generate_handler![ … ]`.
fn registered(lib: &str) -> BTreeSet<String> {
    let at = lib.find("generate_handler![").expect("generate_handler! in lib.rs");
    let body = &lib[at + "generate_handler![".len()..];
    body[..body.find(']').unwrap()].split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()
}

/// Each `invoke("name", { a, b: x })` in native.js: (name, argument keys).
fn calls(native: &str) -> Vec<(String, BTreeSet<String>)> {
    let mut out = Vec::new();
    let mut rest = native;
    while let Some(at) = rest.find("invoke(\"") {
        rest = &rest[at + "invoke(\"".len()..];
        let name = rest[..rest.find('"').unwrap()].to_string();
        let after = &rest[name.len() + 1..];
        let mut keys = BTreeSet::new();
        if let Some(obj) = after.trim_start().strip_prefix(", {") {
            let obj = &obj[..obj.find('}').unwrap()];
            for part in obj.split(',').map(str::trim).filter(|p| !p.is_empty()) {
                keys.insert(part.split(':').next().unwrap().trim().to_string());
            }
        }
        out.push((name, keys));
    }
    out
}

#[test]
fn every_screen_call_reaches_a_command_with_matching_arguments() {
    let lib = read("src/lib.rs");
    let native = read("../src/lib/native.js");
    let commands = commands(&lib);
    let registered = registered(&lib);
    let calls = calls(&native);
    assert!(calls.len() >= 25, "native.js should have its invoke calls; found {}", calls.len());

    let mut problems = Vec::new();
    for name in commands.keys() {
        if !registered.contains(name) {
            problems.push(format!("{name}: a #[tauri::command] not in generate_handler!"));
        }
    }
    for (name, keys) in &calls {
        let Some(args) = commands.get(name) else {
            problems.push(format!("native.js calls {name}, which lib.rs doesn't define"));
            continue;
        };
        if !registered.contains(name) {
            problems.push(format!("native.js calls {name}, which isn't registered"));
        }
        for key in keys {
            if !args.contains_key(key) {
                problems.push(format!("{name}: native.js sends `{key}`, the command takes {:?}", args.keys().collect::<Vec<_>>()));
            }
        }
        for (arg, required) in args {
            if *required && !keys.contains(arg) {
                problems.push(format!("{name}: native.js never sends the required `{arg}`"));
            }
        }
    }
    assert!(problems.is_empty(), "screen ⇄ engine contract broken:\n  {}", problems.join("\n  "));
}

#[test]
fn the_contract_check_itself_notices_mistakes() {
    // Guard the parser: a renamed argument and an unknown command must show up.
    let lib = "#[tauri::command]\nfn set_x(state: Shared, new_path: String, note: Option<String>) -> Value {}\ntauri::generate_handler![set_x]";
    let commands = commands(lib);
    assert_eq!(commands["set_x"].get("newPath"), Some(&true));
    assert_eq!(commands["set_x"].get("note"), Some(&false));
    assert!(!commands["set_x"].contains_key("state"));
    let calls = calls(r#"a: () => invoke("set_x", { path }), b: () => invoke("nope")"#);
    assert_eq!(calls[0].1, BTreeSet::from(["path".to_string()]));
    assert_eq!(calls[1].0, "nope");
}
