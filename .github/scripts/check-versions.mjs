// 確認各處的版本號一致。
// 版本號由 release-please 在發布 PR 中一起更新（見 .github/release-please-config.json 的 extra-files），
// 這個檢查用來擋下只改了其中一處、或設定漏掉某個檔案的情況。
//
// Checks that every place the version number is written agrees.
// Run from the repository root: node .github/scripts/check-versions.mjs
import { readFileSync } from 'node:fs';

const read = (path) => readFileSync(path, 'utf8');
const json = (path) => JSON.parse(read(path));

function match(path, pattern) {
  const found = read(path).match(pattern);
  return found ? found[1] : null;
}

const lock = json('package-lock.json');

const versions = {
  '.github/.release-please-manifest.json': json('.github/.release-please-manifest.json')['.'],
  'package.json': json('package.json').version,
  'package-lock.json (version)': lock.version,
  'package-lock.json (packages[""].version)': lock.packages?.['']?.version,
  'src-tauri/tauri.conf.json': json('src-tauri/tauri.conf.json').version,
  // [package] 區段裡的第一個 version
  'src-tauri/Cargo.toml': match('src-tauri/Cargo.toml', /^\[package\][^[]*?^version\s*=\s*"([^"]+)"/ms),
  // Cargo.lock 裡 theranotes 自己的那一筆；不一致時 `cargo --locked` 會失敗
  'src-tauri/Cargo.lock': match('src-tauri/Cargo.lock', /^name = "theranotes"\nversion = "([^"]+)"/m),
  'src/lib/components/About.svelte': match(
    'src/lib/components/About.svelte',
    /(\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?)[^\n]*x-release-please-version/
  )
};

const expected = versions['.github/.release-please-manifest.json'];
let failed = false;

for (const [where, version] of Object.entries(versions)) {
  const ok = version === expected;
  if (!ok) failed = true;
  console.log(`${ok ? 'ok      ' : 'MISMATCH'}  ${String(version).padEnd(12)} ${where}`);
  if (!ok && process.env.GITHUB_ACTIONS) {
    console.log(`::error::Version mismatch in ${where}: found ${version}, expected ${expected} / 版本號不一致`);
  }
}

if (!/^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$/.test(String(expected))) {
  console.log(`::error::"${expected}" is not a valid SemVer version / 不是合法的 SemVer 版本號`);
  failed = true;
}

if (failed) {
  console.log('\nVersion numbers are managed by release-please. Do not edit them by hand.');
  console.log('版本號由 release-please 管理，請不要手動修改。');
  process.exit(1);
}
console.log(`\nAll version numbers agree: ${expected} / 版本號一致`);
