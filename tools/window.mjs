// Goes through the window in a browser, with a pretend Rust side, the way somebody would: drops films,
// picks languages, watches, corrects a line. Looks for errors and for anything that sticks out.
// Pictures of every step go to dist/pictures. Look at them.
import { mkdirSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { createServer } from 'vite';
import { launch } from './chrome.mjs';

const root = fileURLToPath(new URL('..', import.meta.url));
const server = await createServer({ configFile: `${root}vite.config.ts`, server: { port: 5191 } });
await server.listen();
const browser = await launch();
const pictures = `${root}dist/pictures/`;
mkdirSync(pictures, { recursive: true });
const wrong = [];

const SIZES = [
  ['usual', 1120, 760],
  ['small', 720, 520],
  ['large', 1920, 1050],
];

async function walk(name, width, height) {
  const say = (what) => wrong.push(`${name}: ${what}`);
  const page = await browser.newPage({ viewport: { width, height } });
  page.on('console', (m) => m.type() === 'error' && say(m.text()));
  page.on('pageerror', (e) => say(e.message));

  const look = async (step) => {
    await page.waitForTimeout(250);
    await page.screenshot({ path: `${pictures}${name}-${step}.png` });
    const out = await page.evaluate(() => {
      const found = [];
      if (document.documentElement.scrollWidth > innerWidth)
        found.push('the page is wider than the window');
      if (document.documentElement.scrollHeight > innerHeight)
        found.push('the page is taller than the window');
      for (const e of document.querySelectorAll('button, p, h1, h2, h3, select, .chip, .caption')) {
        const box = e.getBoundingClientRect();
        if (!box.width) continue;
        const what = `"${e.textContent.trim().slice(0, 40)}"`;
        if (box.right > innerWidth + 1 || box.left < -1) found.push(`${what} sticks out`);
        const screen =
          e.classList.contains('caption') && e.closest('.screen')?.getBoundingClientRect();
        if (screen && box.top < screen.top) found.push(`${what} is taller than its picture`);
      }
      return found;
    });
    out.forEach((o) => say(`${step}: ${o}`));
  };
  const button = (text) => page.getByRole('button', { name: text, exact: false }).first();
  const open = (query) =>
    page.goto(`http://localhost:5191/?${query}`).then(() => page.waitForSelector('.app'));

  await open('fresh&models=none');
  await look('1-empty');
  await page.evaluate(() => drop());
  await page.waitForSelector('.card');
  await button('Add a language').click();
  await page.keyboard.type('indo');
  await look('2-language');
  await page.keyboard.press('Enter');
  for (const language of ['fran', 'jap']) {
    await button('Add a language').click();
    await page.keyboard.type(language);
    await page.keyboard.press('Enter');
  }
  await look('3-ready');
  await button('Download and make subtitles').click();
  await page.waitForSelector('.dock progress');
  await look('4-downloading');

  await open('slow=6');
  await page.evaluate(() => drop());
  await button('Make subtitles for 2 films').click();
  await page.waitForFunction(() => /Listening [3-9]\d%/.test(document.body.innerText));
  await look('5-listening');
  await page.waitForFunction(() => /into French [2-9]\d%/.test(document.body.innerText));
  await look('6-translating');
  await button('Watch').click();
  await look('7-watching');
  await button('Stop').click();
  await button('Back').click();
  await page.waitForFunction(() => !document.body.innerText.includes('Stopping'));
  await look('8-stopped');

  await open('old');
  await page.waitForSelector('.before .card');
  await look('9-before');
  await button('Open').click();
  await page.locator('.line').nth(36).locator('.line-text').first().click();
  await look('10-film');
  await page
    .locator('.line')
    .nth(36)
    .locator('textarea')
    .waitFor()
    .catch(() => say('a line cannot be corrected'));
  await page.keyboard.press('Control+A');
  await page.keyboard.type('Corrected by hand.');
  await page.keyboard.press('Enter');
  await page
    .getByText('Corrected by hand.')
    .first()
    .waitFor({ timeout: 3000 })
    .catch(() => say('a correction is lost'));
  await page.locator('.lines-top select').selectOption('ja');
  await button('Make a copy').click();
  await page.getByText('(subtitles).mkv').waitFor();
  await look('11-japanese');

  await button('Models').click();
  await look('12-models');
  await open('card=none&models=none');
  await button('Models').click();
  await look('13-models-without-card');
  await button('Settings').click();
  await look('14-settings');

  await open('fail');
  await page.evaluate(() => drop());
  await button('Make subtitles').click();
  await page.waitForSelector('.card-problem');
  await look('15-failed');
  await page.close();
}

const only = process.argv[2];
for (const [name, width, height] of SIZES)
  if (!only || only === name) await walk(name, width, height);
await browser.close();
await server.close();
if (wrong.length) console.error([...new Set(wrong)].join('\n'));
console.log(
  wrong.length
    ? `${wrong.length} things are wrong`
    : 'The window is fine. Look at the pictures in dist/pictures too.',
);
process.exit(wrong.length ? 1 : 0);
