/**
 * @name 문서 구조 점검
 * @name:en Check Document Structure
 * @version 1.1.0
 * @author FullBit
 * @group 점검
 * @permissions text.read document.read
 * @mcp on
 * @preview off
 * @param {integer} [doc] 문서 — Document id. Omit for the active document.
 * @param:en doc Document — Document id. Omit for the active document.
 * @agent Check a document's structure: duplicate headings at the same level, heading level jumps (e.g. # followed by ###), more than one level-1 heading, links with empty text, links with an empty address and images without alt text. Each problem goes to the app's Check Results panel with its line and column (returned to agents as `findings`). Read-only.
 * @description
 * 같은 단계의 중복 제목, 건너뛴 제목 단계(`#` 다음 `###`), 두 번째 1단계 제목, 글자가 빈 링크·주소가 빈 링크, 대체 글이 없는 그림을 찾습니다.
 *
 * **사용법** — 점검할 문서를 열고 실행합니다. 찾은 문제는 아래 도크의 「점검 결과」 탭에 이 플러그인 이름으로 모이고, 줄을 누르면
 * 그 자리로 갑니다. 다시 실행하면 이 플러그인의 결과만 바뀝니다. 문제가 없으면 알림 「문제가 없습니다」만 뜹니다.
 *
 * **한계** — 문서를 고치지 않습니다. 코드 블록 안의 글은 마크다운으로 보지 않습니다. 중복 제목은 서식 기호를 뗀 글이 같으면 같은 것으로 봅니다.
 * @description:en
 * Finds duplicate headings on the same level, skipped heading levels (`#` followed by `###`), a second level-1 heading, links with empty text or an empty address, and images without alt text.
 *
 * **Usage** — Open the document to check and run. Problems are collected under this plugin's name in the Check Results tab of the bottom dock; click a row to go
 * there. Running again replaces only this plugin's results. When there are no problems, only a "no problems" notification appears.
 *
 * **Limits** — The document is not changed. Text inside code blocks is not read as Markdown. Headings count as duplicates when their text without formatting marks is the same.
 */

const WORDS = {
  ko: {
    duplicate: line => `같은 단계의 중복 제목(처음: ${line}줄)`,
    jump: (a, b) => `제목 단계를 건너뜀(${a}단계 → ${b}단계)`,
    extraH1: '1단계 제목이 두 개 이상',
    emptyText: '링크 글자가 비어 있음',
    emptyUrl: '링크 주소가 비어 있음',
    noAlt: '그림 대체 글이 없음',
  },
  en: {
    duplicate: line => `duplicate heading at the same level (first: line ${line})`,
    jump: (a, b) => `heading level jumps (${a} → ${b})`,
    extraH1: 'more than one level-1 heading',
    emptyText: 'link text is empty',
    emptyUrl: 'link address is empty',
    noAlt: 'image has no alt text',
  },
};

const source = (text, n) => text.slice(n.position.start.offset, n.position.end.offset);

// 발견 사항에 붙일 내용(한 줄로, 길면 줄임).
function brief(text) {
  const t = String(text).replace(/\s+/g, ' ').trim();
  return t.length > 80 ? `${t.slice(0, 79)}…` : t;
}

function headingText(text, node) {
  return source(text, node)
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
  const { nodes } = await sc.invoke('lumimd.ast.get', { doc: info.doc, types: ['heading', 'link', 'image'] });
  const issues = [];
  const at = n => ({ line: n.position.start.line, col: n.position.start.column });

  // 제목: 중복(같은 단계·같은 글) · 단계 건너뜀 · 1단계 둘 이상
  const first = new Map();
  let prev = 0;
  let h1 = 0;
  for (const h of nodes.filter(n => n.type === 'heading')) {
    const line = h.position.start.line;
    const title = headingText(text, h);
    const k = `${h.depth}\u0000${title.toLowerCase()}`;
    if (first.has(k)) issues.push({ ...at(h), what: W.duplicate(first.get(k)), text: title });
    else first.set(k, line);
    if (prev && h.depth > prev + 1) issues.push({ ...at(h), what: W.jump(prev, h.depth), text: title });
    if (h.depth === 1 && ++h1 > 1) issues.push({ ...at(h), what: W.extraH1, text: title });
    prev = h.depth;
  }

  // 링크: 글자가 빈 것(`[](…)`) · 주소가 빈 것(`[글]()`). 자동 링크(<https://…>)는 글자가 곧 주소다
  for (const l of nodes.filter(n => n.type === 'link')) {
    const src = source(text, l);
    if (src.startsWith('<')) continue;
    const label = /^\[([\s\S]*?)\]\(/.exec(src);
    if (label && label[1].replace(/[*_`~\s]/g, '') === '') issues.push({ ...at(l), what: W.emptyText, text: src });
    else if (!String(l.url || '').trim()) issues.push({ ...at(l), what: W.emptyUrl, text: src });
  }

  // 그림: 대체 글
  for (const i of nodes.filter(n => n.type === 'image')) {
    if (!String(i.alt || '').trim()) issues.push({ ...at(i), what: W.noAlt, text: source(text, i) });
  }

  // 찾은 문제 → 「점검 결과」 탭. 없어도 빈 목록으로 알린다(앱이 지난 결과를 지우고 「문제가 없습니다」를 띄운다)
  issues.sort((a, b) => a.line - b.line || a.col - b.col);
  await sc.findings.add(issues.map(i => ({ doc: info.doc, line: i.line, col: i.col, message: i.text ? `${i.what}: ${brief(i.text)}` : i.what })));
  return { problems: issues.length };
});
