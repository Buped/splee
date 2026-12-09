use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::get;
use axum::{Json, Router};
use serde_json::{Value, json};

use crate::state::AppState;

pub mod auth;
mod attachments;
mod playbook;
pub mod linkedin;
pub(crate) mod finders;
mod saved_replies;
mod research;
mod tracking;
pub mod org;
pub mod projects;
pub mod competitors;
pub mod segments;
pub mod leads;
pub mod emails;
pub mod inbox;
pub mod mailboxes;
pub mod settings;
pub mod materials;
pub mod imports;
pub mod suppression_lists;
pub mod dedup_lists;
pub mod suppressions;
pub(crate) mod analytics;
pub mod stats;
pub mod runs;
pub mod unsubscribe;
mod variants;
mod my_copy;
mod util_csv;
pub mod util_input;
pub(crate) mod util_lead_import;
mod util_pagination;
mod util_scope;
mod util_sheet;
mod util_table;

pub fn router() -> Router<AppState> {
    Router::new()
        .merge(auth::router())
        .merge(org::router())
        .merge(projects::router())
        .merge(competitors::router())
        .merge(segments::router())
        .merge(leads::router())
        .merge(research::router())
        .merge(playbook::router())
        .merge(emails::router())
        .merge(inbox::router())
        .merge(attachments::router())
        .merge(saved_replies::router())
        .merge(linkedin::router())
        .merge(mailboxes::router())
        .merge(settings::router())
        .merge(materials::router())
        .merge(imports::router())
        .merge(suppressions::router())
        .merge(suppression_lists::router())
        .merge(dedup_lists::router())
        .merge(stats::router())
        .merge(analytics::router())
        .merge(runs::router())
        .merge(unsubscribe::router())
        .merge(tracking::router())
        .merge(variants::router())
        .merge(my_copy::router())
        .merge(finders::router())
        .route("/health", get(health))
}

/// For uptime checks. Through the frontend's /api proxy it covers the frontend, the API and Postgres.
async fn health(State(state): State<AppState>) -> Result<Json<Value>, StatusCode> {
    // A database that stops answering would otherwise hold this for the pool's 30 s acquire timeout.
    let ping = tokio::time::timeout(std::time::Duration::from_secs(5), sqlx::query("select 1").execute(&state.db)).await;
    if !matches!(ping, Ok(Ok(_))) {
        return Err(StatusCode::SERVICE_UNAVAILABLE);
    }
    Ok(Json(json!({ "ok": true })))
}

#[cfg(test)]
mod tests {
    // axum panics on overlapping routes while building the router, which used to crash the API on boot.
    #[test]
    fn router_builds() {
        let _ = super::router();
    }
}
