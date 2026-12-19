//! Independent, stateless local fixture. No schema or tester imports.
use axum::{Json, Router, http::StatusCode, routing::post};
use serde_json::{Value, json};

async fn check(Json(body): Json<Value>) -> (StatusCode, Json<Value>) {
    match (body["start"].as_i64(), body["end"].as_i64()) {
        (Some(start), Some(end))
            if body.as_object().is_some_and(|o| o.len() == 2)
                && 0 <= start
                && start < end
                && end <= 10 =>
        {
            (StatusCode::OK, Json(json!({"width":end-start})))
        }
        _ => (
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({"error":"invalid range"})),
        ),
    }
}

pub fn router() -> Router {
    Router::new().route("/ranges", post(check))
}
