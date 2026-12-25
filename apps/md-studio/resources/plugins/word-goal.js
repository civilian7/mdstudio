/**
 * @name 목표 글자 수
 * @name:en Word Goal
 * @version 1.0.0
 * @author FullBit
 * @group 예제
 * @permissions document.read text.read ui.status
 * @mcp on
 * @param {integer} [goal] 목표 글자 수 — 적으면 이 문서의 목표로 기억합니다. 비우면 기억해 둔 목표(없으면 2,000자)
 * @param {integer} [doc] 문서 — Document id. Omit for the active document.
 * @param:en goal Character goal — When given, it is remembered as this document's goal. Empty means the remembered goal (2,000 characters if none)
 * @param:en doc Document — Document id. Omit for the active document.
 * @agent Show the character count of a document against a goal in the status bar, e.g. "1,234 / 2,000 (61%)". The goal is remembered per document with plugin storage; pass goal to set it. Code blocks and front matter are not counted. Read-only.
 * @description
 * 문서의 글자 수를 목표와 견주어 상태 표시줄에 「글자 1,234 / 2,000 (61%)」로 보여 줍니다. 목표는 문서마다 기억합니다.
 *
 * **사용법** — 처음에는 목표 글자 수를 적고 실행합니다. 다음부터는 비워 두고 실행하면 기억해 둔 목표로 다시 셉니다(단축키 칸에 묶어 두면 편합니다).
 * 목표에 닿으면 알림을 띄웁니다.
 *
 * **한계** — 실행할 때만 갱신됩니다(입력할 때마다 저절로 바뀌지 않습니다). 글자 수는 줄바꿈을 뺀 공백 포함 글자이고 코드 블록·앞맺음은
 * 세지 않습니다. 이 플러그인은 **호스트 API 예제**입니다 — `sc.storage`(실행 사이에 값 기억)와 `sc.status`(상태 표시줄 칸)를 보여 줍니다.
 * @description:en
 * Shows the document's character count against a goal in the status bar, such as 「글자 1,234 / 2,000 (61%)」. The goal is remembered per document.
 *
 * **Usage** — The first time, enter the goal and run. After that, run with the field empty to count again against the remembered goal (binding it to a shortcut slot is handy).
 * A notification appears when the goal is reached.
 *
 * **Limits** — It updates only when run (not on every keystroke). The count is characters including spaces, without line breaks; code blocks and front matter are not
 * counted. This plugin is a **host API example** — it shows `sc.storage` (keeping values between runs) and `sc.status` (a status bar item).
 */

const DEFAULT_GOAL = 2000;

const n = v => String(v).replace(/\B(?=(\d{3})+(?!\d))/g, ',');

// 세지 않을 부분(코드 블록·앞맺음)을 뺀 글.
function prose(text, nodes) {
  let out = '';
  let last = 0;
  for (const node of nodes) {
    out += text.slice(last, node.position.start.offset);
    last = node.position.end.offset;
  }
  return out + text.slice(last);
}

sc.operation('run', async ({ goal, doc }) => {
  const ko = String(await sc.app.locale()).toLowerCase().startsWith('ko');
  const info = await sc.invoke('document.get', { doc });
  const { text } = await sc.invoke('text.get', { doc: info.doc });
  const { nodes } = await sc.invoke('lumimd.ast.get', { doc: info.doc, types: ['code', 'yaml', 'toml'] });

  // 문서마다 목표 하나(저장소 키는 파일 경로 — 저장하지 않은 문서는 제목)
  const key = `goal:${info.path || info.title}`.slice(-128);
  let target = Number(goal) > 0 ? Math.floor(Number(goal)) : 0;
  if (target) await sc.storage.set(key, target);
  else target = Number(await sc.storage.get(key, DEFAULT_GOAL)) || DEFAULT_GOAL;

  const chars = [...prose(text, nodes).replace(/\n/g, '')].length;
  const percent = Math.floor((chars * 100) / target);
  const label = ko ? `글자 ${n(chars)} / ${n(target)} (${percent}%)` : `${n(chars)} / ${n(target)} chars (${percent}%)`;
  const tip = ko ? `${info.title} — 목표 글자 수(다시 실행하면 갱신됩니다)` : `${info.title} — character goal (run again to update)`;
  await sc.status.set(label, tip);
  if (percent >= 100) await sc.notify(ko ? `목표 글자 수 ${n(target)}자에 닿았습니다.` : `Reached the goal of ${n(target)} characters.`, 'success');
  return { chars, goal: target, percent, remembered: !(Number(goal) > 0) };
});
