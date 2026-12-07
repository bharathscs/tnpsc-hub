use crate::{
    config::Config,
    email::{EmailError, EmailSender},
    questions::QuestionStore,
};
use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use axum::{
    extract::{Query, State},
    http::{
        header::{COOKIE, SET_COOKIE},
        HeaderMap, HeaderValue, StatusCode,
    },
    response::{IntoResponse, Redirect, Response},
    Json,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use hmac::{Hmac, Mac};
use rand::{rngs::OsRng as RandOsRng, Rng, RngCore};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::Sha256;
use sqlx::{FromRow, PgPool};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};
use url::{form_urlencoded, Url};
use uuid::Uuid;

type HmacSha256 = Hmac<Sha256>;

const SESSION_COOKIE_NAME: &str = "tnpschub_session";
const CSRF_COOKIE_NAME: &str = "tnpschub_csrf";
const OAUTH_COOKIE_NAME: &str = "tnpschub_oauth";
const SESSION_TTL_SECS: i64 = 30 * 24 * 60 * 60;
const OTP_TTL_SECS: i64 = 10 * 60;
const OTP_RESEND_COOLDOWN_SECS: i64 = 45;
const OTP_MAX_ATTEMPTS: i64 = 5;

const ALLOWED_EXAMS: &[&str] = &["Group 1", "Group 2", "Group 2A", "Group 4", "VAO"];
const ALLOWED_QUALS: &[&str] = &[
    "12th standard",
    "Diploma",
    "Undergraduate",
    "Graduate",
    "Postgraduate",
];
const ALLOWED_STATUSES: &[&str] = &["Student", "Working", "Full-time aspirant"];
const ALLOWED_SHIFTS: &[&str] = &["Morning", "Evening", "Night shift", "Not applicable"];
const ALLOWED_DAILY_TIMES: &[&str] = &[
    "30 min",
    "1 hr",
    "2 hrs",
    "3 hrs",
    "30 minutes",
    "1 hour",
    "2 hours",
];
const ALLOWED_LANGUAGES: &[&str] = &["Tamil", "English", "Tanglish"];
const ALLOWED_LEVELS: &[&str] = &["Beginner", "Intermediate", "Advanced"];
const ALLOWED_THEMES: &[&str] = &["light", "dark"];

pub struct RateLimiter {
    buckets: Mutex<HashMap<String, Vec<i64>>>,
}

impl Default for RateLimiter {
    fn default() -> Self {
        Self::new()
    }
}

impl RateLimiter {
    pub fn new() -> Self {
        Self {
            buckets: Mutex::new(HashMap::new()),
        }
    }

    pub fn check_and_record(&self, key: &str, max_hits: usize, window_secs: i64) -> bool {
        let now = now_unix();
        let cutoff = now - window_secs;
        let mut map = self.buckets.lock().unwrap_or_else(|e| e.into_inner());
        if map.len() > 2048 {
            map.retain(|_, hits| hits.iter().any(|&ts| ts > cutoff));
        }
        let hits = map.entry(key.to_string()).or_default();
        hits.retain(|&ts| ts > cutoff);
        if hits.len() >= max_hits {
            return false;
        }
        hits.push(now);
        true
    }
}

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub config: Config,
    pub email: Arc<dyn EmailSender>,
    pub http: reqwest::Client,
    pub questions: Arc<QuestionStore>,
    pub limiter: Arc<RateLimiter>,
}

#[derive(Debug)]
pub struct ApiError {
    pub status: StatusCode,
    pub message: String,
}

impl ApiError {
    pub fn bad_request(msg: impl Into<String>) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            message: msg.into(),
        }
    }
    pub fn unauthorized(msg: impl Into<String>) -> Self {
        Self {
            status: StatusCode::UNAUTHORIZED,
            message: msg.into(),
        }
    }
    pub fn forbidden(msg: impl Into<String>) -> Self {
        Self {
            status: StatusCode::FORBIDDEN,
            message: msg.into(),
        }
    }
    pub fn too_many(msg: impl Into<String>) -> Self {
        Self {
            status: StatusCode::TOO_MANY_REQUESTS,
            message: msg.into(),
        }
    }
    pub fn internal(msg: impl Into<String>) -> Self {
        Self {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            message: msg.into(),
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let message = if self.status == StatusCode::INTERNAL_SERVER_ERROR {
            tracing::error!("Internal API error: {}", self.message);
            "Something went wrong on our end. Please try again.".to_string()
        } else {
            self.message
        };
        (self.status, Json(json!({ "error": message }))).into_response()
    }
}

#[derive(Debug, FromRow)]
struct UserRow {
    id: String,
    name: String,
    email: String,
    password_hash: Option<String>,
    google_sub: Option<String>,
    email_verified: i64,
    exam: String,
    qualification: String,
    status: String,
    shift: String,
    daily_time: String,
    language: String,
    level: String,
    theme: String,
    notify_daily: bool,
    notify_test: bool,
    notify_announcements: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicUser {
    pub id: String,
    pub name: String,
    pub email: String,
    pub email_verified: bool,
    pub exam: String,
    pub qualification: String,
    pub status: String,
    pub shift: String,
    pub daily_time: String,
    pub language: String,
    pub level: String,
    pub theme: String,
    pub notify_daily: bool,
    pub notify_test: bool,
    pub notify_announcements: bool,
    pub has_password: bool,
    pub has_google: bool,
}

impl From<UserRow> for PublicUser {
    fn from(r: UserRow) -> Self {
        Self {
            id: r.id,
            name: r.name,
            email: r.email,
            email_verified: r.email_verified != 0,
            exam: r.exam,
            qualification: r.qualification,
            status: r.status,
            shift: r.shift,
            daily_time: r.daily_time,
            language: r.language,
            level: r.level,
            theme: r.theme,
            notify_daily: r.notify_daily,
            notify_test: r.notify_test,
            notify_announcements: r.notify_announcements,
            has_password: r.password_hash.is_some(),
            has_google: r.google_sub.is_some(),
        }
    }
}

#[derive(Debug, FromRow)]
struct OtpRow {
    id: String,
    name: String,
    password_hash: String,
    otp_hash: String,
    attempts: i64,
    expires_at: i64,
}

pub fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

pub fn normalize_email(raw: &str) -> Result<String, ApiError> {
    let email = raw.trim().to_lowercase();
    if email.is_empty() || email.len() > 254 || email.contains(char::is_whitespace) {
        return Err(ApiError::bad_request("Please enter a valid email address"));
    }
    let parts: Vec<&str> = email.split('@').collect();
    if parts.len() != 2 || parts[0].is_empty() || parts[1].is_empty() || !parts[1].contains('.') {
        return Err(ApiError::bad_request("Please enter a valid email address"));
    }
    if parts[1].starts_with('.') || parts[1].ends_with('.') {
        return Err(ApiError::bad_request("Please enter a valid email address"));
    }
    Ok(email)
}

fn hash_password(password: &str) -> Result<String, ApiError> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| ApiError::internal(format!("Failed to hash password: {e}")))
}

