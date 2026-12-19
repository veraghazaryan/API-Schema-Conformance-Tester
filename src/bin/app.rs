//! Browser adapter for embedded fixtures. Assets and contracts never come from filesystem paths supplied by clients.
use api_schema_tester::lab::{Config, embedded};
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Request, State},
    http::{HeaderValue, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde_json::{Value, json};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicU32, Ordering},
};
use tokio::task::AbortHandle;

#[derive(Default)]
struct Job {
    task: Option<AbortHandle>,
    completed: Arc<AtomicU32>,
    state: Value,
}
type Shared = Arc<Mutex<Job>>;
type Failure = (StatusCode, String);

async fn start(
    State(shared): State<Shared>,
    Json(config): Json<Config>,
) -> Result<Json<Value>, Failure> {
    let mut job = shared.lock().unwrap();
    if job.task.is_some() {
        return Err((StatusCode::CONFLICT, "A run is already active".into()));
    }
    let (contract, opt) = config
        .prepare()
        .map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;
    let progress = Arc::new(AtomicU32::new(0));
    job.completed = progress.clone();
    job.state = json!({"state":"running","total":opt.cases});
    let owner = shared.clone();
    job.task = Some(
        tokio::spawn(async move {
            let model =
                serde_json::to_value(contract.select(opt.strategy, opt.extended, opt.pairs))
                    .unwrap();
            let result = embedded(contract, &opt, config.correct, Some(progress.clone())).await;
            let mut job = owner.lock().unwrap();
            if Arc::ptr_eq(&progress, &job.completed) {
                job.task = None;
                job.state = match result {
                    Ok(report) => json!({"state":"complete","report":report,"model":model}),
                    Err(e) => json!({"state":"error","message":e.to_string()}),
                };
            }
        })
        .abort_handle(),
    );
    Ok(Json(job.state.clone()))
}
async fn status(State(shared): State<Shared>) -> Json<Value> {
    let job = shared.lock().unwrap();
    let mut state = job.state.clone();
    state["completed"] = json!(job.completed.load(Ordering::Relaxed));
    Json(state)
}
async fn stop(State(shared): State<Shared>) -> Json<Value> {
    let mut job = shared.lock().unwrap();
    if let Some(handle) = job.task.take() {
        handle.abort();
        *job = Job {
            state: json!({"state":"stopped"}),
            ..Default::default()
        };
    }
    Json(job.state.clone())
}
fn router(host: String) -> Router {
    let state = Arc::new(Mutex::new(Job {
        state: json!({"state":"idle"}),
        ..Default::default()
    }));
    Router::new()
        .route("/",get(|| async { axum::response::Html(include_str!("../../dashboard/index.html")) }))
        .route("/style.css",get(asset("text/css",include_str!("../../dashboard/style.css"))))
        .route("/demo.js",get(asset("text/javascript",include_str!("../../dashboard/demo.js"))))
        .route("/app.js",get(asset("text/javascript",include_str!("../../dashboard/app.js"))))
        .route("/lab.js",get(asset("text/javascript",include_str!("../../dashboard/lab.js"))))
        .route("/api/specs",get(||async{
            Json(json!({"tickets":include_str!("../../demo.yaml"),"ranges":include_str!("../../ranges.yaml")}))
        }))
        .route("/api/reference",get(asset("application/json",include_str!("../../experiments/reference/results.json"))))
        .route("/api/run",post(start))
        .route("/api/status",get(status))
        .route("/api/stop",post(stop))
        .layer(DefaultBodyLimit::max(128*1024))
        .layer(middleware::from_fn_with_state(host,local_only))
        .with_state(state)
}
fn asset(
    mime: &'static str,
    content: &'static str,
) -> impl Fn() -> std::future::Ready<Response> + Clone {
    move || std::future::ready(([("content-type", mime)], content).into_response())
}
async fn local_only(State(host): State<String>, req: Request, next: Next) -> Response {
    let headers = req.headers();
    let expected = format!("http://{host}");
    let is_api = req.uri().path().starts_with("/api/");
    let same_origin = headers
        .get("origin")
        .is_some_and(|v| v == expected.as_str());
    if headers.get("host").is_none_or(|v| v != host.as_str())
        || (is_api
            && (headers.get("x-schema-lab").is_none_or(|v| v != "1")
                || (req.method() == "POST" && !same_origin)))
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    let mut res = next.run(req).await;
    res.headers_mut()
        .insert("cache-control", HeaderValue::from_static("no-store"));
    res.headers_mut()
        .insert("x-frame-options", HeaderValue::from_static("DENY"));
    res.headers_mut().insert(
        "x-content-type-options",
        HeaderValue::from_static("nosniff"),
    );
    res
}
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await?;
    let host = listener.local_addr()?.to_string();
    println!("http://{host}/");
    axum::serve(listener, router(host)).await?;
    Ok(())
}
