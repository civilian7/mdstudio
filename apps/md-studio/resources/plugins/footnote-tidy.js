/**
 * @name 각주 정리
 * @name:en Footnote Tidy
 * @version 1.1.0
 * @author FullBit
 * @group 구조
 * @permissions text.read text.write
 * @mcp on
 * @param {integer} [doc] 문서 — Document id. Omit for the active document.
 * @param:en doc Document — Document id. Omit for the active document.
 * @agent Renumber Markdown footnotes ([^label]) to 1, 2, 3 … in the order they are first referenced, and move all footnote definitions to the end of the document in that order. Unused definitions and references without a definition go to the app's Check Results panel (returned to agents as `findings`); returns { changed }. Footnotes inside code are ignored. One undo step.
 * @description
 * 각주(`[^이름]`)의 번호를 본문에 처음 나오는 차례대로 1, 2, 3 … 으로 다시 매기고, 각주 내용을 문서 끝에 그 차례로 모읍니다.
 *
 * **사용법** — 문서에서 실행합니다. 정리하면 알림 「N곳을 고쳤습니다」가 뜨고 [되돌리기](또는 실행 취소 한 번)로 되돌립니다.
 * 쓰지 않는 각주 내용과 내용이 없는 각주 참조는 아래 도크의 「점검 결과」 탭에 모입니다(쓰지 않는 각주 내용은 끝에 남겨 둡니다 — 지우지 않습니다).
 *
 * **한계** — 각주 이름은 모두 번호로 바뀝니다(`[^출처]` → `[^1]`). 코드 안의 각주 꼴 글은 건드리지 않습니다. 각주 내용 사이의 빈 줄은 한 줄로 맞춥니다.
 * @description:en
 * Renumbers footnotes (`[^label]`) as 1, 2, 3 … in the order they first appear in the text and gathers the footnote text at the end of the document in that order.
 *
 * **Usage** — Run it in a document. A notification "fixed N place(s)" appears and its [Undo] (or one undo) takes it back.
 * Unused footnote definitions and references without a definition are collected in the Check Results tab of the bottom dock (unused definitions are kept at the end — not deleted).
 *
 * **Limits** — Every footnote label becomes a number (`[^source]` → `[^1]`). Footnote-like text inside code is left alone. Blank lines between footnote definitions are reduced to one.
 */

const WORDS = {
  ko: { unused: n => `쓰지 않는 각주 [^${n}]`, missing: n => `내용이 없는 각주 참조 [^${n}]` },
  en: { unused: n => `unused footnote [^${n}]`, missing: n => `footnote reference [^${n}] has no text` },
};

// UTF-16 위치 → 줄(1부터)·칸(코드 포인트 1부터).
function lineColOf(text, at) {
  const before = text.slice(0, Math.max(0, at));
  const nl = before.lastIndexOf('\n');
  return { line: before.split('\n').length, col: Array.from(before.slice(nl + 1)).length + 1 };
}

const labelOf = raw => /^\[\^([^\]]+)\]/.exec(raw)[1];

