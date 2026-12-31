use tauri_build::{Attributes, DefaultPermissionRule, InlinedPlugin};

fn main() {
    // The commands of `PhonePlugin.kt` that the interface may call. The others are for `src/android.rs`.
    let phone = InlinedPlugin::new()
        .commands(&[
            "edges",
            "bars",
            "ready",
            "words",
            "tapped",
            "allowed",
            "ask_notifications",
            "allow_servers",
            "copy",
            "feel",
            "open_settings",
            "register_listener",
            "remove_listener",
        ])
        .default_permission(DefaultPermissionRule::AllowAllCommands);
    tauri_build::try_build(Attributes::new().plugin("phone", phone)).expect("the app could not be prepared");
}
