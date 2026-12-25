/**
 * @name 문서 통계
 * @name:en Document Statistics
 * @version 1.1.0
 * @author FullBit
 * @group 통계·모으기
 * @permissions text.read document.read document.write
 * @mcp on
 * @param {integer} [doc] 문서 — Document id. Omit for the active document.
 * @param:en doc Document — Document id. Omit for the active document.
 * @agent Count characters (with and without spaces), words, paragraphs, reading time in minutes and characters per level-1/level-2 heading of a document, or of the selection when there is one. Code blocks and front matter are not counted. Opens the numbers as a report in a new unsaved tab and returns them. The document itself is not changed.
 * @description
 * 글자 수(공백 포함·제외), 낱말 수, 문단 수, 읽는 시간과 제목별 글자 수를 보고서로 보여 줍니다.
 *
 * **사용법** — 문서에서 실행하면 문서 전체를, 텍스트를 선택하고 실행하면 선택한 부분만 셉니다. 결과는 새 탭(저장하지 않은 문서,
 * 제목 「문서 통계 — 문서 이름」)으로 열립니다 — 표와 제목(1~2단계)별 글자 수. 필요 없으면 저장하지 않고 닫습니다.
 *
 * **한계** — 코드 블록과 앞맺음(front matter)은 세지 않습니다. 읽는 시간은 1분에 500자(공백 제외)로 어림합니다. 문서는 고치지 않습니다.
 * @description:en
 * Shows characters (with and without spaces), words, paragraphs, reading time and characters per heading as a report.
 *
 * **Usage** — Run it in a document to count the whole document, or select text and run to count only the selection. The result opens in a new tab (an unsaved document
 * titled "Document statistics — document name") — a table plus characters per heading (levels 1–2). Close it without saving if you do not need it.
 *
 * **Limits** — Code blocks and front matter are not counted. Reading time assumes 500 characters (without spaces) per minute. The document is not changed.
 */

// 1분에 읽는 글자 수(공백 제외). 한국어 글 기준 어림값.
const CHARS_PER_MINUTE = 500;

// 세지 않을 부분(코드 블록·앞맺음)을 빈 줄로 바꾼 글 — 위치(UTF-16)는 그대로 둔다.
function maskSkipped(text, nodes) {
  let out = text;
  for (const n of nodes) {
    const a = n.position.start.offset;
    const b = n.position.end.offset;
    out = out.slice(0, a) + out.slice(a, b).replace(/[^\n]/g, ' ') + out.slice(b);
  }
  return out;
}

