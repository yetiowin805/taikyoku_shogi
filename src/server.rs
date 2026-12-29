//! Local HTTP API for the GUI workbench.
use crate::debug_tool::DebugTool;
use crate::session_api::CommandResult;
use axum::{
    extract::{Query, Request, State},
    http::{header, StatusCode, Uri},
    middleware::{self, Next},
    response::{IntoResponse, Json, Response},
    routing::{get, post},
    Router,
};
use serde::{Deserialize, Serialize};
use std::net::SocketAddr;
use std::path::{Component, Path, PathBuf};
use std::sync::{
    atomic::{AtomicBool, AtomicU64, Ordering},
    Arc, Mutex as StdMutex,
};
use std::time::Instant;
use tokio::sync::Mutex;
use tower_http::services::{ServeDir, ServeFile};

pub struct ServerState {
    tool: Mutex<DebugTool>,
    analysis: Mutex<Option<AnalysisJob>>,
    next_analysis_id: AtomicU64,
}

pub type AppState = Arc<ServerState>;

#[derive(Clone)]
struct AnalysisJob {
    id: u64,
    cancel: Arc<AtomicBool>,
    view: Arc<StdMutex<AnalysisView>>,
}

#[derive(Clone, Serialize)]
pub struct AnalysisView {
    pub ok: bool,
    pub job_id: u64,
    pub running: bool,
    pub message: String,
    pub elapsed_ms: u64,
    pub search: Option<crate::search::SearchInfo>,
}

#[derive(Deserialize)]
pub struct LoadBody {
    pub filename: String,
}

#[derive(Deserialize)]
pub struct GotoBody {
    pub ply: usize,
}

#[derive(Deserialize)]
pub struct StepBody {
    #[serde(default = "default_one")]
    pub n: usize,
}

fn default_one() -> usize {
    1
}

#[derive(Deserialize)]
pub struct MovesQuery {
    pub file: Option<u8>,
    pub rank: Option<u8>,
    /// Only return moves on success when the client already has a board.
    #[serde(default)]
    pub compact: bool,
}

#[derive(Deserialize)]
pub struct MoveBody {
    pub from_file: u8,
    pub from_rank: u8,
    pub to_file: u8,
    pub to_rank: u8,
    pub promote: Option<bool>,
    pub path_index: Option<usize>,
    /// Two-step intermediate, in shogi coordinates.
    #[serde(default)]
    pub via_file: Option<u8>,
    #[serde(default)]
    pub via_rank: Option<u8>,
    /// When set, ignore two-step moves and keep a direct from→to move.
    #[serde(default)]
    pub direct: bool,
}

#[derive(Deserialize)]
pub struct AgentBody {
    #[serde(default = "default_mi")]
    pub agent: String,
    pub depth: Option<u32>,
    pub model: Option<String>,
    pub max_time_ms: Option<u64>,
    pub quiescence_depth: Option<u32>,
    pub cpu_percent: Option<u8>,
}

fn default_mi() -> String {
    "mi".to_string()
}

impl AgentBody {
    fn options(&self) -> crate::player::AgentOptions {
        crate::player::AgentOptions {
            depth: self.depth,
            model: self.model.clone(),
            max_time_ms: self.max_time_ms,
            quiescence_depth: self.quiescence_depth,
            cpu_percent: self.cpu_percent,
            cancel: None,
        }
    }
}

#[derive(Deserialize)]
pub struct AnalysisQuery {
    pub job_id: u64,
}

#[derive(Deserialize)]
pub struct AnalysisStopBody {
    pub job_id: u64,
}

#[derive(Deserialize)]
pub struct SaveBody {
    pub filename: Option<String>,
}

