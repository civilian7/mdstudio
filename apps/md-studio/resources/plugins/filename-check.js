/**
 * @name 파일 이름 규칙 점검
 * @name:en Check File Name Rules
 * @version 1.1.0
 * @author FullBit
 * @group 일괄
 * @permissions workspace.read
 * @mcp on
 * @preview off
 * @param {string} [folder] 폴더 — 비우면 작업 폴더 전체
 * @param:en folder Folder — Empty means all workspace folders
 * @agent Check the names of Markdown and image files in the workspace folders (or the given folder): spaces, uppercase letters, characters other than a-z 0-9 - _ . and Hangul, double extensions (a.md.md) and names that differ only by letter case. Each file that breaks a rule goes to the app's Check Results panel with the problem and a suggested name (returned to agents as `findings`). Read-only — nothing is renamed.
 * @description
 * 폴더 안 마크다운·그림 파일 이름이 웹·Git 에서 말썽이 나지 않는 규칙을 지키는지 보고, 어긋난 파일과 고칠 이름을 알려 줍니다.
 *
 * **사용법** — 작업 폴더를 열어 두고 실행합니다(폴더 칸에 경로를 적으면 그 폴더만). 규칙: 빈칸 없음, 영문 소문자, `a-z 0-9 - _ .` 와 한글만,
 * 확장자 한 번, 대소문자만 다른 이름 없음. 어긋난 파일은 아래 도크의 「점검 결과」 탭에 모이고, 줄을 누르면 그 파일을 엽니다
 * (그림은 파일 관리자에서 보입니다).
 *
 * **한계** — 보고만 하고 이름을 바꾸지 않습니다(바꾸면 그 파일을 가리키는 링크도 고쳐야 합니다). 폴더 이름은 보지 않습니다. 파일은 5,000개까지.
 * @description:en
 * Checks that the Markdown and image file names in a folder follow rules that cause no trouble on the web or in Git, and lists the files that break them with suggested names.
 *
 * **Usage** — Open a workspace folder and run (enter a path in the folder field to check only that folder). Rules: no spaces, lowercase letters, only `a-z 0-9 - _ .` and Hangul,
 * a single extension, no names that differ only by letter case. Files that break a rule are collected in the Check Results tab of the bottom dock; click a row to open the file
 * (images are shown in the file manager).
 *
 * **Limits** — It only reports and renames nothing (renaming a file would also mean fixing the links to it). Folder names are not checked. Up to 5,000 files.
 */

const MAX_FILES = 5000;
const EXTS = ['md', 'markdown', 'png', 'jpg', 'jpeg', 'gif', 'svg', 'webp'];

const WORDS = {
  ko: {
    space: '빈칸',
    upper: '대문자',
    chars: cs => `쓰지 않는 글자(${cs})`,
    double: '확장자 두 번',
    caseClash: other => `대소문자만 다른 이름(${other})`,
    found: (problems, suggested) => `${problems} — 제안: ${suggested}`,
  },
  en: {
    space: 'spaces',
    upper: 'uppercase letters',
    chars: cs => `unusual characters (${cs})`,
    double: 'double extension',
    caseClash: other => `differs only by case from ${other}`,
    found: (problems, suggested) => `${problems} — suggested: ${suggested}`,
  },
};

const OK_CHAR = /[a-z0-9._\-가-힣]/;
const DOUBLE = new RegExp(`\\.(${EXTS.join('|')})\\.(${EXTS.join('|')})$`, 'i');

// 규칙에 맞춘 이름.
function suggest(name) {
  let s = name.toLowerCase().replace(/\s+/g, '-');
  s = [...s].filter(c => OK_CHAR.test(c)).join('');
  s = s.replace(/-{2,}/g, '-').replace(/^-+/, '');
  const d = DOUBLE.exec(s);
  if (d) s = s.slice(0, s.length - d[0].length) + `.${d[2].toLowerCase()}`;
  return s;
}

sc.operation('run', async ({ folder }) => {
  const W = WORDS[String(await sc.app.locale()).toLowerCase().startsWith('ko') ? 'ko' : 'en'];
  const listing = await sc.workspace.files({ folder: folder || undefined, exts: EXTS, max: MAX_FILES });
  const rows = [];
  const byLower = new Map();
  for (const f of listing.files) {
    const k = f.path.toLowerCase();
    if (!byLower.has(k)) byLower.set(k, []);
    byLower.get(k).push(f);
  }
  for (const f of listing.files) {
    const name = f.name;
    const problems = [];
    if (/\s/.test(name)) problems.push(W.space);
    if (/[A-Z]/.test(name)) problems.push(W.upper);
    const odd = [...new Set([...name].filter(c => !OK_CHAR.test(c) && !/\s/.test(c) && !/[A-Z]/.test(c)))];
    if (odd.length) problems.push(W.chars(odd.join(' ')));
    if (DOUBLE.test(name)) problems.push(W.double);
    const twins = byLower.get(f.path.toLowerCase()).filter(o => o.path !== f.path);
    if (twins.length) problems.push(W.caseClash(twins.map(o => o.name).join(', ')));
    if (problems.length) rows.push({ path: f.path, rel: listing.roots.length > 1 ? f.path : f.rel, problems, suggested: suggest(name) });
  }
  // 어긋난 파일 → 「점검 결과」 탭(파일마다 한 줄 — 누르면 그 파일). 없으면 빈 목록(「문제가 없습니다」)
  await sc.findings.add(rows.map(r => ({ file: r.path, message: W.found(r.problems.join(', '), r.suggested) })));
  return { checked: listing.files.length, problems: rows.length, files: rows.map(r => r.rel) };
});
