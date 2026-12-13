use crate::{
    auth::{now_unix, require_user_id, verify_csrf_double_submit, ApiError, AppState},
    questions::{PublicQuestion, QuestionStore},
};
use axum::{
    body::Body,
    extract::{Path, Query, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::Response,
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::{FromRow, PgPool};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fs,
    path::Path as StdPath,
    sync::Arc,
};
use uuid::Uuid;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DriveResourceSeed {
    pub id: String,
    pub drive_file_id: String,
    pub title: String,
    pub section: String,
    pub subfolder: String,
    pub medium: String,
    pub std_level: String,
    pub subject: String,
    pub resource_type: String,
    pub mime_type: String,
    pub size_bytes: i64,
    pub drive_url: String,
    pub sort_order: i32,
}

#[derive(FromRow)]
struct ResourceRow {
    id: String,
    drive_file_id: String,
    title: String,
    section: String,
    subfolder: String,
    medium: String,
    std_level: String,
    subject: String,
    resource_type: String,
    mime_type: String,
    size_bytes: i64,
    drive_url: String,
    completed: bool,
    saved: bool,
}

#[derive(FromRow)]
struct AttemptSummaryRow {
    id: String,
    test_id: String,
    title: String,
    mode: String,
    score: i32,
    total: i32,
    accuracy_pct: i32,
    duration_sec: i32,
    subject_breakdown_json: String,
    answers_json: String,
    created_at: i64,
}

#[derive(FromRow)]
struct DailyRow {
    question_id: String,
    selected_idx: i32,
    is_correct: bool,
    points: i32,
}

#[derive(FromRow)]
struct LeaderboardRow {
    id: String,
    name: String,
    pts: i64,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TestCatalogItem {
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub tag: String,
    pub mode: String,
    pub question_count: usize,
    pub duration_sec: usize,
    pub badge: String,
}

struct TestSpec {
    item: TestCatalogItem,
    questions: Vec<PublicQuestion>,
}

fn short_subject_name(full: &str) -> String {
    match full {
        s if s.contains("Civics") => "Polity".to_string(),
        s if s.contains("History") => "History".to_string(),
        s if s.contains("Geography") => "Geography".to_string(),
        s if s.contains("Science") && !s.contains("Social") => "Science".to_string(),
        s if s.contains("Social Science") => "Social Science".to_string(),
        s if s.contains("Economics") => "Economics".to_string(),
        s if s.contains("இலக்கணம்") => "Grammar PYQ".to_string(),
        s if s.contains("Tamil") => "Tamil".to_string(),
        other => other.to_string(),
    }
}

fn format_size_label(bytes: i64, resource_type: &str) -> String {
    if bytes <= 0 {
        return resource_type.to_string();
    }
    let kb = bytes as f64 / 1024.0;
    if kb < 1024.0 {
        return format!("{:.0} KB", kb.max(1.0));
    }
    format!("{:.1} MB", kb / 1024.0)
}

pub fn ist_day_number(unix_secs: i64) -> i64 {
    (unix_secs + 19_800).div_euclid(86_400)
}

pub fn civil_from_days(z: i64) -> String {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    format!("{year:04}-{m:02}-{d:02}")
}

fn parse_day_number(day_key: &str) -> Option<i64> {
    let mut parts = day_key.split('-');
    let y: i64 = parts.next()?.parse().ok()?;
    let m: i64 = parts.next()?.parse().ok()?;
    let d: i64 = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe - 719_468)
}

fn format_short_date(unix_secs: i64) -> String {
    let key = civil_from_days(ist_day_number(unix_secs));
    let mut parts = key.split('-');
    let _y = parts.next().unwrap_or("2026");
    let m: usize = parts.next().and_then(|s| s.parse().ok()).unwrap_or(1);
    let d: usize = parts.next().and_then(|s| s.parse().ok()).unwrap_or(1);
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let mon = MONTHS.get(m.saturating_sub(1)).copied().unwrap_or("Jan");
    format!("{d:02} {mon}")
}

fn format_duration_text(sec: i32) -> String {
    let mins = (sec.max(0) + 59) / 60;
    if mins < 60 {
        return format!("{mins} min");
    }
    let hrs = mins / 60;
    let rem = mins % 60;
    if rem == 0 {
        format!("{hrs} hr")
    } else {
        format!("{hrs} hr {rem} min")
    }
}

pub async fn seed_drive_resources(
    pool: &PgPool,
    file_path: impl AsRef<StdPath>,
) -> Result<usize, String> {
    let raw = fs::read_to_string(file_path.as_ref())
        .map_err(|e| format!("Failed reading {}: {e}", file_path.as_ref().display()))?;
    let items: Vec<DriveResourceSeed> = serde_json::from_str(&raw)
        .map_err(|e| format!("Failed parsing {}: {e}", file_path.as_ref().display()))?;

    let mut tx = pool
        .begin()
        .await
        .map_err(|e| format!("DB tx begin error: {e}"))?;

    for item in &items {
        sqlx::query(
            "INSERT INTO drive_resources (id, drive_file_id, title, section, subfolder, medium, std_level, subject, resource_type, mime_type, size_bytes, drive_url, sort_order)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)
             ON CONFLICT (id) DO UPDATE SET
               drive_file_id = EXCLUDED.drive_file_id,
               title = EXCLUDED.title,
               section = EXCLUDED.section,
               subfolder = EXCLUDED.subfolder,
               medium = EXCLUDED.medium,
               std_level = EXCLUDED.std_level,
               subject = EXCLUDED.subject,
               resource_type = EXCLUDED.resource_type,
               mime_type = EXCLUDED.mime_type,
               size_bytes = EXCLUDED.size_bytes,
               drive_url = EXCLUDED.drive_url,
               sort_order = EXCLUDED.sort_order",
        )
        .bind(&item.id)
        .bind(&item.drive_file_id)
        .bind(&item.title)
        .bind(&item.section)
        .bind(&item.subfolder)
        .bind(&item.medium)
        .bind(&item.std_level)
        .bind(&item.subject)
        .bind(&item.resource_type)
        .bind(&item.mime_type)
        .bind(item.size_bytes)
        .bind(&item.drive_url)
        .bind(item.sort_order)
        .execute(&mut *tx)
        .await
        .map_err(|e| format!("Failed seeding {}: {e}", item.id))?;
    }

    tx.commit()
        .await
        .map_err(|e| format!("DB tx commit error: {e}"))?;
    Ok(items.len())
}

async fn collect_active_days(pool: &PgPool, user_id: &str) -> BTreeSet<String> {
    let mut set = BTreeSet::new();

    if let Ok(Some(raw)) =
        sqlx::query_scalar::<_, String>("SELECT state_json FROM user_progress WHERE user_id = $1")
            .bind(user_id)
            .fetch_optional(pool)
            .await
    {
        if let Ok(val) = serde_json::from_str::<Value>(&raw) {
            if let Some(arr) = val.pointer("/stats/activityDays").and_then(|v| v.as_array()) {
                for v in arr {
                    if let Some(s) = v.as_str() {
                        set.insert(s.to_string());
                    }
                }
            }
        }
    }

    if let Ok(days) = sqlx::query_scalar::<_, String>(
        "SELECT DISTINCT day_key FROM daily_attempts WHERE user_id = $1",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await
    {
        for d in days {
            set.insert(d);
        }
    }

    if let Ok(times) = sqlx::query_scalar::<_, i64>(
        "SELECT created_at FROM test_attempts WHERE user_id = $1",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await
    {
        for ts in times {
            set.insert(civil_from_days(ist_day_number(ts)));
        }
    }

    set
}

fn compute_streaks_and_week(active_days: &BTreeSet<String>, now_secs: i64) -> (i64, i64, Vec<bool>) {
    let today_num = ist_day_number(now_secs);
    let day_nums: BTreeSet<i64> = active_days
        .iter()
        .filter_map(|s| parse_day_number(s))
        .collect();

    // Current streak counts back from today (or yesterday if not yet practiced today).
    let start = if day_nums.contains(&today_num) {
        today_num
    } else if day_nums.contains(&(today_num - 1)) {
        today_num - 1
    } else {
        i64::MIN
    };

    let mut current_streak = 0i64;
    if start != i64::MIN {
        let mut cursor = start;
        while day_nums.contains(&cursor) {
            current_streak += 1;
            cursor -= 1;
        }
    }

    // Best streak overall
    let mut best_streak = 0i64;
    let mut run = 0i64;
    let mut prev: Option<i64> = None;
    for &n in &day_nums {
        if prev == Some(n - 1) {
            run += 1;
        } else {
            run = 1;
        }
        if run > best_streak {
            best_streak = run;
        }
        prev = Some(n);
    }

    // Current IST week Monday..Sunday (1970-01-01 was Thursday => offset 3)
    let weekday_idx = (today_num + 3).rem_euclid(7); // 0=Mon .. 6=Sun
    let monday_num = today_num - weekday_idx;
    let week_activity = (0..7)
        .map(|i| day_nums.contains(&(monday_num + i)))
        .collect();

    (current_streak, best_streak, week_activity)
}

async fn record_activity_in_progress(
    pool: &PgPool,
    user_id: &str,
    today_key: &str,
    qs_delta: i64,
    correct_delta: i64,
) -> Result<(), ApiError> {
    let existing: Option<String> =
        sqlx::query_scalar("SELECT state_json FROM user_progress WHERE user_id = $1")
            .bind(user_id)
            .fetch_optional(pool)
            .await
            .map_err(|e| ApiError::internal(format!("DB error: {e}")))?;

    let mut root: Value = existing
        .as_deref()
        .and_then(|s| serde_json::from_str(s).ok())
        .filter(|v: &Value| v.is_object())
        .unwrap_or_else(|| json!({}));

    let stats = root
        .as_object_mut()
        .unwrap()
        .entry("stats")
        .or_insert_with(|| json!({}));
    if !stats.is_object() {
        *stats = json!({});
    }
    let st = stats.as_object_mut().unwrap();

    let practiced = st
        .get("questionsPracticed")
        .and_then(|v| v.as_i64())
        .unwrap_or(0)
        + qs_delta;
    let attempted = st
        .get("totalAttempted")
        .and_then(|v| v.as_i64())
        .unwrap_or(0)
        + qs_delta;
    let correct = st
        .get("totalCorrect")
        .and_then(|v| v.as_i64())
        .unwrap_or(0)
        + correct_delta;
    st.insert("questionsPracticed".to_string(), json!(practiced));
    st.insert("totalAttempted".to_string(), json!(attempted));
    st.insert("totalCorrect".to_string(), json!(correct));
    st.insert("lastPracticeDate".to_string(), json!(today_key));

    let days_val = st.entry("activityDays").or_insert_with(|| json!([]));
    if !days_val.is_array() {
        *days_val = json!([]);
    }
    let arr = days_val.as_array_mut().unwrap();
    if !arr.iter().any(|x| x.as_str() == Some(today_key)) {
        arr.push(json!(today_key));
    }

    let raw = serde_json::to_string(&root)
        .map_err(|e| ApiError::internal(format!("JSON serialize error: {e}")))?;
    let now = now_unix();
    sqlx::query(
        "INSERT INTO user_progress (user_id, state_json, updated_at) VALUES ($1, $2, $3)
         ON CONFLICT (user_id) DO UPDATE SET state_json = EXCLUDED.state_json, updated_at = EXCLUDED.updated_at",
    )
    .bind(user_id)
    .bind(&raw)
    .bind(now)
    .execute(pool)
    .await
    .map_err(|e| ApiError::internal(format!("DB error: {e}")))?;

    Ok(())
}

fn daily_challenge_questions(store: &QuestionStore, day_num: i64) -> Vec<PublicQuestion> {
    if store.ordered_mcqs.is_empty() {
        return Vec::new();
    }
    let len = store.ordered_mcqs.len();
    let count = len.min(3);
    let mut picked = Vec::with_capacity(count);
    let mut seen = BTreeSet::new();
    let mut step = 0usize;
    while picked.len() < count && step < len * 2 {
        let idx = ((day_num.unsigned_abs() as usize) * 37 + step * 73) % len;
        let q = &store.ordered_mcqs[idx];
        if seen.insert(q.id.clone()) {
            picked.push(q.clone());
        }
        step += 1;
    }
    picked
}

fn build_test_specs(store: &QuestionStore) -> Vec<TestSpec> {
    let mut specs = Vec::new();

    // Practice sets split cleanly from each subject that has 4-option MCQs
    for sum in &store.summaries {
        let mcqs: Vec<PublicQuestion> = store
            .by_subject
            .get(&sum.name)
            .into_iter()
            .flatten()
            .filter(|q| q.o.len() == 4)
            .cloned()
            .collect();
        if mcqs.is_empty() {
            continue;
        }
        let short = short_subject_name(&sum.name);
        let slug_base = short.to_ascii_lowercase().replace(' ', "-");
        let chunk_size = 25usize;
        let chunks: Vec<&[PublicQuestion]> = mcqs.chunks(chunk_size).collect();
        let max_sets = chunks.len().min(3);
        for (i, ch) in chunks.into_iter().take(max_sets).enumerate() {
            let set_num = i + 1;
            let title = if max_sets == 1 {
                format!("{short} MCQs")
            } else {
                format!("{short} Set {set_num}")
            };
            specs.push(TestSpec {
                item: TestCatalogItem {
                    id: format!("p-{slug_base}-{set_num}"),
                    title,
                    subtitle: format!("Topic-wise · {short}"),
                    tag: format!("{} · Untimed practice", sum.name),
                    mode: "practice".to_string(),
                    question_count: ch.len(),
                    duration_sec: ch.len() * 60,
                    badge: if i == 0 { "Popular".to_string() } else { "Practice".to_string() },
                },
                questions: ch.to_vec(),
            });
        }
    }

    struct MockDef {
        id: &'static str,
        title: &'static str,
        subtitle: &'static str,
        badge: &'static str,
        limit: usize,
        filter_tags: &'static [&'static str],
    }

    // Mock tests combining real 4-option MCQs across TNPSC subjects
    let mock_configs = [
        MockDef {
            id: "g4-mock1",
            title: "Group 4 Full Mock",
            subtitle: "All TNPSC MCQ subjects · Real 4-option paper",
            badge: "Most popular",
            limit: 30,
            filter_tags: &[],
        },
        MockDef {
            id: "g2-mock1",
            title: "Group 2 Prelims Mock",
            subtitle: "Polity, History, Science, Social & Economics",
            badge: "Prelims",
            limit: 25,
            filter_tags: &["Civics", "History", "Science", "Social Science", "Economics"],
        },
        MockDef {
            id: "g1-mock1",
            title: "Group 1 Science & History Mock",
            subtitle: "High-weightage General Studies MCQs",
            badge: "GS Special",
            limit: 25,
            filter_tags: &["Science", "History"],
        },
        MockDef {
            id: "vao-mock1",
            title: "VAO Tamil & Civics Mock",
            subtitle: "General Tamil + Indian Polity & Administration",
            badge: "Targeted",
            limit: 20,
            filter_tags: &["Tamil", "Civics", "Social Science"],
        },
    ];

    for m in mock_configs {
        let filtered: Vec<PublicQuestion> = store
            .ordered_mcqs
            .iter()
            .filter(|q| {
                m.filter_tags.is_empty() || m.filter_tags.iter().any(|tag| q.subject.contains(tag))
            })
            .take(m.limit)
            .cloned()
            .collect();
        if filtered.is_empty() {
            continue;
        }
        let duration_sec = filtered.len() * 45;
        specs.push(TestSpec {
            item: TestCatalogItem {
                id: m.id.to_string(),
                title: m.title.to_string(),
                subtitle: m.subtitle.to_string(),
                tag: "Mock Exam".to_string(),
                mode: "mock".to_string(),
                question_count: filtered.len(),
                duration_sec,
                badge: m.badge.to_string(),
            },
            questions: filtered,
        });
    }

    specs
}

fn first_name(name: &str) -> String {
    name.split_whitespace()
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or("Aspirant")
        .to_string()
}

pub async fn get_resources(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let user_id = require_user_id(&headers, &state).await?;

    let rows = sqlx::query_as::<_, ResourceRow>(
        "SELECT d.id, d.drive_file_id, d.title, d.section, d.subfolder, d.medium, d.std_level,
                d.subject, d.resource_type, d.mime_type, d.size_bytes, d.drive_url,
                COALESCE(u.completed, FALSE) AS completed,
                COALESCE(u.saved, FALSE) AS saved
         FROM drive_resources d
         LEFT JOIN user_resource_status u
           ON d.id = u.resource_id AND u.user_id = $1
         ORDER BY d.sort_order ASC, d.title ASC",
    )
    .bind(&user_id)
    .fetch_all(&state.pool)
    .await
    .map_err(|e| ApiError::internal(format!("DB error: {e}")))?;

    let completed_count = rows.iter().filter(|r| r.completed).count();
    let saved_count = rows.iter().filter(|r| r.saved).count();
    let total_count = rows.len();

    let items: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            json!({
                "id": r.id,
                "driveFileId": r.drive_file_id,
                "title": r.title,
                "section": r.section,
                "subfolder": r.subfolder,
                "medium": r.medium,
                "stdLevel": r.std_level,
                "subject": r.subject,
                "resourceType": r.resource_type,
                "mimeType": r.mime_type,
                "sizeBytes": r.size_bytes,
                "sizeLabel": format_size_label(r.size_bytes, &r.resource_type),
                "driveUrl": r.drive_url,
                "completed": r.completed,
                "saved": r.saved
            })
        })
        .collect();

    Ok(Json(json!({
        "totalCount": total_count,
        "completedCount": completed_count,
        "savedCount": saved_count,
        "items": items
    })))
}

