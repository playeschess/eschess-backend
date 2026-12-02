//! Notices for a player (see the migration). Written inside the transaction of the change they tell about, read and marked
//! read by the player, and announced on the `notification_events` channel so a connected player sees a new one at once.

use sqlx::{PgConnection, PgPool, Row};
use uuid::Uuid;

/// A notice as the player sees it.
#[derive(Debug, Clone, PartialEq)]
pub struct Notification {
    pub id: Uuid,
    pub kind: String,
    pub data: serde_json::Value,
    pub created_ms: i64,
    pub read: bool,
}

const COLS: &str = "id, kind, data::text AS data, (extract(epoch FROM created_at) * 1000)::bigint AS created_ms, read_at IS NOT NULL AS read";

fn notification_from(r: &sqlx::postgres::PgRow) -> Notification {
    Notification {
        id: r.get("id"),
        kind: r.get("kind"),
        data: serde_json::from_str(&r.get::<String, _>("data")).unwrap_or(serde_json::Value::Null),
        created_ms: r.get("created_ms"),
        read: r.get("read"),
    }
}

/// Writes a notice for `user`, in the caller's transaction. Once that commits, every server tells the player's connected
/// devices. Returns the notice's id.
pub async fn add(
    db: &mut PgConnection,
    user: Uuid,
    kind: &str,
    data: &serde_json::Value,
) -> Result<Uuid, sqlx::Error> {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO notifications (id, user_id, kind, data) VALUES ($1, $2, $3, $4::jsonb)",
    )
    .bind(id)
    .bind(user)
    .bind(kind)
    .bind(data.to_string())
    .execute(&mut *db)
    .await?;
    sqlx::query("SELECT pg_notify('notification_events', $1)")
        .bind(format!("{user}:{id}"))
        .execute(&mut *db)
        .await?;
    Ok(id)
}

/// A notice about one of the player's withdrawals (`withdrawal_sent`, `withdrawal_failed`, `withdrawal_rejected`), with what
/// the app needs to draw it. In the transaction that changed the withdrawal.
pub async fn add_for_withdrawal(
    db: &mut PgConnection,
    withdrawal: Uuid,
    kind: &str,
) -> Result<(), sqlx::Error> {
    let r = sqlx::query(
        "SELECT user_id, asset, amount_minor, destination, failure_reason FROM withdrawals WHERE id = $1",
    )
    .bind(withdrawal)
    .fetch_one(&mut *db)
    .await?;
    let minor: i64 = r.get("amount_minor");
    let amount =
        eschess_domain::money::Amount::new(minor, eschess_domain::money::AssetId::native())
            .map(|a| a.to_decimal_string())
            .unwrap_or_default();
    let data = serde_json::json!({
        "withdrawal_id": withdrawal,
        "asset": r.get::<String, _>("asset"),
        "amount": amount,
        "destination": r.get::<String, _>("destination"),
        "reason": r.get::<Option<String>, _>("failure_reason"),
    });
    add(db, r.get("user_id"), kind, &data).await?;
    Ok(())
}

/// The player's notices, newest first. `before` continues after the last one of an earlier page.
pub async fn list(
    pool: &PgPool,
    user: Uuid,
    unread_only: bool,
    before: Option<Uuid>,
    limit: i64,
) -> Result<Vec<Notification>, sqlx::Error> {
    let rows = sqlx::query(&format!(
        "SELECT {COLS} FROM notifications WHERE user_id = $1 AND (NOT $2 OR read_at IS NULL) \
         AND ($3::uuid IS NULL OR (created_at, id) < (SELECT created_at, id FROM notifications WHERE id = $3 AND user_id = $1)) \
         ORDER BY created_at DESC, id DESC LIMIT $4"
    ))
    .bind(user)
    .bind(unread_only)
    .bind(before)
    .bind(limit)
    .fetch_all(pool)
    .await?;
    Ok(rows.iter().map(notification_from).collect())
}

/// One of the player's notices, for pushing it. Someone else's id finds nothing.
pub async fn get(pool: &PgPool, user: Uuid, id: Uuid) -> Result<Option<Notification>, sqlx::Error> {
    let r = sqlx::query(&format!(
        "SELECT {COLS} FROM notifications WHERE id = $1 AND user_id = $2"
    ))
    .bind(id)
    .bind(user)
    .fetch_optional(pool)
    .await?;
    Ok(r.as_ref().map(notification_from))
}

pub async fn unread_count(pool: &PgPool, user: Uuid) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar("SELECT count(*) FROM notifications WHERE user_id = $1 AND read_at IS NULL")
        .bind(user)
        .fetch_one(pool)
        .await
}

/// Marks some of the player's notices read (`Some(ids)`), or all of them (`None`). Ids that are not theirs, or already read,
/// are ignored. Returns how many changed.
pub async fn mark_read(
    pool: &PgPool,
    user: Uuid,
    ids: Option<&[Uuid]>,
) -> Result<u64, sqlx::Error> {
    let done = sqlx::query(
        "UPDATE notifications SET read_at = now() WHERE user_id = $1 AND read_at IS NULL AND ($2::uuid[] IS NULL OR id = ANY($2))",
    )
    .bind(user)
    .bind(ids)
    .execute(pool)
    .await?;
    Ok(done.rows_affected())
}
