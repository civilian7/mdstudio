/**
 * @name 링크 참조식 ↔ 인라인 바꾸기
 * @name:en Link Style
 * @version 1.0.0
 * @author FullBit
 * @group 구조
 * @permissions text.read text.write
 * @mcp on
 * @param {integer} [doc] 문서 — Document id. Omit for the active document.
 * @param {enum:참조식|인라인} [to=참조식] 바꿀 꼴 — 참조식 = [글][1] + 문서 끝 정의, 인라인 = [글](주소)
 * @param:en doc Document — Document id. Omit for the active document.
 * @param:en to Convert to — 참조식 (reference) = [text][1] + definition at the end of the document, 인라인 (inline) = [text](url)
 * @agent Convert Markdown links and images in a document between inline style [text](url "title") and reference style [text][n] with definitions ([n]: url "title") collected at the end. to=참조식 (reference) reuses an existing definition with the same URL and numbers new ones after the existing numeric labels; to=인라인 (inline) replaces every reference with its definition and removes the definitions that are no longer used. Autolinks, footnotes and code are left alone. One undo step.
 * @description
 * 링크와 그림을 `[글](주소)` 꼴과 `[글][1]` + 문서 끝 정의 꼴 사이에서 바꿉니다. 긴 주소가 많은 문서의 원문을 읽기 쉽게 할 때 씁니다.
 *
 * **사용법** — 「바꿀 꼴」을 고르고 문서에서 실행합니다. 참조식으로 바꿀 때 같은 주소는 한 정의를 함께 쓰고, 새 정의는 문서 끝에 번호 차례로 붙습니다. 인라인으로 바꾸면 쓰이던 정의는 지워집니다.
 *
 * **한계** — 문서 전체에 적용합니다(선택 영역만은 안 됨). `<https://…>` 자동 링크·맨 주소·각주는 그대로 둡니다. 어느 링크도 쓰지 않는 정의는 지우지 않습니다. 코드 안은 건드리지 않습니다.
 * @description:en
 * Converts links and images between the `[text](url)` form and the `[text][1]` form with definitions at the end of the document. Useful for making the source of a document with many long addresses easier to read.
 *
 * **Usage** — Choose "Convert to" and run in a document. When converting to reference style, links to the same address share one definition, and new definitions are numbered and added at the end of the document. Converting to inline style removes the definitions that were used.
 *
 * **Limits** — It applies to the whole document (not to a selection only). `<https://…>` autolinks, bare addresses and footnotes are left alone. Definitions no link uses are not removed. Code is left alone.
 */

// `[글](…)` 원문에서 글 부분이 끝나는 `]` 자리(괄호 짝·역슬래시·인라인 코드를 따진다).
function closeBracket(raw, from) {
  let depth = 0;
  let code = false;
  for (let i = from; i < raw.length; i++) {
    const c = raw[i];
    if (c === '\\') {
      i++;
    } else if (c === '`') {
      code = !code;
    } else if (!code && c === '[') {
      depth++;
    } else if (!code && c === ']') {
      if (depth === 0) return i;
      depth--;
    }
  }
  return -1;
}

