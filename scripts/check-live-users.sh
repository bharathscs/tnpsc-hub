#!/usr/bin/env bash
# Read-only helper for the TNPSCHUB owner to inspect live Fly.io user stats safely.
# Uses authenticated `fly sftp get` over Fly's private tunnel and deletes temp files on exit.
set -euo pipefail

export PATH="$HOME/.fly/bin:$PATH"
if ! command -v fly >/dev/null 2>&1; then
  echo "Error: fly CLI not found. Install or source ~/.zshrc first." >&2
  exit 1
fi

TMPDIR=$(mktemp -d /tmp/tnpschub_live_XXXXXX)
trap 'rm -rf "$TMPDIR"' EXIT

echo "Waking app instance & fetching live database (/data/tnpschub.db)..."
curl -fsS --max-time 20 https://tnpschub.fly.dev/api/health >/dev/null || true
fly sftp get /data/tnpschub.db "$TMPDIR/tnpschub.db" >/dev/null
fly sftp get /data/tnpschub.db-wal "$TMPDIR/tnpschub.db-wal" >/dev/null 2>&1 || true
fly sftp get /data/tnpschub.db-shm "$TMPDIR/tnpschub.db-shm" >/dev/null 2>&1 || true

python3 - "$TMPDIR/tnpschub.db" <<'PY'
import json
import sqlite3
import sys

db_path = sys.argv[1]
conn = sqlite3.connect(db_path)
rows = conn.execute("""
    SELECT
        u.name,
        u.email,
        u.exam,
        u.qualification,
        u.status,
        u.shift,
        u.daily_time,
        u.language,
        u.email_verified,
        CASE WHEN u.password_hash IS NOT NULL THEN 'Password' ELSE '' END ||
        CASE WHEN u.password_hash IS NOT NULL AND u.google_sub IS NOT NULL THEN '+' ELSE '' END ||
        CASE WHEN u.google_sub IS NOT NULL THEN 'Google' ELSE '' END AS auth_via,
        datetime(u.created_at, 'unixepoch', '+5 hours', '+30 minutes') AS joined_ist,
        p.state_json
    FROM users u
    LEFT JOIN user_progress p ON u.id = p.user_id
    ORDER BY u.created_at DESC
""").fetchall()
conn.close()

print(f"\n=== TNPSCHUB Live Users: {len(rows)} total ===")
for idx, (name, email, exam, qual, status, shift, dtime, lang, ver, auth_via, joined, sjson) in enumerate(rows, 1):
    practiced = 0
    streak = 0
    last_day = "-"
    if sjson:
        try:
            st = json.loads(sjson).get("stats", {})
            practiced = st.get("questionsPracticed", 0)
            streak = st.get("streak", 0)
            last_day = st.get("lastPracticeDate") or "-"
        except Exception:
            pass
    print(f"{idx}. {name} <{email}> [{auth_via}, verified={bool(ver)}]")
    print(f"   {exam} | {qual} | {status} | Shift: {shift} | Time: {dtime} | {lang}")
    print(f"   Progress: {practiced} Qs, Streak: {streak}d, Last: {last_day} | Joined: {joined} IST")
PY