fn verify_password(password: &str, hash: &str) -> bool {
    let Ok(parsed) = PasswordHash::new(hash) else {
        return false;
    };
    Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok()
}

fn generate_otp() -> String {
    let mut rng = RandOsRng;
    let code: u32 = rng.gen_range(0..1_000_000);
    format!("{code:06}")
}

fn hash_otp(secret: &[u8], email: &str, otp: &str) -> Result<String, ApiError> {
    let mut mac = HmacSha256::new_from_slice(secret)
        .map_err(|e| ApiError::internal(format!("HMAC error: {e}")))?;
    mac.update(format!("{email}:{otp}").as_bytes());
    Ok(hex::encode(mac.finalize().into_bytes()))
}

fn const_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

#[derive(Clone, Debug)]
pub struct SessionClaims {
    pub session_id: String,
    pub user_id: String,
}

pub fn sign_session(
    secret: &[u8],
    session_id: &str,
    user_id: &str,
    ttl_secs: i64,
) -> Result<String, ApiError> {
    let exp = now_unix() + ttl_secs;
    let payload = format!("{session_id}|{user_id}|{exp}");
    let payload_b64 = URL_SAFE_NO_PAD.encode(payload.as_bytes());
    let mut mac = HmacSha256::new_from_slice(secret)
        .map_err(|e| ApiError::internal(format!("HMAC error: {e}")))?;
    mac.update(payload_b64.as_bytes());
    let sig_b64 = URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes());
    Ok(format!("{payload_b64}.{sig_b64}"))
}

pub fn verify_session(secret: &[u8], token: &str) -> Option<SessionClaims> {
    let (payload_b64, sig_b64) = token.split_once('.')?;
    let mut mac = HmacSha256::new_from_slice(secret).ok()?;
    mac.update(payload_b64.as_bytes());
    let expected_sig = URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes());
    if !const_time_eq(sig_b64.as_bytes(), expected_sig.as_bytes()) {
        return None;
    }
    let payload_bytes = URL_SAFE_NO_PAD.decode(payload_b64).ok()?;
    let payload = String::from_utf8(payload_bytes).ok()?;
    let mut parts = payload.split('|');
    let session_id = parts.next()?;
    let user_id = parts.next()?;
    let exp_str = parts.next()?;
    if parts.next().is_some() {
        return None;
    }
    let exp: i64 = exp_str.parse().ok()?;
    if exp <= now_unix() || session_id.is_empty() || user_id.is_empty() {
        return None;
    }
    Some(SessionClaims {
        session_id: session_id.to_string(),
        user_id: user_id.to_string(),
    })
}

fn build_session_cookie(token: &str, is_https: bool, max_age: i64) -> Result<HeaderValue, ApiError> {
    let secure = if is_https { "; Secure" } else { "" };
    let val = format!(
        "{SESSION_COOKIE_NAME}={token}; HttpOnly; SameSite=Lax; Path=/; Max-Age={max_age}{secure}"
    );
    HeaderValue::from_str(&val).map_err(|e| ApiError::internal(format!("Cookie error: {e}")))
}

fn build_csrf_cookie(token: &str, is_https: bool, max_age: i64) -> Result<HeaderValue, ApiError> {
    let secure = if is_https { "; Secure" } else { "" };
    let val = format!(
        "{CSRF_COOKIE_NAME}={token}; SameSite=Lax; Path=/; Max-Age={max_age}{secure}"
    );
    HeaderValue::from_str(&val).map_err(|e| ApiError::internal(format!("Cookie error: {e}")))
}

fn clear_session_cookie(is_https: bool) -> HeaderValue {
    let secure = if is_https { "; Secure" } else { "" };
    let val = format!("{SESSION_COOKIE_NAME}=; HttpOnly; SameSite=Lax; Path=/; Max-Age=0{secure}");
    HeaderValue::from_str(&val).expect("static cookie header must be valid")
}

fn clear_csrf_cookie(is_https: bool) -> HeaderValue {
    let secure = if is_https { "; Secure" } else { "" };
    let val = format!("{CSRF_COOKIE_NAME}=; SameSite=Lax; Path=/; Max-Age=0{secure}");
    HeaderValue::from_str(&val).expect("static cookie header must be valid")
}

fn get_cookie_value<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    let cookie_header = headers.get(COOKIE)?.to_str().ok()?;
    for pair in cookie_header.split(';') {
        if let Some((k, v)) = pair.trim().split_once('=') {
            if k.trim() == name {
                return Some(v.trim());
            }
        }
    }
    None
}

fn extract_session_claims(headers: &HeaderMap, secret: &[u8]) -> Option<SessionClaims> {
    let token = get_cookie_value(headers, SESSION_COOKIE_NAME)?;
    verify_session(secret, token)
}

pub fn random_hex_token(bytes_len: usize) -> String {
    let mut bytes = vec![0u8; bytes_len];
    RandOsRng.fill_bytes(&mut bytes);
    hex::encode(bytes)
}

fn validate_clean_name(raw: &str, empty_msg: &str) -> Result<String, ApiError> {
    let trimmed = raw.trim().to_string();
    if trimmed.is_empty() || trimmed.chars().count() > 80 || trimmed.chars().any(|c| c.is_control())
    {
        return Err(ApiError::bad_request(empty_msg));
    }
    Ok(trimmed)
}

fn require_allowed<'a>(
    raw: &str,
    allowed: &[&'a str],
    field_name: &str,
) -> Result<&'a str, ApiError> {
    let trimmed = raw.trim();
    allowed
        .iter()
        .copied()
        .find(|&opt| opt == trimmed)
        .ok_or_else(|| ApiError::bad_request(format!("Invalid value for {field_name}")))
}

fn oauth_state_digest(secret: &[u8], oauth_state: &str) -> Result<String, ApiError> {
    let mut mac = HmacSha256::new_from_slice(secret)
        .map_err(|e| ApiError::internal(format!("HMAC error: {e}")))?;
    mac.update(b"oauth:");
    mac.update(oauth_state.as_bytes());
    Ok(hex::encode(mac.finalize().into_bytes()))
}

