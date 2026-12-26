//! Lokale REST- und WebSocket-Schnittstelle für Spiele und Skripte, nur auf 127.0.0.1 und nur mit Token.
use crate::trophies::{self, Result, State as Trophies, Trophy};
use axum::{
    extract::{
        rejection::JsonRejection,
        ws::{Message, WebSocket, WebSocketUpgrade},
        Query, Request, State,
    },
    http::{
        header::{AUTHORIZATION, HOST, ORIGIN, RETRY_AFTER},
        StatusCode,
    },
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
    extract::DefaultBodyLimit,
    Json, Router,
};
use rusqlite::{Connection, TransactionBehavior::Immediate};
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    net::{Ipv4Addr, TcpListener},
    path::Path,
    sync::{Arc, Mutex},
    time::Instant,
};
use tokio::sync::broadcast;

pub struct Api {
    pub conn: Mutex<Connection>,
    pub token: String,
    /// Live-Ereignisse als fertiges JSON
    pub stream: broadcast::Sender<String>,
    limit: Mutex<RateLimit>,
    webhook_limit: Mutex<RateLimit>,
}

impl Api {
    pub fn new(conn: Connection, token: String, stream: broadcast::Sender<String>) -> Self {
        let (limit, webhook_limit) = (Mutex::new(RateLimit::new(200.0, 100.0)), Mutex::new(RateLimit::new(30.0, 5.0)));
        Api { conn: Mutex::new(conn), token, stream, limit, webhook_limit }
    }
}

/// Erlaubt `burst` Anfragen auf einmal und danach `per_second`.
struct RateLimit {
    burst: f64,
    per_second: f64,
    tokens: f64,
    updated: Instant,
}

impl RateLimit {
    fn new(burst: f64, per_second: f64) -> Self {
        RateLimit { burst, per_second, tokens: burst, updated: Instant::now() }
    }

    fn allow(&mut self, now: Instant) -> bool {
        let refill = now.saturating_duration_since(self.updated).as_secs_f64() * self.per_second;
        (self.tokens, self.updated) = ((self.tokens + refill).min(self.burst), now);
        let allowed = self.tokens >= 1.0;
        if allowed {
            self.tokens -= 1.0;
        }
        allowed
    }
}

/// Liest das Token oder legt beim ersten Start ein zufälliges an.
pub fn load_token(data_dir: &Path) -> Result<String> {
    let path = data_dir.join("api-token");
    match crate::read_secret(&path)? {
        Some(token) => Ok(token),
        None => crate::create_secret(&path),
    }
}

/// Lauscht ausschließlich auf 127.0.0.1. Andere Geräte im Netz kommen nicht heran.
pub fn bind(port: u16) -> std::io::Result<TcpListener> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))?;
    listener.set_nonblocking(true)?;
    Ok(listener)
}

const MAX_BODY: usize = 64 * 1024;
const MAX_STREAMS: usize = 16;

pub fn router(api: Arc<Api>) -> Router {
    Router::new()
        .route("/api/v1/events", post(events))
        .route("/api/v1/webhook", post(webhook))
        .route("/api/v1/playtime", post(playtime))
        .route("/api/v1/sets", get(|State(api): State<Arc<Api>>| async move { read(&api, |s| json!(s.sets)) }))
        .route("/api/v1/profile", get(|State(api): State<Arc<Api>>| async move { read(&api, |s| json!(s.profile)) }))
        .route("/api/v1/stream", get(stream))
        .layer(DefaultBodyLimit::max(MAX_BODY))
        .layer(middleware::from_fn_with_state(api.clone(), authorize))
        .with_state(api)
}

async fn authorize(State(api): State<Arc<Api>>, Query(query): Query<HashMap<String, String>>, request: Request, next: Next) -> Response {
    if let Some(refusal) = refuse(&api, &query, &request) {
        return refusal;
    }
    next.run(request).await
}

