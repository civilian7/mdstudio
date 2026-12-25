/**
 * @name 폴더 통계
 * @name:en Folder Statistics
 * @version 1.0.0
 * @author FullBit
 * @group 통계·모으기
 * @permissions workspace.read document.write
 * @mcp on
 * @preview off
 * @param {string} [folder] 폴더 — 비우면 작업 폴더 전체(작업 폴더 밖 열린 문서는 그 폴더의 파일만)
 * @param:en folder Folder — Empty means all workspace folders (for open documents outside the workspace, only the files directly in their folder)
 * @agent Count characters (with and without spaces), words, headings and reading minutes for every Markdown file in the workspace folders (or the given folder, subfolders included; a document folder outside the workspace counts only its own files), without opening tabs. Code blocks and front matter are not counted. Opens a report document with one row per file (largest first) and the totals. Read-only.
 * @description
 * 폴더 안 마크다운 파일마다 글자 수(공백 포함·제외)·낱말·제목 수·읽는 시간을 세어, 큰 것부터 표로 정리한 보고서를 새 탭(저장하지 않은 문서)으로 엽니다.
 *
 * **사용법** — 탐색기에 작업 폴더를 열어 두고 실행합니다(하위 폴더 포함). 폴더 칸에 경로를 적으면 그 폴더만 셉니다(작업 폴더 안이어야 합니다). 작업 폴더 밖에서 연 문서의 폴더는 하위 폴더 없이 그 폴더의 파일만 셉니다.
 *
 * **한계** — 파일을 탭으로 열지 않고 디스크의 내용을 읽으므로, 저장하지 않은 고침은 세지 않습니다. 파일은 2,000개까지, 파일 하나는 4MB까지
 * 읽습니다. 코드 블록·앞맺음은 세지 않고, 읽는 시간은 1분에 500자(공백 제외)로 어림합니다. 파일은 고치지 않습니다.
 * @description:en
 * Counts characters (with and without spaces), words, headings and reading time for every Markdown file in a folder and opens a report, largest first, in a new tab (an unsaved document).
 *
 * **Usage** — Open a workspace folder in the Explorer and run (subfolders included). Enter a path in the folder field to count only that folder (it must be inside the workspace). For a document opened outside the workspace, only the files directly in its folder are counted.
 *
 * **Limits** — Files are read from disk without opening tabs, so unsaved edits are not counted. Up to 2,000 files and 4 MB per file
 * are read. Code blocks and front matter are not counted, and reading time assumes 500 characters (without spaces) per minute. Files are not changed.
 */

const CHARS_PER_MINUTE = 500;
const MAX_FILES = 2000;

const WORDS = {
  ko: {
    title: '폴더 통계',
    summary: (f, c, nc, w, m) => `문서 ${f}개 · 글자 ${c}자(공백 제외 ${nc}자) · 낱말 ${w}개 · 읽는 시간 약 ${m}분`,
    cols: ['문서', '글자', '공백 제외', '낱말', '제목', '읽는 시간(분)'],
    total: '합계',
    truncated: n => `파일이 많아 처음 ${n}개만 셌습니다.`,
    none: '폴더 통계: 마크다운 파일이 없습니다.',
  },
  en: {
    title: 'Folder statistics',
    summary: (f, c, nc, w, m) => `${f} documents · ${c} characters (${nc} without spaces) · ${w} words · about ${m} min to read`,
    cols: ['Document', 'Characters', 'No spaces', 'Words', 'Headings', 'Minutes'],
    total: 'Total',
    truncated: n => `Too many files — only the first ${n} were counted.`,
    none: 'Folder statistics: no Markdown files.',
  },
};

const pad = v => String(v).padStart(2, '0');
const today = (d = new Date()) => `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
const n = v => String(v).replace(/\B(?=(\d{3})+(?!\d))/g, ',');

function escapeCell(text) {
  return String(text).replace(/([\\`*_[\]<>|#])/g, '\\$1').replace(/\r?\n/g, ' ');
}

function table(headers, rows) {
  const line = cells => `| ${cells.join(' | ')} |`;
  return [line(headers), `|${headers.map(() => '---').join('|')}|`, ...rows.map(line)].join('\n');
}

