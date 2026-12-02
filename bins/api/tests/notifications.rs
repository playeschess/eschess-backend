//! A player's notices through the API (`make dev`, then `make test-integration`).

mod common;

use axum::http::{Method, StatusCode};
use common::*;
use eschess_storage::notifications;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

async fn user_id(api: &Api, token: &str) -> Uuid {
    id_of(&api.get("/v1/me", token).await.1)
}

async fn add(api: &Api, user: Uuid, kind: &str, n: i64) -> Uuid {
    let mut conn = api.pool.acquire().await.unwrap();
    notifications::add(&mut conn, user, kind, &json!({ "n": n }))
        .await
        .unwrap()
}

#[sqlx::test(migrator = "eschess_storage::MIGRATOR")]
#[ignore = "needs DATABASE_URL: run `make dev` then `make test-integration`"]
async fn a_player_lists_pages_and_marks_their_own_notices_read(pool: PgPool) {
    let api = Api::new(pool);
    let (ada, grace) = (api.player("ada").await, api.player("grace").await);
    let (ada_id, grace_id) = (user_id(&api, &ada).await, user_id(&api, &grace).await);

    let (status, none) = api.get("/v1/notifications", &ada).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        (
            none["notifications"].as_array().unwrap().len(),
            none["unread_count"].as_i64()
        ),
        (0, Some(0))
    );
    let (status, _) = api.call(Method::GET, "/v1/notifications", None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let mut ids = Vec::new();
    for n in 1..=5 {
        ids.push(add(&api, ada_id, "deposit_credited", n).await);
    }
    let theirs = add(&api, grace_id, "deposit_credited", 99).await;

    // Newest first, with a count of what is unread; Grace's notice is nowhere in Ada's list.
    let (_, all) = api.get("/v1/notifications", &ada).await;
    let listed: Vec<i64> = all["notifications"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["data"]["n"].as_i64().unwrap())
        .collect();
    assert_eq!(listed, [5, 4, 3, 2, 1]);
    assert_eq!(all["unread_count"], 5);
    assert_eq!(all["notifications"][0]["kind"], "deposit_credited");
    assert_eq!(all["notifications"][0]["read"], false);

    // Pages: `before` is the id of the last notice of the page before.
    let (_, page1) = api.get("/v1/notifications?limit=2", &ada).await;
    let last = page1["notifications"][1]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let (_, page2) = api
        .get(&format!("/v1/notifications?limit=2&before={last}"), &ada)
        .await;
    let second: Vec<i64> = page2["notifications"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["data"]["n"].as_i64().unwrap())
        .collect();
    assert_eq!(second, [3, 2]);
    // A cursor that is someone else's notice shows nothing of theirs: it is simply not a place in Ada's list.
    let (status, _) = api
        .get(&format!("/v1/notifications?before={theirs}"), &ada)
        .await;
    assert_eq!(status, StatusCode::OK);

    // Mark two read; the unread count and the `unread` filter follow.
    let (status, r) = api
        .post(
            "/v1/notifications/read",
            &ada,
            json!({ "ids": [ids[0], ids[1], theirs] }),
        )
        .await;
    assert_eq!(
        (status, r["unread_count"].as_i64()),
        (StatusCode::OK, Some(3))
    );
    let (_, unread) = api.get("/v1/notifications?unread=true", &ada).await;
    assert_eq!(unread["notifications"].as_array().unwrap().len(), 3);
    assert_eq!(
        api.get("/v1/notifications", &grace).await.1["unread_count"],
        1,
        "Ada cannot mark Grace's notice read"
    );
    // Marking again is fine, then everything.
    let (_, r) = api
        .post("/v1/notifications/read", &ada, json!({ "ids": [ids[0]] }))
        .await;
    assert_eq!(r["unread_count"], 3);
    let (_, r) = api
        .post("/v1/notifications/read", &ada, json!({ "all": true }))
        .await;
    assert_eq!(r["unread_count"], 0);

    // Neither nor both: refused.
    for bad in [
        json!({}),
        json!({ "ids": [] }),
        json!({ "all": true, "ids": [ids[0]] }),
        json!({ "all": false }),
    ] {
        let (status, body) = api.post("/v1/notifications/read", &ada, bad.clone()).await;
        assert_eq!(
            (status, code(&body)),
            (StatusCode::BAD_REQUEST, "validation_failed"),
            "{bad}"
        );
    }
}
