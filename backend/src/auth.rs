use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use sqlx::PgPool;
use uuid::Uuid;

use crate::error::{AppError, AppResult};
use crate::models::Project;
use crate::state::AppState;

/// Single-user tool: there is no sign-in. The API listens on 127.0.0.1 only (BIND_ADDR) and the dashboard too, so every
/// request is the owner's. The owner is the first owner membership; on an empty database one is created.
#[derive(Debug, Clone)]
pub struct Auth {
    pub user_id: Uuid,
    pub org_id: Uuid,
}

impl Auth {
    /// Kept so handlers read the same; the only user is the owner.
    pub fn require_admin(&self) -> AppResult<()> {
        Ok(())
    }

    /// Loads a project and checks it belongs to the owner's organization.
    pub async fn project(&self, db: &PgPool, project_id: Uuid) -> AppResult<Project> {
        sqlx::query_as::<_, Project>("select * from projects where id = $1 and org_id = $2")
            .bind(project_id)
            .bind(self.org_id)
            .fetch_optional(db)
            .await?
            .ok_or(AppError::NotFound)
    }

    pub async fn owner(db: &PgPool) -> AppResult<Auth> {
        let row: Option<(Uuid, Uuid)> =
            sqlx::query_as("select user_id, org_id from memberships order by (role = 'owner') desc, created_at limit 1")
                .fetch_optional(db)
                .await?;
        if let Some((user_id, org_id)) = row {
            return Ok(Auth { user_id, org_id });
        }
        let mut tx = db.begin().await?;
        let user_id: Uuid = sqlx::query_scalar("insert into users (email, password_hash) values ('owner@localhost', '!none') returning id")
            .fetch_one(&mut *tx)
            .await?;
        let org_id: Uuid = sqlx::query_scalar("insert into organizations (name) values ('Outreach') returning id").fetch_one(&mut *tx).await?;
        sqlx::query("insert into memberships (org_id, user_id, role) values ($1, $2, 'owner')")
            .bind(org_id)
            .bind(user_id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(Auth { user_id, org_id })
    }
}

impl FromRequestParts<AppState> for Auth {
    type Rejection = AppError;

    async fn from_request_parts(_parts: &mut Parts, state: &AppState) -> Result<Self, Self::Rejection> {
        Auth::owner(&state.db).await
    }
}