impl ServerState {
    // Lock the position before the job slot. Registration must not interleave
    // with a move between reading its position and publishing its cancel flag.
    async fn changing_position(&self) -> tokio::sync::MutexGuard<'_, DebugTool> {
        let tool = self.tool.lock().await;
        if let Some(job) = self.analysis.lock().await.as_ref() {
            job.cancel.store(true, Ordering::Relaxed);
        }
        tool
    }

    async fn begin_analysis(&self) -> Result<(crate::game_state::GameState, AnalysisJob), String> {
        let tool = self.tool.lock().await;
        tool.require_current_rules()?;
        let job_id = self.next_analysis_id.fetch_add(1, Ordering::Relaxed);
        let job = AnalysisJob {
            id: job_id,
            cancel: Arc::new(AtomicBool::new(false)),
            view: Arc::new(StdMutex::new(AnalysisView {
                ok: true,
                job_id,
                running: true,
                message: "Loading engine…".into(),
                elapsed_ms: 0,
                search: None,
            })),
        };
        if let Some(previous) = self.analysis.lock().await.replace(job.clone()) {
            previous.cancel.store(true, Ordering::Relaxed);
        }
        Ok((tool.game_state_ref().clone(), job))
    }
}

async fn api_state(State(state): State<AppState>) -> Json<CommandResult> {
    let tool = state.tool.lock().await;
    Json(tool.ok_result_with_record("ok"))
}

async fn api_new(State(state): State<AppState>) -> Json<CommandResult> {
    let mut tool = state.changing_position().await;
    tool.new_game();
    Json(tool.ok_result("New game started"))
}

async fn api_list(State(state): State<AppState>) -> impl IntoResponse {
    let tool = state.tool.lock().await;
    match tool.list_games_pub() {
        Ok(games) => (
            StatusCode::OK,
            Json(serde_json::json!({ "ok": true, "games": games })),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "ok": false, "message": e })),
        )
            .into_response(),
    }
}

async fn api_load(
    State(state): State<AppState>,
    Json(body): Json<LoadBody>,
) -> Json<CommandResult> {
    let mut tool = state.changing_position().await;
    match tool.load_game(&body.filename) {
        Ok(()) => Json(tool.ok_result_with_record(format!("Loaded {}", body.filename))),
        Err(e) => Json(tool.err_result(e)),
    }
}

async fn api_goto(
    State(state): State<AppState>,
    Json(body): Json<GotoBody>,
) -> Json<CommandResult> {
    let mut tool = state.changing_position().await;
    match tool.goto_move(body.ply) {
        Ok(()) => Json(tool.ok_result(format!("At ply {}", body.ply))),
        Err(e) => Json(tool.err_result(e)),
    }
}

async fn api_forward(
    State(state): State<AppState>,
    Json(body): Json<StepBody>,
) -> Json<CommandResult> {
    let mut tool = state.changing_position().await;
    match tool.forward(body.n) {
        Ok(()) => Json(tool.ok_result(format!("Forward {}", body.n))),
        Err(e) => Json(tool.err_result(e)),
    }
}

async fn api_back(
    State(state): State<AppState>,
    Json(body): Json<StepBody>,
) -> Json<CommandResult> {
    let mut tool = state.changing_position().await;
    match tool.back(body.n) {
        Ok(()) => Json(tool.ok_result(format!("Back {}", body.n))),
        Err(e) => Json(tool.err_result(e)),
    }
}

#[derive(Serialize)]
struct MoveList {
    ok: bool,
    message: String,
    moves: Vec<crate::session_api::MoveDto>,
}

async fn api_moves(
    State(state): State<AppState>,
    Query(q): Query<MovesQuery>,
) -> axum::response::Response {
    let tool = state.tool.lock().await;
    let moves = match (q.file, q.rank) {
        (Some(f), Some(r)) => tool.legal_moves_dto(Some((f, r))),
        (None, None) => tool.legal_moves_dto(None),
        _ => Err("Provide both file and rank, or neither".into()),
    };
    let result = match moves {
        Ok(moves) => {
            let message = format!("{} legal moves", moves.len());
            if q.compact {
                // A snapshot recomputes the move count for the entire board.
                drop(tool);
                return Json(MoveList {
                    ok: true,
                    message,
                    moves,
                })
                .into_response();
            }
            tool.ok_result_with_moves(message, moves)
        }
        Err(e) => tool.err_result(e),
    };
    drop(tool);
    Json(result).into_response()
}

