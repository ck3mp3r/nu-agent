use axum::{extract::State, http::StatusCode, response::IntoResponse};

use super::super::AppState;

/// Readiness probe: 200 once the boot sequence announced readiness, 503 before.
///
/// Liveness is `/health`, which answers the moment the listener accepts; this
/// route answers the moment the harness can serve a peer task.
pub(crate) async fn handle_ready(State(state): State<AppState>) -> impl IntoResponse {
    if state.readiness.is_ready() {
        (StatusCode::OK, "ready")
    } else {
        (StatusCode::SERVICE_UNAVAILABLE, "not ready")
    }
}
