# TNPSCHUB — Student Portal (Rust + SQLite + Fly.io)

TNPSCHUB is a TNPSC preparation web app powered by an Axum (Rust) backend with SQLite persistence, real Email OTP registration (Gmail SMTP / Resend fallback), Google Sign-In (OAuth 2.0), and a single-file frontend (`index.html`).

## Features
- **Real Email OTP Registration** (`POST /api/auth/register/request-otp`, `POST /api/auth/register/verify-otp`) via Gmail SMTP (`lettre` + `rustls`) or Resend API fallback
- **Email & Password Login** (`POST /api/auth/login`) with Argon2id password hashing and signed `HttpOnly` session cookies
- **Google Sign-In** (`GET /api/auth/google` & `/api/auth/google/callback`) via OAuth 2.0
- **SQLite Persistence** (`users`, `email_otps`, `oauth_states`, `user_progress`)
- **Fly.io Ready** (`Dockerfile`, `fly.toml` with persistent `/data` volume & `/api/health` check) 

---

## Local Setup

1. **Create `.env` from `.env.example`:**
   ```bash
   cp .env.example .env
   ```

2. **Configure Gmail SMTP (for real Email OTP):**
   - Enable 2-Step Verification on your Google account.
   - Generate an **App Password** under Google Account → Security → App passwords.
   - Set `SMTP_USER`, `SMTP_PASS`, and `SMTP_FROM` in `.env`.

3. **Configure Google OAuth 2.0 (for Google Sign-In):**
   - In [Google Cloud Console](https://console.cloud.google.com/apis/credentials), create an **OAuth 2.0 Client ID** (Web application).
   - Add Authorized Redirect URI:
     - Local: `http://localhost:8080/api/auth/google/callback`
     - Fly.io: `https://<your-app-name>.fly.dev/api/auth/google/callback`
   - Set `GOOGLE_CLIENT_ID` and `GOOGLE_CLIENT_SECRET` in `.env`.

4. **Run locally:**
   ```bash
   source "$HOME/.cargo/env"
   cargo run
   ```
   Open `http://localhost:8080`.

---

## Deploying to Fly.io

1. **Create app and persistent SQLite volume (in `sin` Singapore region):**
   ```bash
   fly launch --no-deploy
   fly volumes create tnpschub_data --region sin --size 1
   ```

2. **Set production secrets on Fly.io:**
   ```bash
   fly secrets set \
     APP_BASE_URL="https://<your-app-name>.fly.dev" \
     SESSION_SECRET="$(openssl rand -hex 32)" \
     SMTP_USER="your-email@gmail.com" \
     SMTP_PASS="your-16-char-app-password" \
     SMTP_FROM="TNPSCHUB <your-email@gmail.com>" \
     GOOGLE_CLIENT_ID="your-google-client-id.apps.googleusercontent.com" \
     GOOGLE_CLIENT_SECRET="your-google-client-secret"
   ```
   *(Optional: If Gmail SMTP is rate-limited on shared cloud IPs, set `RESEND_API_KEY` as a `fly secret` — the backend automatically switches to Resend HTTPS API when `RESEND_API_KEY` is present.)*

3. **Deploy (single machine for SQLite):**
   ```bash
   fly deploy
   fly scale count 1
   ```