#[tokio::test]
async fn compact_move_selection_preserves_moves_and_default_error_contract() {
    async fn request(state: &AppState, params: &str) -> serde_json::Value {
        let uri = format!("/api/moves?{params}").parse().unwrap();
        let query = Query::<MovesQuery>::try_from_uri(&uri).unwrap();
        let response = api_moves(State(state.clone()), query).await;
        assert_eq!(response.status(), StatusCode::OK);
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        serde_json::from_slice(&bytes).unwrap()
    }

    let tool = DebugTool::new();
    let mv = tool.legal_moves_dto(None).unwrap().remove(0);
    let state = Arc::new(ServerState {
        tool: Mutex::new(tool),
        analysis: Mutex::new(None),
        next_analysis_id: AtomicU64::new(1),
    });
    let params = format!("file={}&rank={}", mv.from_file, mv.from_rank);
    let full = request(&state, &params).await;
    let small = request(&state, &format!("{params}&compact=true")).await;
    assert!(full["snapshot"]["pieces"].is_array());
    assert_eq!(full.get("eval_series"), Some(&serde_json::Value::Null));
    assert!(full.get("move_record").is_none() && full.get("search").is_none());
    assert!(!full["moves"].as_array().unwrap().is_empty());
    for key in ["ok", "message", "moves"] {
        assert_eq!(small[key], full[key]);
    }
    assert!(small.get("snapshot").is_none());
    assert!(small.get("eval_series").is_none());
    let invalid = request(&state, "file=1&compact=true").await;
    assert_eq!(invalid["ok"], false);
    assert_eq!(invalid["snapshot"], full["snapshot"]);
    assert_eq!(invalid.get("moves"), Some(&serde_json::Value::Null));
    assert_eq!(invalid, request(&state, "file=1").await);
}

async fn api_move(
    State(state): State<AppState>,
    Json(body): Json<MoveBody>,
) -> Json<CommandResult> {
    let mut tool = state.changing_position().await;
    let via = match (body.via_file, body.via_rank) {
        (Some(file), Some(rank)) => Some((file, rank)),
        (None, None) => None,
        _ => {
            return Json(tool.err_result("Provide both via_file and via_rank, or neither"));
        }
    };
    match tool.apply_human_move(
        (body.from_file, body.from_rank),
        (body.to_file, body.to_rank),
        body.promote,
        body.path_index,
        via,
        body.direct,
    ) {
        Ok(msg) => Json(tool.ok_result(msg)),
        Err(e) => Json(tool.err_result(e)),
    }
}

async fn api_suggest(
    State(state): State<AppState>,
    Json(body): Json<AgentBody>,
) -> Json<CommandResult> {
    let tool = state.tool.lock().await;
    // A search can take seconds. Let the runtime serve other requests meanwhile.
    let result = tokio::task::block_in_place(|| {
        tool.suggest_agent_with_options(&body.agent, &body.options())
    });
    match result {
        Ok((msg, Some(search))) => Json(tool.ok_result_with_search(msg, search)),
        Ok((msg, None)) => Json(tool.ok_result(msg)),
        Err(e) => Json(tool.err_result(e)),
    }
}

async fn api_play_agent(
    State(state): State<AppState>,
    Json(body): Json<AgentBody>,
) -> Json<CommandResult> {
    let mut tool = state.changing_position().await;
    let result =
        tokio::task::block_in_place(|| tool.play_agent_with_options(&body.agent, &body.options()));
    match result {
        Ok((msg, Some(search))) => Json(tool.ok_result_with_search(msg, search)),
        Ok((msg, None)) => Json(tool.ok_result(msg)),
        Err(e) => Json(tool.err_result(e)),
    }
}

