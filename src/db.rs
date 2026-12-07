use sqlx::{
    postgres::{PgConnectOptions, PgPoolOptions},
    PgPool,
};
use std::{str::FromStr, time::Duration};

fn build_connect_options(database_url: &str) -> Result<PgConnectOptions, sqlx::Error> {
    let mut opts = PgConnectOptions::from_str(database_url)?;
    // Transaction poolers (e.g. Supabase PgBouncer port 6543) disable prepared-statement caching.
    if database_url.contains(":6543") || database_url.contains("pgbouncer=true") {
        opts = opts.statement_cache_capacity(0);
    }
    Ok(opts)
}

async fn ensure_schema(pool: &PgPool) -> Result<(), sqlx::Error> {
    let statements = [
        "CREATE TABLE IF NOT EXISTS users (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            email TEXT NOT NULL UNIQUE,
            password_hash TEXT,
            google_sub TEXT UNIQUE,
            email_verified BIGINT NOT NULL DEFAULT 0,
            exam TEXT NOT NULL DEFAULT 'Group 4',
            qualification TEXT NOT NULL DEFAULT 'Graduate',
            status TEXT NOT NULL DEFAULT 'Student',
            shift TEXT NOT NULL DEFAULT 'Evening',
            daily_time TEXT NOT NULL DEFAULT '1 hour',
            language TEXT NOT NULL DEFAULT 'Tamil',
            level TEXT NOT NULL DEFAULT 'Intermediate',
            theme TEXT NOT NULL DEFAULT 'light',
            notify_daily BOOLEAN NOT NULL DEFAULT TRUE,
            notify_test BOOLEAN NOT NULL DEFAULT TRUE,
            notify_announcements BOOLEAN NOT NULL DEFAULT TRUE,
            created_at BIGINT NOT NULL,
            updated_at BIGINT NOT NULL
        )",
        "ALTER TABLE users ADD COLUMN IF NOT EXISTS level TEXT NOT NULL DEFAULT 'Intermediate'",
        "ALTER TABLE users ADD COLUMN IF NOT EXISTS theme TEXT NOT NULL DEFAULT 'light'",
        "ALTER TABLE users ADD COLUMN IF NOT EXISTS notify_daily BOOLEAN NOT NULL DEFAULT TRUE",
        "ALTER TABLE users ADD COLUMN IF NOT EXISTS notify_test BOOLEAN NOT NULL DEFAULT TRUE",
        "ALTER TABLE users ADD COLUMN IF NOT EXISTS notify_announcements BOOLEAN NOT NULL DEFAULT TRUE",
        "CREATE TABLE IF NOT EXISTS email_otps (
            id TEXT PRIMARY KEY,
            email TEXT NOT NULL,
            name TEXT NOT NULL,
            password_hash TEXT NOT NULL,
            otp_hash TEXT NOT NULL,
            attempts BIGINT NOT NULL DEFAULT 0,
            expires_at BIGINT NOT NULL,
            created_at BIGINT NOT NULL
        )",
        "CREATE INDEX IF NOT EXISTS idx_email_otps_email ON email_otps(email)",
        "CREATE TABLE IF NOT EXISTS oauth_states (
            state TEXT PRIMARY KEY,
            expires_at BIGINT NOT NULL
        )",
        "CREATE TABLE IF NOT EXISTS user_progress (
            user_id TEXT PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
            state_json TEXT NOT NULL,
            updated_at BIGINT NOT NULL
        )",
        "CREATE TABLE IF NOT EXISTS sessions (
            id TEXT PRIMARY KEY,
            user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
            expires_at BIGINT NOT NULL,
            created_at BIGINT NOT NULL
        )",
        "CREATE INDEX IF NOT EXISTS idx_sessions_user_id ON sessions(user_id)",
        "CREATE TABLE IF NOT EXISTS drive_resources (
            id TEXT PRIMARY KEY,
            drive_file_id TEXT NOT NULL,
            title TEXT NOT NULL,
            section TEXT NOT NULL,
            subfolder TEXT NOT NULL,
            medium TEXT NOT NULL,
            std_level TEXT NOT NULL,
            subject TEXT NOT NULL,
            resource_type TEXT NOT NULL,
            mime_type TEXT NOT NULL,
            size_bytes BIGINT NOT NULL DEFAULT 0,
            drive_url TEXT NOT NULL,
            sort_order INT NOT NULL DEFAULT 0
        )",
        "CREATE INDEX IF NOT EXISTS idx_drive_resources_subject ON drive_resources(subject, std_level)",
        "CREATE TABLE IF NOT EXISTS user_resource_status (
            user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
            resource_id TEXT NOT NULL REFERENCES drive_resources(id) ON DELETE CASCADE,
            completed BOOLEAN NOT NULL DEFAULT FALSE,
            saved BOOLEAN NOT NULL DEFAULT FALSE,
            updated_at BIGINT NOT NULL,
            PRIMARY KEY (user_id, resource_id)
        )",
        "CREATE TABLE IF NOT EXISTS test_attempts (
            id TEXT PRIMARY KEY,
            user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
            test_id TEXT NOT NULL,
            title TEXT NOT NULL,
            mode TEXT NOT NULL,
            score INT NOT NULL,
            total INT NOT NULL,
            accuracy_pct INT NOT NULL,
            duration_sec INT NOT NULL,
            subject_breakdown_json TEXT NOT NULL,
            answers_json TEXT NOT NULL,
            created_at BIGINT NOT NULL
        )",
        "CREATE INDEX IF NOT EXISTS idx_test_attempts_user ON test_attempts(user_id, created_at DESC)",
        "CREATE TABLE IF NOT EXISTS daily_attempts (
            id TEXT PRIMARY KEY,
            user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
            day_key TEXT NOT NULL,
            question_id TEXT NOT NULL,
            selected_idx INT NOT NULL,
            is_correct BOOLEAN NOT NULL,
            points INT NOT NULL,
            created_at BIGINT NOT NULL,
            UNIQUE(user_id, day_key, question_id)
        )",
        "CREATE INDEX IF NOT EXISTS idx_daily_attempts_day ON daily_attempts(user_id, day_key)",
    ];

    for ddl in statements {
        sqlx::query(ddl).execute(pool).await?;
    }
    for tbl in [
        "users",
        "email_otps",
        "oauth_states",
        "user_progress",
        "sessions",
        "drive_resources",
        "user_resource_status",
        "test_attempts",
        "daily_attempts",
    ] {
        let _ = sqlx::query(&format!("ALTER TABLE {tbl} ENABLE ROW LEVEL SECURITY"))
            .execute(pool)
            .await;
    }
    Ok(())
}

