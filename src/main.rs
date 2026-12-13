mod auth;
mod config;
mod db;
mod email;
mod questions;
mod study;

use auth::AppState;
use axum::{
    extract::{Path, Request, State},
    http::{
        header::{
            CACHE_CONTROL, CONTENT_SECURITY_POLICY, CONTENT_TYPE, REFERRER_POLICY,
            STRICT_TRANSPORT_SECURITY, X_CONTENT_TYPE_OPTIONS, X_FRAME_OPTIONS,
        },
        HeaderName, HeaderValue, StatusCode,
    },
    middleware::{self, Next},
    response::{Html, IntoResponse, Response},
    routing::{get, post, put},
    Json, Router,
};
use config::Config;
use email::ProductionEmailSender;
use questions::QuestionStore;
use serde_json::{json, Value};
use std::{net::SocketAddr, sync::Arc};
use tower_http::{compression::CompressionLayer, trace::TraceLayer};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

const EMBEDDED_OFFLINE_HTML: &str = include_str!("../offline.html");
const EMBEDDED_MANIFEST: &str = include_str!("../manifest.webmanifest");
const EMBEDDED_SW_JS: &str = include_str!("../sw.js");
const EMBEDDED_OG_IMAGE: &[u8] = include_bytes!("../og-image.png");
const EMBEDDED_ICON_192: &[u8] = include_bytes!("../icon-192.png");
const EMBEDDED_ICON_512: &[u8] = include_bytes!("../icon-512.png");

struct ExamSeo {
    slug: &'static str,
    id: &'static str,
    pattern: &'static str,
    posts: &'static str,
    overview: &'static str,
}

const EXAM_SEO_PAGES: &[ExamSeo] = &[
    ExamSeo {
        slug: "group-1",
        id: "Group 1",
        pattern: "Prelims + Mains + Interview",
        posts: "Deputy Collector, DSP & State Civil Services",
        overview: "Three-stage state executive selection covering Degree-standard General Studies and Aptitude.",
    },
    ExamSeo {
        slug: "group-2",
        id: "Group 2",
        pattern: "Prelims + Descriptive Mains",
        posts: "Municipal Commissioner, Sub-Registrar & Civil Posts",
        overview: "Combined Civil Services Examination-II (Interview / Executive & General Mains track).",
    },
    ExamSeo {
        slug: "group-2a",
        id: "Group 2A",
        pattern: "Prelims + CBT Mains · Non-interview",
        posts: "ASO, Senior Inspector & Audit Assistant Posts",
        overview: "Combined Civil Services Examination-II non-interview track filled through objective Computer-Based Mains.",
    },
    ExamSeo {
        slug: "group-4",
        id: "Group 4",
        pattern: "Single Objective Paper (200 Qs)",
        posts: "Junior Assistant, Typist & Bill Collector",
        overview: "Direct selection single OMR exam combining General Tamil (or English Eligibility) with SSLC-standard General Studies.",
    },
    ExamSeo {
        slug: "vao",
        id: "VAO",
        pattern: "Part of Group 4 Single Exam",
        posts: "Village Administrative Officer & Revenue Posts",
        overview: "Selected through TNPSC Group 4 merit list with emphasis on SSLC General Studies, Tamil & Rural Administration.",
    },
];

pub fn build_router(state: Arc<AppState>) -> Router {
    let trace_layer = TraceLayer::new_for_http().make_span_with(|req: &Request| {
        tracing::info_span!(
            "http",
            method = %req.method(),
            path = %req.uri().path()
        )
    });

    let compressed_routes = Router::new()
        .route("/", get(serve_index))
        .route("/assets/{*path}", get(serve_asset))
        .route("/exams/{slug}", get(serve_exam_page))
        .route("/robots.txt", get(serve_robots))
        .route("/sitemap.xml", get(serve_sitemap))
        .route("/manifest.webmanifest", get(serve_manifest))
        .route("/offline.html", get(serve_offline))
        .route("/sw.js", get(serve_sw))
        .route("/og-image.png", get(serve_og_image))
        .route("/icon-192.png", get(serve_icon_192))
        .route("/icon-512.png", get(serve_icon_512))
        .route("/api/health", get(health))
        .route("/api/questions/summary", get(questions::get_summary))
        .route("/api/questions", get(questions::get_questions))
        .route("/api/auth/config", get(auth::auth_config))
        .route("/api/auth/register/request-otp", post(auth::register_request_otp))
        .route("/api/auth/register/verify-otp", post(auth::register_verify_otp))
        .route("/api/auth/login", post(auth::login))
        .route("/api/auth/logout", post(auth::logout))
        .route("/api/auth/google", get(auth::google_start))
        .route("/api/auth/google/callback", get(auth::google_callback))
        .route("/api/me", get(auth::get_me).delete(auth::delete_account))
        .route("/api/me/profile", put(auth::update_profile))
        .route("/api/me/progress", put(auth::update_progress))
        .route("/api/resources", get(study::get_resources))
        .route("/api/resources/{id}", get(study::get_resource_by_id))
        .route("/api/resources/{id}/status", put(study::update_resource_status))
        .route("/api/dashboard", get(study::get_dashboard))
        .route("/api/tests", get(study::get_tests_catalog))
        .route("/api/tests/submit", post(study::submit_test))
        .route("/api/tests/attempts/{id}", get(study::get_attempt_by_id))
        .route("/api/tests/{id}", get(study::get_test_by_id))
        .route("/api/batch-questions", get(study::get_batch_questions))
        .route("/api/daily", get(study::get_daily))
        .route("/api/daily/answer", post(study::submit_daily_answer))
        .route("/api/progress", get(study::get_progress_analytics))
        .fallback(get(serve_spa_fallback))
        .layer(CompressionLayer::new());

    Router::new()
        // Stream PDF/document byte-ranges uncompressed so Content-Length & 206 Partial Content stay intact
        .route("/api/resources/{id}/content", get(study::stream_resource_content))
        .merge(compressed_routes)
        .layer(middleware::from_fn_with_state(
            state.clone(),
            security_headers_middleware,
        ))
        .layer(trace_layer)
        .with_state(state)
}

