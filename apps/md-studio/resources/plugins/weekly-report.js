/**
 * @name 주간 보고
 * @name:en Weekly Report
 * @version 1.0.0
 * @author FullBit
 * @group 만들기
 * @permissions document.read document.write text.read
 * @mcp on
 * @param {string:/^\d{4}-\d{2}-\d{2}$/} [date] 그 주의 아무 날 — YYYY-MM-DD. 비우면 오늘
 * @param:en date Any day of the week — YYYY-MM-DD. Empty means today
 * @agent Create a weekly report document for the Monday–Friday week containing date (today unless given). Checked tasks (- [x]) from open daily notes of that week (documents whose first heading starts with a YYYY-MM-DD date from Monday to Sunday) go under "Done this week"; unchecked ones under "Next week" (once each, minus those finished later in the week). Daily notes are not changed.
 * @description
 * 그 주(월~금) 일지에서 끝낸 일과 남은 일을 모아 「이번 주 한 일 · 다음 주 할 일 · 이슈·메모」 칸이 있는 주간 보고 새 문서를 만듭니다.
 *
 * **사용법** — 그 주의 일지(첫 제목이 `2026-11-10` 꼴인 문서 — 「오늘의 노트」가 만드는 꼴)를 열어 두고 실행합니다. 끝낸 체크박스(`- [x]`)는
 * 「이번 주 한 일」, 끝나지 않은 것(`- [ ]`)은 「다음 주 할 일」로 갑니다. 날짜를 주면 그 날이 든 주로 만듭니다.
 *
 * **한계** — 열려 있는 일지만 봅니다(폴더의 파일은 읽지 않습니다). 같은 글의 항목은 하나로 합치고, 주중에 끝낸 항목은 「다음 주」에서 뺍니다.
 * 항목의 첫 줄만 옮기고 일지는 고치지 않습니다.
 * @description:en
 * Gathers finished and remaining tasks from that week's (Mon–Fri) notes into a new weekly report with "Done this week", "Next week" and "Issues and notes" sections.
 *
 * **Usage** — Open that week's notes (documents whose first heading looks like `2026-11-10` — the form Daily Note creates) and run. Finished checkboxes (`- [x]`) go to
 * "Done this week" and unfinished ones (`- [ ]`) to "Next week". Given a date, the report is for the week that contains it.
 *
 * **Limits** — Only open notes are read (files in the folder are not). Items with the same text are merged into one, and items finished later in the week are left out of "Next week".
 * Only the first line of each item is copied, and the notes are not changed.
 */

const WORDS = {
  ko: { title: '주간 보고', done: '이번 주 한 일', next: '다음 주 할 일', notes: '이슈·메모', none: '(없음)' },
  en: { title: 'Weekly report', done: 'Done this week', next: 'Next week', notes: 'Issues & notes', none: '(none)' },
};

const pad = v => String(v).padStart(2, '0');
const today = (d = new Date()) => `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;

// 날짜 글 ↔ UTC 날짜(시간대와 무관하게 날짜만).
const parse = s => {
  const [y, m, d] = s.split('-').map(Number);
  return new Date(Date.UTC(y, m - 1, d));
};
const format = d => `${d.getUTCFullYear()}-${pad(d.getUTCMonth() + 1)}-${pad(d.getUTCDate())}`;
const addDays = (d, n) => new Date(d.getTime() + n * 86400000);

function noteDate(text) {
  const m = /^#{1,6}\s+(\d{4}-\d{2}-\d{2})\b/m.exec(text);
  return m ? m[1] : null;
}

function firstLine(text, item) {
  const raw = text.slice(item.position.start.offset, item.position.end.offset).split('\n')[0];
  return raw.replace(/^\s*(?:[-*+]|\d+[.)])\s+\[[ xX]\]\s*/, '').trim();
}

sc.operation('run', async ({ date }) => {
  const W = WORDS[String(await sc.app.locale()).toLowerCase().startsWith('ko') ? 'ko' : 'en'];
  const day = date || today();
  if (!/^\d{4}-\d{2}-\d{2}$/.test(day) || Number.isNaN(parse(day).getTime())) throw new Error(`YYYY-MM-DD: ${day}`);
  const d = parse(day);
  const monday = addDays(d, -((d.getUTCDay() + 6) % 7));
  const [from, to, sunday] = [format(monday), format(addDays(monday, 4)), format(addDays(monday, 6))];

  // 그 주 일지들을 날짜 차례로
  const notes = [];
  const { documents } = await sc.invoke('document.list');
  for (const doc of documents) {
    const { text } = await sc.invoke('text.get', { doc: doc.doc });
    const when = noteDate(text);
    if (when && when >= from && when <= sunday) notes.push({ doc: doc.doc, when, text });
  }
  notes.sort((a, b) => (a.when < b.when ? -1 : a.when > b.when ? 1 : 0));

  const done = [];
  const open = [];
  for (const n of notes) {
    const { nodes } = await sc.invoke('lumimd.ast.get', { doc: n.doc, types: ['listItem'] });
    for (const item of nodes.filter(x => x.checked === true || x.checked === false)) {
      const line = firstLine(n.text, item);
      if (!line) continue;
      if (item.checked) {
        if (!done.includes(line)) done.push(line);
      } else if (!open.includes(line)) {
        open.push(line);
      }
    }
  }
  const next = open.filter(t => !done.includes(t));

  const text = [
    `# ${W.title} — ${from} ~ ${to}`,
    '',
    `## ${W.done}`,
    '',
    ...(done.length ? done.map(t => `- ${t}`) : [`- ${W.none}`]),
    '',
    `## ${W.next}`,
    '',
    ...(next.length ? next.map(t => `- [ ] ${t}`) : ['- [ ] ']),
    '',
    `## ${W.notes}`,
    '',
    '- ',
    '',
  ].join('\n');
  const { doc } = await sc.invoke('document.new', { title: `${W.title} ${from}`, text });
  return { doc, from, to, notes: notes.length, done: done.length, next: next.length };
});
