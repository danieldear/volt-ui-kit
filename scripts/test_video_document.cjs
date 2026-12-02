/* DOM contract for the desktop video host's clipping/sizing hook. No media,
 * network or native window required. Uses CI's pinned Playwright runtime. */
'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const { chromium } = require('playwright');
const hook = fs.readFileSync(path.join(__dirname, '../src/native/video-document.js'), 'utf8');
const stop = fs.readFileSync(path.join(__dirname, '../src/native/video-stop.js'), 'utf8');
const apply = p => `(${hook})(${JSON.stringify(p)});`;
(async () => {
  const browser = await chromium.launch(process.env.PLAYWRIGHT_CHANNEL ? {channel: process.env.PLAYWRIGHT_CHANNEL} : {});
  try {
    const page = await browser.newPage({viewport: {width: 320, height: 100}});
    const errors = [];
    page.on('pageerror', e => errors.push(String(e)));
    // The initial page is clipped at the bottom, with no top/left offset.
    // Start-time updates must keep the latest geometry until DOMContentLoaded.
    await page.addInitScript({content: apply([320, 180, 0, 0, 12]) + apply([320, 360, 0, 0, 24])});
    await page.goto('data:text/html,' + encodeURIComponent('<!doctype html><style>html,body{margin:0;height:100%}video{width:100%;height:100%}</style><video></video>'));
    async function geometry() {
      return page.evaluate(() => {
        const r = document.querySelector('video').getBoundingClientRect();
        return {width: r.width, height: r.height, x: r.x, y: r.y,
          clip: document.documentElement.style.clipPath};
      });
    }
    assert.deepEqual(await geometry(), {width: 320, height: 360, x: 0, y: 0, clip: 'inset(0px round 24px)'});
    await page.evaluate(apply([320, 180, 0, 50, 12]));
    assert.deepEqual(await geometry(), {width: 320, height: 180, x: 0, y: -50, clip: 'inset(0px round 12px)'});
    // A child frame cannot resize itself with the top-level host hook.
    await page.evaluate(() => {
      const f = document.createElement('iframe'); f.srcdoc = '<p>child</p>'; document.body.append(f);
    });
    await page.waitForFunction(() => document.querySelector('iframe').contentDocument?.readyState === 'complete');
    await page.frames()[1].evaluate(apply([100, 100, 0, 0, 5]));
    assert.equal(await page.frames()[1].evaluate(() => window.__voltVideoPlacement), undefined);
    await page.evaluate(() => {
      window.stops = [];
      for (const tag of ['video', 'audio']) {
        const m = document.querySelector(tag) || document.body.appendChild(document.createElement(tag));
        m.preload = 'none'; m.src = 'data:video/mp4;base64,';
        m.pause = () => window.stops.push(tag + ':pause');
        m.load = () => window.stops.push(tag + ':load');
        m.appendChild(document.createElement('source'));
      }
    });
    await page.evaluate(`(${stop})();`);
    assert.deepEqual(await page.evaluate(() => window.stops), ['video:pause', 'video:load', 'audio:pause', 'audio:load']);
    assert.equal(await page.locator('video[src],audio[src],video source,audio source').count(), 0);
    assert.deepEqual(errors, []);
    console.log('Video document: initial clip, pending resize, offset, radius, frame isolation and media teardown passed');
  } finally { await browser.close(); }
})().catch(error => { console.error(error); process.exitCode = 1; });