const DEF = /^ {0,3}\[([^\]]+)\]:\s*(<[^>]*>|\S+)(?:\s+("[^"]*"|'[^']*'|\([^)]*\)))?\s*$/;
const norm = l => l.trim().replace(/\s+/g, ' ').toLowerCase();

function destination(url, title) {
  const u = /[\s()]/.test(url) ? `<${url}>` : url;
  return title ? `${u} "${title.replace(/"/g, '\\"')}"` : u;
}

sc.operation('run', async ({ doc, to = '참조식' }) => {
  const { text } = await sc.invoke('text.get', { doc });
  const { nodes } = await sc.invoke('lumimd.ast.get', { doc, types: ['link', 'image', 'linkReference', 'imageReference', 'definition'] });
  // 정의들(원문에서 제목까지 읽는다)
  const defs = nodes
    .filter(n => n.type === 'definition')
    .map(n => {
      const raw = text.slice(n.position.start.offset, n.position.end.offset);
      const m = DEF.exec(raw);
      const title = m && m[3] ? m[3].slice(1, -1) : null;
      return { s: n.position.start.offset, e: n.position.end.offset, label: m ? m[1] : n.label, key: norm(m ? m[1] : n.label || ''), url: n.url, title };
    });
  const edits = [];
  let count = 0;
  if (to === '참조식' || to === 'reference') {
    const numbers = defs.map(d => Number(d.label)).filter(Number.isInteger);
    let next = (numbers.length ? Math.max(...numbers) : 0) + 1;
    const added = [];
    for (const n of nodes.filter(n => n.type === 'link' || n.type === 'image')) {
      const s = n.position.start.offset;
      const e = n.position.end.offset;
      const raw = text.slice(s, e);
      const lead = n.type === 'image' ? 2 : 1;
      if (!raw.startsWith(n.type === 'image' ? '![' : '[') || !raw.endsWith(')')) continue;
      const close = closeBracket(raw, lead);
      if (close < 0 || raw[close + 1] !== '(') continue;
      // 링크 안의 그림([![그림](a)](b))은 바깥 링크가 바꿀 때 함께 남는다 — 겹치는 바깥을 건너뛴다
      if (edits.some(x => x.s < e && s < x.e)) continue;
      const label = raw.slice(lead, close);
      let def = defs.concat(added).find(d => d.url === n.url && (d.title || null) === (n.title || null));
      if (!def) {
        def = { label: String(next++), url: n.url, title: n.title || null };
        added.push(def);
      }
      edits.push({ s, e, text: `${raw.slice(0, lead)}${label}][${def.label}]` });
      count++;
    }
    if (count === 0) return { converted: 0 };
    let out = '';
    let at = 0;
    for (const x of edits.sort((a, b) => a.s - b.s)) {
      out += text.slice(at, x.s) + x.text;
      at = x.e;
    }
    out += text.slice(at);
    if (added.length) out = out.replace(/\s+$/, '') + '\n\n' + added.map(d => `[${d.label}]: ${destination(d.url, d.title)}`).join('\n') + '\n';
    await sc.invoke('text.replace', { doc, edits: [{ range: sc.util.range(text, 0, text.length), text: out }] });
    return { changed: count, converted: count, definitions: added.length };
  }
  // 인라인으로
  const used = new Set();
  for (const n of nodes.filter(n => n.type === 'linkReference' || n.type === 'imageReference')) {
    const s = n.position.start.offset;
    const e = n.position.end.offset;
    const raw = text.slice(s, e);
    const lead = n.type === 'imageReference' ? 2 : 1;
    const close = closeBracket(raw, lead);
    if (close < 0) continue;
    const label = raw.slice(lead, close);
    // [글][이름] · [글][] · [글]
    const rest = raw.slice(close + 1);
    const key = norm(rest.length > 2 ? rest.slice(1, -1) : label);
    const def = defs.find(d => d.key === key);
    if (!def) continue;
    if (edits.some(x => x.s < e && s < x.e)) continue;
    used.add(def);
    edits.push({ s, e, text: `${raw.slice(0, lead)}${label}](${destination(def.url, def.title)})` });
    count++;
  }
  if (count === 0) return { converted: 0 };
  // 쓴 정의는 줄째 지운다(앞뒤가 모두 빈 줄이면 빈 줄 하나도)
  for (const d of used) {
    let e = d.e;
    if (text[e] === '\n') e++;
    const blankBefore = d.s === 0 || (text[d.s - 1] === '\n' && (d.s < 2 || text[d.s - 2] === '\n'));
    if (blankBefore && text[e] === '\n') e++;
    edits.push({ s: d.s, e, text: '' });
  }
  let out = '';
  let at = 0;
  for (const x of edits.sort((a, b) => a.s - b.s)) {
    out += text.slice(at, x.s) + x.text;
    at = x.e;
  }
  out += text.slice(at);
  out = out.replace(/\s+$/, '') + (text.endsWith('\n') ? '\n' : '');
  await sc.invoke('text.replace', { doc, edits: [{ range: sc.util.range(text, 0, text.length), text: out }] });
  return { changed: count, converted: count, removed: used.size };
});