fn build_oauth_cookie(digest: &str, is_https: bool, max_age: i64) -> Result<HeaderValue, ApiError> {
    let secure = if is_https { "; Secure" } else { "" };
    let val = format!(
        "{OAUTH_COOKIE_NAME}={digest}; HttpOnly; SameSite=Lax; Path=/api/auth/google/callback; Max-Age={max_age}{secure}"
    );
    HeaderValue::from_str(&val).map_err(|e| ApiError::internal(format!("Cookie error: {e}")))
}

fn clear_oauth_cookie(is_https: bool) -> HeaderValue {
    let secure = if is_https { "; Secure" } else { "" };
    let val = format!(
        "{OAUTH_COOKIE_NAME}=; HttpOnly; SameSite=Lax; Path=/api/auth/google/callback; Max-Age=0{secure}"
    );
    HeaderValue::from_str(&val).expect("static cookie header must be valid")
}

fn build_google_redirect_uri(config: &Config) -> Result<String, &'static str> {
    let parsed = Url::parse(&config.app_base_url).map_err(|_| "Invalid base URL configuration.")?;
    let host = parsed
        .host_str()
        .ok_or("Missing host in base URL.")?
        .to_ascii_lowercase();
    let is_local = host == "localhost" || host == "127.0.0.1";
    if !is_local && parsed.scheme() != "https" {
        return Err("Production OAuth redirect URI must use HTTPS.");
    }
    if let Ok(fly_app) = std::env::var("FLY_APP_NAME") {
        let app = fly_app.trim();
        if !app.is_empty() && (is_local || parsed.scheme() != "https") {
            return Err("Production Fly deployment requires HTTPS base URL.");
        }
    }
    let base = config.app_base_url.trim_end_matches('/');
    Ok(format!("{base}/api/auth/google/callback"))
}

fn client_ip(headers: &HeaderMap) -> String {
    if let Some(v) = headers.get("fly-client-ip").and_then(|h| h.to_str().ok()) {
        let ip = v.trim();
        if !ip.is_empty() {
            return ip.to_string();
        }
    }
    if let Some(v) = headers.get("x-forwarded-for").and_then(|h| h.to_str().ok()) {
        if let Some(first) = v.split(',').next().map(str::trim).filter(|s| !s.is_empty()) {
            return first.to_string();
        }
    }
    "local".to_string()
}

fn url_origin(raw: &str) -> Option<String> {
    let u = Url::parse(raw).ok()?;
    let scheme = u.scheme().to_ascii_lowercase();
    let host = u.host_str()?.to_ascii_lowercase();
    let port_part = match (scheme.as_str(), u.port()) {
        ("http", Some(80)) | ("https", Some(443)) | (_, None) => String::new(),
        (_, Some(p)) => format!(":{p}"),
    };
    Some(format!("{scheme}://{host}{port_part}"))
}

fn verify_same_origin(headers: &HeaderMap, config: &Config) -> Result<(), ApiError> {
    let source = headers
        .get("origin")
        .or_else(|| headers.get("referer"))
        .and_then(|v| v.to_str().ok());
    let Some(raw) = source else {
        return Ok(());
    };
    let req_origin = url_origin(raw)
        .ok_or_else(|| ApiError::forbidden("Forbidden cross-origin request"))?;
    if let Some(base_origin) = url_origin(&config.app_base_url) {
        if req_origin == base_origin {
            return Ok(());
        }
    }
    if let Some(host) = headers.get("host").and_then(|v| v.to_str().ok()) {
        let scheme = if config.is_https() { "https" } else { "http" };
        if let Some(host_origin) = url_origin(&format!("{scheme}://{}", host.trim())) {
            if req_origin == host_origin {
                return Ok(());
            }
        }
    }
    Err(ApiError::forbidden("Forbidden cross-origin request"))
}

pub fn verify_csrf_double_submit(headers: &HeaderMap, config: &Config) -> Result<(), ApiError> {
    verify_same_origin(headers, config)?;
    let Some(cookie_csrf) = get_cookie_value(headers, CSRF_COOKIE_NAME) else {
        return Err(ApiError::forbidden("Missing CSRF verification token"));
    };
    let Some(header_csrf) = headers.get("x-csrf-token").and_then(|v| v.to_str().ok()) else {
        return Err(ApiError::forbidden("Missing CSRF verification header"));
    };
    if cookie_csrf.is_empty() || !const_time_eq(cookie_csrf.as_bytes(), header_csrf.trim().as_bytes()) {
        return Err(ApiError::forbidden("Invalid CSRF verification token"));
    }
    Ok(())
}

async fn create_session_headers(state: &AppState, user_id: &str) -> Result<HeaderMap, ApiError> {
    let now = now_unix();
    let expires_at = now + SESSION_TTL_SECS;
    let session_id = Uuid::new_v4().to_string();

    let _ = sqlx::query("DELETE FROM sessions WHERE expires_at <= $1")
        .bind(now)
        .execute(&state.pool)
        .await;

    sqlx::query(
        "INSERT INTO sessions (id, user_id, expires_at, created_at) VALUES ($1, $2, $3, $4)",
    )
    .bind(&session_id)
    .bind(user_id)
    .bind(expires_at)
    .bind(now)
    .execute(&state.pool)
    .await
    .map_err(|e| ApiError::internal(format!("DB error: {e}")))?;

    let token = sign_session(
        &state.config.session_secret,
        &session_id,
        user_id,
        SESSION_TTL_SECS,
    )?;
    let session_cookie = build_session_cookie(&token, state.config.is_https(), SESSION_TTL_SECS)?;
    let csrf_cookie = build_csrf_cookie(
        &random_hex_token(24),
        state.config.is_https(),
        SESSION_TTL_SECS,
    )?;

    let mut headers = HeaderMap::new();
    headers.append(SET_COOKIE, session_cookie);
    headers.append(SET_COOKIE, csrf_cookie);
    Ok(headers)
}

pub async fn require_user_id(headers: &HeaderMap, state: &AppState) -> Result<String, ApiError> {
    let claims = extract_session_claims(headers, &state.config.session_secret)
        .ok_or_else(|| ApiError::unauthorized("Please log in to continue"))?;
    let exists: Option<String> = sqlx::query_scalar(
        "SELECT id FROM sessions WHERE id = $1 AND user_id = $2 AND expires_at > $3",
    )
    .bind(&claims.session_id)
    .bind(&claims.user_id)
    .bind(now_unix())
    .fetch_optional(&state.pool)
    .await
    .map_err(|e| ApiError::internal(format!("DB error: {e}")))?;

    if exists.is_none() {
        return Err(ApiError::unauthorized("Please log in to continue"));
    }
    Ok(claims.user_id)
}

