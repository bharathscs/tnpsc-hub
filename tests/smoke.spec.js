const { test, expect } = require('/usr/share/nodejs/@playwright/test');
const { execFileSync } = require('child_process');
const crypto = require('crypto');

const PG_URL = process.env.PW_PG_URL || 'postgres://postgres@127.0.0.1:5432/tnpschub_test';
const PG_SCHEMA = 'pw_e2e';
const SESSION_SECRET = 'playwright-test-secret-key-at-least-32-bytes';

function runPgSql(sql) {
  execFileSync('psql', [PG_URL, '-v', 'ON_ERROR_STOP=1', '-c', `SET search_path TO ${PG_SCHEMA}; ${sql}`], {
    stdio: 'pipe'
  });
}

function sqlLit(str) {
  return `'${String(str).replace(/'/g, "''")}'`;
}

function hashArgon2(password) {
  return execFileSync(
    'python3',
    ['-c', 'import sys; from argon2 import PasswordHasher; print(PasswordHasher().hash(sys.argv[1]), end="")', password],
    { encoding: 'utf8' }
  );
}

function seedVerifiedUser(email, name, password) {
  const id = crypto.randomUUID();
  const pwHash = hashArgon2(password);
  const now = Math.floor(Date.now() / 1000);
  runPgSql(
    `INSERT INTO users (id, email, name, password_hash, email_verified, exam, qualification, status, shift, daily_time, language, level, created_at, updated_at)
     VALUES (${sqlLit(id)}, ${sqlLit(email.trim().toLowerCase())}, ${sqlLit(name)}, ${sqlLit(pwHash)}, 1, 'Group 4', 'Graduate', 'Working', 'Morning', '1 hr', 'Tamil', 'Intermediate', ${now}, ${now});`
  );
}

function seedSignupOtp(email, name, password, otpCode) {
  const otpId = crypto.randomUUID();
  const cleanEmail = email.trim().toLowerCase();
  const pwHash = hashArgon2(password);
  const otpHash = crypto.createHmac('sha256', SESSION_SECRET).update(`${cleanEmail}:${otpCode}`).digest('hex');
  const now = Math.floor(Date.now() / 1000);
  runPgSql(
    `DELETE FROM email_otps WHERE email = ${sqlLit(cleanEmail)};
     INSERT INTO email_otps (id, email, name, password_hash, otp_hash, attempts, expires_at, created_at)
     VALUES (${sqlLit(otpId)}, ${sqlLit(cleanEmail)}, ${sqlLit(name)}, ${sqlLit(pwHash)}, ${sqlLit(otpHash)}, 0, ${now + 600}, ${now});`
  );
}

function attachConsoleErrorTrap(page) {
  const errors = [];
  page.on('console', msg => {
    if (msg.type() === 'error') errors.push(msg.text());
  });
  page.on('pageerror', err => {
    errors.push(String(err));
  });
  page.on('response', res => {
    if (res.status() >= 400) errors.push(`HTTP ${res.status()} ${res.url()}`);
  });
  return errors;
}

