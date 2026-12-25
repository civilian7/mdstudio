<!-- lumi:
  summary: States and the transitions between them
  keywords: state mermaid diagram state machine fsm
  order: 130
-->
```mermaid
stateDiagram-v2
  [*] --> Idle
  Idle --> Processing: Start
  Processing --> Done: Success
  Processing --> Failed: Error
  Failed --> Idle: Retry
  Done --> [*]
```
