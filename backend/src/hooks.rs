//! Remembers how the calls to a project's saved integrations went (email finder, verifier, BCC address), so the
//! integrations page can show a broken one.

use uuid::Uuid;

#[derive(Clone, Copy)]
pub enum Alert {
    /// Matched on verifier_key_enc.
    Verifier,
    /// Matched on project_finders.key_enc.
    Finder,
    /// Matched on bcc_email, the address the copy went to.
    Bcc,
}

/// Saves how an alert went: the error on failure, nothing on success.
/// Matching on the key or address keeps a slow call with an old value from marking one that was saved since.
pub async fn record(db: &sqlx::PgPool, project_id: Uuid, alert: Alert, url: &str, result: &anyhow::Result<()>) {
    // The names are fixed strings, never user input.
    let (prefix, column) = match alert {
        Alert::Finder => return record_row(db, "project_finders", "key_enc", project_id, url, result).await,
        Alert::Verifier => ("verifier", "verifier_key_enc"),
        Alert::Bcc => ("bcc", "bcc_email"),
    };
    let sql = format!(
        "update project_settings set {prefix}_error = $3, {prefix}_failed_at = case when $3::text is null then null else now() end
         where project_id = $1 and {column} = $2"
    );
    let error = result.as_ref().err().map(|e| format!("{e:#}").chars().take(500).collect::<String>());
    if let Err(e) = sqlx::query(&sql).bind(project_id).bind(url).bind(error).execute(db).await {
        tracing::warn!(error = %e, "couldn't save the alert outcome");
    }
}

/// A row of a table with its own error and failed_at, matched on `column`. Both are fixed names, never user input.
async fn record_row(db: &sqlx::PgPool, table: &str, column: &str, project_id: Uuid, url: &str, result: &anyhow::Result<()>) {
    let error = result.as_ref().err().map(|e| format!("{e:#}").chars().take(500).collect::<String>());
    let sql = format!("update {table} set error = $3, failed_at = case when $3::text is null then null else now() end where project_id = $1 and {column} = $2");
    if let Err(e) = sqlx::query(&sql).bind(project_id).bind(url).bind(error).execute(db).await {
        tracing::warn!(error = %e, "couldn't save the alert outcome");
    }
}
