use axum::{
    extract::{Query, State},
    http::StatusCode,
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{collections::HashMap, fs, path::Path, sync::Arc};

use crate::auth::{ApiError, AppState};

pub const SUBJECT_FILES: &[(&str, &str)] = &[
    ("குடிமையியல் (Civics)", "civics.json"),
    ("தமிழ் (Tamil)", "tamil.json"),
    ("அறிவியல் (Science)", "science.json"),
    ("வரலாறு (History)", "history.json"),
    ("புவியியல் (Geography)", "geography.json"),
    ("சமூக அறிவியல் (Social Science)", "social-science.json"),
    ("பொருளாதாரம் (Economics)", "economics.json"),
    ("TNPSC இலக்கணம் (10 வருட வினாக்கள் தொகுப்பு)", "grammar.json"),
];

#[derive(Deserialize)]
struct RawQuestion {
    id: String,
    question: String,
    #[serde(default)]
    options: Vec<String>,
    answer: String,
    answer_option: Option<String>,
    source_video_id: Option<String>,
    source_video_title: Option<String>,
    source_playlist: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicQuestion {
    pub id: String,
    pub subject: String,
    pub q: String,
    pub o: Vec<String>,
    pub a: i32,
    pub answer: String,
    pub playlist: String,
    pub source: String,
    pub video_id: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistSummary {
    pub name: String,
    pub total: usize,
    pub mcq_count: usize,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SubjectSummary {
    pub name: String,
    pub total: usize,
    pub mcq_count: usize,
    pub flashcard_count: usize,
    pub playlists: Vec<PlaylistSummary>,
}

pub struct QuestionStore {
    pub by_subject: HashMap<String, Vec<PublicQuestion>>,
    pub by_id: HashMap<String, PublicQuestion>,
    pub ordered_mcqs: Vec<PublicQuestion>,
    pub ordered_all: Vec<PublicQuestion>,
    pub summaries: Vec<SubjectSummary>,
    pub total_questions: usize,
    pub total_mcq: usize,
}

fn resolve_answer_index(options: &[String], answer: &str, answer_option: Option<&str>) -> i32 {
    if options.len() != 4 {
        return -1;
    }
    let trimmed_ans = answer.trim();
    let letter_idx = answer_option
        .map(|s| s.trim().to_ascii_uppercase())
        .and_then(|s| match s.as_str() {
            "A" => Some(0usize),
            "B" => Some(1usize),
            "C" => Some(2usize),
            "D" => Some(3usize),
            _ => None,
        });

    if let Some(idx) = letter_idx {
        if options
            .get(idx)
            .map(|o| o.trim() == trimmed_ans)
            .unwrap_or(false)
        {
            return idx as i32;
        }
    }

    if let Some(pos) = options.iter().position(|o| o.trim() == trimmed_ans) {
        return pos as i32;
    }

    letter_idx.map(|i| i as i32).unwrap_or(0)
}

impl QuestionStore {
    pub fn load_from_dir(dir: impl AsRef<Path>) -> Result<Self, String> {
        let base = dir.as_ref();
        let mut by_subject = HashMap::new();
        let mut by_id = HashMap::new();
        let mut ordered_mcqs = Vec::new();
        let mut ordered_all = Vec::new();
        let mut summaries = Vec::new();
        let mut total_questions = 0usize;
        let mut total_mcq = 0usize;

        for &(subject_name, filename) in SUBJECT_FILES {
            let path = base.join(filename);
            let raw_text = fs::read_to_string(&path)
                .map_err(|e| format!("Failed reading {}: {e}", path.display()))?;
            let raw_items: Vec<RawQuestion> = serde_json::from_str(&raw_text)
                .map_err(|e| format!("Failed parsing {}: {e}", path.display()))?;

            let mut list = Vec::with_capacity(raw_items.len());
            let mut playlist_order: Vec<String> = Vec::new();
            let mut playlist_counts: HashMap<String, (usize, usize)> = HashMap::new();
            let mut subj_mcq = 0usize;

            for item in raw_items {
                let q_text = item.question.trim().to_string();
                let ans_text = item.answer.trim().to_string();
                if q_text.is_empty() || ans_text.is_empty() {
                    continue;
                }
                let opts: Vec<String> = if item.options.len() == 4 {
                    item.options.into_iter().map(|s| s.trim().to_string()).collect()
                } else {
                    Vec::new()
                };
                let ans_idx =
                    resolve_answer_index(&opts, &ans_text, item.answer_option.as_deref());
                let is_mcq = opts.len() == 4;
                if is_mcq {
                    subj_mcq += 1;
                }

                let playlist = item
                    .source_playlist
                    .unwrap_or_default()
                    .trim()
                    .to_string();
                if !playlist.is_empty() {
                    if !playlist_counts.contains_key(&playlist) {
                        playlist_order.push(playlist.clone());
                    }
                    let entry = playlist_counts.entry(playlist.clone()).or_insert((0, 0));
                    entry.0 += 1;
                    if is_mcq {
                        entry.1 += 1;
                    }
                }

                let q_item = PublicQuestion {
                    id: item.id,
                    subject: subject_name.to_string(),
                    q: q_text,
                    o: opts,
                    a: ans_idx,
                    answer: ans_text,
                    playlist,
                    source: item.source_video_title.unwrap_or_default().trim().to_string(),
                    video_id: item.source_video_id.unwrap_or_default().trim().to_string(),
                };
                if is_mcq {
                    ordered_mcqs.push(q_item.clone());
                }
                ordered_all.push(q_item.clone());
                by_id.insert(q_item.id.clone(), q_item.clone());
                list.push(q_item);
            }

            let subj_total = list.len();
            total_questions += subj_total;
            total_mcq += subj_mcq;

            let playlists = playlist_order
                .into_iter()
                .map(|name| {
                    let (t, m) = playlist_counts.get(&name).copied().unwrap_or((0, 0));
                    PlaylistSummary {
                        name,
                        total: t,
                        mcq_count: m,
                    }
                })
                .collect();

            summaries.push(SubjectSummary {
                name: subject_name.to_string(),
                total: subj_total,
                mcq_count: subj_mcq,
                flashcard_count: subj_total.saturating_sub(subj_mcq),
                playlists,
            });
            by_subject.insert(subject_name.to_string(), list);
        }

        Ok(Self {
            by_subject,
            by_id,
            ordered_mcqs,
            ordered_all,
            summaries,
            total_questions,
            total_mcq,
        })
    }
}

pub async fn get_summary(
    State(state): State<Arc<AppState>>,
) -> (
    [(axum::http::header::HeaderName, &'static str); 1],
    Json<Value>,
) {
    (
        [(axum::http::header::CACHE_CONTROL, "public, max-age=300")],
        Json(json!({
            "subjects": state.questions.summaries,
            "totalQuestions": state.questions.total_questions,
            "totalMcq": state.questions.total_mcq
        })),
    )
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuestionsQuery {
    pub subject: Option<String>,
    pub mcq_only: Option<bool>,
}

pub async fn get_questions(
    State(state): State<Arc<AppState>>,
    Query(q): Query<QuestionsQuery>,
) -> Result<
    (
        [(axum::http::header::HeaderName, &'static str); 1],
        Json<Value>,
    ),
    ApiError,
> {
    let mcq_only = q.mcq_only.unwrap_or(false);
    let mut result: Vec<PublicQuestion> = Vec::new();

    match q.subject.as_deref().map(str::trim).filter(|s| !s.is_empty() && *s != "all") {
        Some(subj) => {
            let Some(items) = state.questions.by_subject.get(subj) else {
                return Err(ApiError {
                    status: StatusCode::NOT_FOUND,
                    message: format!("Unknown subject: {subj}"),
                });
            };
            for item in items {
                if !mcq_only || item.o.len() == 4 {
                    result.push(item.clone());
                }
            }
        }
        None => {
            for &(subj_name, _) in SUBJECT_FILES {
                if let Some(items) = state.questions.by_subject.get(subj_name) {
                    for item in items {
                        if !mcq_only || item.o.len() == 4 {
                            result.push(item.clone());
                        }
                    }
                }
            }
        }
    }

    Ok((
        [(axum::http::header::CACHE_CONTROL, "public, max-age=300")],
        Json(json!({ "questions": result })),
    ))
}
