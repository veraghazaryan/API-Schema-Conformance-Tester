use axum::{Json, Router, http::StatusCode, routing::post};
use serde_json::{Value, json};

pub fn router() -> Router {
    Router::new().route("/tickets", post(ticket))
}

async fn ticket(Json(v): Json<Value>) -> (StatusCode, Json<Value>) {
    let reject = (
        StatusCode::UNPROCESSABLE_ENTITY,
        Json(json!({"error":"invalid"})),
    );
    let (Some(name), Some(n)) = (v["name"].as_str(), v["count"].as_i64()) else {
        return reject;
    };
    // Three deliberate, deterministic defects for the classroom experiment.
    if n > 5 {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({"error":"simulated"})),
        );
    }
    if n < 1 {
        return reject;
    }
    let ok = if name.chars().count() > 8 {
        json!("yes")
    } else {
        json!(true)
    };
    // An empty name is accidentally accepted.
    (StatusCode::OK, Json(json!({"ok":ok})))
}