async fn load_user_and_progress(
    pool: &PgPool,
    user_id: &str,
) -> Result<(PublicUser, Option<Value>), ApiError> {
    let user = sqlx::query_as::<_, UserRow>("SELECT * FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_optional(pool)
        .await
        .map_err(|e| ApiError::internal(format!("DB error: {e}")))?
        .ok_or_else(|| ApiError::unauthorized("Account not found"))?;

    let progress_raw: Option<String> =
        sqlx::query_scalar("SELECT state_json FROM user_progress WHERE user_id = $1")
            .bind(user_id)
            .fetch_optional(pool)
            .await
            .map_err(|e| ApiError::internal(format!("DB error: {e}")))?;

    let progress = progress_raw.and_then(|s| serde_json::from_str::<Value>(&s).ok());
    Ok((user.into(), progress))
}

// ---------- Handlers ----------

pub async fn auth_config(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Json<Value> {
    let authenticated = require_user_id(&headers, &state).await.is_ok();
    Json(json!({
        "googleEnabled": state.config.google_enabled(),
        "emailOtpEnabled": state.config.email_enabled(),
        "authenticated": authenticated
    }))
}

#[derive(Deserialize)]
pub struct RequestOtpInput {
    pub name: String,
    pub email: String,
    pub password: String,
}

pub async fn register_request_otp(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(input): Json<RequestOtpInput>,
) -> Result<Json<Value>, ApiError> {
    verify_same_origin(&headers, &state.config)?;
    let ip = client_ip(&headers);
    if !state.limiter.check_and_record(&format!("otp_ip:{ip}"), 10, 900) {
        return Err(ApiError::too_many(
            "Too many verification requests from this network. Please wait a few minutes.",
        ));
    }

    let name = validate_clean_name(
        &input.name,
        "Please enter your full name (1–80 characters)",
    )?;
    let email = normalize_email(&input.email)?;
    if input.password.len() < 8 || input.password.len() > 128 {
        return Err(ApiError::bad_request("Password must be between 8 and 128 characters"));
    }

    if !state.limiter.check_and_record(&format!("otp_cooldown:{email}"), 1, OTP_RESEND_COOLDOWN_SECS)
        || !state.limiter.check_and_record(&format!("otp_hour:{email}"), 5, 3600)
    {
        return Err(ApiError::too_many(
            "Please wait before requesting another verification code.",
        ));
    }

    let now = now_unix();
    let generic_msg = "If this email is available, we have sent a 6-digit verification code.";

    if sqlx::query_as::<_, UserRow>("SELECT * FROM users WHERE email = $1")
        .bind(&email)
        .fetch_optional(&state.pool)
        .await
        .map_err(|e| ApiError::internal(format!("DB error: {e}")))?
        .is_some()
    {
        if !state.config.email_enabled() {
            let user_msg = if state.config.google_enabled() {
                "OTP service temporarily unavailable, please try Google login."
            } else {
                "OTP service temporarily unavailable. Please try again later."
            };
            return Err(ApiError {
                status: StatusCode::SERVICE_UNAVAILABLE,
                message: user_msg.to_string(),
            });
        }
        return Ok(Json(json!({
            "message": generic_msg,
            "email": email
        })));
    }

    let password_hash = hash_password(&input.password)?;
    let otp = generate_otp();
    let otp_hash = hash_otp(&state.config.session_secret, &email, &otp)?;
    let otp_id = Uuid::new_v4().to_string();
    let expires_at = now + OTP_TTL_SECS;

    sqlx::query("DELETE FROM email_otps WHERE email = $1")
        .bind(&email)
        .execute(&state.pool)
        .await
        .map_err(|e| ApiError::internal(format!("DB error: {e}")))?;

    sqlx::query(
        "INSERT INTO email_otps (id, email, name, password_hash, otp_hash, attempts, expires_at, created_at) VALUES ($1, $2, $3, $4, $5, 0, $6, $7)",
    )
    .bind(&otp_id)
    .bind(&email)
    .bind(&name)
    .bind(&password_hash)
    .bind(&otp_hash)
    .bind(expires_at)
    .bind(now)
    .execute(&state.pool)
    .await
    .map_err(|e| ApiError::internal(format!("DB error: {e}")))?;

    if let Err(err) = state.email.send_otp(&email, &name, &otp).await {
        let _ = sqlx::query("DELETE FROM email_otps WHERE id = $1")
            .bind(&otp_id)
            .execute(&state.pool)
            .await;

        return match err {
            EmailError::NotConfigured(msg) => {
                tracing::error!("OTP email service not configured: {msg}");
                let user_msg = if state.config.google_enabled() {
                    "OTP service temporarily unavailable, please try Google login."
                } else {
                    "OTP service temporarily unavailable. Please try again later."
                };
                Err(ApiError {
                    status: StatusCode::SERVICE_UNAVAILABLE,
                    message: user_msg.to_string(),
                })
            }
            EmailError::DeliveryFailed(msg) => {
                tracing::error!("OTP email delivery failed: {msg}");
                let user_msg = if state.config.google_enabled() {
                    "Could not send verification email right now. Please try again or use Google login."
                } else {
                    "Could not send verification email right now. Please try again later."
                };
                Err(ApiError {
                    status: StatusCode::BAD_GATEWAY,
                    message: user_msg.to_string(),
                })
            }
        };
    }

    Ok(Json(json!({
        "message": generic_msg,
        "email": email
    })))
}

#[derive(Deserialize)]
pub struct VerifyOtpInput {
    pub email: String,
    pub otp: String,
}

pub async fn register_verify_otp(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(input): Json<VerifyOtpInput>,
) -> Result<Response, ApiError> {
    verify_same_origin(&headers, &state.config)?;
    let ip = client_ip(&headers);
    if !state.limiter.check_and_record(&format!("verify_otp_ip:{ip}"), 20, 600) {
        return Err(ApiError::too_many(
            "Too many verification attempts. Please wait a few minutes and try again.",
        ));
    }

    let email = normalize_email(&input.email)?;
    let otp = input.otp.trim();
    if otp.len() != 6 || !otp.chars().all(|c| c.is_ascii_digit()) {
        return Err(ApiError::bad_request("Enter the 6-digit verification code"));
    }

    let invalid_otp_msg = "Invalid or expired verification code. Please check the code or request a new one.";
    let now = now_unix();
    let row = sqlx::query_as::<_, OtpRow>(
        "SELECT id, name, password_hash, otp_hash, attempts, expires_at FROM email_otps WHERE email = $1 ORDER BY created_at DESC LIMIT 1",
    )
    .bind(&email)
    .fetch_optional(&state.pool)
    .await
    .map_err(|e| ApiError::internal(format!("DB error: {e}")))?
    .ok_or_else(|| ApiError::bad_request(invalid_otp_msg))?;

    if row.expires_at <= now {
        let _ = sqlx::query("DELETE FROM email_otps WHERE id = $1")
            .bind(&row.id)
            .execute(&state.pool)
            .await;
        return Err(ApiError::bad_request(invalid_otp_msg));
    }

    if row.attempts >= OTP_MAX_ATTEMPTS {
        let _ = sqlx::query("DELETE FROM email_otps WHERE id = $1")
            .bind(&row.id)
            .execute(&state.pool)
            .await;
        return Err(ApiError::too_many(
            "Too many incorrect attempts. Please request a new verification code.",
        ));
    }

    let candidate_hash = hash_otp(&state.config.session_secret, &email, otp)?;
    if !const_time_eq(candidate_hash.as_bytes(), row.otp_hash.as_bytes()) {
        sqlx::query("UPDATE email_otps SET attempts = attempts + 1 WHERE id = $1")
            .bind(&row.id)
            .execute(&state.pool)
            .await
            .map_err(|e| ApiError::internal(format!("DB error: {e}")))?;
        return Err(ApiError::bad_request(invalid_otp_msg));
    }

    let existing: Option<String> = sqlx::query_scalar("SELECT id FROM users WHERE email = $1")
        .bind(&email)
        .fetch_optional(&state.pool)
        .await
        .map_err(|e| ApiError::internal(format!("DB error: {e}")))?;
    if existing.is_some() {
        let _ = sqlx::query("DELETE FROM email_otps WHERE email = $1")
            .bind(&email)
            .execute(&state.pool)
            .await;
        return Err(ApiError::bad_request(invalid_otp_msg));
    }

    let user_id = Uuid::new_v4().to_string();
    sqlx::query(
        "INSERT INTO users (id, name, email, password_hash, email_verified, created_at, updated_at) VALUES ($1, $2, $3, $4, 1, $5, $6)",
    )
    .bind(&user_id)
    .bind(&row.name)
    .bind(&email)
    .bind(&row.password_hash)
    .bind(now)
    .bind(now)
    .execute(&state.pool)
    .await
    .map_err(|e| ApiError::internal(format!("DB error: {e}")))?;

    let _ = sqlx::query("DELETE FROM email_otps WHERE email = $1")
        .bind(&email)
        .execute(&state.pool)
        .await;

    let headers = create_session_headers(&state, &user_id).await?;
    let (user, progress) = load_user_and_progress(&state.pool, &user_id).await?;

    Ok((
        StatusCode::CREATED,
        headers,
        Json(json!({
            "user": user,
            "progress": progress,
            "needsProfileSetup": true
        })),
    )
        .into_response())
}

#[derive(Deserialize)]
pub struct LoginInput {
    pub email: String,
    pub password: String,
}

const DUMMY_ARGON2_HASH: &str =
    "$argon2id$v=19$m=19456,t=2,p=1$c29tZXNhbHQxMjM0NTY3OA$R8w6Q0fK0fJ2kF8N3sP4oQ7rU9vW1xY3zB5cD7eF9gH";

pub async fn login(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(input): Json<LoginInput>,
) -> Result<Response, ApiError> {
    verify_same_origin(&headers, &state.config)?;
    let ip = client_ip(&headers);
    if !state.limiter.check_and_record(&format!("login_ip:{ip}"), 15, 600) {
        return Err(ApiError::too_many(
            "Too many login attempts from this network. Please wait a few minutes.",
        ));
    }

    let email = normalize_email(&input.email)?;
    if input.password.is_empty() || input.password.len() > 128 {
        return Err(ApiError::bad_request("Please enter your password"));
    }

    if !state.limiter.check_and_record(&format!("login_email:{email}"), 8, 600) {
        return Err(ApiError::too_many(
            "Too many login attempts. Please wait a few minutes and try again.",
        ));
    }

    let user = sqlx::query_as::<_, UserRow>("SELECT * FROM users WHERE email = $1")
        .bind(&email)
        .fetch_optional(&state.pool)
        .await
        .map_err(|e| ApiError::internal(format!("DB error: {e}")))?;

    let valid = match user.as_ref().and_then(|u| u.password_hash.as_deref()) {
        Some(pw_hash) => verify_password(&input.password, pw_hash),
        None => {
            let _ = verify_password(&input.password, DUMMY_ARGON2_HASH);
            false
        }
    };

    if !valid {
        return Err(ApiError::unauthorized("Invalid email or password"));
    }

    let user_id = user.unwrap().id;
    let headers = create_session_headers(&state, &user_id).await?;
    let (pub_user, progress) = load_user_and_progress(&state.pool, &user_id).await?;

    Ok((
        StatusCode::OK,
        headers,
        Json(json!({
            "user": pub_user,
            "progress": progress
        })),
    )
        .into_response())
}

pub async fn logout(
    State(state): State<Arc<AppState>>,
    req_headers: HeaderMap,
) -> Result<Response, ApiError> {
    verify_same_origin(&req_headers, &state.config)?;
    if let Some(claims) = extract_session_claims(&req_headers, &state.config.session_secret) {
        verify_csrf_double_submit(&req_headers, &state.config)?;
        let _ = sqlx::query("DELETE FROM sessions WHERE id = $1")
            .bind(&claims.session_id)
            .execute(&state.pool)
            .await;
    }
    let mut headers = HeaderMap::new();
    headers.append(SET_COOKIE, clear_session_cookie(state.config.is_https()));
    headers.append(SET_COOKIE, clear_csrf_cookie(state.config.is_https()));
    Ok((StatusCode::OK, headers, Json(json!({ "ok": true }))).into_response())
}

fn redirect_with_auth_error(msg: &str) -> Response {
    let encoded: String = form_urlencoded::byte_serialize(msg.as_bytes()).collect();
    Redirect::to(&format!("/?auth_error={encoded}")).into_response()
}

pub async fn google_start(State(state): State<Arc<AppState>>) -> Response {
    let Some(client_id) = state.config.google_client_id.as_deref() else {
        tracing::warn!("Google Sign-In attempted while GOOGLE_CLIENT_ID is unset");
        return redirect_with_auth_error("Google Sign-In is temporarily unavailable.");
    };
    if state.config.google_client_secret.is_none() {
        tracing::warn!("Google Sign-In attempted while GOOGLE_CLIENT_SECRET is unset");
        return redirect_with_auth_error("Google Sign-In is temporarily unavailable.");
    }

    let oauth_state = random_hex_token(24);
    let now = now_unix();
    let _ = sqlx::query("DELETE FROM oauth_states WHERE expires_at <= $1")
        .bind(now)
        .execute(&state.pool)
        .await;

    if let Err(e) = sqlx::query("INSERT INTO oauth_states (state, expires_at) VALUES ($1, $2)")
        .bind(&oauth_state)
        .bind(now + 600)
        .execute(&state.pool)
        .await
    {
        tracing::error!("Failed to store Google OAuth state: {e}");
        return redirect_with_auth_error("Could not start Google Sign-In. Please try again.");
    }

    let redirect_uri = match build_google_redirect_uri(&state.config) {
        Ok(u) => u,
        Err(reason) => {
            tracing::error!("Blocked unsafe Google OAuth redirect URI: {reason}");
            return redirect_with_auth_error("Google Sign-In is temporarily unavailable.");
        }
    };
    let Ok(state_digest) = oauth_state_digest(&state.config.session_secret, &oauth_state) else {
        return redirect_with_auth_error("Could not start Google Sign-In. Please try again.");
    };
    let Ok(oauth_cookie) = build_oauth_cookie(&state_digest, state.config.is_https(), 600) else {
        return redirect_with_auth_error("Could not start Google Sign-In. Please try again.");
    };

    let url = Url::parse_with_params(
        "https://accounts.google.com/o/oauth2/v2/auth",
        &[
            ("client_id", client_id),
            ("redirect_uri", redirect_uri.as_str()),
            ("response_type", "code"),
            ("scope", "openid email profile"),
            ("state", oauth_state.as_str()),
            ("prompt", "select_account"),
        ],
    );

    match url {
        Ok(u) => {
            let mut headers = HeaderMap::new();
            headers.insert(SET_COOKIE, oauth_cookie);
            (headers, Redirect::to(u.as_str())).into_response()
        }
        Err(_) => redirect_with_auth_error("Invalid Google OAuth URL configuration."),
    }
}

#[derive(Deserialize)]
pub struct GoogleCallbackQuery {
    pub code: Option<String>,
    pub state: Option<String>,
    pub error: Option<String>,
}

#[derive(Deserialize)]
struct GoogleTokenResponse {
    access_token: String,
}

#[derive(Deserialize)]
struct GoogleUserInfo {
    sub: String,
    email: String,
    email_verified: Option<bool>,
    name: Option<String>,
}

pub async fn google_callback(
    State(state): State<Arc<AppState>>,
    req_headers: HeaderMap,
    Query(query): Query<GoogleCallbackQuery>,
) -> Response {
    let clear_oauth = clear_oauth_cookie(state.config.is_https());
    let fail = |msg: &str| {
        let mut h = HeaderMap::new();
        h.insert(SET_COOKIE, clear_oauth.clone());
        let encoded: String = form_urlencoded::byte_serialize(msg.as_bytes()).collect();
        (h, Redirect::to(&format!("/?auth_error={encoded}"))).into_response()
    };

    if let Some(err) = query.error {
        return fail(&format!("Google sign-in cancelled: {err}"));
    }

    let (Some(code), Some(oauth_state)) = (query.code, query.state) else {
        return fail("Missing Google authorization code or state.");
    };

    let (Some(client_id), Some(client_secret)) = (
        state.config.google_client_id.as_deref(),
        state.config.google_client_secret.as_deref(),
    ) else {
        tracing::warn!("Google OAuth callback attempted while credentials are unset");
        return fail("Google Sign-In is temporarily unavailable.");
    };

    let Some(cookie_digest) = get_cookie_value(&req_headers, OAUTH_COOKIE_NAME) else {
        return fail("Google sign-in session check failed. Please try again.");
    };
    let Ok(expected_digest) = oauth_state_digest(&state.config.session_secret, &oauth_state) else {
        return fail("Server error verifying Google login state.");
    };
    if !const_time_eq(cookie_digest.as_bytes(), expected_digest.as_bytes()) {
        return fail("Google sign-in state mismatch. Please try again.");
    }

    let now = now_unix();
    let stored_exp: Option<i64> =
        match sqlx::query_scalar("SELECT expires_at FROM oauth_states WHERE state = $1")
            .bind(&oauth_state)
            .fetch_optional(&state.pool)
            .await
        {
            Ok(v) => v,
            Err(e) => {
                tracing::error!("OAuth state lookup failed: {e}");
                return fail("Server error verifying Google login state.");
            }
        };

    let _ = sqlx::query("DELETE FROM oauth_states WHERE state = $1")
        .bind(&oauth_state)
        .execute(&state.pool)
        .await;

    if stored_exp.map(|exp| exp <= now).unwrap_or(true) {
        return fail("Google sign-in state expired. Please try again.");
    }

    let redirect_uri = match build_google_redirect_uri(&state.config) {
        Ok(u) => u,
        Err(reason) => {
            tracing::error!("Blocked unsafe Google OAuth redirect URI: {reason}");
            return fail("Google Sign-In is temporarily unavailable.");
        }
    };
    let token_res = state
        .http
        .post(&state.config.google_token_url)
        .form(&[
            ("code", code.as_str()),
            ("client_id", client_id),
            ("client_secret", client_secret),
            ("redirect_uri", redirect_uri.as_str()),
            ("grant_type", "authorization_code"),
        ])
        .send()
        .await;

    let token_resp = match token_res {
        Ok(r) if r.status().is_success() => match r.json::<GoogleTokenResponse>().await {
            Ok(t) => t,
            Err(e) => {
                tracing::error!("Invalid Google token JSON: {e}");
                return redirect_with_auth_error("Failed to parse Google login token.");
            }
        },
        Ok(r) => {
            let body = r.text().await.unwrap_or_default();
            tracing::error!("Google token exchange failed: {body}");
            return redirect_with_auth_error("Could not complete Google Sign-In. Please try again.");
        }
        Err(e) => {
            tracing::error!("Google token request error: {e}");
            return redirect_with_auth_error("Network error contacting Google OAuth.");
        }
    };

    let userinfo_res = state
        .http
        .get(&state.config.google_userinfo_url)
        .bearer_auth(&token_resp.access_token)
        .send()
        .await;

    let info = match userinfo_res {
        Ok(r) if r.status().is_success() => match r.json::<GoogleUserInfo>().await {
            Ok(u) => u,
            Err(e) => {
                tracing::error!("Invalid Google userinfo JSON: {e}");
                return redirect_with_auth_error("Failed to read Google profile.");
            }
        },
        Ok(r) => {
            let body = r.text().await.unwrap_or_default();
            tracing::error!("Google userinfo failed: {body}");
            return redirect_with_auth_error("Failed to fetch Google user profile.");
        }
        Err(e) => {
            tracing::error!("Google userinfo network error: {e}");
            return redirect_with_auth_error("Network error reading Google profile.");
        }
    };

    if !info.email_verified.unwrap_or(false) {
        return redirect_with_auth_error("Your Google account email is not verified.");
    }

    let email = match normalize_email(&info.email) {
        Ok(e) => e,
        Err(_) => return redirect_with_auth_error("Google returned an invalid email address."),
    };

    let fallback_name = email.split('@').next().unwrap_or("Student").to_string();
    let display_name = info
        .name
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or(fallback_name);

    let existing = sqlx::query_as::<_, UserRow>(
        "SELECT * FROM users WHERE google_sub = $1 OR email = $2 LIMIT 1",
    )
    .bind(&info.sub)
    .bind(&email)
    .fetch_optional(&state.pool)
    .await;

    let (user_id, is_new) = match existing {
        Ok(Some(u)) => {
            if let Err(e) = sqlx::query(
                "UPDATE users SET google_sub = $1, email_verified = 1, updated_at = $2 WHERE id = $3",
            )
            .bind(&info.sub)
            .bind(now)
            .bind(&u.id)
            .execute(&state.pool)
            .await
            {
                tracing::error!("Failed updating Google user: {e}");
                return redirect_with_auth_error("Could not complete Google login.");
            }
            (u.id, false)
        }
        Ok(None) => {
            let new_id = Uuid::new_v4().to_string();
            if let Err(e) = sqlx::query(
                "INSERT INTO users (id, name, email, google_sub, email_verified, created_at, updated_at) VALUES ($1, $2, $3, $4, 1, $5, $6)",
            )
            .bind(&new_id)
            .bind(&display_name)
            .bind(&email)
            .bind(&info.sub)
            .bind(now)
            .bind(now)
            .execute(&state.pool)
            .await
            {
                tracing::error!("Failed creating Google user: {e}");
                return redirect_with_auth_error("Could not create account from Google Sign-In.");
            }
            (new_id, true)
        }
        Err(e) => {
            tracing::error!("DB lookup failed during Google callback: {e}");
            return redirect_with_auth_error("Database error during Google login.");
        }
    };

    let Ok(mut headers) = create_session_headers(&state, &user_id).await else {
        return redirect_with_auth_error("Could not issue session cookie.");
    };
    headers.append(SET_COOKIE, clear_oauth);
    let target = if is_new {
        "/?auth=google_signup"
    } else {
        "/?auth=google_login"
    };
    (headers, Redirect::to(target)).into_response()
}

pub async fn get_me(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let user_id = require_user_id(&headers, &state).await?;
    let (user, progress) = load_user_and_progress(&state.pool, &user_id).await?;
    let mut resp_headers = HeaderMap::new();
    if get_cookie_value(&headers, CSRF_COOKIE_NAME).is_none() {
        let csrf_cookie = build_csrf_cookie(
            &random_hex_token(24),
            state.config.is_https(),
            SESSION_TTL_SECS,
        )?;
        resp_headers.insert(SET_COOKIE, csrf_cookie);
    }
    Ok((
        StatusCode::OK,
        resp_headers,
        Json(json!({
            "user": user,
            "progress": progress
        })),
    )
        .into_response())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProfileInput {
    pub name: String,
    pub exam: String,
    pub qualification: Option<String>,
    pub status: Option<String>,
    pub shift: Option<String>,
    pub daily_time: String,
    pub language: Option<String>,
    pub level: Option<String>,
    pub theme: Option<String>,
    pub notify_daily: Option<bool>,
    pub notify_test: Option<bool>,
    pub notify_announcements: Option<bool>,
}

pub async fn update_profile(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(input): Json<UpdateProfileInput>,
) -> Result<Json<Value>, ApiError> {
    let user_id = require_user_id(&headers, &state).await?;
    verify_csrf_double_submit(&headers, &state.config)?;
    let name = validate_clean_name(&input.name, "Please enter a valid full name (1–80 characters)")?;
    let exam = require_allowed(&input.exam, ALLOWED_EXAMS, "exam")?;
    let daily_time = require_allowed(&input.daily_time, ALLOWED_DAILY_TIMES, "dailyTime")?;

    let now = now_unix();
    let existing = sqlx::query_as::<_, UserRow>("SELECT * FROM users WHERE id = $1")
        .bind(&user_id)
        .fetch_optional(&state.pool)
        .await
        .map_err(|e| ApiError::internal(format!("DB error: {e}")))?
        .ok_or_else(|| ApiError::unauthorized("Account not found"))?;

    let qualification = match input.qualification.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(q) => require_allowed(q, ALLOWED_QUALS, "qualification")?,
        None => existing.qualification.as_str(),
    };
    let status = match input.status.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(st) => require_allowed(st, ALLOWED_STATUSES, "status")?,
        None => existing.status.as_str(),
    };
    let shift = match input.shift.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(sh) => require_allowed(sh, ALLOWED_SHIFTS, "shift")?,
        None => existing.shift.as_str(),
    };
    let language = match input.language.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(lg) => require_allowed(lg, ALLOWED_LANGUAGES, "language")?,
        None => existing.language.as_str(),
    };
    let level = match input.level.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(lv) => require_allowed(lv, ALLOWED_LEVELS, "level")?,
        None => existing.level.as_str(),
    };
    let theme = match input.theme.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(th) => require_allowed(th, ALLOWED_THEMES, "theme")?,
        None => existing.theme.as_str(),
    };
    let notify_daily = input.notify_daily.unwrap_or(existing.notify_daily);
    let notify_test = input.notify_test.unwrap_or(existing.notify_test);
    let notify_announcements = input
        .notify_announcements
        .unwrap_or(existing.notify_announcements);

    sqlx::query(
        "UPDATE users SET name = $1, exam = $2, qualification = $3, status = $4, shift = $5, daily_time = $6, language = $7, level = $8, theme = $9, notify_daily = $10, notify_test = $11, notify_announcements = $12, updated_at = $13 WHERE id = $14",
    )
    .bind(&name)
    .bind(exam)
    .bind(qualification)
    .bind(status)
    .bind(shift)
    .bind(daily_time)
    .bind(language)
    .bind(level)
    .bind(theme)
    .bind(notify_daily)
    .bind(notify_test)
    .bind(notify_announcements)
    .bind(now)
    .bind(&user_id)
    .execute(&state.pool)
    .await
    .map_err(|e| ApiError::internal(format!("DB error: {e}")))?;

    let (user, _) = load_user_and_progress(&state.pool, &user_id).await?;
    Ok(Json(json!({ "user": user })))
}

