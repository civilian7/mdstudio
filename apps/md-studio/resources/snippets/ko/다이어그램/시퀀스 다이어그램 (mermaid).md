<!-- lumi:
  summary: 누가 누구에게 무엇을 주고받나
  keywords: 시퀀스 sequence mermaid 머메이드 다이어그램 호출 통신
  order: 120
-->
```mermaid
sequenceDiagram
  participant A as {{커서}}사용자
  participant B as 서버
  participant C as 데이터베이스

  A->>B: 요청
  B->>C: 조회
  C-->>B: 결과
  B-->>A: 응답

  Note over B,C: 실패하면 세 번까지 다시 시도
```