test.describe('TNPSCHUB New UI E2E Suite', () => {
  test('login page loads cleanly on desktop and mobile, SEO and PWA routes work', async ({ page, request }) => {
    const errors = attachConsoleErrorTrap(page);

    await page.setViewportSize({ width: 1280, height: 800 });
    await page.goto('/');
    await expect(page.getByRole('heading', { name: /TNPSCHUB/i })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Create account' })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Log in', exact: true })).toBeVisible();
    expect(errors).toEqual([]);

    const sRes = await request.get('/sitemap.xml');
    expect(sRes.status()).toBe(200);
    expect(await sRes.text()).toContain('/exams/group-4');

    const rRes = await request.get('/robots.txt');
    expect(rRes.status()).toBe(200);

    const exRes = await request.get('/exams/group-4');
    expect(exRes.status()).toBe(200);
    expect(await exRes.text()).toContain('TNPSC Group 4 Syllabus');

    await page.setViewportSize({ width: 390, height: 844 });
    await page.goto('/');
    const hasOverflow = await page.evaluate(() => document.documentElement.scrollWidth > window.innerWidth + 1);
    expect(hasOverflow).toBe(false);
    expect(errors).toEqual([]);
  });

  test('signup validation, unavailable OTP message, and 2-step onboarding work', async ({ page }) => {
    const errors = attachConsoleErrorTrap(page);
    await page.setViewportSize({ width: 390, height: 844 });
    await page.goto('/');

    // Empty SMTP config hides internal secrets and shows friendly message
    await expect(page.locator('body')).toContainText('temporarily unavailable');
    await expect(page.locator('body')).not.toContainText('SMTP_USER');

    const signupEmail = `signup_${Date.now()}@example.com`;
    const signupPw = 'TestPass123!';
    const testOtp = '482913';

    await page.route('/api/auth/config', route =>
      route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify({ googleEnabled: false, emailOtpEnabled: true, authenticated: false })
      })
    );
    await page.route('/api/auth/register/request-otp', route => {
      seedSignupOtp(signupEmail, 'Kaviya', signupPw, testOtp);
      return route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify({ ok: true, email: signupEmail })
      });
    });

    await page.goto('/');
    await page.locator('button[type="submit"]').click();
    await expect(page.getByRole('alert')).toContainText('full name');

    await page.fill('#authName', 'Kaviya');
    await page.fill('#authEmail', signupEmail);
    await page.fill('#authPassword', 'short');
    await page.locator('button[type="submit"]').click();
    await expect(page.getByRole('alert')).toContainText('8 characters');

    await page.fill('#authPassword', signupPw);
    await page.locator('button[type="submit"]').click();

    await expect(page.getByRole('heading', { name: /Enter 6-digit OTP/i })).toBeVisible();
    await page.fill('#authOtp', testOtp);
    await page.getByRole('button', { name: 'Verify & Continue' }).click();

    await expect(page).toHaveURL(/\/onboarding$/);
    await expect(page.getByRole('heading', { name: 'About you' })).toBeVisible();
    await page.getByRole('button', { name: 'Group 2', exact: true }).click();
    await page.getByRole('button', { name: '2 hrs', exact: true }).click();
    await page.getByRole('button', { name: 'Continue' }).click();

    await expect(page.locator('body')).toContainText('Vanakkam, Kaviya!');
    await page.getByRole('button', { name: /Start learning/i }).click();

    await expect(page).toHaveURL(/\/dashboard$/);
    await expect(page.locator('main h1')).toContainText('Vanakkam, Kaviya');
    expect(errors).toEqual([]);
  });

  test('full student flow: login, dashboard, Google Drive resources, mock test runner, batch qs, daily, progress, and profile delete', async ({ page }) => {
    const errors = attachConsoleErrorTrap(page);
    const email = `smoke_${Date.now()}@example.com`;
    const password = 'SmokeLogin123!';
    seedVerifiedUser(email, 'Arjun Kumar', password);

    await page.setViewportSize({ width: 1280, height: 800 });
    await page.goto('/');
    await page.getByRole('button', { name: 'Log in', exact: true }).click();
    await page.fill('#authEmail', email);
    await page.fill('#authPassword', password);
    await page.locator('button[type="submit"]').click();

    await expect(page).toHaveURL(/\/dashboard$/);
    await expect(page.locator('main h1')).toContainText('Vanakkam, Arjun');

    // Solve dashboard daily question
    await page.locator('main section button').first().click();
    await page.getByRole('button', { name: 'Submit' }).click();
    await expect(page.locator('main')).toContainText('Correct answer:');

    // Resources page with 6th–12th Book folders and separate Tamil & English mediums
    await page.locator('aside').getByRole('link', { name: /Resources/i }).click();
    await expect(page).toHaveURL(/\/resources$/);
    await expect(page.locator('main')).toContainText('of 131 resources');
    await expect(page.getByRole('button', { name: /6th Book/i })).toBeVisible();
    await page.getByRole('button', { name: /6th Book/i }).click();
    await expect(page).toHaveURL(/\/resources\?class=6th(\+|%20)Std$/);
    await expect(page.locator('main')).toContainText('Tamil Medium Books');
    await expect(page.locator('main')).toContainText('English Medium Books');
    await page.getByRole('button', { name: /English Medium \(13\)/i }).click();
    await expect(page.locator('section[aria-label="Tamil Medium Books"]')).toHaveCount(0);
    await expect(page.locator('section[aria-label="English Medium Books"]')).toBeVisible();
    await page.locator('input[type="checkbox"]').first().check();
    await expect(page.locator('main')).toContainText('Completed 1 of 131');
    // Open book inside our own TNPSCHUB page (not Google Drive)
    await page.locator('a', { hasText: 'Read Book' }).first().click();
    await expect(page).toHaveURL(/\/resources\/view\/gd_/);
    await expect(page.locator('canvas')).toBeVisible({ timeout: 20000 });
    await expect(page.locator('main')).toContainText(/of \d+/);
    await page.getByRole('button', { name: '← Back' }).click();
    await expect(page).toHaveURL(/\/resources\?class=6th(\+|%20)Std$/);
    await page.getByRole('button', { name: '← All Books' }).click();
    await expect(page).toHaveURL(/\/resources$/);

    // Tests catalog -> Mock Test Runner -> Result
    await page.locator('aside').getByRole('link', { name: /MCQ & Tests/i }).click();
    await expect(page).toHaveURL(/\/tests$/);
    await page.getByRole('button', { name: 'Mock Test Mode' }).click();
    await page.getByRole('button', { name: 'Start test' }).first().click();
    await expect(page).toHaveURL(/\/test\//);
    await expect(page.locator('main')).toContainText('QUESTION PALETTE');
    // Pick first option on Q1 and submit test
    await page.locator('main button', { hasText: /^A\./ }).click();
    await page.getByRole('button', { name: 'Submit test' }).click();
    await expect(page).toHaveURL(/\/result/);
    await expect(page.locator('main')).toContainText('YOUR SCORE');

    // Batch Repeated Qs
    await page.locator('aside').getByRole('link', { name: /Batch Repeated Qs/i }).click();
    await expect(page).toHaveURL(/\/batch$/);
    await expect(page.locator('main')).toContainText('2,263 TNPSC');
    await page.getByRole('button', { name: 'Quiz mode' }).click();
    await page.getByRole('button', { name: 'Show answer' }).first().click();
    await expect(page.locator('main')).toContainText('Answer:');

    // Daily Questions + Live Leaderboard
    await page.locator('aside').getByRole('link', { name: /Daily Questions/i }).click();
    await expect(page).toHaveURL(/\/daily$/);
    await expect(page.locator('main')).toContainText('THIS WEEK LEADERBOARD');

    // Progress Analytics (Recharts + Recent tests table)
    await page.locator('aside').getByRole('link', { name: /Progress/i }).click();
    await expect(page).toHaveURL(/\/progress$/);
    await expect(page.locator('main')).toContainText('Recent tests');
    await expect(page.locator('main')).toContainText('Group 4 Full Mock');

    // Switch to 390px mobile to verify bottom nav & zero overflow across pages
    await page.setViewportSize({ width: 390, height: 844 });
    const mobileOverflow = await page.evaluate(() => document.documentElement.scrollWidth > window.innerWidth + 1);
    expect(mobileOverflow).toBe(false);

    // Verify mobile Books link in bottom nav + 6th Book mobile layout
    await page.locator('nav').last().getByRole('link', { name: /Books/i }).click();
    await expect(page).toHaveURL(/\/resources$/);
    const resOverflow = await page.evaluate(() => document.documentElement.scrollWidth > window.innerWidth + 1);
    expect(resOverflow).toBe(false);
    await page.getByRole('button', { name: /6th Book/i }).click();
    await expect(page.locator('main')).toContainText('Tamil Medium Books');
    const innerOverflow = await page.evaluate(() => document.documentElement.scrollWidth > window.innerWidth + 1);
    expect(innerOverflow).toBe(false);

    // Mobile drawer -> Profile & Settings -> Delete account
    await page.getByRole('button', { name: 'Open menu' }).click();
    await page.locator('aside').last().getByRole('link', { name: /Profile & Settings/i }).click();
    await expect(page).toHaveURL(/\/profile$/);
    await page.getByRole('button', { name: 'Delete account' }).click();
    await page.getByPlaceholder('Type DELETE').fill('DELETE');
    await page.getByRole('button', { name: 'Confirm Delete' }).click();

    await expect(page).toHaveURL('/');
    expect(errors).toEqual([]);
  });
});