#[derive(Deserialize)]
pub struct UpdateResourceStatusInput {
    pub completed: Option<bool>,
    pub saved: Option<bool>,
}

fn resource_to_json(r: ResourceRow) -> Value {
    json!({
        "id": r.id,
        "driveFileId": r.drive_file_id,
        "title": r.title,
        "section": r.section,
        "subfolder": r.subfolder,
        "medium": r.medium,
        "stdLevel": r.std_level,
        "subject": r.subject,
        "resourceType": r.resource_type,
        "mimeType": r.mime_type,
        "sizeBytes": r.size_bytes,
        "sizeLabel": format_size_label(r.size_bytes, &r.resource_type),
        "driveUrl": r.drive_url,
        "completed": r.completed,
        "saved": r.saved
    })
}

pub async fn get_resource_by_id(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(resource_id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let user_id = require_user_id(&headers, &state).await?;
    let row = sqlx::query_as::<_, ResourceRow>(
        "SELECT d.id, d.drive_file_id, d.title, d.section, d.subfolder, d.medium, d.std_level,
                d.subject, d.resource_type, d.mime_type, d.size_bytes, d.drive_url,
                COALESCE(u.completed, FALSE) AS completed,
                COALESCE(u.saved, FALSE) AS saved
         FROM drive_resources d
         LEFT JOIN user_resource_status u
           ON d.id = u.resource_id AND u.user_id = $1
         WHERE d.id = $2",
    )
    .bind(&user_id)
    .bind(&resource_id)
    .fetch_optional(&state.pool)
    .await
    .map_err(|e| ApiError::internal(format!("DB error: {e}")))?
    .ok_or_else(|| ApiError {
        status: StatusCode::NOT_FOUND,
        message: "Resource not found".to_string(),
    })?;

    Ok(Json(json!({ "item": resource_to_json(row) })))
}

#[derive(Deserialize)]
pub struct ContentQuery {
    pub download: Option<bool>,
}

pub async fn stream_resource_content(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(resource_id): Path<String>,
    Query(query): Query<ContentQuery>,
) -> Result<Response, ApiError> {
    let user_id = require_user_id(&headers, &state).await?;
    let row = sqlx::query_as::<_, ResourceRow>(
        "SELECT d.id, d.drive_file_id, d.title, d.section, d.subfolder, d.medium, d.std_level,
                d.subject, d.resource_type, d.mime_type, d.size_bytes, d.drive_url,
                COALESCE(u.completed, FALSE) AS completed,
                COALESCE(u.saved, FALSE) AS saved
         FROM drive_resources d
         LEFT JOIN user_resource_status u
           ON d.id = u.resource_id AND u.user_id = $1
         WHERE d.id = $2",
    )
    .bind(&user_id)
    .bind(&resource_id)
    .fetch_optional(&state.pool)
    .await
    .map_err(|e| ApiError::internal(format!("DB error: {e}")))?
    .ok_or_else(|| ApiError {
        status: StatusCode::NOT_FOUND,
        message: "Resource not found".to_string(),
    })?;

    let fid = row.drive_file_id.trim();
    if fid.is_empty() || !fid.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
        return Err(ApiError::bad_request("Invalid resource identifier"));
    }

    let is_google_doc = row.mime_type == "application/vnd.google-apps.document";
    let upstream_url = if is_google_doc {
        format!("https://docs.google.com/document/d/{fid}/export?format=pdf")
    } else {
        format!("https://drive.usercontent.google.com/download?id={fid}&export=download&confirm=t")
    };

    let mut req = state.http.get(&upstream_url);
    if !is_google_doc {
        if let Some(range) = headers.get(header::RANGE) {
            req = req.header(header::RANGE, range);
        }
    }

    let upstream = req.send().await.map_err(|e| ApiError {
        status: StatusCode::BAD_GATEWAY,
        message: format!("Could not reach book storage: {e}"),
    })?;

    let status = upstream.status();
    if !status.is_success() {
        return Err(ApiError {
            status: StatusCode::BAD_GATEWAY,
            message: format!("Document unavailable right now ({status})"),
        });
    }

    let upstream_ct = upstream
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_ascii_lowercase();
    if upstream_ct.starts_with("text/html") {
        return Err(ApiError {
            status: StatusCode::BAD_GATEWAY,
            message: "Document link requires Viewer access on Drive".to_string(),
        });
    }

    let content_type = if row.mime_type == "application/pdf" || is_google_doc {
        "application/pdf"
    } else if row.mime_type == "text/markdown" {
        "text/plain; charset=utf-8"
    } else if row.mime_type == "application/json" {
        "application/json; charset=utf-8"
    } else {
        "application/octet-stream"
    };

    let ext = if content_type == "application/pdf" {
        "pdf"
    } else if row.mime_type == "text/markdown" {
        "md"
    } else if row.mime_type == "application/json" {
        "json"
    } else {
        "bin"
    };
    let clean_name: String = row
        .title
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == ' ' || c == '-' || c == '_' || c == '.' { c } else { '_' })
        .collect();
    let base_name = clean_name.trim().trim_matches('_');
    let file_name = if base_name.to_ascii_lowercase().ends_with(&format!(".{ext}")) {
        base_name.to_string()
    } else {
        format!("{}.{ext}", if base_name.is_empty() { "book" } else { base_name })
    };
    let disp = if query.download == Some(true) { "attachment" } else { "inline" };

    let mut resp_builder = Response::builder().status(status);
    if let Ok(v) = HeaderValue::from_str(content_type) {
        resp_builder = resp_builder.header(header::CONTENT_TYPE, v);
    }
    if let Ok(v) = HeaderValue::from_str(&format!("{disp}; filename=\"{file_name}\"")) {
        resp_builder = resp_builder.header(header::CONTENT_DISPOSITION, v);
    }
    resp_builder = resp_builder
        .header(header::CACHE_CONTROL, "private, max-age=3600")
        .header(header::ACCEPT_RANGES, if is_google_doc { "none" } else { "bytes" });

    if let Some(len) = upstream.headers().get(header::CONTENT_LENGTH) {
        resp_builder = resp_builder.header(header::CONTENT_LENGTH, len.clone());
    }
    if let Some(cr) = upstream.headers().get(header::CONTENT_RANGE) {
        resp_builder = resp_builder.header(header::CONTENT_RANGE, cr.clone());
    }

    let body = Body::from_stream(upstream.bytes_stream());
    resp_builder
        .body(body)
        .map_err(|e| ApiError::internal(format!("Stream response error: {e}")))
}

