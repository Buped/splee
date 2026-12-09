use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

use crate::auth::Auth;
use crate::error::{AppError, AppResult};
use crate::models::{Organization, Ts};
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new().route("/organization", get(get_org).patch(update_org)).route("/organization/users", get(list_members))
}

async fn get_org(State(state): State<AppState>, auth: Auth) -> AppResult<Json<Organization>> {
    let org = sqlx::query_as::<_, Organization>("select * from organizations where id = $1")
        .bind(auth.org_id)
        .fetch_one(&state.db)
        .await?;
    Ok(Json(org))
}

#[derive(Deserialize)]
pub(super) struct OrgBody {
    name: String,
}

pub(super) async fn update_org(State(state): State<AppState>, auth: Auth, Json(body): Json<OrgBody>) -> AppResult<Json<Organization>> {
    auth.require_admin()?;
    let name = body.name.trim();
    if name.is_empty() {
        return Err(AppError::BadRequest("Name can't be empty".into()));
    }
    let org = sqlx::query_as::<_, Organization>("update organizations set name = $2 where id = $1 returning *")
        .bind(auth.org_id)
        .bind(name)
        .fetch_one(&state.db)
        .await?;
    Ok(Json(org))
}

#[derive(Serialize, FromRow)]
pub(super) struct Member {
    user_id: Uuid,
    email: String,
    name: String,
    role: String,
    /// Round robin skips them while they're away.
    away: bool,
    created_at: Ts,
}

async fn list_members(State(state): State<AppState>, auth: Auth) -> AppResult<Json<Vec<Member>>> {
    let members = sqlx::query_as::<_, Member>(
        "select m.user_id, u.email::text as email, u.name, m.role, m.away, m.created_at
         from memberships m join users u on u.id = m.user_id where m.org_id = $1 order by m.created_at",
    )
    .bind(auth.org_id)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(members))
}

#[cfg(test)]
mod tests {
    use sqlx::PgPool;

    use super::*;

    #[sqlx::test]
    #[ignore = "needs Postgres"]
    async fn renaming_takes_a_name_and_the_roster_lists_the_team(db: PgPool) {
        let org: Uuid = sqlx::query_scalar("insert into organizations (name) values ('Acme') returning id").fetch_one(&db).await.unwrap();
        let user: Uuid = sqlx::query_scalar("insert into users (email, name, password_hash) values ('olive@acme.example', 'olive', 'x') returning id")
            .fetch_one(&db)
            .await
            .unwrap();
        sqlx::query("insert into memberships (org_id, user_id, role) values ($1, $2, 'owner')").bind(org).bind(user).execute(&db).await.unwrap();
        let state = crate::state::tests::state(db);
        let auth = Auth { user_id: user, org_id: org };

        let rename = |name: &str| update_org(State(state.clone()), auth.clone(), Json(OrgBody { name: name.into() }));
        assert!(matches!(rename("   ").await, Err(AppError::BadRequest(m)) if m == "Name can't be empty"));
        assert_eq!(rename("  Acme Ltd  ").await.unwrap().0.name, "Acme Ltd");
        let Json(found) = get_org(State(state.clone()), auth.clone()).await.unwrap();
        assert_eq!((found.id, found.name.as_str()), (org, "Acme Ltd"));

        let Json(members) = list_members(State(state), auth).await.unwrap();
        assert_eq!(members.iter().map(|m| (m.email.as_str(), m.role.as_str())).collect::<Vec<_>>(), [("olive@acme.example", "owner")]);
    }
}
