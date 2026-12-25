/**
 * @name 문서 안 링크 점검
 * @name:en Check Links in Document
 * @version 1.1.0
 * @author FullBit
 * @group 점검
 * @permissions text.read document.read workspace.read
 * @mcp on
 * @preview off
 * @param {integer} [doc] 문서 — Document id. Omit for the active document.
 * @param:en doc Document — Document id. Omit for the active document.
 * @agent Check the internal links of a document: `#anchor` links whose target heading (GitHub-style slug) does not exist, and relative file links (./a.md, img/b.png, other.md#part) whose file is missing next to the saved document. Each broken link goes to the app's Check Results panel with its line (returned to agents as `findings`). Read-only.
 * @description
 * 문서 안 `#제목` 링크가 없는 제목을 가리키거나, 상대 경로 링크(`./a.md`·`다른.md#절`)의 파일이 없으면 찾아 알립니다.
 *
 * **사용법** — 점검할 문서를 열고 실행합니다. 깨진 링크는 아래 도크의 「점검 결과」 탭에 모이고, 줄을 누르면 그 링크로 갑니다.
 * 제목 앵커는 GitHub 방식(소문자, 기호 제거, 빈칸 → `-`, 같은 제목은 `-1`·`-2`)으로 만들고,
 * `<a id="…">`·`<a name="…">` 앵커도 인정합니다.
 *
 * **한계** — 다른 파일 안의 `#앵커`는 파일이 있는지만 봅니다. 저장하지 않은 문서는 상대 경로 링크를 확인하지 못합니다(「확인 못 함」).
 * 외부 주소는 「외부 링크 검사」를 쓰세요. 그림은 「그림 점검」이 봅니다.
 * @description:en
 * Finds `#heading` links in a document that point to a heading that does not exist, and relative links (`./a.md`, `other.md#part`) whose file is missing.
 *
 * **Usage** — Open the document to check and run. Broken links are collected in the Check Results tab of the bottom dock; click a row to go to the link.
 * Heading anchors are made the GitHub way (lowercase, symbols removed, spaces → `-`, repeated headings get `-1`, `-2`),
 * and `<a id="…">` and `<a name="…">` anchors count too.
 *
 * **Limits** — For a `#anchor` in another file, only the file's existence is checked. Relative links in an unsaved document cannot be checked ("could not check").
 * Use Check External Links for web addresses. Images are covered by Check Images.
 */

const WORDS = {
  ko: {
    noHeading: '그런 제목이 없음',
    noFile: '파일 없음',
    unsaved: '확인 못 함(저장하지 않은 문서)',
    outside: '확인 못 함(작업 폴더 밖)',
  },
  en: {
    noHeading: 'no such heading',
    noFile: 'file not found',
    unsaved: 'not checked (unsaved document)',
    outside: 'not checked (outside the workspace)',
  },
};

function dirOf(p) {
  const i = Math.max(p.lastIndexOf('\\'), p.lastIndexOf('/'));
  return i < 0 ? '' : p.slice(0, i);
}

function resolve(dir, rel) {
  const sep = dir.includes('\\') ? '\\' : '/';
  const parts = dir.split(/[\\/]/).filter((s, i) => s !== '' || i === 0);
  for (const seg of rel.split(/[\\/]/)) {
    if (seg === '' || seg === '.') continue;
    if (seg === '..') {
      if (parts.length > 1) parts.pop();
    } else {
      parts.push(seg);
    }
  }
  return parts.join(sep);
}

function decode(s) {
  try {
    return decodeURIComponent(s);
  } catch (e) {
    return s;
  }
}

// 제목 글 → GitHub 앵커(소문자, 글자·숫자·빈칸·-·_ 만 남기고 빈칸은 -).
function slug(title) {
  return title
    .toLowerCase()
    .trim()
    .replace(/[^\p{L}\p{N}\s_-]/gu, '')
    .replace(/\s/g, '-');
}

// 제목 마디의 글(# 기호·닫는 #·서식 기호·링크 주소를 뗀다).
function headingText(text, node) {
  return text
    .slice(node.position.start.offset, node.position.end.offset)
    .split('\n')[0]
    .replace(/^\s{0,3}#{1,6}\s*/, '')
    .replace(/\s+#+\s*$/, '')
    .replace(/!?\[([^\]]*)\]\([^)]*\)/g, '$1')
    .replace(/[*_`~]/g, '')
    .trim();
}

sc.operation('run', async ({ doc }) => {
  const W = WORDS[String(await sc.app.locale()).toLowerCase().startsWith('ko') ? 'ko' : 'en'];
  const info = await sc.invoke('document.get', { doc });
  const { text } = await sc.invoke('text.get', { doc: info.doc });
  const { nodes } = await sc.invoke('lumimd.ast.get', { doc: info.doc, types: ['heading', 'link', 'definition', 'html'] });

  // 앵커: 제목(같은 글은 -1, -2 …) + <a id/name>
  const anchors = new Set();
  const seen = new Map();
  for (const h of nodes.filter(n => n.type === 'heading')) {
    const base = slug(headingText(text, h));
    const k = seen.get(base) || 0;
    anchors.add(k ? `${base}-${k}` : base);
    seen.set(base, k + 1);
  }
  for (const n of nodes.filter(n => n.type === 'html')) {
    for (const m of String(n.value).matchAll(/<a\b[^>]*\b(?:id|name)\s*=\s*["']([^"']+)["']/gi)) anchors.add(m[1].toLowerCase());
  }

  const links = nodes.filter(n => (n.type === 'link' || n.type === 'definition') && n.url).map(n => ({ url: n.url, line: n.position.start.line, col: n.position.start.column }));
  const internal = [];
  for (const l of links) {
    const u = l.url.trim();
    if (u.startsWith('#')) {
      internal.push({ ...l, anchor: decode(u.slice(1)).toLowerCase() });
    } else if (!/^[a-z][a-z0-9+.-]*:/i.test(u) && !u.startsWith('/') && !u.startsWith('//')) {
      const file = decode(u.replace(/[?#].*$/, ''));
      if (file) internal.push({ ...l, file });
    }
  }

  const broken = [];
  const files = internal.filter(l => l.file);
  if (files.length && !info.path) {
    for (const l of files) broken.push({ ...l, why: W.unsaved });
  } else if (files.length) {
    const dir = dirOf(info.path);
    const exists = await sc.workspace.exists(files.map(l => resolve(dir, l.file)));
    files.forEach((l, i) => {
      if (exists[i] !== true) broken.push({ ...l, why: exists[i] === false ? W.noFile : W.outside });
    });
  }
  for (const l of internal.filter(l => l.anchor !== undefined)) {
    if (!anchors.has(l.anchor)) broken.push({ ...l, why: W.noHeading });
  }

  // 깨진 링크 → 「점검 결과」 탭(없으면 빈 목록 — 앱이 「문제가 없습니다」). 확인 못 한 것은 정보로
  broken.sort((a, b) => a.line - b.line || a.col - b.col);
  await sc.findings.add(
    broken.map(b => ({ doc: info.doc, line: b.line, col: b.col, severity: b.why === W.noFile || b.why === W.noHeading ? 'warning' : 'info', message: `${b.why}: ${b.url}` })),
  );
  return { checked: internal.length, problems: broken.length };
});
