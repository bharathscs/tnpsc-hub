const { defineConfig } = require('/usr/share/nodejs/@playwright/test');

module.exports = defineConfig({
  testDir: './tests',
  timeout: 45000,
  fullyParallel: false,
  workers: 1,
  use: {
    baseURL: process.env.PW_BASE_URL || 'http://127.0.0.1:18080',
    launchOptions: {
      executablePath: process.env.CHROMIUM_PATH || '/usr/bin/chromium',
      args: ['--no-sandbox']
    }
  },
  webServer: {
    command: 'psql "postgres://postgres@127.0.0.1:5432/tnpschub_test" -v ON_ERROR_STOP=1 -c "DROP SCHEMA IF EXISTS pw_e2e CASCADE; CREATE SCHEMA pw_e2e;" && PORT=18080 APP_BASE_URL=http://127.0.0.1:18080 DATABASE_URL="postgres://postgres@127.0.0.1:5432/tnpschub_test?options=-csearch_path%3Dpw_e2e" SESSION_SECRET=playwright-test-secret-key-at-least-32-bytes GOOGLE_CLIENT_ID="" GOOGLE_CLIENT_SECRET="" SMTP_USER="" SMTP_PASS="" RESEND_API_KEY="" ./target/debug/tnpschub-server',
    url: 'http://127.0.0.1:18080/api/health',
    reuseExistingServer: false,
    timeout: 30000
  }
});