// 마크다운 기호를 걷어 낸 줄들(제목 #, 인용 >, 목록 기호·체크박스, 표 구분 줄, 링크 주소, 강조 기호, 표 세로줄). 빈 줄은 뺀다.
function plainLines(text) {
  return text
    .split('\n')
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

// 글자 수(공백 포함 = 줄바꿈 뺀 글자, 낱말 사이 공백은 하나로), 공백 제외, 낱말, 문단(빈 줄로 나뉜 덩어리).
function count(text) {
  const lines = plainLines(text);
  const withSpaces = lines.reduce((s, l) => s + [...l].length, 0);
  const noSpaces = lines.reduce((s, l) => s + [...l.replace(/\s/g, '')].length, 0);
  const words = lines.reduce((s, l) => s + l.split(' ').length, 0);
  const paragraphs = text.split(/\n\s*\n/).filter(p => plainLines(p).length > 0).length;
  return { withSpaces, noSpaces, words, paragraphs };
}

const WORDS = {
  ko: {
    title: '문서 통계',
    selection: '선택 영역',
    item: '항목',
    value: '값',
    chars: '글자(공백 포함)',
    noSpaces: '글자(공백 제외)',
    words: '낱말',
    paragraphs: '문단',
    minutes: '읽는 시간',
    unit: v => `${v}자`,
    min: m => `약 ${m}분`,
    byHeading: '제목별 글자 수',
    heading: '제목',
  },
  en: {
    title: 'Document statistics',
    selection: 'selection',
    item: 'Item',
    value: 'Value',
    chars: 'Characters (with spaces)',
    noSpaces: 'Characters (no spaces)',
    words: 'Words',
    paragraphs: 'Paragraphs',
    minutes: 'Reading time',
    unit: v => v,
    min: m => `about ${m} min`,
    byHeading: 'Characters by heading',
    heading: 'Heading',
  },
};

// 표 칸 — 마크다운 기호·세로줄이 표를 깨뜨리지 않게.
function escapeCell(text) {
  return String(text).replace(/([\\`*_[\]<>|#])/g, '\\$1').replace(/\r?\n/g, ' ');
}

// 천 단위 쉼표.
const n = v => String(v).replace(/\B(?=(\d{3})+(?!\d))/g, ',');

sc.operation('run', async ({ doc }) => {
  const { text } = await sc.invoke('text.get', { doc });
  const sel = await sc.invoke('text.selection', { doc });
  const { nodes: skipped } = await sc.invoke('lumimd.ast.get', { doc, types: ['code', 'yaml', 'toml'] });
  const masked = maskSkipped(text, skipped);
  const selected = sel.start !== sel.end;
  const [from, to] = selected ? [sel.start, sel.end] : [0, text.length];
  const c = count(masked.slice(from, to));
  const minutes = c.noSpaces === 0 ? 0 : Math.max(1, Math.round(c.noSpaces / CHARS_PER_MINUTE));

  // 제목(1~2단계)별: 그 제목부터 다음 1~2단계 제목 앞까지(범위 안의 부분만)
  const { nodes: heads } = await sc.invoke('lumimd.ast.get', { doc, types: ['heading'] });
  const top = heads.filter(h => h.depth <= 2);
  const sections = [];
  top.forEach((h, i) => {
    const a = Math.max(h.position.start.offset, from);
    const b = Math.min(i + 1 < top.length ? top[i + 1].position.start.offset : text.length, to);
    if (a >= b) return;
    const title = plainLines(text.slice(h.position.start.offset, h.position.end.offset)).join(' ');
    sections.push({ title, depth: h.depth, chars: count(masked.slice(a, b)).withSpaces });
  });

  const ko = String(await sc.app.locale()).toLowerCase().startsWith('ko');
  const W = ko ? WORDS.ko : WORDS.en;
  const info = await sc.invoke('document.get', { doc });
  const name = String(info.title || '').replace(/\.(md|markdown|txt)$/i, '');
  const rows = [
    [W.chars, W.unit(n(c.withSpaces))],
    [W.noSpaces, W.unit(n(c.noSpaces))],
    [W.words, n(c.words)],
    [W.paragraphs, n(c.paragraphs)],
    [W.minutes, W.min(minutes)],
  ];
  const lines = [`# ${W.title} — ${escapeCell(name)}${selected ? ` (${W.selection})` : ''}`, '', `| ${W.item} | ${W.value} |`, '|---|--:|', ...rows.map(r => `| ${r[0]} | ${r[1]} |`)];
  if (sections.length) {
    lines.push('', `## ${W.byHeading}`, '', `| ${W.heading} | ${W.chars} |`, '|---|--:|');
    for (const s of sections) lines.push(`| ${s.depth === 2 ? '· ' : ''}${escapeCell(s.title)} | ${n(s.chars)} |`);
  }
  // 보고서 → 새 탭(앱 알림 「문서 통계: 결과를 새 탭으로 열었습니다」)
  const { doc: report } = await sc.invoke('document.new', { title: `${W.title} — ${name}`, text: lines.join('\n') + '\n' });
  return { doc: report, selection: selected, chars: c.withSpaces, chars_no_spaces: c.noSpaces, words: c.words, paragraphs: c.paragraphs, minutes, sections };
});
