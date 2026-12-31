// The Chrome that Playwright downloaded, or the computer's own.
import { existsSync, readdirSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';
import { chromium } from 'playwright-core';

function path() {
  if (process.env.CHROME) return process.env.CHROME;
  const cache = join(homedir(), '.cache/ms-playwright');
  const versions = existsSync(cache)
    ? readdirSync(cache).filter((d) => /^chromium-\d+$/.test(d))
    : [];
  for (const version of versions.sort().reverse())
    for (const folder of ['chrome-linux64', 'chrome-linux']) {
      const chrome = join(cache, version, folder, 'chrome');
      if (existsSync(chrome)) return chrome;
    }
}

export const launch = () => {
  const executablePath = path();
  return chromium.launch(executablePath ? { executablePath } : { channel: 'chrome' });
};
