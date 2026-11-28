// Every text the UI passes through t('...') must have a Turkish one (English is the key).
import { readFileSync, readdirSync } from 'node:fs';

const dir = new URL('../src/', import.meta.url);
const table = readFileSync(new URL('i18n.js', dir), 'utf8');
const keys = new Set([...table.matchAll(/^  ("(?:[^"\\]|\\.)*"):/gm)].map((m) => JSON.parse(m[1])));
const missing = new Set();
for (const f of readdirSync(dir).filter((n) => n.endsWith('.js') && n !== 'i18n.js' && n !== 'themes.js')) {
  const src = readFileSync(new URL(f, dir), 'utf8');
  for (const m of src.matchAll(/\bt\(\s*(?:'((?:[^'\\]|\\.)*)'|"((?:[^"\\]|\\.)*)")/g)) {
    const raw = m[1] ?? m[2];
    // resolve \uXXXX and \' escapes the way JS does
    const key = JSON.parse(`"${raw.replace(/\\'/g, "'").replace(/"/g, '\\"')}"`);
    if (!keys.has(key)) missing.add(key);
  }
}
if (missing.size) { console.error('No Turkish text for:\n  ' + [...missing].join('\n  ')); process.exit(1); }
console.log(`ok: ${keys.size} texts`);
