/**
 * @name HTML 태그 지우기
 * @name:en Strip HTML
 * @version 1.0.0
 * @author FullBit
 * @group 변환
 * @permissions text.read text.write
 * @mcp on
 * @param {integer} [doc] 문서 — Document id. Omit for the active document.
 * @param {boolean} [keep_links=true] 링크(<a href>)는 마크다운 링크로
 * @param:en doc Document — Document id. Omit for the active document.
 * @param:en keep_links Turn links (<a href>) into Markdown links
 * @agent Remove HTML tags and comments from the selection (or the whole document) outside code: <br> becomes a line break, </p><p> a paragraph break, <a href="u">t</a> becomes [t](u) when keep_links is true, common entities (&amp; &quot; &#39; &nbsp; &#NNN; &#xHH;) are decoded (&lt; and &gt; are kept so no new tags appear). Code blocks and inline code are untouched. One undo step.
 * @description
 * 웹 페이지·메일에서 붙여 넣은 글에 남은 HTML 태그를 지우고 글만 남깁니다.
 *
 * **사용법** — 텍스트를 선택하면 선택한 부분만, 선택이 없으면 문서 전체에서 지웁니다. `<br>` 은 줄바꿈, 문단 태그는 빈 줄이 되고, 「링크는 마크다운 링크로」를 켜 두면 `<a href>` 가 `[글](주소)` 가 됩니다. `&amp;`·`&nbsp;` 같은 문자 참조도 글자로 바꿉니다.
 *
 * **한계** — 표(`<table>`)·목록(`<ul>`) 구조는 마크다운으로 바꾸지 않고 칸 글만 남깁니다(구조까지 바꾸려면 HTML 붙여 넣기 변환을 쓰세요). `&lt;`·`&gt;` 는 새 태그가 생기지 않게 그대로 둡니다. 코드 블록·인라인 코드 안은 건드리지 않습니다.
 * @description:en
 * Removes the HTML tags left in text pasted from web pages or mail and keeps only the text.
 *
 * **Usage** — With a selection only the selected text is cleaned; without one the whole document is. `<br>` becomes a line break and paragraph tags a blank line; with "Turn links into Markdown links" on, `<a href>` becomes `[text](url)`. Character references such as `&amp;` and `&nbsp;` become characters.
 *
 * **Limits** — Table (`<table>`) and list (`<ul>`) structure is not converted to Markdown; only the cell text stays (to convert the structure too, use the HTML paste conversion). `&lt;` and `&gt;` are kept so no new tags appear. Code blocks and inline code are left alone.
 */

const NAMED = { amp: '&', quot: '"', apos: "'", nbsp: ' ', middot: '·', hellip: '…', ndash: '–', mdash: '—', lsquo: '‘', rsquo: '’', ldquo: '“', rdquo: '”', copy: '©', reg: '®', trade: '™' };

function decode(s) {
  return s.replace(/&(#\d{1,7}|#x[0-9a-fA-F]{1,6}|[a-zA-Z]+);/g, (m, e) => {
    if (e[0] === '#') {
      const cp = e[1] === 'x' || e[1] === 'X' ? parseInt(e.slice(2), 16) : parseInt(e.slice(1), 10);
      // `<`·`>` 는 남긴다(새 태그가 생기지 않게)
      if (!cp || cp === 60 || cp === 62 || cp > 0x10ffff) return m;
      return String.fromCodePoint(cp);
    }
    return Object.prototype.hasOwnProperty.call(NAMED, e) ? NAMED[e] : m;
  });
}

function strip(s, keepLinks) {
  let out = s.replace(/<!--[\s\S]*?-->/g, '');
  out = out.replace(/<(script|style)\b[^>]*>[\s\S]*?<\/\1\s*>/gi, '');
  if (keepLinks) {
    out = out.replace(/<a\s[^>]*?href\s*=\s*(?:"([^"]*)"|'([^']*)')[^>]*>([\s\S]*?)<\/a\s*>/gi, (m, d, q, inner) => {
      const label = inner.replace(/<[^>]+>/g, '').trim();
      const url = d !== undefined ? d : q;
      return label ? `[${label}](${url})` : `<${url}>`;
    });
  }
  out = out.replace(/<br\s*\/?>[ \t]*\n?/gi, '\n');
  out = out.replace(/<\/(p|div|h[1-6]|li|tr|blockquote|pre|table|ul|ol)\s*>[ \t]*\n?/gi, '\n\n');
  out = out.replace(/<\/?[A-Za-z][A-Za-z0-9-]*(?:\s[^<>]*)?\/?>/g, '');
  out = decode(out);
  // 태그가 빠진 자리의 줄 끝 빈칸·빈 줄 셋 이상
  return out.replace(/[ \t]+\n/g, '\n').replace(/\n{3,}/g, '\n\n');
}

sc.operation('run', async ({ doc, keep_links = true }) => {
  const { text } = await sc.invoke('text.get', { doc });
  const sel = await sc.invoke('text.selection', { doc });
  const [from, to] = sel.start === sel.end ? [0, text.length] : [sel.start, sel.end];
  // 지키는 곳: 코드 블록·인라인 코드·앞맺음
  const { nodes } = await sc.invoke('lumimd.ast.get', { doc, types: ['code', 'inlineCode', 'yaml', 'toml', 'math', 'inlineMath'] });
  const keep = nodes.map(n => [n.position.start.offset, n.position.end.offset]).filter(([s, e]) => e > from && s < to).sort((a, b) => a[0] - b[0]);
  let out = '';
  let at = from;
  for (const [s, e] of keep) {
    if (s > at) out += strip(text.slice(at, s), keep_links !== false);
    out += text.slice(Math.max(s, at), Math.min(e, to));
    at = Math.max(at, Math.min(e, to));
  }
  if (at < to) out += strip(text.slice(at, to), keep_links !== false);
  const before = text.slice(from, to);
  if (out === before) return { changed: false };
  await sc.invoke('text.replace', { doc, edits: [{ range: sc.util.range(text, from, to), text: out }] });
  return { changed: true, removed: before.length - out.length };
});
