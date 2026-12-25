/**
 * @name 앞맺음 일괄 편집
 * @name:en Batch Front Matter Edit
 * @version 1.0.0
 * @author FullBit
 * @group 일괄
 * @permissions workspace.read workspace.write document.write
 * @preview off
 * @param key 키 — 고칠 앞맺음 칸 이름(예: author, draft)
 * @param {enum:set|remove|rename} [action=set] 동작 — set = 값 넣기·바꾸기, remove = 칸 지우기, rename = 칸 이름 바꾸기
 * @param {string} [value] 값 — set 에서 넣을 YAML 값(예: 홍길동, false, [a, b])
 * @param {string} [new_key] 새 키 — rename 에서 바꿀 이름
 * @param {string} [folder] 폴더 — 비우면 작업 폴더 전체
 * @param {boolean} [dry_run=true] 미리 보기만 — 켜 두면 파일을 고치지 않고 바뀔 파일 목록만 보여 줍니다
 * @param:en key Key — The front matter key to edit (e.g. author, draft)
 * @param:en action Action — set = add or change a value, remove = delete the key, rename = rename the key
 * @param:en value Value — The YAML value to put in with set (e.g. Pat Doe, false, [a, b])
 * @param:en new_key New key — The new name for rename
 * @param:en folder Folder — Empty means all workspace folders
 * @param:en dry_run Preview only — When on, no file is changed; only the list of files that would change is shown
 * @agent Edit one YAML front matter key in every Markdown file of the workspace folders (or the given folder): set a value (adding the key or front matter when missing), remove the key, or rename it. With dry_run (the default) only a report of the files that would change is opened; otherwise the files are written after the run (files changed since they were read are skipped). The rest of each file is kept as is.
 * @description
 * 폴더 안 모든 마크다운 파일의 앞맺음(`---` 사이) 한 칸을 한 번에 넣고·바꾸고·지우고·이름을 바꿉니다.
 *
 * **사용법** — 키와 동작(`set`·`remove`·`rename`)을 정하고 실행합니다. 처음에는 「미리 보기만」이 켜져 있어 바뀔 파일과 바뀌는 줄만 보고서로 보여
 * 줍니다. 확인한 뒤 「미리 보기만」을 끄고 다시 실행하면 파일을 고칩니다. `set` 은 칸이 없으면 더하고, 앞맺음이 없는 파일에는 새로 만듭니다.
 *
 * **한계** — 파일을 직접 고칩니다(실행 취소로 되돌릴 수 없습니다 — 먼저 미리 보기로 확인하고, 버전 관리 중인 폴더에서 쓰기를 권합니다).
 * 맨 위 한 단계의 `키: 값` 칸만 다룹니다(여러 줄 값은 그 칸 전체를 바꾸거나 지웁니다). 실행 중에 바뀐 파일은 건너뜁니다. 파일은 2,000개까지.
 * @description:en
 * Adds, changes, removes or renames one front matter key (between `---` lines) in every Markdown file of a folder at once.
 *
 * **Usage** — Choose the key and the action (`set`, `remove`, `rename`) and run. At first "Preview only" is on, so you only get a report of the files and lines that would
 * change. After checking it, turn "Preview only" off and run again to change the files. `set` adds the key when missing and creates front matter in files that have none.
 *
 * **Limits** — Files are changed directly (this cannot be undone — check with the preview first, and preferably use it in a folder under version control).
 * Only top-level `key: value` entries are handled (a multi-line value is replaced or removed as a whole). Files changed during the run are skipped. Up to 2,000 files.
 */

const MAX_FILES = 2000;

const WORDS = {
  ko: {
    title: '앞맺음 일괄 편집',
    preview: '미리 보기 — 파일은 아직 고치지 않았습니다. 「미리 보기만」을 끄고 다시 실행하면 고칩니다.',
    applied: '아래 파일을 고쳤습니다.',
    summary: (scanned, changed) => `파일 ${scanned}개 중 ${changed}개가 바뀝니다.`,
    cols: ['파일', '바뀌는 것'],
    none: '앞맺음 일괄 편집: 바뀔 파일이 없습니다.',
    needValue: 'set 에는 값이 필요합니다.',
    needNewKey: 'rename 에는 새 키가 필요합니다.',
    badKey: k => `키 이름이 올바르지 않습니다: ${k}`,
    removed: '(지움)',
    clash: k => `건너뜀 — ${k} 칸이 이미 있음`,
  },
  en: {
    title: 'Front matter batch edit',
    preview: 'Preview — no file has been changed yet. Turn off "preview only" and run again to apply.',
    applied: 'The files below were changed.',
    summary: (scanned, changed) => `${changed} of ${scanned} files change.`,
    cols: ['File', 'Change'],
    none: 'Front matter batch edit: no file changes.',
    needValue: 'set needs a value.',
    needNewKey: 'rename needs a new key.',
    badKey: k => `Not a valid key: ${k}`,
    removed: '(removed)',
    clash: k => `skipped — ${k} already exists`,
  },
};

