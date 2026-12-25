/**
 * @name 목차 넣기·갱신
 * @name:en Insert / Update TOC
 * @version 1.0.0
 * @author FullBit
 * @group 구조
 * @permissions text.read text.write
 * @mcp on
 * @param {integer} [doc] 문서 — Document id. Omit for the active document.
 * @param {integer:1..6} [max_level=3] 목차에 넣을 제목 단계(이하)
 * @param:en doc Document — Document id. Omit for the active document.
 * @param:en max_level Heading levels to include (up to)
 * @agent Insert a linked table of contents (nested list of the document's headings down to max_level) between <!-- toc --> and <!-- /toc --> markers. When the markers already exist the list between them is replaced (update), otherwise the block is inserted at the start of the caret line. Anchors follow GitHub's rule (lowercase, punctuation removed, spaces to hyphens, Korean kept, duplicates get -1, -2). One undo step.
 * @description
 * 문서의 제목으로 링크가 달린 목차를 만들어 넣습니다. 다시 실행하면 목차를 새로 고칩니다.
 *
 * **사용법** — 목차를 둘 줄에 커서를 두고 실행합니다. 목차는 `<!-- toc -->` 와 `<!-- /toc -->` 표시 사이에 들어가며, 표시가 이미 있으면 커서 자리와 상관없이 그 사이를 새로 씁니다. 「제목 단계」로 몇 단계까지 넣을지 고릅니다(기본 3).
 *
 * **한계** — 링크 주소는 GitHub 규칙(소문자, 문장 부호 제거, 빈칸 → `-`, 같은 이름은 `-1`)으로 만들므로 다른 사이트에서는 맞지 않을 수 있습니다. 제목에 직접 단 앵커(`{#id}`)는 읽지 않습니다. 목차 표시 앞의 제목도 목차에 들어갑니다.
 * @description:en
 * Inserts a table of contents linked to the document's headings. Running it again refreshes the table of contents.
 *
 * **Usage** — Put the caret on the line for the table of contents and run. It goes between `<!-- toc -->` and `<!-- /toc -->` markers; when the markers already exist, the part between them is rewritten wherever the caret is. "Heading levels" sets how deep it goes (default 3).
 *
 * **Limits** — Link targets follow GitHub's rule (lowercase, punctuation removed, spaces → `-`, repeated names get `-1`), so they may not match on other sites. Anchors written on headings (`{#id}`) are not read. Headings before the markers are included too.
 */

const OPEN = '<!-- toc -->';
const CLOSE = '<!-- /toc -->';

// GitHub 앵커: 소문자, 글자·숫자·빈칸·`-`·`_` 만 남기고, 빈칸은 `-`.
function slug(title) {
  return title
    .trim()
    .toLowerCase()
    .replace(/[^\p{L}\p{N}\p{M} _-]/gu, '')
    .replace(/ /g, '-');
}

function escapeLabel(s) {
  return s.replace(/([\\[\]])/g, '\\$1');
}

sc.operation('run', async ({ doc, max_level = 3 }) => {
  const { text } = await sc.invoke('text.get', { doc });
  const sel = await sc.invoke('text.selection', { doc });
  const { headings } = await sc.invoke('lumimd.outline.get', { doc });
  const maxLevel = Math.max(1, Math.min(6, Number(max_level) || 3));
  const used = new Map();
  const items = [];
  for (const h of headings) {
    let id = slug(h.title);
    const n = used.get(id) || 0;
    used.set(id, n + 1);
    if (n > 0) id = `${id}-${n}`;
    if (h.level <= maxLevel && h.title.trim() !== '') items.push({ level: h.level, title: h.title.trim(), id });
  }
  if (items.length === 0) throw new sc.UsageError('목차에 넣을 제목이 없습니다.');
  const top = Math.min(...items.map(i => i.level));
  const list = items.map(i => `${'  '.repeat(i.level - top)}- [${escapeLabel(i.title)}](#${i.id})`).join('\n');
  const block = `${OPEN}\n${list}\n${CLOSE}`;

  // 이미 있는 표시(코드 밖 — HTML 마디로 읽힌 것)
  const { nodes } = await sc.invoke('lumimd.ast.get', { doc, types: ['html'] });
  const open = nodes.find(n => n.value.trim() === OPEN);
  const close = open && nodes.find(n => n.value.trim() === CLOSE && n.position.start.offset > open.position.start.offset);
  if (open && close) {
    const s = open.position.start.offset;
    const e = close.position.end.offset;
    if (text.slice(s, e) !== block) {
      await sc.invoke('text.replace', { doc, edits: [{ range: sc.util.range(text, s, e), text: block }] });
    }
    return { headings: items.length, updated: true };
  }
  // 커서 줄 처음에 넣는다(뒤에 빈 줄 하나)
  const at = text.lastIndexOf('\n', sel.start - 1) + 1;
  const after = text.slice(at).startsWith('\n') || at === text.length ? '\n' : '\n\n';
  await sc.invoke('text.replace', { doc, edits: [{ range: sc.util.range(text, at, at), text: block + after }] });
  return { headings: items.length, updated: false };
});
