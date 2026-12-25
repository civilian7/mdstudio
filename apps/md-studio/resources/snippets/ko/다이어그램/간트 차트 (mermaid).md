<!-- lumi:
  summary: 일정. 구간·마일스톤·의존
  keywords: 간트 gantt mermaid 머메이드 일정 스케줄 차트
  order: 150
-->
```mermaid
gantt
  title {{커서}}
  dateFormat YYYY-MM-DD
  axisFormat %m/%d

  section 준비
  조사      :done,   a1, 2026-09-01, 5d
  설계      :active, a2, 2026-09-08, 5d

  section 만들기
  구현      :        a3, after a2, 10d
  시험      :        a4, after a3, 5d

  section 배포
  배포      :milestone, m1, 2026-10-01, 0d
```