fn validate_progress_payload(progress: &Value) -> Result<(), ApiError> {
    let Some(obj) = progress.as_object() else {
        return Err(ApiError::bad_request("Progress payload must be an object"));
    };
    const ALLOWED_KEYS: &[&str] = &[
        "stats",
        "planDate",
        "planDone",
        "planTopics",
        "syllabusDone",
        "bookmarks",
        "recentTopics",
    ];
    for key in obj.keys() {
        if !ALLOWED_KEYS.contains(&key.as_str()) {
            return Err(ApiError::bad_request("Unsupported progress field"));
        }
    }
    if let Some(pd) = obj.get("planDate") {
        let Some(s) = pd.as_str() else {
            return Err(ApiError::bad_request("Invalid planDate"));
        };
        if s.len() > 20 {
            return Err(ApiError::bad_request("Invalid planDate"));
        }
    }
    if let Some(done) = obj.get("planDone") {
        let Some(arr) = done.as_array() else {
            return Err(ApiError::bad_request("Invalid planDone"));
        };
        if arr.len() > 10 || !arr.iter().all(|v| v.is_boolean()) {
            return Err(ApiError::bad_request("Invalid planDone entries"));
        }
    }
    for (arr_key, max_len) in [
        ("bookmarks", 500usize),
        ("recentTopics", 20usize),
        ("syllabusDone", 500usize),
        ("planTopics", 20usize),
    ] {
        if let Some(v) = obj.get(arr_key) {
            let Some(arr) = v.as_array() else {
                return Err(ApiError::bad_request(format!("Invalid {arr_key}")));
            };
            if arr.len() > max_len {
                return Err(ApiError::bad_request(format!("{arr_key} exceeds limit")));
            }
        }
    }
    if let Some(stats) = obj.get("stats") {
        let Some(st_obj) = stats.as_object() else {
            return Err(ApiError::bad_request("Invalid stats object"));
        };
        if let Some(days) = st_obj.get("activityDays") {
            let Some(arr) = days.as_array() else {
                return Err(ApiError::bad_request("Invalid activityDays"));
            };
            if arr.len() > 1095 || !arr.iter().all(|v| v.as_str().map(|s| s.len() <= 20).unwrap_or(false)) {
                return Err(ApiError::bad_request("Invalid activityDays entries"));
            }
        }
        if let Some(ct) = st_obj.get("completedTopics") {
            let Some(arr) = ct.as_array() else {
                return Err(ApiError::bad_request("Invalid completedTopics"));
            };
            if arr.len() > 500 {
                return Err(ApiError::bad_request("completedTopics exceeds limit"));
            }
        }
    }
    Ok(())
}

