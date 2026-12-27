import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page } from '@playwright/test';

interface ViewportSpec {
  readonly name: string;
  readonly width: number;
  readonly height: number;
}

const VIEWPORTS: readonly ViewportSpec[] = [
  { name: 'mobile-390', width: 390, height: 844 },
  { name: 'tablet-768', width: 768, height: 1024 },
  { name: 'desktop-1280', width: 1280, height: 800 },
];

function trackErrors(page: Page): {
  readonly errors: string[];
  readonly cspViolations: string[];
} {
  const errors: string[] = [];
  const cspViolations: string[] = [];

  page.on('pageerror', (err) => {
    errors.push(`pageerror: ${err.message}`);
  });
  page.on('console', (msg) => {
    if (msg.type() === 'error') {
      const text = msg.text();
      if (text.includes('Content Security Policy') || text.includes('CSP')) {
        cspViolations.push(text);
      }
      // Allow expected offline/404 bug-smasher-config optional fetch or WebGL software warnings if non-fatal.
      if (text.includes('bug-smasher-config.json') && text.includes('404')) {
        return;
      }
      if (
        text.includes('bug-smasher-ce9fb.web.app') ||
        text.includes('gravitation-8f550-downloads.web.app')
      ) {
        return;
      }
      errors.push(`console.error: ${text}`);
    }
  });
  return { errors, cspViolations };
}

function formatViolations(
  violations: readonly {
    id: string;
    impact?: string | null;
    help: string;
    nodes: readonly { html: string }[];
  }[],
): { id: string; impact: string | null | undefined; help: string; html: string[] }[] {
  return violations.map((v) => ({
    id: v.id,
    impact: v.impact,
    help: v.help,
    html: v.nodes.slice(0, 3).map((n) => n.html),
  }));
}

async function mockExternalManifest(page: Page): Promise<void> {
  const manifestBody = JSON.stringify({
    schemaVersion: 1,
    appVersion: '2.0.0',
    commitSha: '0000000000000000000000000000000000000000',
    shortSha: '0000000',
    runId: '1',
    runNumber: '1',
    builtAt: '2026-12-27T00:00:00Z',
    artifacts: [],
  });
  await page.route('**/manifest.json*', async (route) => {
    await route.fulfill({
      status: 200,
      contentType: 'application/json; charset=utf-8',
      body: manifestBody,
    });
  });
}

for (const vp of VIEWPORTS) {
  test(`simulator renders cleanly and passes axe WCAG 2.2 AA at ${vp.name}`, async ({ page }) => {
    const tracker = trackErrors(page);
    await page.setViewportSize({ width: vp.width, height: vp.height });
    await page.goto('/', { waitUntil: 'domcontentloaded' });

    const canvas = page.locator('canvas');
    await expect(canvas).toBeVisible({ timeout: 25_000 });

    const axeResults = await new AxeBuilder({ page })
      .withTags(['wcag2a', 'wcag2aa', 'wcag22aa'])
      .options({ rules: { 'color-contrast': { enabled: true } } })
      .analyze();

    expect(formatViolations(axeResults.violations)).toEqual([]);
    expect(tracker.cspViolations).toEqual([]);
    expect(tracker.errors).toEqual([]);
  });

  test(`downloads page renders cleanly and passes axe WCAG 2.2 AA at ${vp.name}`, async ({
    page,
  }) => {
    const tracker = trackErrors(page);
    await mockExternalManifest(page);
    await page.setViewportSize({ width: vp.width, height: vp.height });
    await page.goto('/downloads', { waitUntil: 'domcontentloaded' });

    await expect(page.getByRole('heading', { level: 1 })).toBeVisible();

    const axeResults = await new AxeBuilder({ page })
      .withTags(['wcag2a', 'wcag2aa', 'wcag22aa'])
      .options({ rules: { 'color-contrast': { enabled: true } } })
      .analyze();

    expect(formatViolations(axeResults.violations)).toEqual([]);
    expect(tracker.cspViolations).toEqual([]);
    expect(tracker.errors).toEqual([]);
  });
}