async fn security_headers_middleware(
    State(state): State<Arc<AppState>>,
    req: Request,
    next: Next,
) -> Response {
    let mut res = next.run(req).await;
    let headers = res.headers_mut();
    headers.insert(X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    headers.insert(X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    headers.insert(
        REFERRER_POLICY,
        HeaderValue::from_static("strict-origin-when-cross-origin"),
    );
    headers.insert(
        HeaderName::from_static("permissions-policy"),
        HeaderValue::from_static("camera=(), microphone=(), geolocation=()"),
    );
    if !headers.contains_key(CONTENT_SECURITY_POLICY) {
        headers.insert(
            CONTENT_SECURITY_POLICY,
            HeaderValue::from_static(
                "default-src 'self'; frame-ancestors 'none'; base-uri 'self'; object-src 'none'",
            ),
        );
    }
    if state.config.is_https() {
        headers.insert(
            STRICT_TRANSPORT_SECURITY,
            HeaderValue::from_static("max-age=31536000; includeSubDomains"),
        );
    }
    res
}

fn html_with_csp(raw: String, base: &str) -> Response {
    let nonce = auth::random_hex_token(16);
    let html = raw
        .replace("https://tnpschub.fly.dev", base)
        .replace("<script>", &format!("<script nonce=\"{nonce}\">"));

    let csp = format!(
        "default-src 'self'; script-src 'self' 'nonce-{nonce}'; style-src 'self' 'unsafe-inline' https://fonts.googleapis.com; font-src 'self' data: https://fonts.gstatic.com; img-src 'self' data: blob: https:; connect-src 'self'; worker-src 'self' blob:; frame-ancestors 'none'; base-uri 'self'; object-src 'none'; form-action 'self' https://accounts.google.com"
    );
    let mut res = Html(html).into_response();
    if let Ok(val) = HeaderValue::from_str(&csp) {
        res.headers_mut().insert(CONTENT_SECURITY_POLICY, val);
    }
    res
}

async fn read_html_template() -> String {
    for candidate in [
        "frontend/dist/index.html",
        concat!(env!("CARGO_MANIFEST_DIR"), "/frontend/dist/index.html"),
    ] {
        if let Ok(s) = tokio::fs::read_to_string(candidate).await {
            return s;
        }
    }
    "<!DOCTYPE html><html><head><title>TNPSCHUB</title></head><body><div id=\"root\">Frontend bundle not built.</div></body></html>".to_string()
}

async fn serve_index(State(state): State<Arc<AppState>>) -> Response {
    let raw = read_html_template().await;
    let base = state.config.app_base_url.trim_end_matches('/');
    html_with_csp(raw, base)
}

async fn serve_spa_fallback(State(state): State<Arc<AppState>>, req: Request) -> Response {
    if req.uri().path().starts_with("/api/") {
        return (StatusCode::NOT_FOUND, Json(json!({ "error": "Not found" }))).into_response();
    }
    let raw = read_html_template().await;
    let base = state.config.app_base_url.trim_end_matches('/');
    html_with_csp(raw, base)
}

async fn serve_asset(Path(rel): Path<String>) -> Response {
    let clean = rel.trim_start_matches('/');
    let valid = !clean.is_empty()
        && clean
            .split('/')
            .all(|seg| !seg.is_empty() && seg != "." && seg != ".." && !seg.contains('\\') && !seg.contains('\0'));
    if !valid {
        return (StatusCode::NOT_FOUND, "Not found").into_response();
    }

    let rel_disk = format!("frontend/dist/assets/{clean}");
    let abs_disk = format!("{}/frontend/dist/assets/{clean}", env!("CARGO_MANIFEST_DIR"));
    let bytes = match tokio::fs::read(&rel_disk).await {
        Ok(b) => b,
        Err(_) => match tokio::fs::read(&abs_disk).await {
            Ok(b) => b,
            Err(_) => return (StatusCode::NOT_FOUND, "Not found").into_response(),
        },
    };

    let ctype = if clean.ends_with(".js") || clean.ends_with(".mjs") {
        "application/javascript; charset=utf-8"
    } else if clean.ends_with(".css") {
        "text/css; charset=utf-8"
    } else if clean.ends_with(".svg") {
        "image/svg+xml"
    } else if clean.ends_with(".png") {
        "image/png"
    } else if clean.ends_with(".woff2") {
        "font/woff2"
    } else if clean.ends_with(".json") {
        "application/json; charset=utf-8"
    } else {
        "application/octet-stream"
    };

    (
        StatusCode::OK,
        [
            (CONTENT_TYPE, ctype),
            (CACHE_CONTROL, "public, max-age=31536000, immutable"),
        ],
        bytes,
    )
        .into_response()
}

async fn serve_exam_page(
    State(state): State<Arc<AppState>>,
    Path(slug): Path<String>,
) -> Response {
    let clean_slug = slug.trim().to_ascii_lowercase();
    let Some(ex) = EXAM_SEO_PAGES.iter().find(|x| x.slug == clean_slug) else {
        return (StatusCode::NOT_FOUND, "Exam page not found").into_response();
    };

    let base = state.config.app_base_url.trim_end_matches('/');
    let exam_url = format!("{base}/exams/{}", ex.slug);
    let exam_title = format!("TNPSC {} Syllabus & Exam Pattern — TNPSCHUB", ex.id);
    let exam_desc = format!(
        "TNPSC {} ({}) — {}. Practice questions, Samacheer books and mock tests on TNPSCHUB.",
        ex.id, ex.pattern, ex.posts
    );
    let course_ld = json!({
        "@context": "https://schema.org",
        "@type": "Course",
        "name": format!("TNPSC {} Preparation Plan", ex.id),
        "description": format!("{} {}", ex.overview, ex.posts),
        "url": exam_url,
        "provider": {
            "@type": "Organization",
            "name": "TNPSCHUB",
            "url": base
        }
    })
    .to_string();

    let subjects_html: String = state
        .questions
        .summaries
        .iter()
        .map(|s| {
            format!(
                "<li><b>{}</b> — {} questions ({} 4-option MCQs)</li>",
                s.name, s.total, s.mcq_count
            )
        })
        .collect();

    let page_html = format!(
        "<!DOCTYPE html><html lang=\"en\"><head>\
         <meta charset=\"UTF-8\">\
         <meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
         <title>{exam_title}</title>\
         <meta name=\"description\" content=\"{exam_desc}\">\
         <link rel=\"canonical\" href=\"{exam_url}\">\
         <script type=\"application/ld+json\">{course_ld}</script>\
         <style>body{{margin:0;background:#faf6ef;color:#16233f;font:15px/1.6 system-ui,sans-serif}}.wrap{{max-width:780px;margin:40px auto;padding:0 16px}}.card{{background:#fff;border-radius:16px;padding:28px;box-shadow:0 2px 10px rgba(16,26,48,.06)}}.btn{{display:inline-block;background:#16233f;color:#fff;padding:12px 20px;border-radius:12px;text-decoration:none;font-weight:700;margin-top:12px}}</style>\
         </head><body><div class=\"wrap\"><div class=\"card\">\
         <p style=\"font-size:12px;font-weight:700;color:#f5a623;margin:0\">{}</p>\
         <h1 style=\"margin:6px 0 8px\">TNPSC {} Syllabus &amp; Exam Pattern</h1>\
         <p style=\"color:#4b5563\">{}</p>\
         <p><b>Key posts:</b> {}</p>\
         <a class=\"btn\" href=\"/\">Open TNPSCHUB {} Portal →</a>\
         <h3 style=\"margin-top:24px\">Subject Question Bank Coverage</h3>\
         <ul>{}</ul>\
         </div></div></body></html>",
        ex.pattern, ex.id, ex.overview, ex.posts, ex.id, subjects_html
    );

    html_with_csp(page_html, base)
}

async fn serve_robots(State(state): State<Arc<AppState>>) -> Response {
    let base = state.config.app_base_url.trim_end_matches('/');
    let body = format!("User-agent: *\nAllow: /\nDisallow: /api/\nSitemap: {base}/sitemap.xml\n");
    (
        StatusCode::OK,
        [
            (CONTENT_TYPE, "text/plain; charset=utf-8"),
            (CACHE_CONTROL, "public, max-age=3600"),
        ],
        body,
    )
        .into_response()
}

async fn serve_sitemap(State(state): State<Arc<AppState>>) -> Response {
    let base = state.config.app_base_url.trim_end_matches('/');
    let mut urls = format!("<url><loc>{base}/</loc><priority>1.0</priority></url>");
    for ex in EXAM_SEO_PAGES {
        urls.push_str(&format!(
            "<url><loc>{base}/exams/{}</loc><priority>0.8</priority></url>",
            ex.slug
        ));
    }
    let xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">{urls}</urlset>\n"
    );
    (
        StatusCode::OK,
        [
            (CONTENT_TYPE, "application/xml; charset=utf-8"),
            (CACHE_CONTROL, "public, max-age=3600"),
        ],
        xml,
    )
        .into_response()
}

async fn serve_manifest() -> Response {
    let text = tokio::fs::read_to_string("manifest.webmanifest")
        .await
        .unwrap_or_else(|_| EMBEDDED_MANIFEST.to_string());
    (
        StatusCode::OK,
        [
            (CONTENT_TYPE, "application/manifest+json; charset=utf-8"),
            (CACHE_CONTROL, "public, max-age=86400"),
        ],
        text,
    )
        .into_response()
}

async fn serve_offline() -> Response {
    let html = tokio::fs::read_to_string("offline.html")
        .await
        .unwrap_or_else(|_| EMBEDDED_OFFLINE_HTML.to_string());
    let mut res = Html(html).into_response();
    res.headers_mut().insert(
        CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(
            "default-src 'self'; style-src 'self' 'unsafe-inline'; frame-ancestors 'none'; base-uri 'self'; object-src 'none'",
        ),
    );
    res
}

async fn serve_sw() -> Response {
    let js = tokio::fs::read_to_string("sw.js")
        .await
        .unwrap_or_else(|_| EMBEDDED_SW_JS.to_string());
    (
        StatusCode::OK,
        [
            (CONTENT_TYPE, "application/javascript; charset=utf-8"),
            (CACHE_CONTROL, "no-cache"),
            (HeaderName::from_static("service-worker-allowed"), "/"),
        ],
        js,
    )
        .into_response()
}

async fn serve_png_asset(file_name: &str, embedded: &'static [u8], max_age: &str) -> Response {
    let bytes = tokio::fs::read(file_name)
        .await
        .unwrap_or_else(|_| embedded.to_vec());
    let mut res = (StatusCode::OK, bytes).into_response();
    res.headers_mut()
        .insert(CONTENT_TYPE, HeaderValue::from_static("image/png"));
    if let Ok(val) = HeaderValue::from_str(max_age) {
        res.headers_mut().insert(CACHE_CONTROL, val);
    }
    res
}

async fn serve_og_image() -> Response {
    serve_png_asset("og-image.png", EMBEDDED_OG_IMAGE, "public, max-age=86400").await
}

async fn serve_icon_192() -> Response {
    serve_png_asset("icon-192.png", EMBEDDED_ICON_192, "public, max-age=604800").await
}

async fn serve_icon_512() -> Response {
    serve_png_asset("icon-512.png", EMBEDDED_ICON_512, "public, max-age=604800").await
}

async fn health(State(state): State<Arc<AppState>>) -> (StatusCode, Json<Value>) {
    match sqlx::query("SELECT 1").execute(&state.pool).await {
        Ok(_) => (
            StatusCode::OK,
            Json(json!({ "status": "ok", "db": "connected" })),
        ),
        Err(e) => {
            tracing::error!("Healthcheck DB failure: {e}");
            (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(json!({ "status": "error", "db": "disconnected" })),
            )
        }
    }
}

#[tokio::main]
async fn main() {
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "tnpschub_server=info,tower_http=info".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    config::load_dotenv_file();

    let cfg = Config::from_env();
    let pool = db::init_pool(&cfg.database_url)
        .await
        .expect("Failed to initialize PostgreSQL database");

    let seeded_resources = study::seed_drive_resources(&pool, "data/drive_resources.json")
        .await
        .expect("Failed to seed Google Drive resources");

    let questions = Arc::new(
        QuestionStore::load_from_dir("questions").expect("Failed to load questions/*.json"),
    );

    let addr = SocketAddr::from(([0, 0, 0, 0], cfg.port));
    tracing::info!(
        "TNPSCHUB Rust backend listening on http://{} (base_url={}, email_otp={}, google_signin={}, questions={}, mcq_4opt={}, drive_resources={})",
        addr,
        cfg.app_base_url,
        cfg.email_enabled(),
        cfg.google_enabled(),
        questions.total_questions,
        questions.total_mcq,
        seeded_resources
    );

    let state = Arc::new(AppState {
        pool,
        config: cfg.clone(),
        email: Arc::new(ProductionEmailSender::new(cfg)),
        http: reqwest::Client::new(),
        questions,
        limiter: Arc::new(auth::RateLimiter::new()),
    });

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("Failed to bind port");

    axum::serve(listener, build_router(state))
        .await
        .expect("Server failed");
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        body::Body,
        http::{header::COOKIE, Request},
    };
    use email::{BoxFuture, EmailError, EmailSender};
    use http_body_util::BodyExt;
    use std::sync::Mutex;
    use tower::ServiceExt;

    struct MockEmailSender {
        sent: Mutex<Vec<(String, String, String)>>,
    }

    impl MockEmailSender {
        fn new() -> Self {
            Self {
                sent: Mutex::new(Vec::new()),
            }
        }
        fn last_otp(&self) -> Option<String> {
            self.sent.lock().unwrap().last().map(|x| x.2.clone())
        }
    }

    impl EmailSender for MockEmailSender {
        fn send_otp<'a>(
            &'a self,
            to_email: &'a str,
            to_name: &'a str,
            otp: &'a str,
        ) -> BoxFuture<'a, Result<(), EmailError>> {
            let entry = (to_email.to_string(), to_name.to_string(), otp.to_string());
            self.sent.lock().unwrap().push(entry);
            Box::pin(async { Ok(()) })
        }
    }

    fn test_pg_url() -> String {
        std::env::var("TEST_DATABASE_URL")
            .unwrap_or_else(|_| "postgres://postgres@127.0.0.1:5432/tnpschub_test".to_string())
    }

    async fn test_app_with_urls(
        google_token_url: String,
        google_userinfo_url: String,
    ) -> (Router, Arc<MockEmailSender>) {
        let db_url = test_pg_url();
        let schema = format!("test_{}", uuid::Uuid::new_v4().simple());
        let pool = db::init_test_pool(&db_url, &schema).await.unwrap();
        study::seed_drive_resources(
            &pool,
            concat!(env!("CARGO_MANIFEST_DIR"), "/data/drive_resources.json"),
        )
        .await
        .unwrap();
        let cfg = Config {
            port: 8080,
            app_base_url: "http://localhost:8080".to_string(),
            database_url: db_url,
            session_secret: b"super-secret-test-key-32-bytes-long".to_vec(),
            smtp_host: "smtp.gmail.com".to_string(),
            smtp_port: 587,
            smtp_user: Some("test@gmail.com".to_string()),
            smtp_pass: Some("apppass123".to_string()),
            smtp_from: Some("TNPSCHUB <test@gmail.com>".to_string()),
            resend_api_key: None,
            google_client_id: Some("test-google-client-id".to_string()),
            google_client_secret: Some("test-google-secret".to_string()),
            google_token_url,
            google_userinfo_url,
        };
        let mailer = Arc::new(MockEmailSender::new());
        let questions = Arc::new(
            QuestionStore::load_from_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/questions")).unwrap(),
        );
        let state = Arc::new(AppState {
            pool,
            config: cfg,
            email: mailer.clone(),
            http: reqwest::Client::new(),
            questions,
            limiter: Arc::new(auth::RateLimiter::new()),
        });
        (build_router(state), mailer)
    }

    fn extract_cookies(resp: &axum::response::Response) -> (String, String) {
        let mut pairs = Vec::new();
        let mut csrf = String::new();
        for val in resp.headers().get_all(axum::http::header::SET_COOKIE) {
            if let Ok(s) = val.to_str() {
                if let Some(kv) = s.split(';').next() {
                    let kv_t = kv.trim();
                    pairs.push(kv_t.to_string());
                    if let Some((k, v)) = kv_t.split_once('=') {
                        if k == "tnpschub_csrf" {
                            csrf = v.to_string();
                        }
                    }
                }
            }
        }
        (pairs.join("; "), csrf)
    }

    async fn test_app() -> (Router, Arc<MockEmailSender>) {
        test_app_with_urls(
            "https://oauth2.googleapis.com/token".to_string(),
            "https://openidconnect.googleapis.com/v1/userinfo".to_string(),
        )
        .await
    }

    async fn body_json(resp: axum::response::Response) -> Value {
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
        serde_json::from_slice(&bytes).unwrap()
    }

    #[tokio::test]
    async fn full_email_otp_signup_login_profile_and_progress_flow() {
        let (app, mailer) = test_app().await;

        // 1. Health check & auth config
        let health_res = app
            .clone()
            .oneshot(Request::get("/api/health").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(health_res.status(), StatusCode::OK);

        let cfg_res = app
            .clone()
            .oneshot(Request::get("/api/auth/config").body(Body::empty()).unwrap())
            .await
            .unwrap();
        let cfg_json = body_json(cfg_res).await;
        assert_eq!(cfg_json["googleEnabled"], true);
        assert_eq!(cfg_json["emailOtpEnabled"], true);

        // 2. Request OTP
        let req_otp = app
            .clone()
            .oneshot(
                Request::post("/api/auth/register/request-otp")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "name": "Bharath",
                            "email": "Bharath@Example.com",
                            "password": "password123"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(req_otp.status(), StatusCode::OK);
        let otp = mailer.last_otp().expect("OTP must be sent");
        assert_eq!(otp.len(), 6);

        // 3. Wrong OTP fails
        let bad_verify = app
            .clone()
            .oneshot(
                Request::post("/api/auth/register/verify-otp")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "email": "bharath@example.com",
                            "otp": "000000"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        if otp != "000000" {
            assert_eq!(bad_verify.status(), StatusCode::BAD_REQUEST);
        }

        // 4. Correct OTP creates account & returns HttpOnly cookie
        let verify_res = app
            .clone()
            .oneshot(
                Request::post("/api/auth/register/verify-otp")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "email": "bharath@example.com",
                            "otp": otp
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(verify_res.status(), StatusCode::CREATED);
        let (cookie_header, csrf_token) = extract_cookies(&verify_res);
        assert!(!csrf_token.is_empty());

        // Missing or cross-origin CSRF must be rejected with 403
        let missing_csrf = app
            .clone()
            .oneshot(
                Request::put("/api/me/profile")
                    .header("content-type", "application/json")
                    .header(COOKIE, &cookie_header)
                    .body(Body::from(
                        json!({
                            "name": "Bharath K",
                            "exam": "Group 1",
                            "qualification": "Graduate",
                            "status": "Working",
                            "shift": "Night shift",
                            "dailyTime": "2 hours",
                            "language": "English"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(missing_csrf.status(), StatusCode::FORBIDDEN);

        let evil_origin = app
            .clone()
            .oneshot(
                Request::put("/api/me/profile")
                    .header("content-type", "application/json")
                    .header("origin", "https://evil.example")
                    .header(COOKIE, &cookie_header)
                    .header("x-csrf-token", &csrf_token)
                    .body(Body::from(
                        json!({
                            "name": "Bharath K",
                            "exam": "Group 1",
                            "qualification": "Graduate",
                            "status": "Working",
                            "shift": "Night shift",
                            "dailyTime": "2 hours",
                            "language": "English"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(evil_origin.status(), StatusCode::FORBIDDEN);

        // 5. Update profile
        let prof_res = app
            .clone()
            .oneshot(
                Request::put("/api/me/profile")
                    .header("content-type", "application/json")
                    .header(COOKIE, &cookie_header)
                    .header("x-csrf-token", &csrf_token)
                    .body(Body::from(
                        json!({
                            "name": "Bharath K",
                            "exam": "Group 1",
                            "qualification": "Graduate",
                            "status": "Working",
                            "shift": "Night shift",
                            "dailyTime": "2 hours",
                            "language": "English"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(prof_res.status(), StatusCode::OK);
        let prof_json = body_json(prof_res).await;
        assert_eq!(prof_json["user"]["exam"], "Group 1");

        // 6. Save & retrieve progress
        let prog_res = app
            .clone()
            .oneshot(
                Request::put("/api/me/progress")
                    .header("content-type", "application/json")
                    .header(COOKIE, &cookie_header)
                    .header("x-csrf-token", &csrf_token)
                    .body(Body::from(
                        json!({ "stats": { "questionsPracticed": 10, "streak": 1 } }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(prog_res.status(), StatusCode::OK);

        // 6b. Logout revokes the server-side session token immediately
        let logout_res = app
            .clone()
            .oneshot(
                Request::post("/api/auth/logout")
                    .header(COOKIE, &cookie_header)
                    .header("x-csrf-token", &csrf_token)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(logout_res.status(), StatusCode::OK);

        let replayed_me = app
            .clone()
            .oneshot(
                Request::get("/api/me")
                    .header(COOKIE, &cookie_header)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(replayed_me.status(), StatusCode::UNAUTHORIZED);

        // 7. Login with email + password
        let login_res = app
            .clone()
            .oneshot(
                Request::post("/api/auth/login")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "email": "bharath@example.com",
                            "password": "password123"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(login_res.status(), StatusCode::OK);
        let login_json = body_json(login_res).await;
        assert_eq!(login_json["user"]["name"], "Bharath K");
        assert_eq!(login_json["progress"]["stats"]["questionsPracticed"], 10);

        // 8. Google OAuth redirect starts cleanly
        let google_res = app
            .clone()
            .oneshot(Request::get("/api/auth/google").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(google_res.status(), StatusCode::SEE_OTHER);
        let loc = google_res
            .headers()
            .get(axum::http::header::LOCATION)
            .unwrap()
            .to_str()
            .unwrap();
        assert!(loc.starts_with("https://accounts.google.com/o/oauth2/v2/auth"));
    }

    #[tokio::test]
    async fn otp_cooldown_brute_force_and_auth_guards() {
        let (app, mailer) = test_app().await;

        // Protected routes reject unauthenticated / tampered cookies
        let me_unauth = app
            .clone()
            .oneshot(Request::get("/api/me").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(me_unauth.status(), StatusCode::UNAUTHORIZED);

        let me_tampered = app
            .clone()
            .oneshot(
                Request::get("/api/me")
                    .header(COOKIE, "tnpschub_session=ZmFrZQ.badsignature")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(me_tampered.status(), StatusCode::UNAUTHORIZED);

        // Request OTP -> immediate second request hits 429 cooldown
        let r1 = app
            .clone()
            .oneshot(
                Request::post("/api/auth/register/request-otp")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({"name":"Kavi","email":"kavi@example.com","password":"password123"})
                            .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r1.status(), StatusCode::OK);
        let real_otp = mailer.last_otp().unwrap();
        let wrong_otp = if real_otp == "111111" { "222222" } else { "111111" };

        let r2 = app
            .clone()
            .oneshot(
                Request::post("/api/auth/register/request-otp")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({"name":"Kavi","email":"kavi@example.com","password":"password123"})
                            .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r2.status(), StatusCode::TOO_MANY_REQUESTS);

        // 5 wrong OTP attempts lock out & invalidate the OTP on the 6th try
        for _ in 0..5 {
            let bad = app
                .clone()
                .oneshot(
                    Request::post("/api/auth/register/verify-otp")
                        .header("content-type", "application/json")
                        .body(Body::from(
                            json!({"email":"kavi@example.com","otp":wrong_otp}).to_string(),
                        ))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(bad.status(), StatusCode::BAD_REQUEST);
        }
        let locked = app
            .clone()
            .oneshot(
                Request::post("/api/auth/register/verify-otp")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({"email":"kavi@example.com","otp":real_otp}).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(locked.status(), StatusCode::TOO_MANY_REQUESTS);

        // Logout clears cookie
        let logout_res = app
            .clone()
            .oneshot(Request::post("/api/auth/logout").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(logout_res.status(), StatusCode::OK);
        let set_cookie = logout_res
            .headers()
            .get(axum::http::header::SET_COOKIE)
            .unwrap()
            .to_str()
            .unwrap();
        assert!(set_cookie.contains("Max-Age=0"));
    }

    #[tokio::test]
    async fn google_oauth_callback_signup_and_returning_login() {
        // Spin up a local mock Google OAuth server
        let mock_google = Router::new()
            .route(
                "/token",
                post(|| async { Json(json!({ "access_token": "mock-google-token" })) }),
            )
            .route(
                "/userinfo",
                get(|| async {
                    Json(json!({
                        "sub": "google-sub-999",
                        "email": "priya@gmail.com",
                        "email_verified": true,
                        "name": "Priya S"
                    }))
                }),
            );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(listener, mock_google).await.unwrap();
        });

        let (app, _) = test_app_with_urls(
            format!("http://{addr}/token"),
            format!("http://{addr}/userinfo"),
        )
        .await;

        // 1. Start Google OAuth -> extract generated state param & cookie
        let start_res = app
            .clone()
            .oneshot(Request::get("/api/auth/google").body(Body::empty()).unwrap())
            .await
            .unwrap();
        let (oauth_cookie, _) = extract_cookies(&start_res);
        assert!(oauth_cookie.contains("tnpschub_oauth="));
        let loc = start_res
            .headers()
            .get(axum::http::header::LOCATION)
            .unwrap()
            .to_str()
            .unwrap();
        let parsed = url::Url::parse(loc).unwrap();
        let state_param = parsed
            .query_pairs()
            .find(|(k, _)| k == "state")
            .map(|(_, v)| v.into_owned())
            .unwrap();

        // Missing browser OAuth binding cookie must be rejected
        let cb_no_cookie = app
            .clone()
            .oneshot(
                Request::get(format!(
                    "/api/auth/google/callback?code=auth-code-1&state={state_param}"
                ))
                .body(Body::empty())
                .unwrap(),
            )
            .await
            .unwrap();
        assert!(cb_no_cookie
            .headers()
            .get(axum::http::header::LOCATION)
            .unwrap()
            .to_str()
            .unwrap()
            .starts_with("/?auth_error="));

        // 2. First callback creates Google user -> redirects to /?auth=google_signup
        let cb1 = app
            .clone()
            .oneshot(
                Request::get(format!(
                    "/api/auth/google/callback?code=auth-code-1&state={state_param}"
                ))
                .header(COOKIE, &oauth_cookie)
                .body(Body::empty())
                .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(cb1.status(), StatusCode::SEE_OTHER);
        assert_eq!(
            cb1.headers().get(axum::http::header::LOCATION).unwrap(),
            "/?auth=google_signup"
        );
        let (cookie_header, _) = extract_cookies(&cb1);

        // Replaying same state must fail
        let replay = app
            .clone()
            .oneshot(
                Request::get(format!(
                    "/api/auth/google/callback?code=auth-code-1&state={state_param}"
                ))
                .header(COOKIE, &oauth_cookie)
                .body(Body::empty())
                .unwrap(),
            )
            .await
            .unwrap();
        assert!(replay
            .headers()
            .get(axum::http::header::LOCATION)
            .unwrap()
            .to_str()
            .unwrap()
            .starts_with("/?auth_error="));

        // 3. /api/me returns Google user
        let me = app
            .clone()
            .oneshot(
                Request::get("/api/me")
                    .header(COOKIE, &cookie_header)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(me.status(), StatusCode::OK);
        let me_json = body_json(me).await;
        assert_eq!(me_json["user"]["email"], "priya@gmail.com");
        assert_eq!(me_json["user"]["hasGoogle"], true);
        assert_eq!(me_json["user"]["hasPassword"], false);

        // 4. Attempting password OTP registration or password login on Google-only email returns generic anti-enumeration responses
        let dup_otp = app
            .clone()
            .oneshot(
                Request::post("/api/auth/register/request-otp")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({"name":"Priya","email":"priya@gmail.com","password":"password123"})
                            .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(dup_otp.status(), StatusCode::OK);

        let pw_login_on_google = app
            .clone()
            .oneshot(
                Request::post("/api/auth/login")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({"email":"priya@gmail.com","password":"password123"})
                            .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(pw_login_on_google.status(), StatusCode::UNAUTHORIZED);

        // 5. Second Google OAuth login redirects to /?auth=google_login
        let start2 = app
            .clone()
            .oneshot(Request::get("/api/auth/google").body(Body::empty()).unwrap())
            .await
            .unwrap();
        let (oauth_cookie2, _) = extract_cookies(&start2);
        let state2 = url::Url::parse(
            start2
                .headers()
                .get(axum::http::header::LOCATION)
                .unwrap()
                .to_str()
                .unwrap(),
        )
        .unwrap()
        .query_pairs()
        .find(|(k, _)| k == "state")
        .map(|(_, v)| v.into_owned())
        .unwrap();

        let cb2 = app
            .clone()
            .oneshot(
                Request::get(format!(
                    "/api/auth/google/callback?code=auth-code-2&state={state2}"
                ))
                .header(COOKIE, &oauth_cookie2)
                .body(Body::empty())
                .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(
            cb2.headers().get(axum::http::header::LOCATION).unwrap(),
            "/?auth=google_login"
        );
    }

    #[tokio::test]
    async fn drive_questions_endpoints_work() {
        let (app, _) = test_app().await;

        let sum_res = app
            .clone()
            .oneshot(Request::get("/api/questions/summary").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(sum_res.status(), StatusCode::OK);
        let sum_json = body_json(sum_res).await;
        assert_eq!(sum_json["totalQuestions"], 2263);
        assert_eq!(sum_json["totalMcq"], 582);
        assert_eq!(sum_json["subjects"].as_array().unwrap().len(), 8);

        let tamil_encoded: String = url::form_urlencoded::byte_serialize("தமிழ் (Tamil)".as_bytes()).collect();
        let tamil_res = app
            .clone()
            .oneshot(
                Request::get(format!("/api/questions?subject={tamil_encoded}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(tamil_res.status(), StatusCode::OK);
        let tamil_json = body_json(tamil_res).await;
        assert_eq!(tamil_json["questions"].as_array().unwrap().len(), 179);

        let mcq_res = app
            .clone()
            .oneshot(
                Request::get("/api/questions?mcqOnly=true")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(mcq_res.status(), StatusCode::OK);
        let mcq_json = body_json(mcq_res).await;
        let mcqs = mcq_json["questions"].as_array().unwrap();
        assert_eq!(mcqs.len(), 582);
        for q in mcqs {
            let opts = q["o"].as_array().unwrap();
            let ans_idx = q["a"].as_i64().unwrap() as usize;
            assert_eq!(opts.len(), 4);
            assert_eq!(opts[ans_idx].as_str().unwrap(), q["answer"].as_str().unwrap());
        }
    }

    #[tokio::test]
    async fn unconfigured_auth_hides_internal_details() {
        let db_url = test_pg_url();
        let schema = format!("test_{}", uuid::Uuid::new_v4().simple());
        let pool = db::init_test_pool(&db_url, &schema).await.unwrap();
        study::seed_drive_resources(
            &pool,
            concat!(env!("CARGO_MANIFEST_DIR"), "/data/drive_resources.json"),
        )
        .await
        .unwrap();
        let cfg = Config {
            port: 8080,
            app_base_url: "http://localhost:8080".to_string(),
            database_url: db_url,
            session_secret: b"super-secret-test-key-32-bytes-long".to_vec(),
            smtp_host: "smtp.gmail.com".to_string(),
            smtp_port: 587,
            smtp_user: None,
            smtp_pass: None,
            smtp_from: None,
            resend_api_key: None,
            google_client_id: Some("test-google-client-id".to_string()),
            google_client_secret: None,
            google_token_url: "http://127.0.0.1:0/token".to_string(),
            google_userinfo_url: "http://127.0.0.1:0/userinfo".to_string(),
        };
        let questions = Arc::new(
            QuestionStore::load_from_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/questions")).unwrap(),
        );
        let state = Arc::new(AppState {
            pool,
            config: cfg.clone(),
            email: Arc::new(ProductionEmailSender::new(cfg)),
            http: reqwest::Client::new(),
            questions,
            limiter: Arc::new(auth::RateLimiter::new()),
        });
        let app = build_router(state);

        let otp_res = app
            .clone()
            .oneshot(
                Request::post("/api/auth/register/request-otp")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "name": "Bharath",
                            "email": "bharath@example.com",
                            "password": "password123"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(otp_res.status(), StatusCode::SERVICE_UNAVAILABLE);
        let otp_json = body_json(otp_res).await;
        let otp_err = otp_json["error"].as_str().unwrap();
        assert!(!otp_err.contains("SMTP"));
        assert!(!otp_err.contains(".env"));
        assert!(otp_err.contains("temporarily unavailable"));

        let g_res = app
            .oneshot(Request::get("/api/auth/google").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(g_res.status(), StatusCode::SEE_OTHER);
        let loc = g_res
            .headers()
            .get(axum::http::header::LOCATION)
            .unwrap()
            .to_str()
            .unwrap();
        assert!(!loc.contains("GOOGLE_CLIENT"));
        assert!(loc.contains("temporarily"));
    }

    #[tokio::test]
    async fn og_image_and_meta_tags_are_served() {
        let (app, _) = test_app().await;

        let index_res = app
            .clone()
            .oneshot(Request::get("/").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(index_res.status(), StatusCode::OK);
        let html_bytes = index_res.into_body().collect().await.unwrap().to_bytes();
        let html = String::from_utf8_lossy(&html_bytes);
        assert!(html.contains(r#"property="og:image" content="http://localhost:8080/og-image.png""#));
        assert!(html.contains(r#"name="twitter:image" content="http://localhost:8080/og-image.png""#));

        let img_res = app
            .oneshot(Request::get("/og-image.png").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(img_res.status(), StatusCode::OK);
        assert_eq!(
            img_res.headers().get(CONTENT_TYPE).unwrap(),
            "image/png"
        );
        let bytes = img_res.into_body().collect().await.unwrap().to_bytes();
        assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
        assert!(bytes.len() > 10_000);
    }

    #[tokio::test]
    async fn rate_limiting_blocks_login_bruteforce_and_ip_otp_floods() {
        let (app, _) = test_app().await;

        for i in 0..8 {
            let res = app
                .clone()
                .oneshot(
                    Request::post("/api/auth/login")
                        .header("content-type", "application/json")
                        .header("fly-client-ip", format!("198.51.100.{i}"))
                        .body(Body::from(
                            json!({"email":"victim@example.com","password":"wrongpass"}).to_string(),
                        ))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
        }

        let blocked_login = app
            .clone()
            .oneshot(
                Request::post("/api/auth/login")
                    .header("content-type", "application/json")
                    .header("fly-client-ip", "198.51.100.99")
                    .body(Body::from(
                        json!({"email":"victim@example.com","password":"wrongpass"}).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(blocked_login.status(), StatusCode::TOO_MANY_REQUESTS);

        for i in 0..10 {
            let res = app
                .clone()
                .oneshot(
                    Request::post("/api/auth/register/request-otp")
                        .header("content-type", "application/json")
                        .header("fly-client-ip", "203.0.113.5")
                        .body(Body::from(
                            json!({
                                "name": "Test User",
                                "email": format!("flood{i}@example.com"),
                                "password": "password123"
                            })
                            .to_string(),
                        ))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(res.status(), StatusCode::OK);
        }

        let blocked_ip_otp = app
            .oneshot(
                Request::post("/api/auth/register/request-otp")
                    .header("content-type", "application/json")
                    .header("fly-client-ip", "203.0.113.5")
                    .body(Body::from(
                        json!({
                            "name": "Test User",
                            "email": "flood10@example.com",
                            "password": "password123"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(blocked_ip_otp.status(), StatusCode::TOO_MANY_REQUESTS);
    }

    #[tokio::test]
    async fn validation_security_headers_and_account_deletion_work() {
        let (app, mailer) = test_app().await;

        // 1. Check security headers & per-request CSP nonce on index
        let idx1 = app
            .clone()
            .oneshot(Request::get("/").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(idx1.status(), StatusCode::OK);
        assert_eq!(
            idx1.headers().get(X_CONTENT_TYPE_OPTIONS).unwrap(),
            "nosniff"
        );
        assert_eq!(idx1.headers().get(X_FRAME_OPTIONS).unwrap(), "DENY");
        let csp1 = idx1
            .headers()
            .get(CONTENT_SECURITY_POLICY)
            .unwrap()
            .to_str()
            .unwrap()
            .to_string();
        assert!(csp1.contains("'nonce-"));
        assert!(!csp1.contains("script-src 'self' 'unsafe-inline'"));

        // 2. Signup user, test invalid profile/progress rejection, then permanently delete account
        let _ = app
            .clone()
            .oneshot(
                Request::post("/api/auth/register/request-otp")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({"name":"Meena","email":"meena@example.com","password":"password123"})
                            .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        let otp = mailer.last_otp().unwrap();
        let verify_res = app
            .clone()
            .oneshot(
                Request::post("/api/auth/register/verify-otp")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({"email":"meena@example.com","otp":otp}).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(verify_res.status(), StatusCode::CREATED);
        let (cookie_header, csrf_token) = extract_cookies(&verify_res);

        // Invalid exam enum rejected
        let bad_prof = app
            .clone()
            .oneshot(
                Request::put("/api/me/profile")
                    .header("content-type", "application/json")
                    .header(COOKIE, &cookie_header)
                    .header("x-csrf-token", &csrf_token)
                    .body(Body::from(
                        json!({
                            "name": "Meena",
                            "exam": "Group 999",
                            "shift": "Evening",
                            "dailyTime": "1 hour",
                            "language": "Tamil"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad_prof.status(), StatusCode::BAD_REQUEST);

        // Unsupported progress field rejected
        let bad_prog = app
            .clone()
            .oneshot(
                Request::put("/api/me/progress")
                    .header("content-type", "application/json")
                    .header(COOKIE, &cookie_header)
                    .header("x-csrf-token", &csrf_token)
                    .body(Body::from(json!({ "evilKey": "bad" }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad_prog.status(), StatusCode::BAD_REQUEST);

        // Delete account permanently removes user & invalidates session
        let del_res = app
            .clone()
            .oneshot(
                Request::delete("/api/me")
                    .header(COOKIE, &cookie_header)
                    .header("x-csrf-token", &csrf_token)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(del_res.status(), StatusCode::OK);

        let me_after = app
            .clone()
            .oneshot(
                Request::get("/api/me")
                    .header(COOKIE, &cookie_header)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(me_after.status(), StatusCode::UNAUTHORIZED);

        let login_after = app
            .clone()
            .oneshot(
                Request::post("/api/auth/login")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({"email":"meena@example.com","password":"password123"}).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(login_after.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn seo_routes_compression_and_pwa_assets_are_served() {
        let (app, _email) = test_app().await;

        let index_gz = app
            .clone()
            .oneshot(
                Request::get("/")
                    .header("accept-encoding", "gzip")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(index_gz.status(), StatusCode::OK);
        assert_eq!(
            index_gz
                .headers()
                .get(axum::http::header::CONTENT_ENCODING)
                .and_then(|v| v.to_str().ok()),
            Some("gzip")
        );

        let robots = app
            .clone()
            .oneshot(Request::get("/robots.txt").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(robots.status(), StatusCode::OK);
        let robots_txt = String::from_utf8(
            robots
                .into_body()
                .collect()
                .await
                .unwrap()
                .to_bytes()
                .to_vec(),
        )
        .unwrap();
        assert!(robots_txt.contains("Sitemap: http://localhost:8080/sitemap.xml"));

        let sitemap = app
            .clone()
            .oneshot(Request::get("/sitemap.xml").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(sitemap.status(), StatusCode::OK);
        let sitemap_xml = String::from_utf8(
            sitemap
                .into_body()
                .collect()
                .await
                .unwrap()
                .to_bytes()
                .to_vec(),
        )
        .unwrap();
        assert!(sitemap_xml.contains("/exams/group-4"));
        assert!(sitemap_xml.contains("/exams/vao"));

        let g4 = app
            .clone()
            .oneshot(Request::get("/exams/group-4").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(g4.status(), StatusCode::OK);
        let g4_html = String::from_utf8(
            g4.into_body().collect().await.unwrap().to_bytes().to_vec(),
        )
        .unwrap();
        assert!(g4_html.contains("TNPSC Group 4 Syllabus"));
        assert!(g4_html.contains("\"@type\":\"Course\""));
        assert!(g4_html.contains("<link rel=\"canonical\" href=\"http://localhost:8080/exams/group-4\">"));

        let missing_exam = app
            .clone()
            .oneshot(Request::get("/exams/unknown").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(missing_exam.status(), StatusCode::NOT_FOUND);

        for (path, expected_ct) in [
            ("/manifest.webmanifest", "application/manifest+json"),
            ("/sw.js", "application/javascript"),
            ("/offline.html", "text/html"),
            ("/icon-192.png", "image/png"),
            ("/icon-512.png", "image/png"),
        ] {
            let res = app
                .clone()
                .oneshot(Request::get(path).body(Body::empty()).unwrap())
                .await
                .unwrap();
            assert_eq!(res.status(), StatusCode::OK, "path={path}");
            let ct = res
                .headers()
                .get(CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .unwrap_or("");
            assert!(ct.contains(expected_ct), "path={path} ct={ct}");
        }
    }

    #[tokio::test]
    async fn drive_resources_tests_daily_and_progress_flow() {
        let (app, mailer) = test_app().await;

        let _ = app
            .clone()
            .oneshot(
                Request::post("/api/auth/register/request-otp")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({"name":"Priya Kumar","email":"priya@example.com","password":"password123"})
                            .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        let otp = mailer.last_otp().unwrap();
        let verify_res = app
            .clone()
            .oneshot(
                Request::post("/api/auth/register/verify-otp")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({"email":"priya@example.com","otp":otp}).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(verify_res.status(), StatusCode::CREATED);
        let (cookie_header, csrf_token) = extract_cookies(&verify_res);

        // 1. Google Drive Resources loaded from PostgreSQL
        let res_list = app
            .clone()
            .oneshot(
                Request::get("/api/resources")
                    .header(COOKIE, &cookie_header)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res_list.status(), StatusCode::OK);
        let res_json = body_json(res_list).await;
        assert_eq!(res_json["totalCount"], 131);
        let first_id = res_json["items"][0]["id"].as_str().unwrap().to_string();

        let upd_res = app
            .clone()
            .oneshot(
                Request::put(format!("/api/resources/{first_id}/status"))
                    .header("content-type", "application/json")
                    .header(COOKIE, &cookie_header)
                    .header("x-csrf-token", &csrf_token)
                    .body(Body::from(json!({"completed": true, "saved": true}).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(upd_res.status(), StatusCode::OK);
        let upd_json = body_json(upd_res).await;
        assert_eq!(upd_json["completed"], true);
        assert_eq!(upd_json["saved"], true);

        let item_res = app
            .clone()
            .oneshot(
                Request::get(format!("/api/resources/{first_id}"))
                    .header(COOKIE, &cookie_header)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(item_res.status(), StatusCode::OK);
        let item_json = body_json(item_res).await;
        assert_eq!(item_json["item"]["id"], first_id);

        let unauth_stream = app
            .clone()
            .oneshot(
                Request::get(format!("/api/resources/{first_id}/content"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unauth_stream.status(), StatusCode::UNAUTHORIZED);

        let missing_stream = app
            .clone()
            .oneshot(
                Request::get("/api/resources/gd_nonexistent/content")
                    .header(COOKIE, &cookie_header)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(missing_stream.status(), StatusCode::NOT_FOUND);

        // 2. Fetch tests catalog & runner questions, submit mock test
        let cat_res = app
            .clone()
            .oneshot(
                Request::get("/api/tests")
                    .header(COOKIE, &cookie_header)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(cat_res.status(), StatusCode::OK);
        let cat_json = body_json(cat_res).await;
        assert!(!cat_json["practiceSets"].as_array().unwrap().is_empty());
        assert!(!cat_json["mockTests"].as_array().unwrap().is_empty());

        let mock_res = app
            .clone()
            .oneshot(
                Request::get("/api/tests/g4-mock1")
                    .header(COOKIE, &cookie_header)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(mock_res.status(), StatusCode::OK);
        let mock_json = body_json(mock_res).await;
        let q0 = mock_json["questions"][0]["id"].as_str().unwrap().to_string();
        let mut ans = serde_json::Map::new();
        ans.insert(q0, json!(0));

        let sub_res = app
            .clone()
            .oneshot(
                Request::post("/api/tests/submit")
                    .header("content-type", "application/json")
                    .header(COOKIE, &cookie_header)
                    .header("x-csrf-token", &csrf_token)
                    .body(Body::from(
                        json!({"testId":"g4-mock1","durationSec":95,"answers":ans}).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(sub_res.status(), StatusCode::OK);
        let sub_json = body_json(sub_res).await;
        let attempt_id = sub_json["attemptId"].as_str().unwrap().to_string();

        let att_res = app
            .clone()
            .oneshot(
                Request::get(format!("/api/tests/attempts/{attempt_id}"))
                    .header(COOKIE, &cookie_header)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(att_res.status(), StatusCode::OK);

        // 3. Batch Repeated Qs + Daily Questions + Progress analytics + Dashboard
        let batch_res = app
            .clone()
            .oneshot(
                Request::get("/api/batch-questions?limit=15")
                    .header(COOKIE, &cookie_header)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(batch_res.status(), StatusCode::OK);
        let batch_json = body_json(batch_res).await;
        assert_eq!(batch_json["items"].as_array().unwrap().len(), 15);

        let daily_res = app
            .clone()
            .oneshot(
                Request::get("/api/daily")
                    .header(COOKIE, &cookie_header)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(daily_res.status(), StatusCode::OK);
        let daily_json = body_json(daily_res).await;
        let dq0 = daily_json["questions"][0]["id"].as_str().unwrap().to_string();

        let daily_ans = app
            .clone()
            .oneshot(
                Request::post("/api/daily/answer")
                    .header("content-type", "application/json")
                    .header(COOKIE, &cookie_header)
                    .header("x-csrf-token", &csrf_token)
                    .body(Body::from(
                        json!({"questionId":dq0,"selectedIdx":0}).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(daily_ans.status(), StatusCode::OK);
        let daily_ans_json = body_json(daily_ans).await;
        assert_eq!(daily_ans_json["streakDays"], 1);

        let prog_res = app
            .clone()
            .oneshot(
                Request::get("/api/progress")
                    .header(COOKIE, &cookie_header)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(prog_res.status(), StatusCode::OK);
        let prog_json = body_json(prog_res).await;
        assert_eq!(prog_json["testsAttended"], 1);
        assert_eq!(prog_json["recentTests"].as_array().unwrap().len(), 1);

        let dash_res = app
            .clone()
            .oneshot(
                Request::get("/api/dashboard")
                    .header(COOKIE, &cookie_header)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(dash_res.status(), StatusCode::OK);
        let dash_json = body_json(dash_res).await;
        assert_eq!(dash_json["testsAttended"], 1);
        assert_eq!(dash_json["streakDays"], 1);

        // 4. SPA fallback serves HTML for /dashboard and /resources
        let spa_res = app
            .oneshot(Request::get("/resources").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(spa_res.status(), StatusCode::OK);
    }
}