async fn api_list_models() -> impl IntoResponse {
    match crate::eval::list_model_files("models") {
        Ok(models) => (
            StatusCode::OK,
            Json(serde_json::json!({ "ok": true, "models": models })),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "ok": false, "message": e })),
        )
            .into_response(),
    }
}

async fn api_save(
    State(state): State<AppState>,
    Json(body): Json<SaveBody>,
) -> Json<CommandResult> {
    let tool = state.tool.lock().await;
    let saved = body
        .filename
        .as_deref()
        .map(library_name)
        .transpose()
        .and_then(|name| tool.save_current(name.as_deref()));
    match saved {
        Ok(msg) => Json(tool.ok_result(msg)),
        Err(e) => Json(tool.err_result(e)),
    }
}

async fn api_analysis_start(
    State(state): State<AppState>,
    Json(body): Json<AgentBody>,
) -> impl IntoResponse {
    let (
        game_state,
        AnalysisJob {
            id: job_id,
            cancel,
            view,
        },
    ) = match state.begin_analysis().await {
        Ok(job) => job,
        Err(message) => {
            return (
                StatusCode::CONFLICT,
                Json(serde_json::json!({"ok":false,"message":message})),
            )
        }
    };
    let side = match game_state.get_current_turn() {
        crate::piece::Color::Black => "Black",
        crate::piece::Color::White => "White",
    };
    let mut options = body.options();
    options.cancel = Some(Arc::clone(&cancel));
    tokio::task::spawn_blocking(move || {
        let started = Instant::now();
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let player = match crate::alphabeta_player::AlphaBetaPlayer::from_options(&options) {
                Ok(player) => player,
                Err(error) => {
                    let mut current = view.lock().unwrap_or_else(|e| e.into_inner());
                    current.ok = false;
                    current.running = false;
                    current.message = error;
                    return;
                }
            };
            let search_started = Instant::now();
            let weights = player.weights();
            let config = player.config();
            let requested_depth = config.depth;
            let mut progress =
                |depth,
                 score,
                 best_move: &crate::game_state::Move,
                 nodes,
                 root_lines: &[(crate::game_state::Move, i32)]| {
                    let search = crate::search::search_info_from_iteration(
                        "ab",
                        side,
                        &game_state,
                        weights,
                        requested_depth,
                        depth,
                        score,
                        best_move,
                        nodes,
                        root_lines,
                    );
                    let mut current = view.lock().unwrap_or_else(|e| e.into_inner());
                    current.elapsed_ms = search_started.elapsed().as_millis() as u64;
                    current.message = format!("Depth {depth} complete · deepening");
                    current.search = Some(search);
                };
            let result = player.search_with_progress(&game_state, config, &mut progress);
            if cancel.load(Ordering::Relaxed) {
                let mut current = view.lock().unwrap_or_else(|e| e.into_inner());
                current.running = false;
                current.message = "Analysis paused".into();
                current.elapsed_ms = search_started.elapsed().as_millis() as u64;
                return;
            }
            let final_search = crate::search::search_info_for_display(
                "ab",
                side,
                &game_state,
                requested_depth,
                &result,
            );
            let mut current = view.lock().unwrap_or_else(|e| e.into_inner());
            current.running = false;
            current.elapsed_ms = search_started.elapsed().as_millis() as u64;
            current.message = format!("Depth {} complete", final_search.depth);
            current.search = Some(final_search);
        }));
        if outcome.is_err() {
            let mut current = view.lock().unwrap_or_else(|e| e.into_inner());
            current.ok = false;
            current.running = false;
            current.elapsed_ms = started.elapsed().as_millis() as u64;
            current.message = "Engine analysis failed while loading or searching".into();
        }
    });

    (
        StatusCode::ACCEPTED,
        Json(serde_json::json!({ "ok": true, "job_id": job_id })),
    )
}

