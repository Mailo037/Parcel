//! Starts the program itself, the way Docker and people do.
#![cfg(unix)]

use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Child, Command, Output, Stdio};
use std::sync::mpsc;
use std::time::Duration;

fn program(data: &Path, port: u16) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_parcel-server"));
    command.env_clear().env("PARCEL_DATA", data).env("PARCEL_LISTEN", format!("127.0.0.1:{port}"));
    command
}

fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
}

/// Ends the program also when a test fails.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Starts the server and returns what it wrote up to the setup code, and the code.
fn start(command: &mut Command) -> (Running, String, String) {
    let mut child = command.stdout(Stdio::piped()).spawn().unwrap();
    let out = child.stdout.take().unwrap();
    let running = Running(child);
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || BufReader::new(out).lines().map_while(Result::ok).for_each(|line| drop(sender.send(line))));
    let mut text = String::new();
    loop {
        let line = receiver.recv_timeout(Duration::from_secs(20)).unwrap_or_else(|_| panic!("no code in:\n{text}"));
        text += &format!("{line}\n");
        if let Some(code) = line.trim().strip_prefix("Code: ") {
            return (running, text, code.to_owned());
        }
    }
}

fn text(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned() + &String::from_utf8_lossy(&output.stderr)
}

#[tokio::test]
async fn it_runs_and_stops_and_forgets_a_password() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    let port = free_port();
    let (mut server, log, code) = start(&mut program(&data, port));
    assert!(log.contains("vault.key") && log.contains(&format!("Open http://127.0.0.1:{port}")), "{log}");
    assert_eq!(std::fs::metadata(&data).unwrap().permissions().mode() & 0o777, 0o700);
    assert!(program(&data, port).arg("health").status().unwrap().success());

    let address = format!("http://127.0.0.1:{port}");
    let client = parcel_core::net::tls::http().unwrap();
    let post = |path: &str, body: serde_json::Value| {
        client.post(format!("{address}/api/{path}")).header("x-parcel", "1").header("origin", &address).json(&body)
    };
    let done = post("login/setup", serde_json::json!({ "code": code, "password": "a long password" })).send().await.unwrap();
    let cookie = done.headers()["set-cookie"].to_str().unwrap().split(';').next().unwrap().to_owned();
    assert!(cookie.starts_with("parcel-session="), "no Secure cookie without encryption");
    let call = post("call", serde_json::json!({ "method": "accounts.list" })).header("cookie", &cookie).send().await.unwrap();
    assert_eq!(call.json::<serde_json::Value>().await.unwrap(), serde_json::json!([]), "the real engine answers");

    // The password goes away while the server runs, and the new code works at once.
    let reset = program(&data, port).arg("reset-password").output().unwrap();
    assert!(reset.status.success(), "{}", text(&reset));
    let code = text(&reset).lines().find_map(|line| line.trim().strip_prefix("Code: ").map(str::to_owned)).unwrap();
    let call = post("call", serde_json::json!({ "method": "accounts.list" })).header("cookie", &cookie).send().await.unwrap();
    assert_eq!(call.status(), 401);
    let again = post("login/setup", serde_json::json!({ "code": code, "password": "another password" })).send().await.unwrap();
    assert_eq!(again.json::<serde_json::Value>().await.unwrap()["kind"], "done");

    assert!(Command::new("kill").args(["-TERM", &server.0.id().to_string()]).status().unwrap().success());
    let ended = tokio::task::spawn_blocking(move || server.0.wait().unwrap());
    assert!(tokio::time::timeout(Duration::from_secs(15), ended).await.expect("it does not stop").unwrap().success());
    assert!(!program(&data, port).arg("health").output().unwrap().status.success());
}

#[test]
fn it_says_what_is_wrong() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    let refused = |listen: &str, command: &str, words: &str| {
        let output = program(&data, 0).env("PARCEL_LISTEN", listen).args(command.split_whitespace()).output().unwrap();
        assert!(!output.status.success() && text(&output).contains(words), "{}", text(&output));
    };
    refused("0.0.0.0:4600", "", "PARCEL_PUBLIC_URL is needed");
    refused("127.0.0.1:0", "reset-password", "There is no Parcel in");
    refused("127.0.0.1:0", "restart", "Usage:");
    assert!(!data.exists(), "nothing is made before the settings are right");

    std::fs::create_dir(&data).unwrap();
    std::fs::write(data.join("vault"), "parcel-vault-1\n0123456789012345678901234567890123456789").unwrap();
    refused("127.0.0.1:0", "", "does not open with this key");
    std::fs::remove_file(data.join("vault")).unwrap();
    let busy = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    refused(&busy.local_addr().unwrap().to_string(), "", "cannot listen on");
}
