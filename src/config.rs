use rand::RngCore;
use std::env;

#[derive(Clone, Debug)]
pub struct Config {
    pub port: u16,
    pub app_base_url: String,
    pub database_url: String,
    pub session_secret: Vec<u8>,
    pub smtp_host: String,
    pub smtp_port: u16,
    pub smtp_user: Option<String>,
    pub smtp_pass: Option<String>,
    pub smtp_from: Option<String>,
    pub resend_api_key: Option<String>,
    pub google_client_id: Option<String>,
    pub google_client_secret: Option<String>,
    pub google_token_url: String,
    pub google_userinfo_url: String,
}

fn non_placeholder(val: Option<String>, placeholders: &[&str]) -> Option<String> {
    val.map(|s| s.trim().to_string()).filter(|s| {
        !s.is_empty() && !placeholders.iter().any(|p| s.eq_ignore_ascii_case(p))
    })
}

pub fn load_dotenv_file() {
    match dotenvy::dotenv() {
        Ok(_) => return,
        Err(dotenvy::Error::Io(ref e)) if e.kind() == std::io::ErrorKind::NotFound => return,
        Err(err) => {
            tracing::warn!("dotenvy strict parse failed ({err}); loading .env with permissive parser");
        }
    }
    let Ok(contents) = std::fs::read_to_string(".env") else {
        return;
    };
    for raw_line in contents.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let key = k.trim();
        if key.is_empty() || env::var_os(key).is_some() {
            continue;
        }
        let mut val = v.trim();
        if ((val.starts_with('"') && val.ends_with('"'))
            || (val.starts_with('\'') && val.ends_with('\'')))
            && val.len() >= 2
        {
            val = &val[1..val.len() - 1];
        }
        env::set_var(key, val);
    }
}

impl Config {
    pub fn from_env() -> Self {
        let port = env::var("PORT")
            .ok()
            .and_then(|v| v.parse::<u16>().ok())
            .unwrap_or(8080);

        let app_base_url = env::var("APP_BASE_URL")
            .ok()
            .map(|s| s.trim().trim_end_matches('/').to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| {
                if let Ok(app) = env::var("FLY_APP_NAME") {
                    let trimmed = app.trim();
                    if !trimmed.is_empty() {
                        return format!("https://{trimmed}.fly.dev");
                    }
                }
                format!("http://localhost:{port}")
            });

        let database_url = env::var("DATABASE_URL")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "postgres://postgres@127.0.0.1:5432/tnpschub".to_string());

        let session_secret = match non_placeholder(
            env::var("SESSION_SECRET").ok(),
            &["change-this-to-a-long-random-secret-in-production"],
        ) {
            Some(s) if s.len() >= 16 => s.into_bytes(),
            _ => {
                tracing::warn!(
                    "SESSION_SECRET not set (or too short); generating an ephemeral secret for this process"
                );
                let mut key = vec![0u8; 32];
                rand::thread_rng().fill_bytes(&mut key);
                key
            }
        };

        let smtp_host = env::var("SMTP_HOST")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "smtp.gmail.com".to_string());

        let smtp_port = env::var("SMTP_PORT")
            .ok()
            .and_then(|v| v.parse::<u16>().ok())
            .unwrap_or(587);

        let smtp_user = non_placeholder(env::var("SMTP_USER").ok(), &["your-email@gmail.com"]);
        let smtp_pass = non_placeholder(
            env::var("SMTP_PASS").ok(),
            &["your-16-char-app-password"],
        )
        .map(|p| {
            if smtp_host.eq_ignore_ascii_case("smtp.gmail.com") {
                p.chars().filter(|c| !c.is_whitespace()).collect()
            } else {
                p
            }
        });
        let smtp_from = non_placeholder(
            env::var("SMTP_FROM").ok(),
            &["TNPSCHUB <your-email@gmail.com>"],
        )
        .or_else(|| smtp_user.as_ref().map(|u| format!("TNPSCHUB <{u}>")));

        let resend_api_key = non_placeholder(env::var("RESEND_API_KEY").ok(), &["re_xxxxxxxxx"]);

        let google_client_id = non_placeholder(
            env::var("GOOGLE_CLIENT_ID").ok(),
            &["your-google-client-id.apps.googleusercontent.com"],
        );
        let google_client_secret = non_placeholder(
            env::var("GOOGLE_CLIENT_SECRET").ok(),
            &["your-google-client-secret"],
        );

        Self {
            port,
            app_base_url,
            database_url,
            session_secret,
            smtp_host,
            smtp_port,
            smtp_user,
            smtp_pass,
            smtp_from,
            resend_api_key,
            google_client_id,
            google_client_secret,
            google_token_url: "https://oauth2.googleapis.com/token".to_string(),
            google_userinfo_url: "https://openidconnect.googleapis.com/v1/userinfo".to_string(),
        }
    }

    pub fn is_https(&self) -> bool {
        self.app_base_url.starts_with("https://")
    }

    pub fn email_enabled(&self) -> bool {
        self.resend_api_key.is_some() || (self.smtp_user.is_some() && self.smtp_pass.is_some())
    }

    pub fn google_enabled(&self) -> bool {
        self.google_client_id.is_some() && self.google_client_secret.is_some()
    }
}
