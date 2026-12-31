use std::sync::Arc;

use parcel_core::model::{Call, ErrorCode};
use parcel_core::{Config, Engine, MemorySecrets, OauthClients, Platform};
use serde_json::json;

async fn engine(dir: &std::path::Path) -> Engine {
    Engine::open(Config {
        data_dir: dir.join("data"),
        secrets: Arc::new(MemorySecrets::default()),
        platform: Platform::Desktop,
        oauth: OauthClients::default(),
    })
    .await
    .unwrap()
}

#[tokio::test]
async fn a_new_engine_is_empty_and_can_be_opened_again() {
    let dir = tempfile::tempdir().unwrap();
    for _ in 0..2 {
        let engine = engine(dir.path()).await;
        let accounts = engine.call(Call { method: "accounts.list".into(), params: json!({}) }).await.unwrap();
        assert_eq!(accounts, json!([]));
        let page = engine.call(Call { method: "mail.list".into(), params: json!({ "view": "inbox" }) }).await.unwrap();
        assert_eq!(page["mails"], json!([]));
        engine.catch_up().await.unwrap();
        assert_eq!(engine.wake_at().await.unwrap(), None);
        engine.stop().await;
    }
}

#[tokio::test]
async fn unknown_calls_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let engine = engine(dir.path()).await;
    for (method, code) in
        [("nonsense", ErrorCode::BadRequest), ("no.list", ErrorCode::NotFound), ("mail.no", ErrorCode::NotFound)]
    {
        let error = engine.call(Call { method: method.into(), params: json!({}) }).await.unwrap_err();
        assert_eq!(error.code, code, "{method}");
    }
}