pub async fn init_pool(database_url: &str) -> Result<PgPool, sqlx::Error> {
    let connect_opts = build_connect_options(database_url)?;
    let pool = PgPoolOptions::new()
        .max_connections(5)
        .acquire_timeout(Duration::from_secs(10))
        .connect_with(connect_opts)
        .await?;
    ensure_schema(&pool).await?;
    Ok(pool)
}

#[cfg(test)]
pub async fn init_test_pool(database_url: &str, schema: &str) -> Result<PgPool, sqlx::Error> {
    let setup_pool = PgPoolOptions::new()
        .max_connections(1)
        .connect_with(build_connect_options(database_url)?)
        .await?;
    sqlx::query(&format!("CREATE SCHEMA IF NOT EXISTS {schema}"))
        .execute(&setup_pool)
        .await?;
    setup_pool.close().await;

    let schema_name = schema.to_string();
    let pool = PgPoolOptions::new()
        .max_connections(5)
        .after_connect(move |conn, _meta| {
            let s = schema_name.clone();
            Box::pin(async move {
                sqlx::query(&format!("SET search_path TO {s}"))
                    .execute(conn)
                    .await?;
                Ok(())
            })
        })
        .connect_with(build_connect_options(database_url)?)
        .await?;

    ensure_schema(&pool).await?;
    Ok(pool)
}