async fn api_analysis_state(
    State(state): State<AppState>,
    Query(query): Query<AnalysisQuery>,
) -> impl IntoResponse {
    let analysis = state.analysis.lock().await;
    let Some(job) = analysis.as_ref().filter(|job| job.id == query.job_id) else {
        return (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({ "ok": false, "message": "Analysis job not found" })),
        )
            .into_response();
    };
    let view = job.view.lock().unwrap_or_else(|e| e.into_inner()).clone();
    (StatusCode::OK, Json(serde_json::json!(view))).into_response()
}

async fn api_analysis_stop(
    State(state): State<AppState>,
    Json(body): Json<AnalysisStopBody>,
) -> impl IntoResponse {
    let analysis = state.analysis.lock().await;
    let Some(job) = analysis.as_ref().filter(|job| job.id == body.job_id) else {
        return (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({ "ok": false, "message": "Analysis job not found" })),
        )
            .into_response();
    };
    job.cancel.store(true, Ordering::Relaxed);
    let mut view = job.view.lock().unwrap_or_else(|e| e.into_inner());
    view.running = false;
    view.message = "Stopping analysis…".into();
    (
        StatusCode::OK,
        Json(serde_json::json!({ "ok": true, "job_id": body.job_id })),
    )
        .into_response()
}

/// Read `data/run/status.json` written by `worker daemon` (or 404 if absent).
async fn api_training_status() -> impl IntoResponse {
    let path = crate::training::paths::status_path();
    match crate::training::run_status::RunStatus::load_path(&path) {
        Ok(status) => (
            StatusCode::OK,
            Json(serde_json::json!({ "ok": true, "status": status })),
        )
            .into_response(),
        Err(e) => {
            let missing = !path.exists();
            let code = if missing {
                StatusCode::NOT_FOUND
            } else {
                StatusCode::INTERNAL_SERVER_ERROR
            };
            (
                code,
                Json(serde_json::json!({
                    "ok": false,
                    "message": e,
                    "path": path.display().to_string(),
                })),
            )
                .into_response()
        }
    }
}

/// Web pages from other sites must not drive this unauthenticated local API.
/// Browsers name the calling page in `Origin`; the workbench is always opened
/// on this machine, directly, through Vite or through an SSH tunnel.
async fn reject_other_sites(request: Request, next: Next) -> Response {
    let foreign = request
        .headers()
        .get(header::ORIGIN)
        .is_some_and(|origin| !origin.to_str().is_ok_and(is_loopback_origin));
    if foreign {
        return (
            StatusCode::FORBIDDEN,
            Json(
                serde_json::json!({ "ok": false, "message": "Request from another site refused" }),
            ),
        )
            .into_response();
    }
    next.run(request).await
}

fn is_loopback_origin(origin: &str) -> bool {
    origin
        .parse::<Uri>()
        .is_ok_and(|uri| matches!(uri.host(), Some("localhost" | "127.0.0.1" | "[::1]")))
}

/// Name inside the game library, or an error for a path that would leave it.
fn library_name(filename: &str) -> Result<String, String> {
    let name = filename.strip_prefix("games/").unwrap_or(filename);
    let inside = !name.is_empty()
        && !name.contains('\\')
        && Path::new(name)
            .components()
            .all(|part| matches!(part, Component::Normal(_)));
    if inside {
        Ok(format!("games/{name}"))
    } else {
        Err(format!("Not a name inside the games folder: {filename}"))
    }
}

pub fn app_router(state: AppState, static_dir: Option<PathBuf>) -> Router {
    let api = Router::new()
        .route("/state", get(api_state))
        .route("/new", post(api_new))
        .route("/list", get(api_list))
        .route("/load", post(api_load))
        .route("/goto", post(api_goto))
        .route("/forward", post(api_forward))
        .route("/back", post(api_back))
        .route("/moves", get(api_moves))
        .route("/move", post(api_move))
        .route("/suggest", post(api_suggest))
        .route("/play", post(api_play_agent))
        .route("/analysis/start", post(api_analysis_start))
        .route("/analysis/state", get(api_analysis_state))
        .route("/analysis/stop", post(api_analysis_stop))
        .route("/save", post(api_save))
        .route("/models", get(api_list_models))
        .route("/training/status", get(api_training_status))
        .with_state(state);

    let api = api.layer(middleware::from_fn(reject_other_sites));
    let mut router = Router::new().nest("/api", api);

    if let Some(dir) = static_dir {
        if dir.exists() {
            let index = dir.join("index.html");
            router = router
                .fallback_service(ServeDir::new(dir).not_found_service(ServeFile::new(index)));
        }
    }

    router
}

