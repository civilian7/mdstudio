/**
 * @name 오늘의 노트
 * @name:en Daily Note
 * @version 1.0.0
 * @author FullBit
 * @group 만들기
 * @permissions document.read document.write text.read
 * @mcp on
 * @param {string:/^\d{4}-\d{2}-\d{2}$/} [date] 날짜 — YYYY-MM-DD. 비우면 오늘
 * @param:en date Date — YYYY-MM-DD. Empty means today
 * @agent Create a new daily note document titled with the date (today unless date is given) and its weekday, with "To do" and "Notes" sections. Unchecked task items (- [ ]) from open notes of earlier dates (documents whose first heading starts with a YYYY-MM-DD date) are carried over into "To do"; those documents are not changed.
 * @description
 * 오늘 날짜 제목과 「할 일」·「메모」 칸이 있는 새 문서를 만듭니다.
 *
 * **사용법** — 실행하면 오늘 노트가 열립니다. 열려 있는 이전 날짜 노트(첫 제목이 `2026-11-12` 꼴인 문서)의 끝나지 않은 체크박스(`- [ ]`)를 「할 일」로 옮겨 옵니다.
 *
 * **한계** — 열려 있는 노트만 봅니다. 이전 노트는 고치지 않으므로 옮긴 항목은 양쪽에 남습니다. 저장 위치는 정하지 않습니다(새 문서).
 * @description:en
 * Creates a new document titled with today's date, with "To do" and "Notes" sections.
 *
 * **Usage** — Run it and today's note opens. Unfinished checkboxes (`- [ ]`) from open notes of earlier dates (documents whose first heading looks like `2026-11-12`) are carried over into "To do".
 *
 * **Limits** — Only open notes are read. Earlier notes are not changed, so carried-over items stay in both places. No save location is chosen (it is a new document).
 */

const WORDS = {
  ko: { days: ['일', '월', '화', '수', '목', '금', '토'], todo: '할 일', notes: '메모' },
  en: { days: ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'], todo: 'To do', notes: 'Notes' },
};

const pad = v => String(v).padStart(2, '0');

// 오늘 날짜(로컬) — YYYY-MM-DD.
function today(d = new Date()) {
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
}

// 요일 번호(0 = 일요일). 시간대와 무관하게 날짜만으로 계산한다.
function weekday(date) {
  const [y, m, d] = date.split('-').map(Number);
  return new Date(Date.UTC(y, m - 1, d)).getUTCDay();
}

// 앱 화면 언어(ko · en). 앱 언어가 한국어가 아니면 영어.
async function language() {
  return String(await sc.app.locale()).toLowerCase().startsWith('ko') ? 'ko' : 'en';
}

// 문서 첫 제목의 날짜(없으면 null).
function noteDate(text) {
  const m = /^#{1,6}\s+(\d{4}-\d{2}-\d{2})\b/m.exec(text);
  return m ? m[1] : null;
}

// 체크박스 항목의 첫 줄(기호를 뗀 글).
function firstLine(text, item) {
  const raw = text.slice(item.position.start.offset, item.position.end.offset).split('\n')[0];
  return raw.replace(/^\s*(?:[-*+]|\d+[.)])\s+\[[ ]\]\s*/, '').trim();
}

sc.operation('run', async ({ date }) => {
  const day = date || today();
  if (!/^\d{4}-\d{2}-\d{2}$/.test(day) || Number.isNaN(weekday(day))) throw new Error(`날짜는 YYYY-MM-DD 꼴로 적으세요: ${day}`);
  const w = WORDS[await language()];

  // 이전 날짜 노트의 끝나지 않은 할 일(같은 글은 한 번만)
  const carried = [];
  const { documents } = await sc.invoke('document.list');
  for (const d of documents) {
    const { text } = await sc.invoke('text.get', { doc: d.doc });
    const when = noteDate(text);
    if (!when || when >= day) continue;
    const { nodes } = await sc.invoke('lumimd.ast.get', { doc: d.doc, types: ['listItem'] });
    for (const item of nodes.filter(n => n.checked === false)) {
      const line = firstLine(text, item);
      if (line && !carried.includes(line)) carried.push(line);
    }
  }

  const todo = carried.length ? carried.map(t => `- [ ] ${t}`) : ['- [ ] '];
  const text = [`# ${day} (${w.days[weekday(day)]})`, '', `## ${w.todo}`, '', ...todo, '', `## ${w.notes}`, '', ''].join('\n');
  const { doc } = await sc.invoke('document.new', { title: day, text });
  return { doc, date: day, carried: carried.length };
});
