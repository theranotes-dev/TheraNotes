// 把 `npm audit --json` 與 `cargo audit --json` 的結果整理成一份 Markdown 報告（輸出到 stdout），
// 並在 GITHUB_OUTPUT 寫入 found=true|false，供 .github/workflows/audit.yml 決定要不要開 Issue。
//
// Usage: node .github/scripts/audit-report.mjs npm-audit.json cargo-audit.json
import { appendFileSync, readFileSync } from 'node:fs';

const [npmPath, cargoPath] = process.argv.slice(2);
const npm = JSON.parse(readFileSync(npmPath, 'utf8'));
const cargo = JSON.parse(readFileSync(cargoPath, 'utf8'));

// 公告標題來自外部資料庫：跳脫會破壞 Markdown 表格或連結的字元（反斜線要最先處理）
const cell = (text) =>
  String(text ?? '')
    .replace(/\\/g, '\\\\')
    .replace(/[|[\]<>]/g, (ch) => `\\${ch}`)
    .replace(/\s+/g, ' ')
    .trim();
const order = { critical: 0, high: 1, moderate: 2, medium: 2, low: 3, info: 4, unknown: 5 };
const bySeverity = (a, b) => (order[a.severity] ?? 9) - (order[b.severity] ?? 9) || a.name.localeCompare(b.name);

// npm：每個有問題的套件一列，列出直接造成問題的公告
const npmRows = Object.values(npm.vulnerabilities ?? {})
  .map((v) => {
    const advisories = v.via.filter((via) => typeof via === 'object');
    const inherited = v.via.filter((via) => typeof via === 'string');
    return {
      name: v.name,
      severity: v.severity,
      direct: v.isDirect,
      fix: v.fixAvailable === true ? '`npm audit fix`' : v.fixAvailable ? `major update of \`${v.fixAvailable.name}\`` : 'none yet',
      details: advisories.length
        ? advisories.map((a) => `[${cell(a.title)}](${a.url})`).join('<br>')
        : `via ${inherited.map((n) => `\`${n}\``).join(', ')}`
    };
  })
  .sort(bySeverity);

// cargo：RustSec 的公告
const cargoRows = (cargo.vulnerabilities?.list ?? [])
  .map((v) => ({
    name: v.package.name,
    version: v.package.version,
    id: v.advisory.id,
    title: v.advisory.title,
    url: `https://rustsec.org/advisories/${v.advisory.id}.html`,
    patched: (v.versions?.patched ?? []).join(', ') || 'none yet'
  }))
  .sort((a, b) => a.name.localeCompare(b.name) || a.id.localeCompare(b.id));

const warnings = cargo.warnings ?? {};
const count = (kind) => (warnings[kind] ?? []).length;

const found = npmRows.length > 0 || cargoRows.length > 0;
const lines = [];
const today = new Date().toISOString().slice(0, 10);

lines.push(`_Updated automatically by the **Dependency audit** workflow on ${today}. 這份報告由 **Dependency audit** workflow 自動更新，請不要手動編輯。_`);
lines.push('');
if (!found) {
  lines.push('No known vulnerabilities. / 沒有發現已知漏洞。');
} else {
  lines.push('Known vulnerabilities in the dependencies currently in use. This issue is closed automatically once everything is resolved.');
  lines.push('目前使用的相依套件中已公布的漏洞。全部解決後這個 Issue 會自動關閉。');
  lines.push('');
  lines.push('Many of these only affect development tools or code paths TheraNotes does not use, so each one needs a look before deciding how urgent it is.');
  lines.push('其中不少只影響開發工具，或是 TheraNotes 沒有用到的功能，所以需要逐項判斷急迫性。');
}

if (npmRows.length) {
  const m = npm.metadata.vulnerabilities;
  lines.push('', `## npm (${npmRows.length} packages)`, '');
  lines.push(`critical ${m.critical} · high ${m.high} · moderate ${m.moderate} · low ${m.low}`, '');
  lines.push('| Package | Severity | Direct | Advisory | Fix |', '| --- | --- | --- | --- | --- |');
  for (const r of npmRows) {
    lines.push(`| \`${cell(r.name)}\` | ${r.severity} | ${r.direct ? 'yes' : 'no'} | ${r.details} | ${r.fix} |`);
  }
}

if (cargoRows.length) {
  lines.push('', `## Cargo (${cargoRows.length} advisories)`, '');
  lines.push('| Crate | Version | Advisory | Patched in |', '| --- | --- | --- | --- |');
  for (const r of cargoRows) {
    lines.push(`| \`${cell(r.name)}\` | ${cell(r.version)} | [${r.id}](${r.url}): ${cell(r.title)} | ${cell(r.patched)} |`);
  }
}

if (count('unmaintained') || count('unsound') || count('yanked')) {
  lines.push('', '## Cargo warnings', '');
  lines.push(`Not vulnerabilities, listed for reference: ${count('unmaintained')} unmaintained, ${count('unsound')} unsound, ${count('yanked')} yanked.`);
  lines.push('以下不算漏洞，僅供參考：不再維護、有健全性問題、已撤回的套件數量如上。執行 `cargo audit`（在 `src-tauri`）可看完整清單。');
}

if (found) {
  lines.push('', '## How to fix / 處理方式', '');
  lines.push('- Dependabot opens pull requests for the updates it can make. Merge those first. / 先合併 Dependabot 開的更新 PR。');
  lines.push('- For the rest, run `npm audit fix` in the repository root, or `cargo update` in `src-tauri`, then open a pull request. / 其餘的在本機執行 `npm audit fix`（根目錄）或 `cargo update`（`src-tauri`）後開 PR。');
  lines.push('- A fix that needs a major version may need code changes. / 需要升級大版本的，可能要配合修改程式碼。');
}

console.log(lines.join('\n'));

if (process.env.GITHUB_OUTPUT) {
  appendFileSync(process.env.GITHUB_OUTPUT, `found=${found}\n`);
}