/// Token im Header `Authorization: Bearer …`. Nur der Stream nimmt auch `?token=…`, weil WebSockets im Browser keine Header erlauben.
fn refuse(api: &Api, query: &HashMap<String, String>, request: &Request) -> Option<Response> {
    let header = |name| request.headers().get(name).map(|v| v.to_str().unwrap_or("?"));
    // Eine fremde Webseite im Browser verrät sich durch Origin, bei DNS-Rebinding durch Host.
    let local_origin = header(ORIGIN).is_none_or(|o| o.strip_prefix("http://").is_some_and(is_local));
    if !header(HOST).is_some_and(is_local) || !local_origin {
        return Some(error(StatusCode::FORBIDDEN, tr!("Anfragen sind nur von diesem Rechner erlaubt", "Requests are only allowed from this computer")));
    }
    let from_query = || query.get("token").filter(|_| request.uri().path() == "/api/v1/stream").map(String::as_str);
    let given = header(AUTHORIZATION).and_then(|h| h.strip_prefix("Bearer ")).or_else(from_query).unwrap_or("");
    // Hashes vergleichen, damit die Antwortzeit nichts über das Token verrät.
    if Sha256::digest(given) != Sha256::digest(&api.token) {
        return Some(error(StatusCode::UNAUTHORIZED, tr!("Token fehlt oder ist falsch", "Token is missing or wrong")));
    }
    (!api.limit.lock().unwrap().allow(Instant::now())).then(|| too_many(&tr!("Zu viele Anfragen, höchstens 100 pro Sekunde", "Too many requests, at most 100 per second")))
}

/// `127.0.0.1` oder `localhost`, mit oder ohne Port
fn is_local(authority: &str) -> bool {
    let host = match authority.rsplit_once(':') {
        Some((host, port)) if port.parse::<u16>().is_ok() => host,
        _ => authority,
    };
    host == "127.0.0.1" || host.eq_ignore_ascii_case("localhost")
}

fn too_many(message: &str) -> Response {
    let mut response = error(StatusCode::TOO_MANY_REQUESTS, message);
    response.headers_mut().insert(RETRY_AFTER, axum::http::HeaderValue::from_static("1"));
    response
}

fn error(status: StatusCode, message: impl ToString) -> Response {
    (status, Json(json!({ "error": message.to_string() }))).into_response()
}

fn respond(result: Result<Value>) -> Response {
    match result {
        Ok(value) => Json(value).into_response(),
        Err(e) => error(StatusCode::BAD_REQUEST, e),
    }
}

