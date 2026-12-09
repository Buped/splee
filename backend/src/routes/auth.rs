use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};
use serde::Serialize;
use uuid::Uuid;

use crate::auth::Auth;
use crate::error::AppResult;
use crate::models::{Organization, User};
use crate::state::AppState;

/// Single-user tool: no sign-in, sign-up or passwords. Every request runs as the owner (see crate::auth::Auth).
pub fn router() -> Router<AppState> {
    Router::new().route("/auth/me", get(get_me))
}

#[derive(Serialize)]
pub struct Me {
    user: User,
    org: Organization,
    role: String,
    /// Links in emails point here.
    public_url: String,
}

pub async fn me(state: &AppState, user_id: Uuid, org_id: Uuid) -> AppResult<Me> {
    let db = &state.db;
    let user = sqlx::query_as::<_, User>("select * from users where id = $1").bind(user_id).fetch_one(db).await?;
    let org = sqlx::query_as::<_, Organization>("select * from organizations where id = $1").bind(org_id).fetch_one(db).await?;
    Ok(Me { user, org, role: "owner".into(), public_url: state.cfg.public_url.clone() })
}

async fn get_me(State(state): State<AppState>, auth: Auth) -> AppResult<Json<Me>> {
    Ok(Json(me(&state, auth.user_id, auth.org_id).await?))
}