test('desktop renders non-blank moon thumbnails, >=24px jpl-btn, Y hotkey, and Escape dismissal', async ({
  page,
}) => {
  const tracker = trackErrors(page);
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.goto('/', { waitUntil: 'domcontentloaded' });
  await expect(page.locator('canvas')).toBeVisible({ timeout: 25_000 });

  // AUD-006: .jpl-btn target height >= 24px (SC 2.5.8)
  const jplBtn = page.locator('.jpl-btn');
  await expect(jplBtn).toBeVisible();
  const jplBox = await jplBtn.boundingBox();
  expect(jplBox).not.toBeNull();
  expect(jplBox!.height).toBeGreaterThanOrEqual(24);

  // AUD-003: desktop moon thumbnails must have non-none background-image gradients on default Stars & Worlds tab
  for (const cls of [
    '.thumb-io',
    '.thumb-europa',
    '.thumb-ganymede',
    '.thumb-callisto',
    '.thumb-titan',
  ]) {
    const thumb = page.locator(cls);
    await expect(thumb).toBeVisible();
    const bgImage = await thumb.evaluate((el) => getComputedStyle(el).backgroundImage);
    expect(bgImage, `${cls} should render a radial-gradient on desktop`).not.toBe('none');
    expect(bgImage, `${cls} should contain radial-gradient`).toContain('radial-gradient');
  }

  // AUD-006: Y hotkey toggles Invert Controls & Escape closes ObjectRoster + Lab
  await page.getByRole('button', { name: /^Lab$/i }).click();
  const invertBtn = page.getByRole('button', { name: /Invert Controls \(Y\)/i });
  await expect(invertBtn).toBeVisible();
  const beforeText = await invertBtn.textContent();
  await page.keyboard.press('y');
  await expect(invertBtn).not.toHaveText(beforeText ?? '');

  await page.keyboard.press('Escape');
  await expect(invertBtn).toBeHidden();
  await expect(page.locator('app-object-roster aside')).toBeHidden();

  expect(tracker.cspViolations).toEqual([]);
  expect(tracker.errors).toEqual([]);
});

test('renders dark-only Help dialog, release build datetime, /version.json, and self-cleaning ngsw-worker.js', async ({
  page,
}) => {
  const tracker = trackErrors(page);
  await mockExternalManifest(page);
  await page.setViewportSize({ width: 1280, height: 800 });

  for (const routePath of ['/', '/downloads']) {
    await page.goto(routePath, { waitUntil: 'domcontentloaded' });
    if (routePath === '/') {
      await expect(page.locator('canvas')).toBeVisible({ timeout: 25_000 });
      await expect(page.locator('.release-badge')).toBeVisible();
    } else {
      await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
    }

    const helpBtn = page.getByRole('button', { name: /Help and keyboard shortcuts/i }).first();
    await expect(helpBtn).toBeVisible();
    await helpBtn.click();

    const dialog = page.getByRole('dialog', { name: /Help & Keyboard Shortcuts/i });
    await expect(dialog).toBeVisible();
    await expect(dialog.locator('.release-meta')).toContainText(/Built /);
    await expect(dialog.getByRole('button', { name: /^Light$/i })).toHaveCount(0);
    await dialog.getByRole('button', { name: /Close help dialog/i }).click();
    await expect(dialog).toBeHidden();

    const axeResults = await new AxeBuilder({ page })
      .withTags(['wcag2a', 'wcag2aa', 'wcag22aa'])
      .options({ rules: { 'color-contrast': { enabled: true } } })
      .analyze();
    expect(formatViolations(axeResults.violations)).toEqual([]);
  }

  const versionRes = await page.request.get('/version.json');
  expect(versionRes.ok()).toBe(true);
  const versionJson = (await versionRes.json()) as {
    schemaVersion?: number;
    appVersion?: string;
    builtAt?: string;
  };
  expect(versionJson.schemaVersion).toBe(1);
  expect(typeof versionJson.appVersion).toBe('string');
  expect(typeof versionJson.builtAt).toBe('string');

  const swRes = await page.request.get('/ngsw-worker.js');
  expect(swRes.ok()).toBe(true);
  const swText = await swRes.text();
  expect(swText).toContain('unregister');

  expect(tracker.cspViolations).toEqual([]);
  expect(tracker.errors).toEqual([]);
});
