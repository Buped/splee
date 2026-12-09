mod ab_test;
mod agent;
mod auth;
mod config;
mod crypto;
mod directory;
mod email_lookups;
mod error;
mod events;
mod hooks;
mod language;
mod mail;
mod my_copy;
mod models;
mod monthly_cap;
mod ownership;
mod phone;
mod review_window;
mod routes;
mod send_state;
mod spam_words;
mod state;
mod text;
mod tracking;
mod verify;
mod waterfall;

use std::sync::Arc;

use axum::Router;
use sqlx::postgres::PgPoolOptions;
use tokio::sync::broadcast;
use tower_http::trace::TraceLayer;
use tracing_subscriber::EnvFilter;

use crate::config::Config;
use crate::state::AppState;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt().with_env_filter(EnvFilter::from_default_env()).init();

    let cfg = Config::from_env()?;
    let db = PgPoolOptions::new().max_connections(10).connect(&cfg.database_url).await?;
    sqlx::migrate!().run(&db).await?;

    let (events, _) = broadcast::channel(1024);
    let state = AppState {
        db,
        cfg: Arc::new(cfg.clone()),
        events,
    };

    agent::spawn_workers(state.clone());
    mail::spawn_workers(state.clone());
    waterfall::spawn_worker(state.clone());
    email_lookups::spawn_worker(state.clone());

    let app = Router::new()
        .nest("/api", routes::router())
        .layer(TraceLayer::new_for_http())
        .with_state(state);

    let listener = tokio::net::TcpListener::bind(&cfg.bind_addr).await?;
    tracing::info!("listening on {}", cfg.bind_addr);
    // ConnectInfo gives public routes the peer address for rate limiting.
    let server = axum::serve(listener, app.into_make_service_with_connect_info::<std::net::SocketAddr>());
    // Without this, SIGTERM ends the process on the spot and the `claude` processes of running agent calls live on,
    // still spending. Returning drops the runtime's tasks, and the vendored SDK spawns the CLI with kill_on_drop.
    // Not axum's graceful shutdown: it would wait for the SSE streams, which never end on their own.
    tokio::select! {
        served = server => served?,
        () = stop_signal() => tracing::info!("stopping"),
    }
    Ok(())
}

#[cfg(not(unix))]
async fn stop_signal() {
    // Windows has no SIGTERM: Ctrl+C (or the process being ended) stops the server.
    let _ = tokio::signal::ctrl_c().await;
}

#[cfg(unix)]
async fn stop_signal() {
    let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).expect("SIGTERM handler installs");
    tokio::select! {
        _ = tokio::signal::ctrl_c() => {}
        _ = term.recv() => {}
    }
}
