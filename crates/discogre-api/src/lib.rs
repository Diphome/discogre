use axum::{Router, routing::get};

pub fn router() -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/status", get(status))
}

async fn health() -> &'static str {
    "ok"
}

async fn status() -> &'static str {
    "{\"stage\": \"idle\"}"
}