pub async fn update_resource_status(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(resource_id): Path<String>,
    Json(input): Json<UpdateResourceStatusInput>,
) -> Result<Json<Value>, ApiError> {
    let user_id = require_user_id(&headers, &state).await?;
    verify_csrf_double_submit(&headers, &state.config)?;

    let exists: Option<String> =
        sqlx::query_scalar("SELECT id FROM drive_resources WHERE id = $1")
            .bind(&resource_id)
            .fetch_optional(&state.pool)
            .await
            .map_err(|e| ApiError::internal(format!("DB error: {e}")))?;
    if exists.is_none() {
        return Err(ApiError::bad_request("Resource not found"));
    }

    let current: Option<(bool, bool)> = sqlx::query_as(
        "SELECT completed, saved FROM user_resource_status WHERE user_id = $1 AND resource_id = $2",
    )
    .bind(&user_id)
    .bind(&resource_id)
    .fetch_optional(&state.pool)
    .await
    .map_err(|e| ApiError::internal(format!("DB error: {e}")))?;

    let (prev_completed, prev_saved) = current.unwrap_or((false, false));
    let completed = input.completed.unwrap_or(prev_completed);
    let saved = input.saved.unwrap_or(prev_saved);
    let now = now_unix();

    sqlx::query(
        "INSERT INTO user_resource_status (user_id, resource_id, completed, saved, updated_at)
         VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (user_id, resource_id) DO UPDATE SET
           completed = EXCLUDED.completed,
           saved = EXCLUDED.saved,
           updated_at = EXCLUDED.updated_at",
    )
    .bind(&user_id)
    .bind(&resource_id)
    .bind(completed)
    .bind(saved)
    .bind(now)
    .execute(&state.pool)
    .await
    .map_err(|e| ApiError::internal(format!("DB error: {e}")))?;

    Ok(Json(json!({
        "id": resource_id,
        "completed": completed,
        "saved": saved
    })))
}

