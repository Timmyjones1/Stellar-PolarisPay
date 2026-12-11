use crate::routes::{anchors, escrows, health, milestones};
use crate::state::AppState;
use axum::{routing::get, Router};

/// Builds the application router.
///
/// Transport layers such as CORS, tracing, and timeouts are applied by the
/// binary so tests can exercise handlers without unrelated middleware.
pub fn build_router(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health::health_check))
        .route("/metrics", get(health::metrics))
        .route("/api/v1/escrows", get(escrows::list_escrows))
        .route("/api/v1/escrows/:id", get(escrows::get_escrow))
        .route("/api/v1/escrows/:id/dispute", get(escrows::get_dispute))
        .route(
            "/api/v1/escrows/:id/milestones",
            get(milestones::list_milestones),
        )
        .route("/api/v1/anchors/quote", get(anchors::get_offramp_quote))
        .with_state(state)
}