// 앞맺음과 코드 블록을 뺀 줄들 + 제목 수.
function prose(text) {
  let body = text;
  const fm = /^(---|\+\+\+)\n[\s\S]*?\n\1[ \t]*(?:\n|$)/.exec(body);
  if (fm) body = body.slice(fm[0].length);
  const out = [];
  let fence = null;
  let headings = 0;
  for (const line of body.split('\n')) {
    const f = /^ {0,3}(`{3,}|~{3,})/.exec(line);
    if (fence) {
      if (f && f[1][0] === fence[0] && f[1].length >= fence.length) fence = null;
      continue;
    }
    if (f) {
      fence = f[1];
      continue;
    }
    if (/^ {0,3}#{1,6}\s/.test(line)) headings++;
    out.push(line);
  }
  return { lines: out, headings };
}

// 문서 통계와 같은 규칙으로 기호를 걷어 낸 줄(빈 줄은 뺀다).
function plain(lines) {
  return lines
    .map(line =>
      line
        .replace(/^\s{0,3}#{1,6}\s+/, '')
        .replace(/^\s*(?:>\s?)+/, '')
        .replace(/^\s*(?:[-*+]|\d+[.)])\s+(?:\[[ xX]\]\s+)?/, '')
        .replace(/^\s*\|?\s*:?-{3,}:?\s*(?:\|\s*:?-{3,}:?\s*)*\|?\s*$/, '')
        .replace(/!?\[([^\]]*)\]\([^)]*\)/g, '$1')
        .replace(/\*\*|__|~~|[*_`]/g, '')
        .replace(/\s*\|\s*/g, ' ')
        .replace(/\s+/g, ' ')
        .trim(),
    )
    .filter(line => line !== '');
}

function count(text) {
  const p = prose(text);
  const lines = plain(p.lines);
  const chars = lines.reduce((s, l) => s + [...l].length, 0);
  const noSpaces = lines.reduce((s, l) => s + [...l.replace(/\s/g, '')].length, 0);
  const words = lines.reduce((s, l) => s + l.split(' ').length, 0);
  return { chars, noSpaces, words, headings: p.headings };
}

const minutes = noSpaces => (noSpaces === 0 ? 0 : Math.max(1, Math.round(noSpaces / CHARS_PER_MINUTE)));

sc.operation('run', async ({ folder }, ctx) => {
  const W = WORDS[String(await sc.app.locale()).toLowerCase().startsWith('ko') ? 'ko' : 'en'];
  const listing = await sc.workspace.files({ folder: folder || undefined, max: MAX_FILES });
  if (listing.files.length === 0) {
    await sc.notify(W.none, 'warning');
    return { files: 0 };
  }
  const rows = [];
  let done = 0;
  for (const f of listing.files) {
    ctx.signal.throwIfAborted();
    const c = count(await sc.workspace.read(f.path));
    rows.push({ rel: listing.roots.length > 1 ? f.path : f.rel, ...c });
    done++;
    ctx.progress(Math.round((done * 100) / listing.files.length), `${done}/${listing.files.length}`);
  }
  rows.sort((a, b) => b.chars - a.chars || (a.rel < b.rel ? -1 : 1));
  const sum = k => rows.reduce((s, r) => s + r[k], 0);
  const total = { chars: sum('chars'), noSpaces: sum('noSpaces'), words: sum('words'), headings: sum('headings') };
  const body = rows.map(r => [escapeCell(r.rel), n(r.chars), n(r.noSpaces), n(r.words), n(r.headings), minutes(r.noSpaces)]);
  body.push([`**${W.total}**`, n(total.chars), n(total.noSpaces), n(total.words), n(total.headings), minutes(total.noSpaces)]);
  const text = [
    `# ${W.title} — ${escapeCell(listing.roots.join(', '))}`,
    '',
    `${today()} · ${W.summary(rows.length, n(total.chars), n(total.noSpaces), n(total.words), minutes(total.noSpaces))}`,
    ...(listing.truncated ? ['', `> ${W.truncated(MAX_FILES)}`] : []),
    '',
    table(W.cols, body),
    '',
  ].join('\n');
  // 보고서 → 새 탭(제목 「폴더 통계 — 폴더 이름」, 앱 알림 「결과를 새 탭으로 열었습니다」)
  const target = listing.roots.map(r => r.split(/[\\/]/).filter(Boolean).pop() || r).join(', ');
  const { doc } = await sc.invoke('document.new', { title: `${W.title} — ${target}`, text });
  return { doc, files: rows.length, chars: total.chars, chars_no_spaces: total.noSpaces, words: total.words, minutes: minutes(total.noSpaces), truncated: listing.truncated };
});