sc.operation('run', async ({ doc }) => {
  const { text } = await sc.invoke('text.get', { doc });
  // 내용이 없는 각주 참조는 마크다운이 각주로 읽지 않는다(그냥 글) — 글 마디에서 `[^이름]` 꼴을 따로 찾는다
  const { nodes } = await sc.invoke('lumimd.ast.get', { doc, types: ['footnoteReference', 'footnoteDefinition', 'text'] });
  const defs = [];
  const refs = [];
  for (const n of nodes) {
    const s = n.position.start.offset;
    const e = n.position.end.offset;
    const raw = text.slice(s, e);
    if (n.type === 'text') {
      for (const m of raw.matchAll(/\[\^([^\]\s]+)\](?!:)/g)) refs.push({ s: s + m.index, e: s + m.index + m[0].length, label: m[1].toLowerCase() });
      continue;
    }
    if (n.type === 'footnoteDefinition') defs.push({ s, e, raw, label: labelOf(raw).toLowerCase() });
    else refs.push({ s, e, label: labelOf(raw).toLowerCase() });
  }
  if (defs.length === 0 && refs.length === 0) return { changed: 0, footnotes: 0 };
  const inDef = r => defs.find(d => d.s <= r.s && r.e <= d.e);
  // 새 번호: 본문(각주 내용 밖) 참조에 처음 나온 차례, 그다음 각주 내용 안에서만 나온 참조, 끝으로 쓰지 않는 각주 내용
  const order = [];
  const add = l => {
    if (!order.includes(l)) order.push(l);
  };
  refs.filter(r => !inDef(r)).forEach(r => add(r.label));
  refs.filter(r => inDef(r)).forEach(r => add(r.label));
  const unused = defs.filter(d => !order.includes(d.label)).map(d => d.label);
  defs.forEach(d => add(d.label));
  const num = l => String(order.indexOf(l) + 1);
  const missing = [...new Set(refs.map(r => r.label).filter(l => !defs.some(d => d.label === l)))];

  // 각주 내용 글(안의 참조도 바꿈)
  const defText = d => {
    let out = '';
    let at = d.s;
    for (const r of refs.filter(r => d.s <= r.s && r.e <= d.e)) {
      out += text.slice(at, r.s) + `[^${num(r.label)}]`;
      at = r.e;
    }
    out += text.slice(at, d.e);
    return out.replace(/^\[\^[^\]]+\]/, `[^${num(d.label)}]`).replace(/\s+$/, '');
  };
  // 본문: 참조를 바꾸고 각주 내용은 뺀다
  const items = [...refs.filter(r => !inDef(r)).map(r => ({ ...r, kind: 'ref' })), ...defs.map(d => ({ ...d, kind: 'def' }))].sort((a, b) => a.s - b.s);
  let body = '';
  let at = 0;
  for (const it of items) {
    if (it.s < at) continue;
    body += text.slice(at, it.s) + (it.kind === 'ref' ? `[^${num(it.label)}]` : '');
    let e = it.e;
    if (it.kind === 'def') {
      // 각주 내용 줄을 통째로 빼고, 앞뒤가 모두 빈 줄이면 빈 줄 하나도 뺀다(코드 블록의 빈 줄은 건드리지 않는다)
      if (text[e] === '\n') e++;
      const blankBefore = it.s === 0 || (text[it.s - 1] === '\n' && (it.s < 2 || text[it.s - 2] === '\n'));
      if (blankBefore && text[e] === '\n') e++;
    }
    at = e;
  }
  body += text.slice(at);
  // 각주 내용은 끝에 모은다
  body = body.replace(/\s+$/, '');
  const sorted = defs.slice().sort((a, b) => order.indexOf(a.label) - order.indexOf(b.label));
  const out = defs.length ? `${body}\n\n${sorted.map(defText).join('\n')}\n` : body + (text.endsWith('\n') ? '\n' : '');
  if (out !== text) {
    await sc.invoke('text.replace', { doc, edits: [{ range: sc.util.range(text, 0, text.length), text: out }] });
  }
  // 쓰지 않는 각주 내용 · 내용이 없는 참조 → 「점검 결과」 탭(고친 글의 자리로). 없으면 빈 목록
  const W = WORDS[String(await sc.app.locale()).toLowerCase().startsWith('ko') ? 'ko' : 'en'];
  const where = needle => {
    const i = out.indexOf(needle);
    return i < 0 ? {} : lineColOf(out, i + (needle.startsWith('\n') ? 1 : 0));
  };
  await sc.findings.add([
    ...unused.map(l => ({ doc, ...where(`\n[^${num(l)}]:`), message: W.unused(num(l)) })),
    ...missing.map(l => ({ doc, ...where(`[^${num(l)}]`), message: W.missing(num(l)) })),
  ]);
  return { changed: out !== text ? order.length : 0, footnotes: order.length, unused: unused.map(num), missing: missing.map(num) };
});
