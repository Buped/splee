//! The worker that finds the emails of the people in email_lookup_batches (migration 0185) with the project's email waterfall
//! (waterfall.rs). Searches count against the same hourly limit as the leads the waterfall searches, so a big batch waits for
//! room rather than spending a month's credits at once.

use std::time::Duration;

use futures::{StreamExt, stream};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use tokio::sync::Notify;
use uuid::Uuid;

use crate::state::AppState;
use crate::waterfall::{self, Outcome};

/// Searched at the same time, like the waterfall's leads.
const PARALLEL: usize = 4;

static WAKE: Notify = Notify::const_new();

#[derive(Deserialize, FromRow)]
pub struct Person {
    pub first_name: String,
    #[serde(default)]
    pub last_name: String,
    /// A domain or a website address.
    pub company_domain: String,
    #[serde(default)]
    pub linkedin_url: String,
}

impl Person {
}

/// What a search found, as the API returns it.
#[derive(Serialize, FromRow)]
pub struct Found {
    /// found, guessed, catch_all, not_found, suppressed, duplicate or failed, as on a lead's email_search. A batch's person is
    /// pending until searched.
    pub status: String,
    pub email: Option<String>,
    /// verified, or found when a finder had it and no verifier confirmed it.
    pub email_status: Option<String>,
    /// The finder that found it, or the pattern a guess followed.
    pub source: String,
    pub note: String,
    /// A mobile in E.164, only when the project's "Find phone numbers too" is on.
    pub phone: Option<String>,
}

impl From<Outcome> for Found {
    fn from(o: Outcome) -> Found {
        Found {
            status: o.state.to_string(),
            email: o.email.as_ref().map(|(email, _)| email.clone()),
            email_status: o.email.map(|(_, status)| status.to_string()),
            source: o.source,
            note: o.note,
            phone: o.phone.map(|(phone, _)| phone),
        }
    }
}

/// Searches `person`, checked, with the project's waterfall. The caller has claimed the search.
pub async fn find(state: &AppState, project_id: Uuid, person: &Person) -> Found {
    let lead = waterfall::unsaved_lead(project_id, &person.first_name, &person.last_name, &person.company_domain, &person.linkedin_url);
    match waterfall::search(state, &lead).await {
        Ok(outcome) => outcome.into(),
        Err(e) => Outcome::ended("failed", format!("{e:#}")).into(),
    }
}

pub fn spawn_worker(state: AppState) {
    tokio::spawn(async move {
        loop {
            if let Err(e) = tick(&state).await {
                tracing::error!(error = ?e, "email lookups failed");
            }
            let _ = tokio::time::timeout(Duration::from_secs(60), WAKE.notified()).await;
        }
    });
}

/// Searches the waiting people of every organization, oldest batch first, as many as its hour has room for.
pub async fn tick(state: &AppState) -> anyhow::Result<()> {
    sqlx::query("delete from email_lookup_batches where created_at < now() - interval '30 days'").execute(&state.db).await?;
    let orgs: Vec<Uuid> = sqlx::query_scalar("select distinct org_id from email_lookup_batches where finished_at is null").fetch_all(&state.db).await?;
    for org in orgs {
        if let Err(e) = search_org(state, org).await {
            tracing::error!(error = ?e, %org, "email lookups failed for an organization");
        }
    }
    Ok(())
}

#[derive(FromRow)]
struct Waiting {
    batch_id: Uuid,
    position: i32,
    project_id: Uuid,
    #[sqlx(flatten)]
    person: Person,
}

async fn search_org(state: &AppState, org_id: Uuid) -> anyhow::Result<()> {
    // Held for the round, so a second backend on the database skips this organization instead of searching its people twice.
    let mut lock = state.db.begin().await?;
    let owned: bool = sqlx::query_scalar("select pg_try_advisory_xact_lock(hashtextextended('email-lookups:' || $1::text, 0))")
        .bind(org_id)
        .fetch_one(&mut *lock)
        .await?;
    if !owned {
        return Ok(());
    }
    let mut waiting: Vec<Waiting> = sqlx::query_as(
        "select l.batch_id, l.position, b.project_id, l.first_name, l.last_name, l.company_domain, l.linkedin_url
         from email_lookups l join email_lookup_batches b on b.id = l.batch_id
         where b.org_id = $1 and b.finished_at is null and l.result is null order by b.created_at, l.batch_id, l.position limit $2",
    )
    .bind(org_id)
    .bind(waterfall::HOURLY)
    .fetch_all(&state.db)
    .await?;
    if !waiting.is_empty() {
        // Spent for the hour: the next tick tries again.
        let Ok(room) = waterfall::claim(&state.db, org_id, waterfall::HOURLY, waiting.len() as i64).await? else { return Ok(()) };
        waiting.truncate(room as usize);
        let search = |w: Waiting| async move {
            let found = find(state, w.project_id, &w.person).await;
            (found, w)
        };
        let mut done = stream::iter(waiting).map(search).buffer_unordered(PARALLEL);
        while let Some((found, w)) = done.next().await {
            if let Err(e) = save(&state.db, &w, &found).await {
                tracing::error!(error = ?e, batch = %w.batch_id, "could not save an email lookup");
            }
        }
    }
    sqlx::query(
        "update email_lookup_batches b set finished_at = now() where b.org_id = $1 and b.finished_at is null
           and not exists (select 1 from email_lookups l where l.batch_id = b.id and l.result is null)",
    )
    .bind(org_id)
    .execute(&state.db)
    .await?;
    Ok(())
}

async fn save(db: &PgPool, w: &Waiting, found: &Found) -> sqlx::Result<()> {
    sqlx::query(
        "update email_lookups set result = $3, email = $4, email_status = $5, source = $6, note = $7, phone = $8, searched_at = now()
         where batch_id = $1 and position = $2",
    )
    .bind(w.batch_id)
    .bind(w.position)
    .bind(&found.status)
    .bind(&found.email)
    .bind(&found.email_status)
    .bind(&found.source)
    .bind(&found.note)
    .bind(&found.phone)
    .execute(db)
    .await?;
    Ok(())
}
