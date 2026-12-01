//! What this server offers, for the web app to draw its screens from: which stakes, the withdrawal limits, and which
//! of the optional parts (deposits, Lichess, own-currency payments) are switched on. Nothing here is secret, so no sign-in
//! is needed and the sign-up page can read it too.

use axum::extract::State;
use axum::Json;
use eschess_domain::money::{Amount, AssetId};
use serde_json::{json, Value};

use crate::error::ApiError;
use crate::AppState;

/// A whole number of minor units as decimal text (every Stellar asset has seven decimals).
fn decimal(minor: i64) -> String {
    Amount::new(minor.max(0), AssetId::native())
        .expect("not negative")
        .to_decimal_string()
}

pub async fn get(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let c = &state.config;
    let stakes = match c.stake_policy() {
        None => Value::Null,
        Some(policy) => {
            let mut conn = state.pool.acquire().await.map_err(ApiError::internal)?;
            let venue = eschess_storage::stakes::current_venue(&mut conn)
                .await
                .map_err(ApiError::internal)?;
            json!({
                "asset": policy.asset.to_string(),
                "offered": policy.allowed_minor.iter().map(|m| decimal(*m)).collect::<Vec<_>>(),
                // `lichess`: staked games are played on lichess.org, so players must link a Lichess account first.
                "venue": venue.as_str(),
            })
        }
    };
    let (network, usdc, withdrawals) = match &c.stellar {
        None => (Value::Null, Value::Null, Value::Null),
        Some(st) => (
            json!(st.network),
            json!({ "code": st.usdc.code(), "issuer": st.usdc.issuer(), "id": st.usdc.to_string() }),
            json!({
                "min": decimal(st.withdraw.min_minor),
                "auto_approve_up_to": decimal(st.withdraw.auto_approve_minor),
                "daily_limit": decimal(st.withdraw.daily_limit_minor),
            }),
        ),
    };
    Ok(Json(json!({
        "network": network,
        "usdc": usdc,
        "deposits": c.stellar.is_some(),
        "withdrawals": withdrawals,
        "stakes": stakes,
        "lichess": c.lichess.is_some() && state.lichess.is_some(),
        "fiat": { "available": c.fiat.is_some() && state.anchor.is_some() && state.vault.is_some() },
    })))
}
