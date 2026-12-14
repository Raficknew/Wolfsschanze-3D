// @ts-check
import { expect, test } from '@playwright/test';

// Smoke test of the browser build: the wasm game boots, draws, takes keys and keeps drawing, with no console errors
// (a Rust panic reaches the console through console_error_panic_hook). The canvas is WebGPU or WebGL2, so its pixels
// are read from page screenshots, decoded in the page itself.

/** Mean and spread of the canvas' luminance, and a hash, from a screenshot of the canvas. */
async function readCanvas(page) {
  const png = (await page.locator('#game').screenshot()).toString('base64');
  return page.evaluate(async (b64) => {
    const img = new Image();
    img.src = `data:image/png;base64,${b64}`;
    await img.decode();
    const c = document.createElement('canvas');
    c.width = img.width;
    c.height = img.height;
    const ctx = c.getContext('2d');
    ctx.drawImage(img, 0, 0);
    const d = ctx.getImageData(0, 0, c.width, c.height).data;
    let sum = 0;
    let sq = 0;
    let hash = 0x811c9dc5;
    const n = d.length / 4;
    for (let i = 0; i < d.length; i += 4) {
      const l = (d[i] + d[i + 1] + d[i + 2]) / 3;
      sum += l;
      sq += l * l;
      hash = Math.imul(hash ^ d[i], 0x01000193);
    }
    const mean = sum / n;
    return { w: c.width, h: c.height, mean, spread: Math.sqrt(Math.max(0, sq / n - mean * mean)), hash: hash >>> 0 };
  }, png);
}

test('smoke: title → New Game → intro → playing, the canvas draws and stays live, no console errors', async ({ page }) => {
  // Headless CI renders WebGL2 on SwiftShader (CPU): frames and screenshots are slow there.
  test.setTimeout(180000);
  const errors = [];
  page.on('console', (msg) => {
    if (msg.type() === 'error') errors.push(`console: ${msg.text()}`);
  });
  page.on('pageerror', (err) => errors.push(`pageerror: ${err.message}`));

  await page.goto('/');
  await expect
    .poll(async () => (await readCanvas(page)).spread, { message: `title never drew; errors: ${errors}`, timeout: 60000 })
    .toBeGreaterThan(10);
  const title = await readCanvas(page);
  expect(title.w).toBeGreaterThan(300);
  expect(errors).toEqual([]);

  // New Game → intro: a different screen.
  await page.keyboard.press('Enter');
  await expect
    .poll(async () => (await readCanvas(page)).hash, { message: `Enter did not change the screen; errors: ${errors}`, timeout: 30000 })
    .not.toBe(title.hash);

  // The intro takes only a fresh key at least 0.5 s after it appeared; then the level (unlocked play: headless
  // Chromium refuses the pointer lock, so the world is drawn with "Click to play" and the sim paused).
  await page.waitForTimeout(800);
  await page.keyboard.press('Enter');
  await page.waitForTimeout(1500);
  const playing = await readCanvas(page);
  expect(playing.spread).toBeGreaterThan(10);

  // Live: film grain and lamp flicker change every frame.
  await page.waitForTimeout(3000);
  const later = await readCanvas(page);
  expect(later.hash).not.toBe(playing.hash);
  expect(errors).toEqual([]);
});
