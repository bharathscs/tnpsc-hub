# TNPSCHUB — System, Database & App Flowchart Guide

This document explains **what database TNPSCHUB uses**, **how every layer connects**, and **how the app works end-to-end** (React + Vite frontend, Rust + Axum backend, 9 PostgreSQL tables, and 131 Google Drive TNPSC Samacheer books).

---

## 1. High-Level Architecture (How Everything Connects)

```mermaid
flowchart LR
    subgraph Client["User Browser / Mobile PWA (frontend/dist)"]
        UI["React 18 + Tailwind + Recharts SPA (frontend/src)"]
        SW["Service Worker (sw.js / tnpschub-shell-v2)"]
    end

    subgraph Server["Rust + Axum Backend (PORT 8080)"]
        MW["Middleware (CSP Nonce, Security Headers, Gzip/Brotli)"]
        QStore["QuestionStore in RAM (questions/*.json)"]
        StudyAPI["Study & Analytics Engine (src/study.rs)"]
        Auth["Auth & Security (src/auth.rs: Argon2id, HMAC, CSRF, RateLimiter)"]
        Mailer["OTP Mailer (src/email.rs: Resend HTTPS or Gmail SMTP)"]
        DBPool["sqlx PgPool (src/db.rs: max 5 conns, TLS rustls)"]
    end

    subgraph External["External Services & Databases"]
        PG_Prod["Supabase PostgreSQL (Live on Fly.io)"]
        PG_Local["Local PostgreSQL 18.6 (127.0.0.1:5432)"]
        GDrive["Google Drive (tnpc book: 131 Books & Notes)"]
        Google["Google OAuth 2.0 (accounts.google.com)"]
        EmailAPI["Resend API / Gmail SMTP"]
    end

    UI <-->|"JSON API + HttpOnly & CSRF Cookies"| MW
    SW <-->|"App Shell + Question Cache"| UI
    UI -->|"Open Book PDF / Study Doc"| GDrive
    MW --> Auth
    MW --> StudyAPI
    StudyAPI --> QStore
    Auth <--> DBPool
    StudyAPI <--> DBPool
    Auth <-->|"OAuth 2.0"| Google
    Auth --> Mailer
    Mailer --> EmailAPI
    DBPool <-->|"Fly secret DATABASE_URL + SSL"| PG_Prod
    DBPool <-->|".env DATABASE_URL"| PG_Local
```

### Quick Tech Stack Summary

| Layer | What is used | Where it lives |
|---|---|---|
| **Frontend UI** | React 18 + React Router v6 + Tailwind CSS + Recharts + Vite | [frontend/](frontend/) -> built to `frontend/dist/` |
| **Backend Server** | Rust + Axum 0.8 + Tokio + Tower-HTTP | [src/main.rs](src/main.rs), [src/study.rs](src/study.rs), [src/auth.rs](src/auth.rs) |
| **Database Driver** | SQLx 0.8 (`postgres`, `tls-rustls`) | [src/db.rs](src/db.rs) |
| **Live Production Host** | Fly.io (`tnpschub` app, `sin` Singapore region) | [fly.toml](fly.toml), [Dockerfile](Dockerfile) |
| **Live Production DB** | Supabase PostgreSQL (`aws-1-ap-southeast-1.pooler.supabase.com:5432`, RLS enabled) | Configured via Fly secret `DATABASE_URL` |
| **Local Dev DB** | PostgreSQL 18.6 (`127.0.0.1:5432`, DBs `tnpschub` & `tnpschub_test`) | `.env` / [src/config.rs](src/config.rs) |
| **Google Drive Books** | 131 items (`103` 6th–12th Samacheer PDFs + Current Affairs + Master Pack) seeded in PostgreSQL | [data/drive_resources.json](data/drive_resources.json) |
| **Question Bank** | 8 static JSON files loaded into RAM at boot (`2,263` total: `582` MCQs + `1,681` Q&A) | [questions/](questions/) & [src/questions.rs](src/questions.rs) |

---

## 2. Database Schema & Connections (9 PostgreSQL Tables)

