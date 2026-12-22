// Captures UI screenshots from the mock-backend build into docs/screenshots/.
//
// Usage (from ui/):
//   npm run mock:build && npm run screenshots
//   npm run screenshots -- --build     (rebuilds the mock bundle first)
//
// Requires a Chromium binary: set CHROMIUM_PATH, or let the script find the
// Playwright cache under the user profile. The mock backend needs no network.
import http from 'node:http';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { execSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { chromium } from 'playwright-core';

const here = path.dirname(fileURLToPath(import.meta.url));
const uiDir = path.resolve(here, '..');
const distDir = path.join(uiDir, 'dist');
const outDir = path.resolve(uiDir, '..', 'docs', 'screenshots');
const args = new Set(process.argv.slice(2));

if (args.has('--build') || !fs.existsSync(path.join(distDir, 'index.html'))) {
  console.log('Building mock bundle (VITE_MOCK=1)…');
  execSync('npm run mock:build', { cwd: uiDir, stdio: 'inherit' });
}

const MIME = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.svg': 'image/svg+xml',
  '.png': 'image/png',
  '.ico': 'image/x-icon',
  '.woff2': 'font/woff2',
  '.woff': 'font/woff',
  '.json': 'application/json',
};

const server = http.createServer((req, res) => {
  const urlPath = decodeURIComponent((req.url ?? '/').split('?')[0]);
  let file = path.normalize(path.join(distDir, urlPath === '/' ? 'index.html' : urlPath));
  if (!file.startsWith(distDir) || !fs.existsSync(file) || fs.statSync(file).isDirectory()) {
    file = path.join(distDir, 'index.html');
  }
  res.writeHead(200, { 'content-type': MIME[path.extname(file)] ?? 'application/octet-stream' });
  fs.createReadStream(file).pipe(res);
});

function findChromium() {
  const home = os.homedir();
  const candidates = [
    process.env.CHROMIUM_PATH,
    (() => {
      try {
        return chromium.executablePath();
      } catch {
        return null;
      }
    })(),
    path.join(home, 'AppData/Local/ms-playwright/chromium-1255/chrome-win64/chrome.exe'),
    path.join(home, 'AppData/Local/ms-playwright/chromium-1234/chrome-win64/chrome.exe'),
    '/usr/bin/chromium',
    '/usr/bin/chromium-browser',
    '/usr/bin/google-chrome',
    '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
  ].filter(Boolean);
  // Ignore the playwright "headless shell" path: we want a full Chromium/Chrome.
  for (const c of candidates) {
    if (fs.existsSync(c) && !/headless_shell/i.test(c)) return c;
  }
  throw new Error('No Chromium binary found. Set CHROMIUM_PATH to a Chrome/Chromium executable.');
}

fs.mkdirSync(outDir, { recursive: true });

await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
const port = server.address().port;
const base = `http://127.0.0.1:${port}`;

const browser = await chromium.launch({
  executablePath: findChromium(),
  headless: true,
  args: ['--hide-scrollbars', '--force-color-profile=srgb', '--disable-lcd-text'],
});

const context = await browser.newContext({
  viewport: { width: 1440, height: 900 },
  deviceScaleFactor: 1,
  colorScheme: 'dark',
  reducedMotion: 'no-preference',
});

const page = await context.newPage();
const errors = [];
page.on('pageerror', (err) => errors.push(String(err)));
page.on('console', (msg) => {
  if (msg.type() === 'error') errors.push(msg.text());
});

async function shot(name) {
  await page.screenshot({ path: path.join(outDir, `${name}.png`) });
  console.log(`  captured ${name}.png`);
}

// A changing query string forces a full document load, so deep links are
// exercised the way they are on a cold start instead of via hash-only updates.
let navSeq = 0;

/** Navigate via hash (full reload so each screen starts clean) and wait for boot + splash. */
async function open(hash, waitMs = 900) {
  navSeq += 1;
  await page.goto(`${base}/?shot=${navSeq}#${hash}`, { waitUntil: 'domcontentloaded' });
  await page.waitForSelector('.shell', { timeout: 20000 });
  await page
    .waitForFunction(() => !document.querySelector('.splash-overlay'), null, { timeout: 8000 })
    .catch(() => {});
  await page.waitForTimeout(waitMs);
}

console.log('Capturing screenshots into', outDir);

// --- Splash screen (fresh document, captured while the overlay is fully opaque) ---
{
  const splashPage = await context.newPage();
  await splashPage.goto(`${base}/#/home`, { waitUntil: 'domcontentloaded' });
  await splashPage.waitForSelector('.splash-overlay', { timeout: 10000 }).catch(() => {});
  // `transition:fade` also fades the overlay in (about 420 ms); wait it out.
  await splashPage.waitForTimeout(900);
  await splashPage.screenshot({ path: path.join(outDir, 'splash.png') });
  console.log('  captured splash.png');
  await splashPage.close();
}

await open('/home', 1200);
await shot('home');

await open('/library');
await shot('library');

await open('/instance/inst-fabulous?tab=overview');
await shot('instance-overview');

await open('/instance/inst-fabulous?tab=mods');
await shot('instance-mods');

await open('/instance/inst-fabulous?tab=worlds');
await shot('instance-worlds');

await open('/instance/inst-fabulous?tab=logs');
await shot('instance-console');

await open('/instance/inst-fabulous?tab=settings');
await shot('instance-settings');

await open('/instance/inst-bedrock?tab=overview');
await shot('instance-bedrock');

await open('/create', 1400);
await shot('create');
// Horizon is detected and ready: the wizard goes straight to its details step.
await page.locator('.edition-card', { hasText: 'Horizon' }).click();
await page.waitForTimeout(500);
await shot('create-horizon');
// Bedrock is installed in the mock backend: the wizard shows its details step.
await page.locator('.edition-card', { hasText: 'Bedrock' }).click();
await page.waitForTimeout(500);
await shot('create-bedrock');

await open('/discover', 1600);
await shot('discover');

await open('/discover?project=AANobbMI&type=mod', 2000);
await shot('discover-project');

await open('/accounts');
await shot('accounts');

// Offline account dialog (mock already has a verified Microsoft account, so it is unlocked).
await page.locator('.add-card button.btn-gold').click();
await page.getByRole('dialog').waitFor({ timeout: 5000 });
await page.waitForTimeout(700);
await shot('accounts-offline');
await page.keyboard.press('Escape');
await page.waitForTimeout(350);

await open('/settings');
await shot('settings-general');

await open('/settings?section=appearance');
await shot('settings-appearance');

await open('/settings?section=about');
await shot('settings-about');

// Task center: start the hero launch, then open the tasks slide-over.
await open('/home', 1100);
await page.locator('.play-btn').first().click();
await page.waitForTimeout(250);
await page.locator('.tasks-btn').click();
await page.waitForTimeout(450);
await shot('task-center');

await browser.close();
server.close();

if (errors.length > 0) {
  console.log(`\nBrowser reported ${errors.length} console/page error(s):`);
  for (const e of [...new Set(errors)].slice(0, 12)) console.log('  -', e);
} else {
  console.log('\nNo browser console or page errors.');
}
console.log('Done.');
