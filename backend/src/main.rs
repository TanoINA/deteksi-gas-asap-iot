use axum::{
    extract::State,
    http::StatusCode,
    response::Html,
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::VecDeque,
    env,
    net::SocketAddr,
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};

const MAX_HISTORY: usize = 60;
const INDEX_HTML: &str = include_str!("../static/index.html");

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
enum AirStatus {
    Aman,
    Waspada,
    Bahaya,
}

impl AirStatus {
    fn as_str(&self) -> &'static str {
        match self {
            AirStatus::Aman => "Aman",
            AirStatus::Waspada => "Waspada",
            AirStatus::Bahaya => "Bahaya",
        }
    }
}

#[derive(Deserialize)]
struct SensorPayload {
    device_id: String,
    raw_adc: u16,
    ppm: f32,
}

#[derive(Clone, Serialize)]
struct SensorRecord {
    device_id: String,
    raw_adc: u16,
    ppm: f32,
    status: AirStatus,
    timestamp: u64,
}

#[derive(Serialize)]
struct LatestResponse {
    latest: Option<SensorRecord>,
    threshold_waspada: f32,
    threshold_bahaya: f32,
    server_os: &'static str,
    server_arch: &'static str,
    telegram_enabled: bool,
}

#[derive(Serialize)]
struct HealthResponse {
    ok: bool,
    os: &'static str,
    arch: &'static str,
}

struct Config {
    port: u16,
    threshold_waspada: f32,
    threshold_bahaya: f32,
    alert_cooldown_secs: u64,
    telegram_token: Option<String>,
    telegram_chat_id: Option<String>,
}

struct AppState {
    config: Config,
    history: Mutex<VecDeque<SensorRecord>>,
    last_alert: Mutex<(u64, Option<AirStatus>)>,
    http_client: reqwest::Client,
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn classify_status(ppm: f32, waspada: f32, bahaya: f32) -> AirStatus {
    if ppm >= bahaya {
        AirStatus::Bahaya
    } else if ppm >= waspada {
        AirStatus::Waspada
    } else {
        AirStatus::Aman
    }
}

async fn index_handler() -> Html<&'static str> {
    Html(INDEX_HTML)
}

async fn health_handler() -> Json<HealthResponse> {
    Json(HealthResponse {
        ok: true,
        os: env::consts::OS,
        arch: env::consts::ARCH,
    })
}

async fn latest_handler(State(state): State<Arc<AppState>>) -> Json<LatestResponse> {
    let latest = state
        .history
        .lock()
        .expect("history lock poisoned")
        .back()
        .cloned();
    Json(LatestResponse {
        latest,
        threshold_waspada: state.config.threshold_waspada,
        threshold_bahaya: state.config.threshold_bahaya,
        server_os: env::consts::OS,
        server_arch: env::consts::ARCH,
        telegram_enabled: state.config.telegram_token.is_some()
            && state.config.telegram_chat_id.is_some(),
    })
}

async fn history_handler(State(state): State<Arc<AppState>>) -> Json<Vec<SensorRecord>> {
    let items = state
        .history
        .lock()
        .expect("history lock poisoned")
        .iter()
        .cloned()
        .collect();
    Json(items)
}

async fn ingest_sensor(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<SensorPayload>,
) -> (StatusCode, Json<SensorRecord>) {
    let ts = now_unix();
    let status = classify_status(
        payload.ppm,
        state.config.threshold_waspada,
        state.config.threshold_bahaya,
    );
    let record = SensorRecord {
        device_id: payload.device_id,
        raw_adc: payload.raw_adc,
        ppm: (payload.ppm * 10.0).round() / 10.0,
        status,
        timestamp: ts,
    };

    {
        let mut hist = state.history.lock().expect("history lock poisoned");
        if hist.len() >= MAX_HISTORY {
            hist.pop_front();
        }
        hist.push_back(record.clone());
    }

    println!(
        "[{}] device={} adc={} ppm={:.1} status={}",
        record.timestamp,
        record.device_id,
        record.raw_adc,
        record.ppm,
        record.status.as_str()
    );

    if matches!(record.status, AirStatus::Waspada | AirStatus::Bahaya) {
        let should_send = {
            let mut last = state.last_alert.lock().expect("alert lock poisoned");
            let escalated =
                record.status == AirStatus::Bahaya && last.1 != Some(AirStatus::Bahaya);
            if escalated || ts.saturating_sub(last.0) >= state.config.alert_cooldown_secs {
                *last = (ts, Some(record.status));
                true
            } else {
                false
            }
        };

        if should_send {
            let state_clone = Arc::clone(&state);
            let rec_clone = record.clone();
            tokio::spawn(async move {
                send_telegram_alert(&state_clone, &rec_clone).await;
            });
        }
    }

    (StatusCode::CREATED, Json(record))
}