pub async fn get_dashboard(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let user_id = require_user_id(&headers, &state).await?;
    let now = now_unix();
    let today_num = ist_day_number(now);
    let today_key = civil_from_days(today_num);

    let active_days = collect_active_days(&state.pool, &user_id).await;
    let (streak_days, best_streak, week_activity) = compute_streaks_and_week(&active_days, now);

    let attempts = sqlx::query_as::<_, AttemptSummaryRow>(
        "SELECT id, test_id, title, mode, score, total, accuracy_pct, duration_sec, subject_breakdown_json, answers_json, created_at
         FROM test_attempts
         WHERE user_id = $1
         ORDER BY created_at DESC",
    )
    .bind(&user_id)
    .fetch_all(&state.pool)
    .await
    .map_err(|e| ApiError::internal(format!("DB error: {e}")))?;

    let tests_attended = attempts.len();
    let (avg_score, overall_accuracy) = if tests_attended == 0 {
        (0, 0)
    } else {
        let sum_pct: i64 = attempts
            .iter()
            .map(|a| {
                if a.total > 0 {
                    ((a.score as i64) * 100) / (a.total as i64)
                } else {
                    0
                }
            })
            .sum();
        let total_correct: i64 = attempts.iter().map(|a| a.score as i64).sum();
        let total_qs: i64 = attempts.iter().map(|a| a.total as i64).sum();
        let avg = (sum_pct / (tests_attended as i64)) as i32;
        let acc = if total_qs > 0 {
            ((total_correct * 100) / total_qs) as i32
        } else {
            0
        };
        (avg, acc)
    };

    let last_test = attempts.first().map(|a| {
        json!({
            "attemptId": a.id,
            "testId": a.test_id,
            "title": a.title,
            "score": a.score,
            "total": a.total,
            "accuracyPct": a.accuracy_pct,
            "durationText": format_duration_text(a.duration_sec),
        })
    });

    // Latest resource interacted with or top Samacheer book from Drive
    let resume_resource = sqlx::query_as::<_, ResourceRow>(
        "SELECT d.id, d.drive_file_id, d.title, d.section, d.subfolder, d.medium, d.std_level,
                d.subject, d.resource_type, d.mime_type, d.size_bytes, d.drive_url,
                COALESCE(u.completed, FALSE) AS completed,
                COALESCE(u.saved, FALSE) AS saved
         FROM drive_resources d
         LEFT JOIN user_resource_status u
           ON d.id = u.resource_id AND u.user_id = $1
         ORDER BY CASE WHEN u.updated_at IS NOT NULL THEN 0 ELSE 1 END,
                  COALESCE(u.updated_at, 0) DESC,
                  d.sort_order ASC
         LIMIT 1",
    )
    .bind(&user_id)
    .fetch_optional(&state.pool)
    .await
    .map_err(|e| ApiError::internal(format!("DB error: {e}")))?
    .map(|r| {
        json!({
            "id": r.id,
            "title": r.title,
            "meta": format!("{} · {} · {}", r.std_level, r.subject, format_size_label(r.size_bytes, &r.resource_type)),
            "driveUrl": r.drive_url,
            "completed": r.completed,
        })
    });

    let drive_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM drive_resources")
        .fetch_one(&state.pool)
        .await
        .unwrap_or(0);

    let daily_qs = daily_challenge_questions(&state.questions, today_num);
    let today_rows = sqlx::query_as::<_, DailyRow>(
        "SELECT question_id, selected_idx, is_correct, points
         FROM daily_attempts
         WHERE user_id = $1 AND day_key = $2",
    )
    .bind(&user_id)
    .bind(&today_key)
    .fetch_all(&state.pool)
    .await
    .map_err(|e| ApiError::internal(format!("DB error: {e}")))?;

    let today_q = daily_qs.first().map(|q| {
        let sub = today_rows
            .iter()
            .find(|r| r.question_id == q.id)
            .map(|r| json!({ "selectedIdx": r.selected_idx, "isCorrect": r.is_correct }));
        json!({
            "id": q.id,
            "tag": short_subject_name(&q.subject),
            "q": q.q,
            "options": q.o,
            "answer": q.a,
            "explanation": q.source,
            "submitted": sub,
        })
    });

    Ok(Json(json!({
        "streakDays": streak_days,
        "bestStreak": best_streak,
        "weekActivity": week_activity,
        "dailyDoneCount": today_rows.len(),
        "dailyTotalCount": daily_qs.len(),
        "testsAttended": tests_attended,
        "avgScore": avg_score,
        "overallAccuracy": overall_accuracy,
        "banner": {
            "badge": "New",
            "text": format!(
                "{drive_count} Google Drive TNPSC Samacheer books & {} MCQs loaded from PostgreSQL.",
                state.questions.total_mcq
            )
        },
        "todayQuestion": today_q,
        "resumeResource": resume_resource,
        "lastTest": last_test,
    })))
}

