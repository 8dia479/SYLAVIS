// SPDX-License-Identifier: GPL-3.0-or-later
// Fail closed on npm lockfile license metadata outside the approved permissive set.
import { readFile } from 'node:fs/promises';

const lock = JSON.parse(await readFile(new URL('../package-lock.json', import.meta.url), 'utf8'));
const allowed = new Set(['MIT', 'Apache-2.0', 'BSD-2-Clause', 'BSD-3-Clause', 'ISC', '0BSD', 'Unlicense', 'Unicode-3.0']);
const packages = Object.entries(lock.packages ?? {})
  .filter(([path]) => path.startsWith('node_modules/'))
  .sort(([a], [b]) => a.localeCompare(b));
const failures = [];
for (const [path, metadata] of packages) {
  const expression = metadata.license;
  if (typeof expression !== 'string' || expression.trim() === '') {
    failures.push(`${path}: missing license metadata`);
    continue;
  }
  const tokens = expression.match(/[A-Za-z0-9.+-]+|[()]/g) ?? [];
  const reconstructed = tokens.join('');
  if (reconstructed !== expression.replaceAll(' ', '')) {
    failures.push(`${path}: unsupported license expression syntax '${expression}'`);
    continue;
  }
  const licenses = tokens.filter(token => !['OR', 'AND', '(', ')'].includes(token));
  const unknown = licenses.filter(token => !allowed.has(token));
  if (unknown.length) failures.push(`${path}: GPL-compatibility review required for '${expression}'`);
  console.log(`${path}\t${metadata.version ?? 'unknown'}\t${expression}`);
}
if (failures.length) {
  console.error('npm license audit failed:');
  for (const failure of failures) console.error(`- ${failure}`);
  process.exitCode = 1;
} else {
  console.log(`PASS: ${packages.length} locked npm packages use approved GPL-compatible permissive licenses.`);
}
