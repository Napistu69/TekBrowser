use super::*;

#[test]
fn only_the_frame_may_call_commands() {
    assert!(guard_label(UI).is_ok());
    for other in ["tab-1", "tab-99", "main", "", "UI"] {
        assert!(guard_label(other).is_err(), "{other}");
    }
}

#[test]
fn tabs_cannot_open_files_or_other_programs() {
    for ok in ["https://overseer.ae", "http://example.com/", "about:blank", "blob:https://a.example/x", "data:text/plain,hi"] {
        assert!(allowed_navigation(&ok.parse().unwrap()), "{ok}");
    }
    for bad in ["file:///C:/Windows/win.ini", "ms-settings:privacy", "mailto:a@b.c", "tauri://localhost/index.html", "javascript:alert(1)"] {
        assert!(!allowed_navigation(&bad.parse().unwrap()), "{bad}");
    }
}

#[test]
fn page_engine_switches_keep_privacy_defaults_and_use_the_proxy() {
    let a = browser_args("http://127.0.0.1:5555");
    for want in ["msSmartScreenProtection", "msWebOOUI", "msPdfOOUI", "--no-pings", "--disable-domain-reliability", "--disable-background-networking", "--disable-component-update", "--proxy-server=http://127.0.0.1:5555"] {
        assert!(a.contains(want), "{want} missing from {a}");
    }
}

#[test]
fn tab_labels_round_trip() {
    assert_eq!(tab_id(&tab_label(7)), Some(7));
    assert_eq!(tab_id("ui"), None);
}

#[test]
fn first_argument_opens_as_first_tab() {
    let a = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert_eq!(start_input(&a(&["TekBrowser.exe"])), None);
    assert_eq!(start_input(&a(&["TekBrowser.exe", "--flag", "overseer.ae"])).as_deref(), Some("overseer.ae"));
}

#[test]
fn every_command_is_registered_and_listed_for_the_frame() {
    let src = include_str!("lib.rs");
    let handler = src.split("generate_handler![").nth(1).unwrap().split(']').next().unwrap();
    let registered: Vec<&str> = handler.split(',').map(str::trim).filter(|s| !s.is_empty()).collect();
    assert_eq!(registered, COMMANDS);
    let ui = include_str!("../../src/lib/api.ts");
    for c in COMMANDS {
        assert!(ui.contains(&format!("\"{c}\"")), "{c} missing from src/lib/api.ts");
        assert!(src.contains(&format!("async fn {c}(webview: Webview")), "{c} must take the calling webview to check it");
        let body = src.split(&format!("async fn {c}(")).nth(1).unwrap();
        let body = &body[..body.find("\n}\n").unwrap()];
        assert!(body.contains("guard(&webview)?"), "{c} must refuse calls from web pages");
    }
}
