<!-- lumi:
  summary: Flow and branches. graph LR
  keywords: flowchart mermaid diagram flow graph
  order: 110
-->
```mermaid
graph LR
  A[{{cursor}}Start] --> B{Condition}
  B -->|Yes| C[Process]
  B -->|No| D[Other process]
  C --> E[End]
  D --> E
```
