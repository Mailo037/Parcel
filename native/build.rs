use tauri_build::{Attributes, DefaultPermissionRule, InlinedPlugin};

/// Tells this program to build only the Swift half, see [`link_ios`].
const LINK_ONLY: &str = "link-ios";

fn main() {
    if std::env::args().nth(1).as_deref() == Some(LINK_ONLY) {
        return link_ios();
    }
    // The commands of the phone plugin that the interface may call. The others are for the engine.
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
            "sign_in",
            "register_listener",
            "remove_listener",
        ])
        .default_permission(DefaultPermissionRule::AllowAllCommands);
    tauri_build::try_build(Attributes::new().plugin("phone", phone)).expect("the app could not be prepared");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("ios") {
        link_ios();
    }
}

/// Compiles `native/ios` with the Tauri Swift API, so that `init_plugin_phone` is there when the library is linked.
#[cfg(target_os = "macos")]
fn link_ios() {
    use std::path::{Path, PathBuf};
    use std::process::Command;

    // Xcode sets SDKROOT to the iOS SDK. Swift then looks for the macOS standard library in that SDK and fails.
    // So this program runs itself once more without it. Cargo reads what that one prints as well.
    if std::env::var_os("SDKROOT").is_some() {
        let me = std::env::current_exe().expect("the build script knows itself");
        let done = Command::new(me).arg(LINK_ONLY).env_remove("SDKROOT").status().expect("the build script runs again");
        assert!(done.success(), "the Swift half could not be built");
        return;
    }

    let source = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("ios");
    let tauri_api = std::env::var("DEP_TAURI_IOS_LIBRARY_PATH").expect("Tauri did not say where its Swift API lies");
    println!("cargo:rerun-if-env-changed=DEP_TAURI_IOS_LIBRARY_PATH");
    println!("cargo:rerun-if-changed=ios/Package.swift");
    println!("cargo:rerun-if-changed=ios/Sources");
    copy_folder(Path::new(&tauri_api), &source.join(".tauri/tauri-api"), &[".build", "Package.resolved", "Tests"]);
    swift_rs::SwiftLinker::new("10.13")
        .with_ios(&std::env::var("IPHONEOS_DEPLOYMENT_TARGET").unwrap_or_else(|_| "15.0".into()))
        .with_package("parcel-app", &source)
        .link();
}

#[cfg(target_os = "macos")]
fn copy_folder(source: &std::path::Path, target: &std::path::Path, ignore: &[&str]) {
    use std::fs::{copy, create_dir_all, remove_dir_all};

    let _ = remove_dir_all(target);
    for entry in walkdir::WalkDir::new(source) {
        let entry = entry.expect("the Swift API of Tauri");
        let inside = entry.path().strip_prefix(source).unwrap();
        if ignore.iter().any(|name| inside.starts_with(name)) {
            continue;
        }
        let copied = target.join(inside);
        if entry.file_type().is_dir() {
            create_dir_all(&copied).expect("a folder of the Swift API");
        } else {
            copy(entry.path(), &copied).expect("a file of the Swift API");
        }
    }
}

#[cfg(not(target_os = "macos"))]
fn link_ios() {
    panic!("the iOS app is built on a Mac");
}
