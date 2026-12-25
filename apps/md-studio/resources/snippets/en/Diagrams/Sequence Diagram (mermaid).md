<!-- lumi:
  summary: Who sends what to whom
  keywords: sequence mermaid diagram call communication
  order: 120
-->
```mermaid
sequenceDiagram
  participant A as {{cursor}}User
  participant B as Server
  participant C as Database

  A->>B: Request
  B->>C: Query
  C-->>B: Result
  B-->>A: Response

  Note over B,C: Retry up to three times on failure
```
