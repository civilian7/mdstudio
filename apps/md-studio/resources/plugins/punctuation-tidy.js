/**
 * @name 문장 부호·전각 문자 정리
 * @name:en Punctuation and Full-width Tidy
 * @version 1.0.0
 * @author FullBit
 * @group 정리·서식
 * @permissions text.read text.write
 * @mcp on
 * @param {integer} [doc] 문서 — Document id. Omit for the active document.
 * @param {boolean} [halfwidth=true] 전각 영숫자·기호를 반각으로
 * @param {enum:곧은 따옴표|둥근 따옴표|그대로} [quotes=곧은 따옴표] 따옴표
 * @param {enum:그대로|…|...} [ellipsis=그대로] 말줄임표
 * @param:en doc Document — Document id. Omit for the active document.
 * @param:en halfwidth Full-width letters, digits and symbols to half-width
 * @param:en quotes Quotes
 * @param:en ellipsis Ellipsis
 * @agent Normalize punctuation in prose text (selection or whole document): full-width ASCII letters, digits and symbols (Ａ１！) become half-width and the ideographic space becomes a normal space; quotes become straight ("...") or curly (“...”) or stay; ellipses become … or ... or stay. Code, URLs, link targets, HTML and front matter are skipped. One undo step.
 * @description
 * 전각 영숫자·기호(`Ａ１！`)를 반각으로 바꾸고, 따옴표와 말줄임표를 한 가지 꼴로 맞춥니다.
 *
 * **사용법** — 텍스트를 선택하면 선택한 부분만, 선택이 없으면 문서 전체를 고칩니다. 따옴표는 「곧은 따옴표」(`"`·`'`)·「둥근 따옴표」(`“ ”`·`‘ ’`)·「그대로」, 말줄임표는 `…`·`...`·「그대로」 가운데 고릅니다. 전각 빈칸(U+3000)은 보통 빈칸이 됩니다.
 *
 * **한계** — 둥근 따옴표로 바꿀 때는 앞뒤 글자로 여는/닫는 쪽을 짐작하므로 드물게 틀릴 수 있습니다(낱말 속 `'` 는 닫는 따옴표 `’` 로). 한글 문장 부호(「」·『』·、)는 그대로 둡니다. 코드·URL·링크 주소·HTML·앞맺음은 건드리지 않습니다.
 * @description:en
 * Turns full-width letters, digits and symbols (`Ａ１！`) into half-width and makes quotes and ellipses one consistent form.
 *
 * **Usage** — With a selection only the selected text is fixed; without one the whole document is. Quotes can be straight (`"`, `'`), curly (`“ ”`, `‘ ’`) or left as they are, and ellipses `…`, `...` or left as they are. The full-width space (U+3000) becomes a normal space.
 *
 * **Limits** — When converting to curly quotes, opening and closing are guessed from the neighboring characters, so they can rarely be wrong (a `'` inside a word becomes the closing quote `’`). Korean punctuation (「」, 『』, 、) is kept. Code, URLs, link targets, HTML and front matter are left alone.
 */

function toHalf(s) {
  return s.replace(/[！-～]/g, c => String.fromCharCode(c.charCodeAt(0) - 0xfee0)).replace(/　/g, ' ');
}

function straight(s) {
  return s.replace(/[“”„‟″]/g, '"').replace(/[‘’‚‛′]/g, "'");
}

// 곧은 따옴표 → 둥근 따옴표: 앞 글자가 빈칸·여는 괄호·문장 처음이면 여는 쪽.
function curly(s, before) {
  let out = '';
  let prev = before;
  for (const c of s) {
    if (c === '"' || c === "'") {
      const opening = prev === '' || /[\s([{<“‘—–-]/.test(prev);
      if (c === '"') out += opening ? '“' : '”';
      else out += opening ? '‘' : '’';
    } else {
      out += c;
    }
    prev = c;
  }
  return out;
}

async function commit(doc, text, out) {
  if (out === text) return false;
  const max = Math.min(text.length, out.length);
  let a = 0;
  while (a < max && text.charCodeAt(a) === out.charCodeAt(a)) a++;
  if (a > 0 && /[\uD800-\uDBFF]/.test(text[a - 1])) a--;
  let b = 0;
  while (b < max - a && text.charCodeAt(text.length - 1 - b) === out.charCodeAt(out.length - 1 - b)) b++;
  if (b > 0 && /[\uDC00-\uDFFF]/.test(text[text.length - b])) b--;
  await sc.invoke('text.replace', { doc, edits: [{ range: sc.util.range(text, a, text.length - b), text: out.slice(a, out.length - b) }] });
  return true;
}

sc.operation('run', async ({ doc, halfwidth = true, quotes = '곧은 따옴표', ellipsis = '그대로' }) => {
  const { text } = await sc.invoke('text.get', { doc });
  const sel = await sc.invoke('text.selection', { doc });
  const [from, to] = sel.start === sel.end ? [0, text.length] : [sel.start, sel.end];
  const { nodes } = await sc.invoke('lumimd.ast.get', { doc, types: ['text'] });
  let out = '';
  let at = 0;
  let spots = 0;
  for (const n of nodes) {
    const s = Math.max(n.position.start.offset, from);
    const e = Math.min(n.position.end.offset, to);
    if (s >= e) continue;
    const raw = text.slice(s, e);
    let fixed = raw;
    if (halfwidth !== false) fixed = toHalf(fixed);
    if (quotes === '곧은 따옴표' || quotes === 'straight') fixed = straight(fixed);
    else if (quotes === '둥근 따옴표' || quotes === 'curly') fixed = curly(straight(fixed), s > 0 ? text[s - 1] : '');
    if (ellipsis === '…') fixed = fixed.replace(/…{2,}/g, '…').replace(/\.{3,}/g, '…');
    else if (ellipsis === '...') fixed = fixed.replace(/…+/g, '...');
    if (fixed === raw) continue;
    for (let i = 0; i < Math.max(raw.length, fixed.length); i++) if (raw[i] !== fixed[i]) spots++;
    out += text.slice(at, s) + fixed;
    at = e;
  }
  out += text.slice(at);
  await commit(doc, text, out);
  // 바뀐 글자 수 = 고친 곳(앱 알림 「N곳을 고쳤습니다」 + [되돌리기])
  return { changed: out !== text ? spots : 0, chars: spots };
});
