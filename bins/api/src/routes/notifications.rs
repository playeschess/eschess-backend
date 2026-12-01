//! A player's notices: "your deposit arrived", "your withdrawal was sent". New ones are also pushed over the WebSocket as
//! `NOTIFICATION` messages (see `hub.rs`); these routes are for the list when the app opens and for marking notices read.

use axum::extract::{Query, State};
use axum::Json;
use eschess_storage::notifications::{self, Notification};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::error::ApiError;
use crate::extract::AuthUser;
use crate::AppState;

pub fn notification_json(n: &Notification) -> Value {
    json!({ "id": n.id, "kind": n.kind, "data": n.data, "created_at_ms": n.created_ms, "read": n.read })
}

#[derive(Deserialize)]
pub struct ListQuery {
    /// Only the ones not read yet.
    #[serde(default)]
    unread: bool,
    limit: Option<i64>,
    /// The `id` of the last notice of the page before, to get the next page.
    before: Option<Uuid>,
}

pub async fn list(
    State(state): State<AppState>,
    user: AuthUser,
    Query(q): Query<ListQuery>,
) -> Result<Json<Value>, ApiError> {
    let found = notifications::list(
        &state.pool,
        user.user_id,
        q.unread,
        q.before,
        q.limit.unwrap_or(50).clamp(1, 200),
    )
    .await
    .map_err(ApiError::internal)?;
    let unread = notifications::unread_count(&state.pool, user.user_id)
        .await
        .map_err(ApiError::internal)?;
    Ok(Json(json!({
        "notifications": found.iter().map(notification_json).collect::<Vec<_>>(),
        "unread_count": unread,
    })))
}

#[derive(Deserialize)]
pub struct ReadBody {
    /// The notices to mark read. Ids that are not yours are ignored.
    ids: Option<Vec<Uuid>>,
    /// Or all of yours.
    #[serde(default)]
    all: bool,
}

/// Marks notices read: the listed ones, or all with `{"all": true}`. Marking one that is already read is fine.
pub async fn mark_read(
    State(state): State<AppState>,
    user: AuthUser,
    Json(b): Json<ReadBody>,
) -> Result<Json<Value>, ApiError> {
    match (b.all, &b.ids) {
        (true, None) => {
            notifications::mark_read(&state.pool, user.user_id, None)
                .await
                .map_err(ApiError::internal)?;
        }
        (false, Some(ids)) if !ids.is_empty() && ids.len() <= 200 => {
            notifications::mark_read(&state.pool, user.user_id, Some(ids))
                .await
                .map_err(ApiError::internal)?;
        }
        _ => {
            return Err(ApiError::Validation(
                "send either {\"all\": true} or {\"ids\": [1 to 200 notification ids]}".into(),
            ))
        }
    }
    let unread = notifications::unread_count(&state.pool, user.user_id)
        .await
        .map_err(ApiError::internal)?;
    Ok(Json(json!({ "unread_count": unread })))
}