fn read(api: &Api, pick: impl Fn(&Trophies) -> Value) -> Response {
    respond(trophies::state(&api.conn.lock().unwrap()).map(|s| pick(&s)))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Event {
    set_id: String,
    event_key: String,
    #[serde(default = "one")]
    amount: i64,
}

fn one() -> i64 {
    1
}

async fn events(State(api): State<Arc<Api>>, Json(event): Json<Event>) -> Response {
    let result = trophies::emit_event(&mut api.conn.lock().unwrap(), &event.set_id, &event.event_key, event.amount);
    respond(result.map(|unlocked| json!({ "unlocked": unlocked })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Webhook {
    /// Name des Absenders, nur für die Fehlersuche
    #[serde(default)]
    source: String,
    events: Vec<WebhookEvent>,
    #[serde(default)]
    dry_run: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WebhookEvent {
    set_id: String,
    event_key: String,
    #[serde(default = "one")]
    amount: i64,
}

/// Nimmt mehrere Events auf einmal an: entweder alle oder keines. Mit `dry_run` wird nur geprüft.
async fn webhook(State(api): State<Arc<Api>>, body: std::result::Result<Json<Webhook>, JsonRejection>) -> Response {
    if !api.webhook_limit.lock().unwrap().allow(Instant::now()) {
        return too_many(&tr!("Zu viele Anfragen, höchstens 5 pro Sekunde", "Too many requests, at most 5 per second"));
    }
    match body {
        Ok(Json(hook)) => respond(run_webhook(&mut api.conn.lock().unwrap(), &hook)),
        Err(e) => error(e.status(), e.body_text()),
    }
}

fn run_webhook(conn: &mut Connection, hook: &Webhook) -> Result<Value> {
    if !(1..=50).contains(&hook.events.len()) || hook.source.chars().count() > 64 {
        return Err(tr!("Erlaubt sind 1 bis 50 events und eine source bis 64 Zeichen", "1 to 50 events and a source of up to 64 characters are allowed").into());
    }
    let tx = conn.transaction_with_behavior(Immediate)?;
    let mut unlocked = vec![];
    for (i, event) in hook.events.iter().enumerate() {
        if event.set_id.len() > 256 || event.event_key.len() > 256 || !(1..=1_000_000).contains(&event.amount) {
            return Err(tr!("events[{i}]: Namen bis 256 Bytes und amount von 1 bis 1000000 sind erlaubt", "events[{i}]: names of up to 256 bytes and an amount from 1 to 1000000 are allowed").into());
        }
        unlocked.extend(trophies::emit_in(&tx, &event.set_id, &event.event_key, event.amount).map_err(|e| format!("events[{i}]: {e}"))?);
    }
    if !hook.dry_run {
        tx.commit()?;
    }
    Ok(json!({ "dry_run": hook.dry_run, "unlocked": unlocked }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Playtime {
    set_id: String,
    seconds: i64,
}

async fn playtime(State(api): State<Arc<Api>>, Json(body): Json<Playtime>) -> Response {
    respond(trophies::add_playtime(&api.conn.lock().unwrap(), &body.set_id, body.seconds).map(|()| json!({ "ok": true })))
}

async fn stream(State(api): State<Arc<Api>>, upgrade: WebSocketUpgrade) -> Response {
    if api.stream.receiver_count() >= MAX_STREAMS {
        return too_many(&tr!("Zu viele offene Streams", "Too many open streams"));
    }
    let events = api.stream.subscribe();
    // Der Server sendet nur; große eingehende Nachrichten braucht niemand.
    upgrade.max_message_size(1024).on_upgrade(|socket| forward(socket, events))
}

async fn forward(mut socket: WebSocket, mut events: broadcast::Receiver<String>) {
    loop {
        tokio::select! {
            event = events.recv() => match event {
                Ok(json) => if socket.send(Message::Text(json.into())).await.is_err() { return },
                Err(broadcast::error::RecvError::Lagged(_)) => {}
                Err(broadcast::error::RecvError::Closed) => return,
            },
            message = socket.recv() => if !matches!(message, Some(Ok(_))) { return },
        }
    }
}

/// Unterschiede zwischen zwei Ständen als Live-Ereignisse `unlock` und `progress`
pub fn changes(old: &Trophies, new: &Trophies) -> Vec<String> {
    if old.profile.id != new.profile.id {
        return vec![]; // Ein Profilwechsel ist kein Fortschritt.
    }
    let before: HashMap<i64, &Trophy> = old.sets.iter().flat_map(|s| &s.trophies).map(|t| (t.id, t)).collect();
    let mut events = vec![];
    for t in new.sets.iter().flat_map(|s| &s.trophies) {
        let Some(old) = before.get(&t.id) else { continue };
        let kind = if t.unlocked_at.is_some() && old.unlocked_at.is_none() {
            "unlock"
        } else if t.current_progress > old.current_progress {
            "progress"
        } else {
            continue;
        };
        events.push(json!({ "type": kind, "set_id": t.set_id, "trophy": t }).to_string());
    }
    events
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_dir;
    use std::{io::{Read, Write}, net::TcpStream};

    /// Startet den Server auf einem freien Port und schickt eine einzelne HTTP-Anfrage.
    fn request(port: u16, method: &str, path: &str, token: &str, body: &str) -> (u16, String) {
        send(port, method, path, &format!("Host: localhost\r\nAuthorization: Bearer {token}\r\n"), body)
    }

    fn send(port: u16, method: &str, path: &str, headers: &str, body: &str) -> (u16, String) {
        // Lehnt der Server ab, ohne den Body zu lesen, darf das System die Verbindung samt Antwort zurücksetzen (macOS).
        (0..5).find_map(|_| try_send(port, method, path, headers, body).ok()).expect("fünfmal keine Antwort")
    }

    fn try_send(port: u16, method: &str, path: &str, headers: &str, body: &str) -> std::io::Result<(u16, String)> {
        let mut socket = TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(
            socket,
            "{method} {path} HTTP/1.1\r\n{headers}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )?;
        let mut response = String::new();
        socket.read_to_string(&mut response)?;
        let (head, body) = response.split_once("\r\n\r\n").unwrap();
        Ok((head.split(' ').nth(1).unwrap().parse().unwrap(), body.to_string()))
    }

    fn start(name: &str) -> (tokio::runtime::Runtime, u16, String) {
        let dir = test_dir(name);
        let token = load_token(&dir).unwrap();
        assert_eq!(token, load_token(&dir).unwrap());
        let api = Arc::new(Api::new(trophies::open(&dir.join("t.db")).unwrap(), token.clone(), broadcast::channel(8).0));
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let listener = bind(0).unwrap();
        let address = listener.local_addr().unwrap();
        assert!(address.ip().is_loopback());
        runtime.spawn(async move { axum::serve(tokio::net::TcpListener::from_std(listener).unwrap(), router(api)).await });
        (runtime, address.port(), token)
    }

    #[test]
    fn only_local_requests_with_a_token_get_through() {
        let (runtime, port, token) = start("http-auth");
        let auth = format!("Authorization: Bearer {token}\r\n");
        let photo = r#"{"set_id":"demo","event_key":"photo"}"#;
        for (method, path) in [("POST", "/api/v1/events"), ("POST", "/api/v1/webhook"), ("POST", "/api/v1/playtime"), ("GET", "/api/v1/sets"), ("GET", "/api/v1/profile"), ("GET", "/api/v1/stream"), ("GET", "/gibtsnicht")] {
            for bad in ["", "Authorization: Bearer falsch\r\n", "Authorization: Bearer \r\n", &auth.replace("Bearer", "Basic")] {
                assert_eq!(send(port, method, path, &format!("Host: localhost\r\n{bad}"), photo).0, 401, "{path} {bad}");
            }
        }
        // Das Token in der Adresse gilt nur für den Stream; ohne Upgrade scheitert der danach mit 4xx.
        assert_eq!(send(port, "POST", &format!("/api/v1/events?token={token}"), "Host: localhost\r\n", photo).0, 401);
        assert_ne!(send(port, "GET", &format!("/api/v1/stream?token={token}"), "Host: localhost\r\n", "").0, 401);

        for (headers, status) in [
            ("Host: 127.0.0.1:47821\r\n", 200),
            ("Host: localhost\r\nOrigin: http://localhost:3000\r\n", 200),
            ("Host: boese.example\r\n", 403),
            ("Host: 127.0.0.1.boese.example\r\n", 403),
            ("Host: localhost\r\nOrigin: https://boese.example\r\n", 403),
            ("Host: localhost\r\nOrigin: http://localhost.boese.example\r\n", 403),
            ("Host: localhost\r\nOrigin: null\r\n", 403),
        ] {
            assert_eq!(send(port, "GET", "/api/v1/profile", &format!("{headers}{auth}"), "").0, status, "{headers}");
        }
        assert_eq!(request(port, "POST", "/api/v1/events", &token, &" ".repeat(MAX_BODY + 1)).0, 413);
        assert_eq!(request(port, "POST", "/api/v1/events", &token, &photo.replace("}", ",\"x\":1}")).0, 422);
        assert!(request(port, "GET", "/api/v1/profile", &token, "").1.contains("\"points\":0"));
        runtime.shutdown_background();
    }

    #[test]
    fn rate_limit_refills_over_time() {
        let mut limit = RateLimit::new(2.0, 1.0);
        let now = limit.updated;
        assert_eq!([0, 0, 0, 1, 1].map(|s| limit.allow(now + std::time::Duration::from_secs(s))), [true, true, false, true, false]);
    }

    #[test]
    fn http_events_need_token_and_unlock_trophies() {
        let (runtime, port, token) = start("http");

        let photo = r#"{"set_id":"demo","event_key":"photo"}"#;
        assert_eq!(request(port, "POST", "/api/v1/events", "falsch", photo).0, 401);
        assert!(request(port, "GET", "/api/v1/profile", &token, "").1.contains("\"points\":0"));

        let (status, body) = request(port, "POST", "/api/v1/events", &token, photo);
        assert!(status == 200 && body.contains("\"slug\":\"photo\""), "{status} {body}");
        assert_eq!(request(port, "POST", "/api/v1/events", &token, photo), (200, "{\"unlocked\":[]}".into()));
        assert!(request(port, "GET", "/api/v1/profile", &token, "").1.contains("\"points\":15"));
        assert!(!request(port, "GET", "/api/v1/sets", &token, "").1.contains("Hinter der Wand"));

        for bad in [r#"{"set_id":"demo","event_key":"platinum"}"#, r#"{"set_id":"demo","event_key":"photo","amount":0}"#, "quatsch"] {
            assert_eq!(request(port, "POST", "/api/v1/events", &token, bad).0, 400, "{bad}");
        }
        assert_eq!(request(port, "POST", "/api/v1/playtime", &token, r#"{"set_id":"demo","seconds":60}"#).0, 200);
        assert!(request(port, "GET", "/api/v1/sets", &token, "").1.contains("\"playtime_seconds\":60"));

        // Webhook: gleiche Anmeldung, strenges Schema, alles oder nichts
        let hook = |token: &str, body: &str| request(port, "POST", "/api/v1/webhook", token, body);
        let boss = r#"{"source":"skript","events":[{"set_id":"demo","event_key":"first_boss"}]}"#;
        assert_eq!(hook("", boss).0, 401);
        assert_eq!(hook("falsch", boss).0, 401);
        let points = || request(port, "GET", "/api/v1/profile", &token, "").1.contains("\"points\":15");
        let dry = hook(&token, &boss.replace("\"source\"", "\"dry_run\":true,\"source\""));
        assert!(dry.0 == 200 && dry.1.contains("first_boss") && points(), "{dry:?}");
        for bad in [
            r#"{"events":[]}"#.to_string(),
            boss.replace("]}", ",{\"set_id\":\"demo\",\"event_key\":\"nix\"}]}"),
            boss.replace("source", "quelle"),
            boss.replace("\"first_boss\"", "\"first_boss\",\"amount\":1000001"),
            boss.replace("skript", &"x".repeat(70_000)),
        ] {
            let status = hook(&token, &bad).0;
            assert!((400..=422).contains(&status) && points(), "{status}");
        }
        assert_eq!(hook(&token, boss).0, 200);
        assert!(!points());
        assert!((0..60).any(|_| hook(&token, "{}").0 == 429), "Rate-Limit greift nicht");
        assert_eq!(hook("falsch", boss).0, 401);
        runtime.shutdown_background();
    }

    #[test]
    fn changes_become_stream_events() {
        let dir = test_dir("stream");
        let mut conn = trophies::open(&dir.join("t.db")).unwrap();
        let before = trophies::state(&conn).unwrap();
        trophies::emit_event(&mut conn, "demo", "photo", 1).unwrap();
        trophies::emit_event(&mut conn, "demo", "defeat_100", 3).unwrap();
        let events = changes(&before, &trophies::state(&conn).unwrap());
        assert_eq!(events.len(), 2);
        assert!(events.iter().any(|e| e.contains("\"type\":\"unlock\"") && e.contains("photo")));
        assert!(events.iter().any(|e| e.contains("\"type\":\"progress\"") && e.contains("\"current_progress\":3")));
    }
}
