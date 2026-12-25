<!-- lumi:
  summary: 상태와 그 사이의 옮겨 감
  keywords: 상태 state mermaid 머메이드 다이어그램 상태 기계 fsm
  order: 130
-->
```mermaid
stateDiagram-v2
  [*] --> 대기
  대기 --> 처리중: 시작
  처리중 --> 완료: 성공
  처리중 --> 실패: 오류
  실패 --> 대기: 다시 시도
  완료 --> [*]
```