pub async fn get_tests_catalog(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let _user_id = require_user_id(&headers, &state).await?;
    let specs = build_test_specs(&state.questions);
    let practice_sets: Vec<TestCatalogItem> = specs
        .iter()
        .filter(|s| s.item.mode == "practice")
        .map(|s| s.item.clone())
        .collect();
    let mock_tests: Vec<TestCatalogItem> = specs
        .iter()
        .filter(|s| s.item.mode == "mock")
        .map(|s| s.item.clone())
        .collect();

    Ok(Json(json!({
        "practiceSets": practice_sets,
        "mockTests": mock_tests
    })))
}

pub async fn get_test_by_id(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(test_id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let _user_id = require_user_id(&headers, &state).await?;
    let specs = build_test_specs(&state.questions);
    let found = specs
        .into_iter()
        .find(|s| s.item.id == test_id)
        .ok_or_else(|| ApiError::bad_request("Test not found"))?;

    let is_practice = found.item.mode == "practice";
    let qs: Vec<Value> = found
        .questions
        .into_iter()
        .map(|q| {
            let mut obj = json!({
                "id": q.id,
                "subject": short_subject_name(&q.subject),
                "text": q.q,
                "options": q.o,
            });
            if is_practice {
                obj.as_object_mut().unwrap().insert("answer".to_string(), json!(q.a));
                obj.as_object_mut().unwrap().insert("explanation".to_string(), json!(q.source));
            }
            obj
        })
        .collect();

    Ok(Json(json!({
        "id": found.item.id,
        "title": found.item.title,
        "subtitle": found.item.subtitle,
        "mode": found.item.mode,
        "duration": found.item.duration_sec,
        "questions": qs
    })))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubmitTestInput {
    pub test_id: String,
    pub duration_sec: i32,
    pub answers: HashMap<String, i32>,
}

pub async fn submit_test(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(input): Json<SubmitTestInput>,
) -> Result<Json<Value>, ApiError> {
    let user_id = require_user_id(&headers, &state).await?;
    verify_csrf_double_submit(&headers, &state.config)?;

    let specs = build_test_specs(&state.questions);
    let found = specs
        .into_iter()
        .find(|s| s.item.id == input.test_id)
        .ok_or_else(|| ApiError::bad_request("Test not found"))?;

    let total = found.questions.len() as i32;
    let mut score = 0i32;
    let mut attempted = 0i32;
    let mut subj_map: BTreeMap<String, (i32, i32)> = BTreeMap::new();
    let mut review = Vec::with_capacity(found.questions.len());

    for q in &found.questions {
        let short_subj = short_subject_name(&q.subject);
        let entry = subj_map.entry(short_subj.clone()).or_insert((0, 0));
        entry.1 += 1;
        let user_ans = input.answers.get(&q.id).copied();
        let is_correct = user_ans == Some(q.a);
        if user_ans.is_some() {
            attempted += 1;
        }
        if is_correct {
            score += 1;
            entry.0 += 1;
        }
        review.push(json!({
            "id": q.id,
            "subject": short_subj,
            "text": q.q,
            "options": q.o,
            "answer": q.a,
            "userAnswer": user_ans,
            "correct": is_correct,
            "explanation": if q.source.is_empty() { q.playlist.clone() } else { q.source.clone() },
        }));
    }

    let accuracy_pct = if total > 0 { (score * 100) / total } else { 0 };
    let safe_duration = input.duration_sec.max(1);
    let subj_json = serde_json::to_string(&subj_map)
        .map_err(|e| ApiError::internal(format!("JSON error: {e}")))?;
    let review_json = serde_json::to_string(&review)
        .map_err(|e| ApiError::internal(format!("JSON error: {e}")))?;

    let attempt_id = Uuid::new_v4().to_string();
    let now = now_unix();
    let today_key = civil_from_days(ist_day_number(now));

    sqlx::query(
        "INSERT INTO test_attempts (id, user_id, test_id, title, mode, score, total, accuracy_pct, duration_sec, subject_breakdown_json, answers_json, created_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)",
    )
    .bind(&attempt_id)
    .bind(&user_id)
    .bind(&found.item.id)
    .bind(&found.item.title)
    .bind(&found.item.mode)
    .bind(score)
    .bind(total)
    .bind(accuracy_pct)
    .bind(safe_duration)
    .bind(&subj_json)
    .bind(&review_json)
    .bind(now)
    .execute(&state.pool)
    .await
    .map_err(|e| ApiError::internal(format!("DB error: {e}")))?;

    record_activity_in_progress(&state.pool, &user_id, &today_key, attempted as i64, score as i64)
        .await?;

    let subjects: Vec<String> = subj_map.keys().cloned().collect();
    Ok(Json(json!({
        "attemptId": attempt_id,
        "testId": found.item.id,
        "title": found.item.title,
        "score": score,
        "total": total,
        "attempted": attempted,
        "accuracyPct": accuracy_pct,
        "durationSec": safe_duration,
        "subjects": subjects,
        "review": review
    })))
}

pub async fn get_attempt_by_id(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(attempt_id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let user_id = require_user_id(&headers, &state).await?;
    let row = sqlx::query_as::<_, AttemptSummaryRow>(
        "SELECT id, test_id, title, mode, score, total, accuracy_pct, duration_sec, subject_breakdown_json, answers_json, created_at
         FROM test_attempts WHERE id = $1 AND user_id = $2",
    )
    .bind(&attempt_id)
    .bind(&user_id)
    .fetch_optional(&state.pool)
    .await
    .map_err(|e| ApiError::internal(format!("DB error: {e}")))?
    .ok_or_else(|| ApiError::bad_request("Test attempt not found"))?;

    let review: Value = serde_json::from_str(&row.answers_json).unwrap_or_else(|_| json!([]));
    let subj_map: BTreeMap<String, (i32, i32)> =
        serde_json::from_str(&row.subject_breakdown_json).unwrap_or_default();
    let subjects: Vec<String> = subj_map.keys().cloned().collect();
    let attempted = review
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter(|x| !x.get("userAnswer").map(|u| u.is_null()).unwrap_or(true))
                .count()
        })
        .unwrap_or(0);

    Ok(Json(json!({
        "attemptId": row.id,
        "testId": row.test_id,
        "title": row.title,
        "mode": row.mode,
        "score": row.score,
        "total": row.total,
        "attempted": attempted,
        "accuracyPct": row.accuracy_pct,
        "durationSec": row.duration_sec,
        "subjects": subjects,
        "review": review
    })))
}

#[derive(Deserialize)]
pub struct BatchQuery {
    pub subject: Option<String>,
    pub q: Option<String>,
    pub limit: Option<usize>,
}

pub async fn get_batch_questions(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(query): Query<BatchQuery>,
) -> Result<Json<Value>, ApiError> {
    let _user_id = require_user_id(&headers, &state).await?;
    let subj_filter = query.subject.as_deref().map(str::trim).unwrap_or("All");
    let search = query
        .q
        .as_deref()
        .map(str::trim)
        .unwrap_or("")
        .to_lowercase();
    let limit = query.limit.unwrap_or(60).clamp(1, 250);

    // Order MCQs and Grammar 10-Yr PYQs first for rich batch study
    let mut pool: Vec<&PublicQuestion> = Vec::with_capacity(state.questions.ordered_all.len());
    for q in &state.questions.ordered_all {
        if q.o.len() == 4 || q.subject.contains("இலக்கணம்") {
            pool.push(q);
        }
    }
    for q in &state.questions.ordered_all {
        if q.o.len() != 4 && !q.subject.contains("இலக்கணம்") {
            pool.push(q);
        }
    }

    let mut matched = Vec::new();
    let mut subjects_set = BTreeSet::new();
    for q in &state.questions.ordered_all {
        subjects_set.insert(short_subject_name(&q.subject));
    }

    for item in pool {
        let short = short_subject_name(&item.subject);
        if subj_filter != "All" && !subj_filter.is_empty() && short != subj_filter {
            continue;
        }
        if !search.is_empty()
            && !item.q.to_lowercase().contains(&search)
            && !item.answer.to_lowercase().contains(&search)
            && !item.playlist.to_lowercase().contains(&search)
        {
            continue;
        }
        matched.push(item);
    }

    let total_matching = matched.len();
    let items: Vec<Value> = matched
        .into_iter()
        .take(limit)
        .map(|item| {
            let short = short_subject_name(&item.subject);
            let exam_tag = if item.subject.contains("இலக்கணம்") {
                "10 Yr PYQ · Tamil".to_string()
            } else if !item.playlist.is_empty() {
                item.playlist.clone()
            } else {
                short.clone()
            };
            let repeated_label = if item.subject.contains("இலக்கணம்") {
                "10-Year PYQ"
            } else if item.o.len() == 4 {
                "Frequently asked"
            } else {
                "Important Q&A"
            };
            json!({
                "id": item.id,
                "repeatedTag": repeated_label,
                "exam": exam_tag,
                "subject": short,
                "q": item.q,
                "options": item.o,
                "answerIndex": item.a,
                "answer": item.answer,
                "explanation": item.source,
            })
        })
        .collect();

    Ok(Json(json!({
        "totalCount": state.questions.total_questions,
        "matchingCount": total_matching,
        "subjects": subjects_set.into_iter().collect::<Vec<_>>(),
        "items": items
    })))
}

async fn load_leaderboard(pool: &PgPool, user_id: &str, now_secs: i64) -> Vec<Value> {
    let since = now_secs - 7 * 86_400;
    let rows = sqlx::query_as::<_, LeaderboardRow>(
        "SELECT u.id, u.name,
                COALESCE(t.pts, 0) + COALESCE(d.pts, 0) AS pts
         FROM users u
         LEFT JOIN (
             SELECT user_id, SUM(score * 10) AS pts
             FROM test_attempts
             WHERE created_at >= $1
             GROUP BY user_id
         ) t ON u.id = t.user_id
         LEFT JOIN (
             SELECT user_id, SUM(points) AS pts
             FROM daily_attempts
             WHERE created_at >= $1
             GROUP BY user_id
         ) d ON u.id = d.user_id
         ORDER BY pts DESC, u.created_at ASC
         LIMIT 5",
    )
    .bind(since)
    .fetch_all(pool)
    .await
    .unwrap_or_default();

    rows.into_iter()
        .enumerate()
        .map(|(i, r)| {
            let is_you = r.id == user_id;
            json!({
                "rank": i + 1,
                "name": if is_you { "You".to_string() } else { first_name(&r.name) },
                "points": r.pts,
                "isYou": is_you
            })
        })
        .collect()
}

pub async fn get_daily(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let user_id = require_user_id(&headers, &state).await?;
    let now = now_unix();
    let today_num = ist_day_number(now);
    let today_key = civil_from_days(today_num);

    let questions = daily_challenge_questions(&state.questions, today_num);
    let rows = sqlx::query_as::<_, DailyRow>(
        "SELECT question_id, selected_idx, is_correct, points
         FROM daily_attempts
         WHERE user_id = $1 AND day_key = $2",
    )
    .bind(&user_id)
    .bind(&today_key)
    .fetch_all(&state.pool)
    .await
    .map_err(|e| ApiError::internal(format!("DB error: {e}")))?;

    let active_days = collect_active_days(&state.pool, &user_id).await;
    let (streak_days, best_streak, week_activity) = compute_streaks_and_week(&active_days, now);
    let leaderboard = load_leaderboard(&state.pool, &user_id, now).await;

    let items: Vec<Value> = questions
        .into_iter()
        .map(|q| {
            let sub = rows.iter().find(|r| r.question_id == q.id);
            json!({
                "id": q.id,
                "tag": short_subject_name(&q.subject),
                "q": q.q,
                "options": q.o,
                "answer": q.a,
                "explanation": q.source,
                "submitted": sub.map(|r| json!({
                    "selectedIdx": r.selected_idx,
                    "isCorrect": r.is_correct,
                    "points": r.points
                }))
            })
        })
        .collect();

    Ok(Json(json!({
        "dayKey": today_key,
        "doneCount": rows.len(),
        "totalCount": items.len(),
        "streakDays": streak_days,
        "bestStreak": best_streak,
        "weekActivity": week_activity,
        "questions": items,
        "leaderboard": leaderboard
    })))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DailyAnswerInput {
    pub question_id: String,
    pub selected_idx: i32,
}

pub async fn submit_daily_answer(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(input): Json<DailyAnswerInput>,
) -> Result<Json<Value>, ApiError> {
    let user_id = require_user_id(&headers, &state).await?;
    verify_csrf_double_submit(&headers, &state.config)?;

    let q = state
        .questions
        .by_id
        .get(&input.question_id)
        .ok_or_else(|| ApiError::bad_request("Question not found"))?;
    if q.o.len() != 4 || !(0..=3).contains(&input.selected_idx) {
        return Err(ApiError::bad_request("Invalid answer option"));
    }

    let now = now_unix();
    let today_num = ist_day_number(now);
    let today_key = civil_from_days(today_num);
    let is_correct = input.selected_idx == q.a;
    let points = if is_correct { 10 } else { 2 };
    let attempt_id = Uuid::new_v4().to_string();

    let res = sqlx::query(
        "INSERT INTO daily_attempts (id, user_id, day_key, question_id, selected_idx, is_correct, points, created_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
         ON CONFLICT (user_id, day_key, question_id) DO NOTHING",
    )
    .bind(&attempt_id)
    .bind(&user_id)
    .bind(&today_key)
    .bind(&q.id)
    .bind(input.selected_idx)
    .bind(is_correct)
    .bind(points)
    .bind(now)
    .execute(&state.pool)
    .await
    .map_err(|e| ApiError::internal(format!("DB error: {e}")))?;

    if res.rows_affected() > 0 {
        record_activity_in_progress(
            &state.pool,
            &user_id,
            &today_key,
            1,
            if is_correct { 1 } else { 0 },
        )
        .await?;
    }

    let existing = sqlx::query_as::<_, DailyRow>(
        "SELECT question_id, selected_idx, is_correct, points
         FROM daily_attempts WHERE user_id = $1 AND day_key = $2 AND question_id = $3",
    )
    .bind(&user_id)
    .bind(&today_key)
    .bind(&q.id)
    .fetch_one(&state.pool)
    .await
    .map_err(|e| ApiError::internal(format!("DB error: {e}")))?;

    let active_days = collect_active_days(&state.pool, &user_id).await;
    let (streak_days, best_streak, week_activity) = compute_streaks_and_week(&active_days, now);
    let leaderboard = load_leaderboard(&state.pool, &user_id, now).await;

    Ok(Json(json!({
        "questionId": existing.question_id,
        "selectedIdx": existing.selected_idx,
        "correctIdx": q.a,
        "isCorrect": existing.is_correct,
        "points": existing.points,
        "streakDays": streak_days,
        "bestStreak": best_streak,
        "weekActivity": week_activity,
        "leaderboard": leaderboard
    })))
}

pub async fn get_progress_analytics(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let user_id = require_user_id(&headers, &state).await?;

    let attempts = sqlx::query_as::<_, AttemptSummaryRow>(
        "SELECT id, test_id, title, mode, score, total, accuracy_pct, duration_sec, subject_breakdown_json, answers_json, created_at
         FROM test_attempts
         WHERE user_id = $1
         ORDER BY created_at DESC",
    )
    .bind(&user_id)
    .fetch_all(&state.pool)
    .await
    .map_err(|e| ApiError::internal(format!("DB error: {e}")))?;

    let tests_attended = attempts.len();
    let total_correct: i64 = attempts.iter().map(|a| a.score as i64).sum();
    let total_qs: i64 = attempts.iter().map(|a| a.total as i64).sum();
    let avg_score = if tests_attended == 0 {
        0
    } else {
        let sum_pct: i64 = attempts
            .iter()
            .map(|a| {
                if a.total > 0 {
                    ((a.score as i64) * 100) / (a.total as i64)
                } else {
                    0
                }
            })
            .sum();
        (sum_pct / (tests_attended as i64)) as i32
    };
    let overall_accuracy = if total_qs > 0 {
        ((total_correct * 100) / total_qs) as i32
    } else {
        0
    };

    // Chronological trend for chart (up to last 10 attempts)
    let mut trend_src: Vec<&AttemptSummaryRow> = attempts.iter().take(10).collect();
    trend_src.reverse();
    let score_trend: Vec<Value> = trend_src
        .into_iter()
        .enumerate()
        .map(|(i, a)| {
            let pct = if a.total > 0 { (a.score * 100) / a.total } else { 0 };
            json!({
                "test": format!("T{}", i + 1),
                "title": a.title,
                "score": pct,
                "date": format_short_date(a.created_at)
            })
        })
        .collect();

    // Aggregated subject accuracy from real attempts
    let mut subj_totals: BTreeMap<String, (i64, i64)> = BTreeMap::new();
    for a in &attempts {
        if let Ok(map) = serde_json::from_str::<BTreeMap<String, (i32, i32)>>(&a.subject_breakdown_json) {
            for (k, (c, t)) in map {
                let e = subj_totals.entry(k).or_insert((0, 0));
                e.0 += c as i64;
                e.1 += t as i64;
            }
        }
    }
    let subject_accuracy: Vec<Value> = subj_totals
        .into_iter()
        .map(|(subject, (c, t))| {
            let acc = if t > 0 { (c * 100) / t } else { 0 };
            json!({ "subject": subject, "acc": acc, "correct": c, "total": t })
        })
        .collect();

    let recent_tests: Vec<Value> = attempts
        .into_iter()
        .take(20)
        .map(|a| {
            let score_pct = if a.total > 0 { (a.score * 100) / a.total } else { 0 };
            json!({
                "attemptId": a.id,
                "name": a.title,
                "date": format_short_date(a.created_at),
                "score": format!("{score_pct}%"),
                "acc": format!("{}% ({}/{})", a.accuracy_pct, a.score, a.total),
                "time": format_duration_text(a.duration_sec),
            })
        })
        .collect();

    Ok(Json(json!({
        "testsAttended": tests_attended,
        "avgScore": avg_score,
        "overallAccuracy": overall_accuracy,
        "scoreTrend": score_trend,
        "subjectAccuracy": subject_accuracy,
        "recentTests": recent_tests
    })))
}