async fn send_telegram_alert(state: &AppState, rec: &SensorRecord) {
    let (Some(token), Some(chat_id)) = (
        state.config.telegram_token.as_deref(),
        state.config.telegram_chat_id.as_deref(),
    ) else {
        println!(
            "[ALERT] Status {} ({:.1} ppm) - Telegram belum dikonfigurasi.",
            rec.status.as_str(),
            rec.ppm
        );
        return;
    };

    let url = format!("https://api.telegram.org/bot{token}/sendMessage");
    let text = format!(
        "PERINGATAN GAS/ASAP [{}]\nPerangkat: {}\nKadar: {:.1} ppm (ADC: {})",
        rec.status.as_str(),
        rec.device_id,
        rec.ppm,
        rec.raw_adc
    );

    match state
        .http_client
        .post(&url)
        .json(&serde_json::json!({ "chat_id": chat_id, "text": text }))
        .send()
        .await
    {
        Ok(resp) if resp.status().is_success() => {
            println!("[TELEGRAM] Notifikasi {} terkirim.", rec.status.as_str());
        }
        Ok(resp) => {
            eprintln!("[TELEGRAM] Gagal HTTP {}", resp.status());
        }
        Err(err) => {
            eprintln!("[TELEGRAM] Error jaringan: {err}");
        }
    }
}

fn load_config() -> Config {
    let port = env::var("PORT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(3000);
    let threshold_waspada = env::var("THRESHOLD_WASPADA")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(300.0);
    let threshold_bahaya = env::var("THRESHOLD_BAHAYA")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(700.0);
    let alert_cooldown_secs = env::var("ALERT_COOLDOWN_SECS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(60);
    let telegram_token = env::var("TELEGRAM_BOT_TOKEN").ok().filter(|s| !s.is_empty());
    let telegram_chat_id = env::var("TELEGRAM_CHAT_ID").ok().filter(|s| !s.is_empty());

    Config {
        port,
        threshold_waspada,
        threshold_bahaya,
        alert_cooldown_secs,
        telegram_token,
        telegram_chat_id,
    }
}

#[tokio::main]
async fn main() {
    let config = load_config();
    let port = config.port;
    let state = Arc::new(AppState {
        config,
        history: Mutex::new(VecDeque::with_capacity(MAX_HISTORY)),
        last_alert: Mutex::new((0, None)),
        http_client: reqwest::Client::new(),
    });

    let app = Router::new()
        .route("/", get(index_handler))
        .route("/api/health", get(health_handler))
        .route("/api/latest", get(latest_handler))
        .route("/api/history", get(history_handler))
        .route("/api/sensor", post(ingest_sensor))
        .with_state(state);

    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    println!(
        "Server Deteksi Gas & Asap berjalan di http://0.0.0.0:{port} ({}/{})",
        env::consts::OS,
        env::consts::ARCH
    );

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("gagal bind port");
    axum::serve(listener, app).await.expect("server error");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_thresholds_work() {
        assert_eq!(classify_status(120.0, 300.0, 700.0), AirStatus::Aman);
        assert_eq!(classify_status(299.9, 300.0, 700.0), AirStatus::Aman);
        assert_eq!(classify_status(300.0, 300.0, 700.0), AirStatus::Waspada);
        assert_eq!(classify_status(699.9, 300.0, 700.0), AirStatus::Waspada);
        assert_eq!(classify_status(700.0, 300.0, 700.0), AirStatus::Bahaya);
    }
}