pub async fn serve(addr: SocketAddr, static_dir: Option<PathBuf>) -> Result<(), String> {
    let state: AppState = Arc::new(ServerState {
        tool: Mutex::new(DebugTool::new()),
        analysis: Mutex::new(None),
        next_analysis_id: AtomicU64::new(1),
    });
    let app = app_router(state, static_dir);
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .map_err(|e| format!("bind {}: {}", addr, e))?;
    println!("Taikyoku GUI server listening on http://{}", addr);
    axum::serve(listener, app)
        .await
        .map_err(|e| format!("server error: {}", e))?;
    Ok(())
}

#[cfg(test)]
mod access_tests {
    use super::*;

    #[test]
    fn only_pages_on_this_machine_may_call_the_api() {
        for origin in [
            "http://localhost:5173",
            "http://127.0.0.1:3000",
            "http://[::1]:3000",
        ] {
            assert!(is_loopback_origin(origin), "{origin}");
        }
        for origin in [
            "https://example.com",
            "http://localhost.example.com",
            "http://127.0.0.1.example.com:3000",
            "null",
            "",
        ] {
            assert!(!is_loopback_origin(origin), "{origin}");
        }
    }

    #[test]
    fn saves_stay_inside_the_games_folder() {
        for (name, expected) in [
            ("mine.json", "games/mine.json"),
            ("games/mine.json", "games/mine.json"),
            ("folder/mine.json", "games/folder/mine.json"),
        ] {
            assert_eq!(library_name(name).unwrap(), expected);
        }
        for name in [
            "",
            "..",
            "../mine.json",
            "./../../mine.json",
            "games/../models/ab-seed.json",
            "games//etc/passwd",
            "/etc/passwd",
            "folder/../../mine.json",
            "..\\mine.json",
        ] {
            assert!(library_name(name).is_err(), "{name}");
        }
    }
}

#[cfg(test)]
mod analysis_tests {
    use super::*;

    #[tokio::test]
    async fn concurrent_starts_and_position_changes_cancel_the_preceding_job() {
        let state = Arc::new(ServerState {
            tool: Mutex::new(DebugTool::new()),
            analysis: Mutex::new(None),
            next_analysis_id: AtomicU64::new(1),
        });

        // Queue both requests on the same position without spawning a search.
        let held = state.tool.lock().await;
        let (a, b, ()) = tokio::join!(
            biased;
            state.begin_analysis(),
            state.begin_analysis(),
            async { drop(held) }
        );
        let (_, a) = a.unwrap();
        let (_, b) = b.unwrap();
        assert!(a.cancel.load(Ordering::Relaxed));
        assert!(!b.cancel.load(Ordering::Relaxed));
        assert_eq!(state.analysis.lock().await.as_ref().unwrap().id, b.id);

        let stale = api_analysis_stop(
            State(state.clone()),
            Json(AnalysisStopBody { job_id: a.id }),
        )
        .await;
        assert_eq!(stale.into_response().status(), StatusCode::NOT_FOUND);
        assert!(!b.cancel.load(Ordering::Relaxed));

        let mut tool = state.changing_position().await;
        assert!(b.cancel.load(Ordering::Relaxed));
        let mv = tool.game_state_ref().generate_legal_moves().pop().unwrap();
        tool.apply_live_move_pub(mv).unwrap();
        drop(tool);
        let (position, fresh) = state.begin_analysis().await.unwrap();
        assert_eq!(position.get_current_turn(), crate::piece::Color::White);
        assert!(!fresh.cancel.load(Ordering::Relaxed));
    }
}
