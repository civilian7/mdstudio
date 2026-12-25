<!-- lumi:
  summary: 흐름과 갈림길. graph LR
  keywords: 순서도 flowchart mermaid 머메이드 다이어그램 흐름 graph
  order: 110
-->
```mermaid
graph LR
  A[{{커서}}시작] --> B{조건}
  B -->|예| C[처리]
  B -->|아니오| D[다른 처리]
  C --> E[끝]
  D --> E
```
