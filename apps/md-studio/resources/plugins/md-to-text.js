/**
 * @name 마크다운 → 일반 텍스트
 * @name:en Markdown to Plain Text
 * @version 1.0.0
 * @author FullBit
 * @group 변환
 * @permissions text.read document.read document.write
 * @mcp on
 * @preview off
 * @param {integer} [doc] 문서 — Document id. Omit for the active document.
 * @param:en doc Document — Document id. Omit for the active document.
 * @agent Make a plain-text copy of the document (or of the selection) in a new document: heading marks, emphasis, inline code marks and HTML tags are removed, links become "text (url)", images become their alt text, tables become tab-separated rows, bullets become •, code fences are dropped but their content kept, front matter and link definitions are dropped. The original is not changed.
 * @description
 * 마크다운 기호를 걷어 낸 일반 텍스트를 새 문서로 만듭니다. 메일·메신저·기호를 못 쓰는 입력란에 붙여 넣을 글을 만들 때 씁니다.
 *
 * **사용법** — 문서에서 실행하면 문서 전체, 텍스트를 선택하고 실행하면 선택한 부분만 바꿉니다. 원래 문서는 그대로입니다. 링크는 `글 (주소)`, 그림은 대체 글, 표는 탭으로 나뉜 줄, 글머리 기호는 `•` 가 됩니다.
 *
 * **한계** — 줄 단위로 기호를 걷어 내므로 아주 복잡한 중첩(인용 속 표, 여러 줄 HTML)은 기호가 남을 수 있습니다. 낱말 속 밑줄(`snake_case`)은 강조로 보지 않고 그대로 둡니다. 각주 표시(`[^1]`)는 그대로 남습니다.
 * @description:en
 * Makes a plain-text copy without Markdown marks in a new document. Useful for text to paste into mail, a messenger or an input field that cannot take the marks.
 *
 * **Usage** — Run it in a document to convert the whole document, or select text and run to convert only the selection. The original document stays as it is. Links become `text (url)`, images their alt text, tables tab-separated lines and bullets `•`.
 *
 * **Limits** — Marks are removed line by line, so very complex nesting (a table in a quote, multi-line HTML) may keep some marks. Underscores inside words (`snake_case`) are not taken as emphasis and stay. Footnote marks (`[^1]`) remain.
 */

const FENCE = /^\s*(`{3,}|~{3,})/;

function inline(s) {
  let t = s;
  // 인라인 코드: 기호만 떼고 안은 그대로(안의 다른 기호를 풀지 않게 잠시 빼 둔다)
  const codes = [];
  t = t.replace(/(`+)([\s\S]*?[^`])\1(?!`)/g, (m, ticks, body) => {
    codes.push(body.trim());
    return `\u0000${codes.length - 1}\u0000`;
  });
  t = t.replace(/!\[([^\]]*)\]\([^)]*\)/g, '$1');
  t = t.replace(/!\[([^\]]*)\]\[[^\]]*\]/g, '$1');
  t = t.replace(/\[([^\]]+)\]\(\s*<?([^)\s>]+)>?(?:\s+"[^"]*")?\s*\)/g, (m, label, url) => (label === url ? url : `${label} (${url})`));
  t = t.replace(/\[([^\]]+)\]\[[^\]]*\]/g, '$1');
  t = t.replace(/<(https?:\/\/[^>\s]+)>/g, '$1');
  t = t.replace(/<\/?[A-Za-z][A-Za-z0-9-]*(?:\s[^<>]*)?\/?>/g, '');
  t = t.replace(/(\*\*|__)(?=\S)([\s\S]*?\S)\1/g, '$2');
  t = t.replace(/~~(?=\S)([\s\S]*?\S)~~/g, '$1');
  t = t.replace(/(^|[^\w*])\*(?=\S)([^*]*?\S)\*(?!\w)/g, '$1$2');
  t = t.replace(/(^|[^\w])_(?=\S)([^_]*?\S)_(?![\w])/g, '$1$2');
  t = t.replace(/\\([\\`*_{}[\]()#+\-.!|<>~])/g, '$1');
  t = t.replace(/&nbsp;/g, ' ').replace(/&amp;/g, '&').replace(/&lt;/g, '<').replace(/&gt;/g, '>').replace(/&quot;/g, '"');
  return t.replace(/\u0000(\d+)\u0000/g, (m, i) => codes[Number(i)]);
}

function splitRow(line) {
  let s = line.trim();
  if (s.startsWith('|')) s = s.slice(1);
  if (s.endsWith('|') && !s.endsWith('\\|')) s = s.slice(0, -1);
  return s.split(/(?<!\\)\|/).map(c => c.trim());
}

function plain(md) {
  const lines = md.split('\n');
  const out = [];
  let fence = null;
  let i = 0;
  if (lines[0] === '---') {
    const end = lines.findIndex((l, k) => k > 0 && (l === '---' || l === '...'));
    if (end > 0) i = end + 1;
  }
  for (; i < lines.length; i++) {
    const line = lines[i];
    const f = FENCE.exec(line);
    if (fence) {
      if (f && f[1][0] === fence[0] && f[1].length >= fence.length && line.trim() === f[1]) fence = null;
      else out.push(line);
      continue;
    }
    if (f) {
      fence = f[1];
      continue;
    }
    // 링크 정의·밑줄 꼴 제목의 밑줄·가로줄
    if (/^ {0,3}\[[^\]^][^\]]*\]:\s/.test(line)) continue;
    if (/^ {0,3}(=+|-+)\s*$/.test(line) && out.length && out[out.length - 1].trim() !== '') continue;
    if (/^ {0,3}([-*_])(\s*\1){2,}\s*$/.test(line)) {
      out.push('');
      continue;
    }
    // 표: 머리·정렬 줄
    if (/^\s*\|?\s*:?-{3,}:?\s*(\|\s*:?-{3,}:?\s*)*\|?\s*$/.test(line) && line.includes('-') && line.includes('|')) continue;
    if (/^\s*\|.*\|\s*$/.test(line)) {
      out.push(splitRow(line).map(c => inline(c).replace(/\\\|/g, '|')).join('\t'));
      continue;
    }
    let t = line;
    t = t.replace(/^ {0,3}#{1,6}\s+/, '').replace(/\s+#+\s*$/, '');
    t = t.replace(/^(\s*>\s?)+/, '');
    t = t.replace(/^(\s*)[-*+]\s+\[[ xX]\]\s+/, '$1• ');
    t = t.replace(/^(\s*)[-*+]\s+/, '$1• ');
    out.push(inline(t));
  }
  return out.join('\n').replace(/\n{3,}/g, '\n\n').replace(/\s+$/, '') + '\n';
}

sc.operation('run', async ({ doc }) => {
  const { text } = await sc.invoke('text.get', { doc });
  const sel = await sc.invoke('text.selection', { doc });
  const source = sel.start === sel.end ? text : text.slice(sel.start, sel.end);
  const result = plain(source);
  const { title } = await sc.invoke('document.get', { doc });
  const base = String(title || 'document').replace(/\.[^.]+$/, '');
  const created = await sc.invoke('document.new', { title: `${base}.txt`, text: result });
  return { chars: result.length, doc: created.doc };
});