function escapeCell(text) {
  return String(text).replace(/([\\`*_[\]<>|#])/g, '\\$1').replace(/\r?\n/g, ' ');
}

function table(headers, rows) {
  const line = cells => `| ${cells.join(' | ')} |`;
  return [line(headers), `|${headers.map(() => '---').join('|')}|`, ...rows.map(line)].join('\n');
}

const keyRe = k => new RegExp(`^${k.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}\\s*:`);

// 칸 하나의 줄 범위 [시작, 끝): 그 줄과 뒤따르는 들여 쓴 줄·목록 줄.
function span(lines, at) {
  let end = at + 1;
  while (end < lines.length && /^(\s+\S|\s*-\s)/.test(lines[end])) end++;
  return [at, end];
}

// 글 하나를 고친다 → { text, change } 또는 null(바뀌지 않음) 또는 { skip }.
function edit(text, { action, key, value, newKey }, W) {
  const m = /^---\n([\s\S]*?\n)?---[ \t]*(?:\n|$)/.exec(text);
  const lines = m && m[1] ? m[1].replace(/\n$/, '').split('\n') : [];
  const at = lines.findIndex(l => keyRe(key).test(l));
  const rebuild = ls => `---\n${ls.length ? `${ls.join('\n')}\n` : ''}---\n`;
  const rest = m ? text.slice(m[0].length) : text;
  if (action === 'set') {
    const line = `${key}: ${value}`;
    if (!m) return { text: `---\n${line}\n---\n\n${text}`, change: line };
    if (at < 0) return { text: rebuild([...lines, line]) + rest, change: line };
    const [a, b] = span(lines, at);
    if (b - a === 1 && lines[a] === line) return null;
    return { text: rebuild([...lines.slice(0, a), line, ...lines.slice(b)]) + rest, change: `${lines[a]} → ${line}` };
  }
  if (!m || at < 0) return null;
  const [a, b] = span(lines, at);
  if (action === 'remove') {
    const left = [...lines.slice(0, a), ...lines.slice(b)];
    if (left.some(l => l.trim() !== '')) return { text: rebuild(left) + rest, change: `${lines[a]} ${W.removed}` };
    // 칸이 하나도 남지 않으면 앞맺음째 지운다(만들 때 붙인 빈 줄 하나도)
    return { text: rest.replace(/^\n/, ''), change: `${lines[a]} ${W.removed}` };
  }
  // rename
  if (lines.some(l => keyRe(newKey).test(l))) return { skip: W.clash(newKey) };
  const renamed = lines[a].replace(/^[^:]*:/, `${newKey}:`);
  return { text: rebuild([...lines.slice(0, a), renamed, ...lines.slice(a + 1)]) + rest, change: `${lines[a]} → ${renamed}` };
}

sc.operation('run', async ({ key, action = 'set', value, new_key: newKey, folder, dry_run: dryRun = true }, ctx) => {
  const W = WORDS[String(await sc.app.locale()).toLowerCase().startsWith('ko') ? 'ko' : 'en'];
  key = String(key || '').trim();
  newKey = String(newKey || '').trim();
  value = value === undefined || value === null ? '' : String(value).trim();
  if (!/^[A-Za-z_][\w-]*$/.test(key)) throw new Error(W.badKey(key));
  if (action === 'set' && value === '') throw new Error(W.needValue);
  if (action === 'rename' && !/^[A-Za-z_][\w-]*$/.test(newKey)) throw new Error(newKey ? W.badKey(newKey) : W.needNewKey);

  const listing = await sc.workspace.files({ folder: folder || undefined, max: MAX_FILES });
  const rows = [];
  const files = [];
  for (const f of listing.files) {
    ctx.signal.throwIfAborted();
    const text = await sc.workspace.read(f.path);
    const r = edit(text, { action, key, value, newKey }, W);
    if (!r) continue;
    const name = listing.roots.length > 1 ? f.path : f.rel;
    if (r.skip) {
      rows.push([escapeCell(name), escapeCell(r.skip)]);
      continue;
    }
    if (!dryRun) await sc.workspace.write(f.path, r.text);
    rows.push([escapeCell(name), escapeCell(r.change)]);
    files.push(name);
  }

  if (rows.length === 0) {
    await sc.notify(W.none);
    return { scanned: listing.files.length, changed: 0, dry_run: dryRun, files };
  }
  const text = [
    `# ${W.title} — ${action} ${key}${action === 'rename' ? ` → ${newKey}` : ''}`,
    '',
    `> ${dryRun ? W.preview : W.applied}`,
    '',
    W.summary(listing.files.length, files.length),
    '',
    table(W.cols, rows),
    '',
  ].join('\n');
  // 미리 보기·결과 보고서 → 새 탭(제목 「앞맺음 일괄 편집 — 키」). 실제로 고친 파일 수는 `changed`(앱 알림 「N곳을 고쳤습니다」)
  const { doc } = await sc.invoke('document.new', { title: `${W.title} — ${key}`, text });
  return { doc, scanned: listing.files.length, changed: files.length, dry_run: dryRun, files };
});