```mermaid
erDiagram
    users ||--o{ sessions : "has active logins"
    users ||--o| user_progress : "stores streak and stats"
    users ||--o{ test_attempts : "submits test scores"
    users ||--o{ daily_attempts : "answers daily challenge"
    users ||--o{ user_resource_status : "marks books done or saved"
    drive_resources ||--o{ user_resource_status : "tracked per user"

    users {
        TEXT id PK
        TEXT name
        TEXT email UK
        TEXT password_hash
        TEXT google_sub UK
        BIGINT email_verified
        TEXT exam
        TEXT qualification
        TEXT status
        TEXT shift
        TEXT daily_time
        TEXT language
        TEXT level
        TEXT theme
        BOOLEAN notify_daily
        BOOLEAN notify_test
        BOOLEAN notify_announcements
        BIGINT created_at
        BIGINT updated_at
    }

    sessions {
        TEXT id PK
        TEXT user_id FK
        BIGINT expires_at
        BIGINT created_at
    }

    user_progress {
        TEXT user_id PK
        TEXT state_json
        BIGINT updated_at
    }

    drive_resources {
        TEXT id PK
        TEXT drive_file_id
        TEXT title
        TEXT section
        TEXT subfolder
        TEXT medium
        TEXT std_level
        TEXT subject
        TEXT resource_type
        TEXT mime_type
        BIGINT size_bytes
        TEXT drive_url
        INT sort_order
    }

    user_resource_status {
        TEXT user_id PK
        TEXT resource_id PK
        BOOLEAN completed
        BOOLEAN saved
        BIGINT updated_at
    }

    test_attempts {
        TEXT id PK
        TEXT user_id FK
        TEXT test_id
        TEXT title
        TEXT mode
        INT score
        INT total
        INT accuracy_pct
        INT duration_sec
        TEXT subject_breakdown_json
        TEXT answers_json
        BIGINT created_at
    }

    daily_attempts {
        TEXT id PK
        TEXT user_id FK
        TEXT day_key
        TEXT question_id
        INT selected_idx
        BOOLEAN is_correct
        INT points
        BIGINT created_at
    }

    email_otps {
        TEXT id PK
        TEXT email
        TEXT name
        TEXT password_hash
        TEXT otp_hash
        BIGINT attempts
        BIGINT expires_at
        BIGINT created_at
    }

    oauth_states {
        TEXT state PK
        BIGINT expires_at
    }
```

---

## 3. Application User & Data Flow

```mermaid
flowchart TD
    Visit["User opens app (/)"] --> AuthCheck{"Valid HttpOnly session cookie?"}
    AuthCheck -->|"No"| Login["Login / Signup Page (Email+Password, Email OTP, or Google OAuth)"]
    Login -->|"New Signup"| Onb["Onboarding (/onboarding): Exam, Level, Daily Time, Language"]
    Onb --> Dash
    AuthCheck -->|"Yes"| Dash["Dashboard (/dashboard): Daily Q, Resume Drive Book, Stats, 7-Day Streak, Last Test"]

    Dash --> Res["Resources (/resources): 131 Google Drive Samacheer Books (Tamil/English Medium, 6th-12th Std)"]
    Res -->|"Toggle Done / Save"| SaveRes["PUT /api/resources/{id}/status -> PostgreSQL user_resource_status"]
    Res -->|"Open PDF"| DriveOpen["Opens real Google Drive file viewer"]

    Dash --> Tests["MCQ & Tests (/tests): Practice Mode & Mock Test Mode (582 4-option MCQs)"]
    Tests --> Runner["TestRunner (/test/:id): Countdown timer, A/B/C/D options, Question Palette"]
    Runner -->|"Submit"| SubmitTest["POST /api/tests/submit -> Grades in Rust + saves to test_attempts"]
    SubmitTest --> Result["TestResult (/result?attempt=...): Score summary & full answer review"]

    Dash --> Batch["Batch Repeated Qs (/batch): Read mode & Quiz mode across 2,263 TNPSC Qs"]
    Dash --> Daily["Daily Questions (/daily): IST daily challenge + live Weekly Leaderboard"]
    Dash --> Prog["Progress (/progress): Recharts Score Trend, Subject Accuracy & Recent Tests table"]
    Dash --> Prof["Profile & Settings (/profile): Update Exam/Theme/Notifications or Delete Account"]
```

---

## 4. API Routes (`src/main.rs`)

| Route | Handler | Auth / Security | Purpose |
|---|---|---|---|
| `GET /` & SPA fallback | `serve_index` / `serve_spa_fallback` | Public | Serves `frontend/dist/index.html` with CSP headers |
| `GET /assets/{*path}` | `serve_asset` | Public | Serves Vite JS/CSS bundles from `frontend/dist/assets` |
| `GET /api/health` | `health` | Public | PostgreSQL connectivity check (`SELECT 1`) |
| `GET /api/auth/config` | `auth::auth_config` | Public | Auth provider flags & current login status |
| `POST /api/auth/register/request-otp`, `verify-otp`, `login`, `logout` | `auth::*` | Rate limit + Argon2id / CSRF | Account signup, login & session cookie lifecycle |
| `GET /api/auth/google`, `callback` | `auth::google_*` | Signed OAuth state | Google OAuth 2.0 login & signup |
| `GET /api/me`, `PUT /api/me/profile`, `DELETE /api/me` | `auth::*` | Session + CSRF | User profile, settings, and account deletion |
| `GET /api/dashboard` | `study::get_dashboard` | Session | Streak, week grid, today's Q, resume book & stats |
| `GET /api/resources`, `PUT /api/resources/{id}/status` | `study::*` | Session (+ CSRF on PUT) | 131 Google Drive books & Done/Saved state in PostgreSQL |
| `GET /api/tests`, `/api/tests/{id}`, `POST /api/tests/submit`, `/api/tests/attempts/{id}` | `study::*` | Session (+ CSRF on POST) | Practice/mock papers, server grading & attempt history |
| `GET /api/batch-questions` | `study::get_batch_questions` | Session | Filterable 2,263 repeated & PYQ question bank |
| `GET /api/daily`, `POST /api/daily/answer` | `study::*` | Session (+ CSRF on POST) | IST daily challenge & live PostgreSQL weekly leaderboard |
| `GET /api/progress` | `study::get_progress_analytics` | Session | Score trend, subject accuracy & recent tests |