pub async fn update_progress(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(progress): Json<Value>,
) -> Result<Json<Value>, ApiError> {
    let user_id = require_user_id(&headers, &state).await?;
    verify_csrf_double_submit(&headers, &state.config)?;
    validate_progress_payload(&progress)?;
    let raw = serde_json::to_string(&progress)
        .map_err(|e| ApiError::bad_request(format!("Invalid JSON: {e}")))?;
    if raw.len() > 262_144 {
        return Err(ApiError::bad_request("Progress payload too large"));
    }

    let now = now_unix();
    sqlx::query(
        "INSERT INTO user_progress (user_id, state_json, updated_at) VALUES ($1, $2, $3) ON CONFLICT(user_id) DO UPDATE SET state_json = EXCLUDED.state_json, updated_at = EXCLUDED.updated_at",
    )
    .bind(&user_id)
    .bind(&raw)
    .bind(now)
    .execute(&state.pool)
    .await
    .map_err(|e| ApiError::internal(format!("DB error: {e}")))?;

    Ok(Json(json!({ "ok": true })))
}

pub async fn delete_account(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let user_id = require_user_id(&headers, &state).await?;
    verify_csrf_double_submit(&headers, &state.config)?;

    let email: Option<String> = sqlx::query_scalar("SELECT email FROM users WHERE id = $1")
        .bind(&user_id)
        .fetch_optional(&state.pool)
        .await
        .map_err(|e| ApiError::internal(format!("DB error: {e}")))?;

    let mut tx = state
        .pool
        .begin()
        .await
        .map_err(|e| ApiError::internal(format!("DB error: {e}")))?;

    sqlx::query("DELETE FROM test_attempts WHERE user_id = $1")
        .bind(&user_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| ApiError::internal(format!("DB error: {e}")))?;

    sqlx::query("DELETE FROM daily_attempts WHERE user_id = $1")
        .bind(&user_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| ApiError::internal(format!("DB error: {e}")))?;

    sqlx::query("DELETE FROM user_resource_status WHERE user_id = $1")
        .bind(&user_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| ApiError::internal(format!("DB error: {e}")))?;

    sqlx::query("DELETE FROM sessions WHERE user_id = $1")
        .bind(&user_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| ApiError::internal(format!("DB error: {e}")))?;

    sqlx::query("DELETE FROM user_progress WHERE user_id = $1")
        .bind(&user_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| ApiError::internal(format!("DB error: {e}")))?;

    if let Some(em) = email {
        sqlx::query("DELETE FROM email_otps WHERE email = $1")
            .bind(em)
            .execute(&mut *tx)
            .await
            .map_err(|e| ApiError::internal(format!("DB error: {e}")))?;
    }

    sqlx::query("DELETE FROM users WHERE id = $1")
        .bind(&user_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| ApiError::internal(format!("DB error: {e}")))?;

    tx.commit()
        .await
        .map_err(|e| ApiError::internal(format!("DB error: {e}")))?;

    let mut resp_headers = HeaderMap::new();
    resp_headers.append(SET_COOKIE, clear_session_cookie(state.config.is_https()));
    resp_headers.append(SET_COOKIE, clear_csrf_cookie(state.config.is_https()));
    Ok((StatusCode::OK, resp_headers, Json(json!({ "deleted": true }))).into_response())
}
