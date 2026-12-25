/**
 * @name 회의록
 * @name:en Meeting Note
 * @version 1.0.0
 * @author FullBit
 * @group 만들기
 * @permissions document.write
 * @mcp on
 * @param {string} [title] 회의 이름 — 비우면 「회의록」
 * @param {string:/^\d{4}-\d{2}-\d{2}$/} [date] 날짜 — YYYY-MM-DD. 비우면 오늘
 * @param {string[]} [attendees] 참석자 — 쉼표로 나눠 적습니다
 * @param:en title Meeting name — Empty means 「회의록」 (Meeting notes on an English screen)
 * @param:en date Date — YYYY-MM-DD. Empty means today
 * @param:en attendees Attendees — Separate with commas
 * @agent Create a new meeting notes document with the meeting name, date (today unless given) and weekday, attendees, and sections for agenda, discussion, decisions and an action items table (task, owner, due date). Labels follow the app language.
 * @description
 * 날짜·참석자 칸과 「안건 · 논의 · 결정 사항 · 할 일(담당·기한 표)」 칸이 있는 회의록 새 문서를 만듭니다.
 *
 * **사용법** — 실행하고 회의 이름·날짜·참석자를 입력합니다(모두 비워도 됩니다). 날짜를 비우면 오늘, 참석자는 쉼표로 나눠 적습니다.
 *
 * **한계** — 새 문서만 만듭니다(저장 위치·파일 이름은 저장할 때 정합니다). 일정 앱·메일과 연결하지 않습니다.
 * @description:en
 * Creates a new meeting notes document with date and attendees fields and sections for agenda, discussion, decisions and action items (a table with owner and due date).
 *
 * **Usage** — Run it and enter the meeting name, date and attendees (all may be left empty). An empty date means today; separate attendees with commas.
 *
 * **Limits** — It only creates a new document (the location and file name are chosen when you save). It is not connected to calendar apps or mail.
 */

const WORDS = {
  ko: {
    days: ['일', '월', '화', '수', '목', '금', '토'],
    title: '회의록',
    when: '일시',
    who: '참석자',
    writer: '작성자',
    agenda: '안건',
    discussion: '논의',
    decisions: '결정 사항',
    actions: '할 일',
    cols: ['할 일', '담당', '기한'],
  },
  en: {
    days: ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'],
    title: 'Meeting notes',
    when: 'Date',
    who: 'Attendees',
    writer: 'Notes by',
    agenda: 'Agenda',
    discussion: 'Discussion',
    decisions: 'Decisions',
    actions: 'Action items',
    cols: ['Task', 'Owner', 'Due'],
  },
};

const pad = v => String(v).padStart(2, '0');
const today = (d = new Date()) => `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;

function weekday(date) {
  const [y, m, d] = date.split('-').map(Number);
  return new Date(Date.UTC(y, m - 1, d)).getUTCDay();
}

sc.operation('run', async ({ title, date, attendees }) => {
  const W = WORDS[String(await sc.app.locale()).toLowerCase().startsWith('ko') ? 'ko' : 'en'];
  const day = date || today();
  if (!/^\d{4}-\d{2}-\d{2}$/.test(day) || Number.isNaN(weekday(day))) throw new Error(`YYYY-MM-DD: ${day}`);
  const name = String(title || '').trim() || W.title;
  const people = (Array.isArray(attendees) ? attendees : String(attendees || '').split(','))
    .map(s => String(s).trim())
    .filter(Boolean);
  const text = [
    `# ${name} — ${day}`,
    '',
    `- ${W.when}: ${day} (${W.days[weekday(day)]})`,
    `- ${W.who}: ${people.join(', ')}`,
    `- ${W.writer}: `,
    '',
    `## ${W.agenda}`,
    '',
    '1. ',
    '',
    `## ${W.discussion}`,
    '',
    '- ',
    '',
    `## ${W.decisions}`,
    '',
    '- ',
    '',
    `## ${W.actions}`,
    '',
    `| ${W.cols.join(' | ')} |`,
    '| --- | --- | --- |',
    '|  |  |  |',
    '',
  ].join('\n');
  const { doc } = await sc.invoke('document.new', { title: `${name} ${day}`, text });
  return { doc, date: day, attendees: people.length };
});
