use tauri_build::{Attributes, DefaultPermissionRule, InlinedPlugin};

fn main() {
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
    use std::fs::{copy, create_dir_all, remove_dir_all};
    use std::path::{Path, PathBuf};

    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let source = manifest.join("ios");
    let tauri_library_path = std::env::var("DEP_TAURI_IOS_LIBRARY_PATH").expect("Tauri did not say where its Swift API lies");
    println!("cargo:rerun-if-env-changed=DEP_TAURI_IOS_LIBRARY_PATH");
    println!("cargo:rerun-if-changed=ios");
    let tauri_dep = source.join(".tauri");
    create_dir_all(&tauri_dep).expect("the folder of the Swift API");
    copy_folder(Path::new(&tauri_library_path), &tauri_dep.join("tauri-api"), &[".build", "Package.resolved", "Tests"]);
    // Xcode sets SDKROOT to the iOS SDK. Swift then looks for the macOS standard library in that SDK and fails.
    let sdk_root = std::env::var_os("SDKROOT");
    #[allow(unsafe_code)]
    if sdk_root.is_some() {
        unsafe { std::env::remove_var("SDKROOT") };
    }
    swift_rs::SwiftLinker::new("10.13")
        .with_ios(&std::env::var("IPHONEOS_DEPLOYMENT_TARGET").unwrap_or_else(|_| "15.0".into()))
        .with_package("parcel-app", &source)
        .link();
    #[allow(unsafe_code)]
    if let Some(root) = sdk_root {
        unsafe { std::env::set_var("SDKROOT", root) };
    }

    fn copy_folder(source: &Path, target: &Path, ignore: &[&str]) {
        let _ = remove_dir_all(target);
        for entry in walkdir::WalkDir::new(source) {
            let entry = entry.expect("the Swift API of Tauri");
            let rel = entry.path().strip_prefix(source).unwrap();
            let rel_str = rel.to_string_lossy();
            if ignore.iter().any(|path| rel_str.starts_with(path)) {
                continue;
            }
            let dest = target.join(rel);
            if entry.file_type().is_dir() {
                create_dir_all(&dest).expect("a folder of the Swift API");
            } else {
                if let Some(parent) = dest.parent() {
                    create_dir_all(parent).expect("a folder of the Swift API");
                }
                copy(entry.path(), &dest).expect("a file of the Swift API");
                println!("cargo:rerun-if-changed={}", entry.path().display());
            }
        }
    }
}

#[cfg(not(target_os = "macos"))]
fn link_ios() {
    panic!("the iOS app is built on a Mac");
}
