/**
 * @name README 뼈대
 * @name:en README Skeleton
 * @version 1.0.0
 * @author FullBit
 * @group 만들기
 * @permissions document.write
 * @mcp on
 * @param {string} [name] 프로젝트 이름
 * @param {string} [summary] 한 줄 소개
 * @param:en name Project name
 * @param:en summary One-line summary
 * @agent Create a new README document skeleton for a project: title, one-line summary, and sections for introduction, installation, usage, configuration, contributing and license with placeholder text and example code blocks. Labels follow the app language.
 * @description
 * 프로젝트 이름과 한 줄 소개, 「소개 · 설치 · 사용법 · 설정 · 기여 · 라이선스」 칸이 있는 README 새 문서를 만듭니다.
 *
 * **사용법** — 실행하고 프로젝트 이름과 한 줄 소개를 입력합니다(비워도 됩니다). 칸마다 들어갈 내용을 안내 글로 적어 두었으니 바꿔 쓰면 됩니다.
 *
 * **한계** — 새 문서만 만듭니다. 프로젝트 폴더를 읽어 설치 명령·라이선스를 알아내지는 않습니다.
 * @description:en
 * Creates a new README document with the project name, a one-line summary and sections for introduction, installation, usage, configuration, contributing and license.
 *
 * **Usage** — Run it and enter the project name and a one-line summary (both may be empty). Each section has guidance text about what goes there, so just replace it.
 *
 * **Limits** — It only creates a new document. It does not read the project folder to find install commands or the license.
 */

const WORDS = {
  ko: {
    name: '프로젝트 이름',
    summary: '이 프로젝트가 하는 일을 한 줄로 적습니다.',
    sections: [
      ['소개', ['무엇을 위한 프로젝트인지, 누가 쓰는지, 주요 기능은 무엇인지 적습니다.', '', '- 기능 1', '- 기능 2']],
      ['설치', ['필요한 것(운영 체제·런타임 판)과 설치 순서를 적습니다.', '', '```sh', '# 설치 명령', '```']],
      ['사용법', ['가장 흔한 사용 예를 적습니다.', '', '```sh', '# 실행 예', '```']],
      ['설정', ['설정 파일 위치와 주요 항목을 표로 정리합니다.', '', '| 항목 | 기본값 | 설명 |', '| --- | --- | --- |', '|  |  |  |']],
      ['기여', ['버그 신고·기능 제안·코드 기여 방법을 적습니다.']],
      ['라이선스', ['라이선스 이름과 파일(LICENSE)을 적습니다.']],
    ],
  },
  en: {
    name: 'Project name',
    summary: 'Describe what this project does in one line.',
    sections: [
      ['Introduction', ['What the project is for, who uses it and its main features.', '', '- Feature 1', '- Feature 2']],
      ['Installation', ['Requirements (OS, runtime versions) and installation steps.', '', '```sh', '# install command', '```']],
      ['Usage', ['The most common usage example.', '', '```sh', '# run example', '```']],
      ['Configuration', ['Where the configuration lives and its main settings.', '', '| Setting | Default | Description |', '| --- | --- | --- |', '|  |  |  |']],
      ['Contributing', ['How to report bugs, suggest features and contribute code.']],
      ['License', ['The license name and file (LICENSE).']],
    ],
  },
};

sc.operation('run', async ({ name, summary }) => {
  const W = WORDS[String(await sc.app.locale()).toLowerCase().startsWith('ko') ? 'ko' : 'en'];
  const title = String(name || '').trim() || W.name;
  const lines = [`# ${title}`, '', String(summary || '').trim() || W.summary, ''];
  for (const [head, body] of W.sections) lines.push(`## ${head}`, '', ...body, '');
  const { doc } = await sc.invoke('document.new', { title: 'README', text: lines.join('\n') });
  return { doc, name: title, sections: W.sections.length };
});
