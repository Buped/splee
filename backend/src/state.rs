use std::sync::Arc;

use sqlx::PgPool;
use tokio::sync::broadcast;

use crate::config::Config;
use crate::models::AgentEvent;

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub cfg: Arc<Config>,
    /// Every agent event is persisted first, then broadcast here so SSE handlers can push it live.
    pub events: broadcast::Sender<AgentEvent>,
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A state over `db` with a test config: nothing sent, no agents, every API URL empty.
    pub(crate) fn state(db: PgPool) -> AppState {
        let cfg = Config {
            app_secret: String::new(),
            public_url: "http://localhost:3349".into(),
            unsubscribe_url: "http://localhost:3349".into(),
            ..Config::test()
        };
        AppState { db, cfg: Arc::new(cfg), events: broadcast::channel(16).0 }
    }
}
