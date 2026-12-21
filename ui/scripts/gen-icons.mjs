// Renders the master gem SVG to a 1024x1024 transparent PNG for `tauri icon`.
import { chromium } from 'playwright-core';
import fs from 'node:fs';
import path from 'node:path';
import os from 'node:os';

const root = path.resolve(import.meta.dirname, '..', '..');
const svgPath = path.join(root, 'src-tauri', 'icons', 'gem.svg');
const outPath = path.join(root, 'src-tauri', 'icons', 'icon-1024.png');

function findChromium() {
  if (process.env.CHROMIUM_PATH) return process.env.CHROMIUM_PATH;
  const base = path.join(os.homedir(), 'AppData', 'Local', 'ms-playwright');
  if (!fs.existsSync(base)) return undefined;
  for (const dir of fs.readdirSync(base).sort().reverse()) {
    if (!dir.startsWith('chromium-')) continue;
    for (const rel of ['chrome-win64/chrome.exe', 'chrome-win/chrome.exe', 'chrome-linux/chrome', 'chrome-mac/Chromium.app/Contents/MacOS/Chromium']) {
      const p = path.join(base, dir, rel);
      if (fs.existsSync(p)) return p;
    }
  }
  return undefined;
}

const svg = fs.readFileSync(svgPath, 'utf8');
const browser = await chromium.launch({ executablePath: findChromium(), args: ['--force-device-scale-factor=1'] });
const page = await browser.newPage({ viewport: { width: 1024, height: 1024 }, deviceScaleFactor: 1 });
await page.setContent(`<!doctype html><html><body style="margin:0;background:transparent">
  <div style="width:1024px;height:1024px;display:grid;place-items:center;padding:70px;box-sizing:border-box">
    ${svg.replace('width="128" height="128"', 'width="884" height="884"')}
  </div></body></html>`);
await page.screenshot({ path: outPath, omitBackground: true });
await browser.close();
console.log('wrote', outPath);
