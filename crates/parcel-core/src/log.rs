//! What goes into the log.

/// Rules for `tracing_subscriber::EnvFilter`, made from the wish in `RUST_LOG`.
///
/// Only Parcel's own parts can say more than usual. Some libraries write whole mails and answers of servers
/// into the log when they are asked for details, and those must never get there.
pub fn log_rules(wish: Option<&str>) -> String {
    // The parser of HTML complains about every mail that is not perfect.
    let mut rules = vec!["info".to_owned(), "html5ever=off".to_owned()];
    for rule in wish.unwrap_or_default().split(',').map(str::trim) {
        match rule.split_once('=') {
            Some((part, _)) if part.starts_with("parcel") => rules.push(rule.into()),
            None if ["off", "error", "warn", "info", "debug", "trace"].contains(&rule.to_ascii_lowercase().as_str()) => {
                rules.extend(["parcel_core", "parcel_server", "parcel_app"].map(|part| format!("{part}={rule}")));
                if ["off", "error", "warn"].contains(&rule.to_ascii_lowercase().as_str()) {
                    rules[0] = rule.into();
                }
            }
            _ => {}
        }
    }
    rules.join(",")
}

#[cfg(test)]
mod tests {
    use super::log_rules;

    #[test]
    fn only_own_parts_say_more() {
        let own = |level: &str| format!("parcel_core={level},parcel_server={level},parcel_app={level}");
        assert_eq!(log_rules(None), "info,html5ever=off");
        assert_eq!(log_rules(Some("debug")), format!("info,html5ever=off,{}", own("debug")));
        assert_eq!(log_rules(Some("warn")), format!("warn,html5ever=off,{}", own("warn")));
        assert_eq!(log_rules(Some("async_imap=trace, html5ever=debug")), "info,html5ever=off");
        assert_eq!(log_rules(Some("parcel_core::net=trace,nonsense")), "info,html5ever=off,parcel_core::net=trace");
    }
}
