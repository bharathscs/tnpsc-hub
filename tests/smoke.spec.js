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
    `INSERT INTO users (id, email, name, password_hash, email_verified, exam, qualification, status, shift, daily_time, language, created_at, updated_at)
     VALUES (${sqlLit(id)}, ${sqlLit(email.trim().toLowerCase())}, ${sqlLit(name)}, ${sqlLit(pwHash)}, 1, 'Group 4', 'Graduate', 'Working', 'Morning', '1 hour', 'Tamil', ${now}, ${now});`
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

test.describe('TNPSCHUB Smoke Suite', () => {
  test('landing page loads cleanly on desktop (1280px) and mobile (390px), legal and SEO routes work', async ({ page, request }) => {
    const errors = attachConsoleErrorTrap(page);

    await page.setViewportSize({ width: 1280, height: 800 });
    await page.goto('/');
    await expect(page.locator('#landing h1')).toContainText('Crack TNPSC');
    await expect(page.locator('#examGrid .exam')).toHaveCount(5);

    // Zero console/CSP errors on anonymous landing load
    expect(errors).toEqual([]);

    // Exam syllabus link & crawlable URL
    await page.locator('#examGrid .exam').first().click();
    await expect(page).toHaveURL(/\/exams\/group-1$/);
    await expect(page.locator('#syllabus h1')).toContainText('TNPSC Group 1 Syllabus');
    await page.getByRole('button', { name: '← Back to Exams' }).click();
    await expect(page.locator('#landing')).toBeVisible();

    // Legal pages open & show non-affiliation + support address
    await page.locator('footer').getByRole('link', { name: 'Privacy' }).click();
    await expect(page.locator('#legal')).toBeVisible();
    await expect(page.locator('#legalContent')).toContainText('not affiliated with TNPSC');
    await expect(page.locator('#legalContent')).toContainText('Support.tnpsc-hub@proton.me');
    await page.getByRole('button', { name: 'Terms of Use' }).click();
    await expect(page.locator('#legalContent h1')).toContainText('Terms of Use');

    // Direct crawlable URLs + robots + sitemap + manifest
    const sRes = await request.get('/sitemap.xml');
    expect(sRes.status()).toBe(200);
    expect(await sRes.text()).toContain('/exams/group-4');

    const rRes = await request.get('/robots.txt');
    expect(rRes.status()).toBe(200);
    expect(await rRes.text()).toContain('Sitemap:');

    const mRes = await request.get('/manifest.webmanifest');
    expect(mRes.status()).toBe(200);

    // Mobile 390px layout check (no horizontal overflow)
    await page.setViewportSize({ width: 390, height: 844 });
    await page.goto('/');
    const hasOverflow = await page.evaluate(() => document.documentElement.scrollWidth > window.innerWidth + 1);
    expect(hasOverflow).toBe(false);
    expect(errors).toEqual([]);
  });

  test('signup validation, unavailable OTP message, 2-step onboarding, and login work', async ({ page }) => {
    const errors = attachConsoleErrorTrap(page);
    await page.setViewportSize({ width: 390, height: 844 });
    await page.goto('/');

    // 1. Real server has no SMTP configured -> friendly non-dev message shown
    await page.locator('#landing').getByRole('button', { name: 'Sign up free →' }).click();
    await expect(page.locator('#auth')).toBeVisible();
    await expect(page.locator('#authFields')).toContainText('OTP service temporarily unavailable');
    await expect(page.locator('#authFields')).not.toContainText('SMTP_USER');
    await expect(page.locator('#authFields')).not.toContainText('.env');

    // 2. Client-side form validation when OTP service is enabled
    const signupEmail = `signup_${Date.now()}@example.com`;
    const signupPw = 'TestPass123!';
    const testOtp = '482913';
    seedSignupOtp(signupEmail, 'Kaviya', signupPw, testOtp);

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
    await page.locator('#landing').getByRole('button', { name: 'Sign up free →' }).click();

    await page.locator('#authAction').click();
    await expect(page.locator('#authError')).toContainText('full name');

    await page.fill('#name', 'Kaviya');
    await page.fill('#email', 'invalid-email');
    await page.fill('#password', 'short');
    await page.locator('#authAction').click();
    await expect(page.locator('#authError')).toContainText('valid email');

    await page.fill('#email', signupEmail);
    await page.locator('#authAction').click();
    await expect(page.locator('#authError')).toContainText('at least 8 characters');

    // Valid Step 1 -> Step 2 OTP -> Step 3 Progressive Onboarding (1 of 2 -> 2 of 2)
    await page.fill('#password', signupPw);
    await page.locator('#authAction').click();

    await expect(page.locator('#authStep')).toContainText('STEP 2 OF 3');
    await page.fill('#otpCode', testOtp);
    await page.locator('#authAction').click();

    await expect(page.locator('#authStep')).toContainText('STEP 1 OF 2');
    await page.selectOption('#exam', 'Group 2');
    await page.selectOption('#qual', 'Graduate');
    await page.selectOption('#status', 'Working');
    await page.locator('#authAction').click();

    await expect(page.locator('#authStep')).toContainText('STEP 2 OF 2');
    await page.selectOption('#shift', 'Night shift');
    await page.selectOption('#dailyTime', '2 hours');
    await page.selectOption('#lang', 'Tanglish');
    await page.locator('#authAction').click();

    await expect(page.locator('#app')).toBeVisible();
    await expect(page.locator('#main h1')).toContainText('Kaviya');
    expect(errors).toEqual([]);
  });

  test('login, smart plan, quiz completion, wrong-question link, mobile nav + More sheet, and account deletion work', async ({ page }) => {
    const errors = attachConsoleErrorTrap(page);
    const email = `smoke_${Date.now()}@example.com`;
    const password = 'SmokeLogin123!';
    seedVerifiedUser(email, 'Arjun', password);

    await page.setViewportSize({ width: 390, height: 844 });
    await page.goto('/');
    await page.locator('#topNavActions').getByRole('button', { name: 'Log in' }).click();
    await page.fill('#email', email);
    await page.fill('#password', password);
    await page.locator('#authAction').click();

    await expect(page.locator('#app')).toBeVisible();
    await expect(page.locator('#main h1')).toContainText('Arjun');

    // Verify smart plan (3 items) renders and toggles cleanly
    const planRows = page.locator('#main [data-act="toggle-plan"]');
    await expect(planRows).toHaveCount(3);
    await planRows.first().click();
    await expect(page.locator('#main')).toContainText('1/3 done');

    // Verify desktop 1280px layout too
    await page.setViewportSize({ width: 1280, height: 800 });
    await expect(page.locator('.sidebar')).toBeVisible();
    await expect(page.locator('.sidebar [data-page="progress"]')).toBeHidden();

    // Switch back to mobile 390px and test bottom nav + More sheet
    await page.setViewportSize({ width: 390, height: 844 });
    await expect(page.locator('.mobile-menu')).toBeVisible();
    await expect(page.locator('.mobile-menu button')).toHaveCount(5);

    await page.locator('#mobileMoreBtn').click();
    await expect(page.locator('#moreSheet')).toBeVisible();
    await expect(page.locator('#moreSheet [data-page="progress"]')).toBeHidden();
    await page.locator('#moreSheet').getByRole('button', { name: 'Study materials' }).click();
    await expect(page.locator('#moreSheet')).toBeHidden();
    await expect(page.locator('#main h1')).toContainText('Study materials');

    // Navigate via mobile bottom nav -> Planner and update plan
    await page.locator('.mobile-menu [data-page="planner"]').click();
    await expect(page.locator('#main h1')).toContainText('Study planner');
    await page.selectOption('#planShift', 'Night shift');
    await page.selectOption('#planTime', '30 minutes');
    await page.locator('[data-act="save-planner"]').click();
    await expect(page.locator('#main')).toContainText('Afternoon Focus');

    // Navigate to Practice -> Civics -> All Questions -> Quick Practice (10 Qs) and finish quiz
    await page.locator('.mobile-menu [data-page="practice"]').click();
    await page.locator('.subject-grid [data-subj="குடிமையியல் (Civics)"]').click();
    await page.locator('[data-act="pick-topic-set"]').first().click();
    await page.locator('[data-act="launch-practice"]').first().click();

    await expect(page.locator('.question-card')).toBeVisible();
    const reportHref = await page.locator('.q-actions a', { hasText: 'Report wrong question' }).getAttribute('href');
    expect(reportHref).toContain('mailto:Support.tnpsc-hub@proton.me');

    for (let i = 0; i < 10; i++) {
      const firstOpt = page.locator('[data-act="select-opt"]').first();
      if (await firstOpt.count()) {
        await firstOpt.click();
      } else {
        await page.locator('[data-act="reveal-flash"]').click();
        await page.locator('[data-act="self-check"][data-ok="1"]').click();
      }
      await page.locator('[data-act="next-q"]').click();
    }

    // Quiz summary renders
    await expect(page.locator('#main')).toContainText('PRACTICE SUMMARY');
    await expect(page.locator('#main [data-page="progress"]')).toHaveCount(0);
    await expect(page.locator('.review-item')).toHaveCount(10);

    // Home streak & completed today updated
    await page.locator('.mobile-menu [data-page="home"]').click();
    await expect(page.locator('#main')).toContainText('1 day');

    // Open More -> My profile -> Delete my account permanently
    await page.locator('#mobileMoreBtn').click();
    await page.locator('#moreSheet').getByRole('button', { name: 'My profile' }).click();
    await page.locator('[data-act="open-delete-acct"]').click();
    await page.fill('#deleteAcctInput', 'DELETE');
    await page.locator('[data-act="confirm-delete-acct"]').click();
    await expect(page.locator('#landing')).toBeVisible();
    expect(errors).toEqual([]);
  });
});
