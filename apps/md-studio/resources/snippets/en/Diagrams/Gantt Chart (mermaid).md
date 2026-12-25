<!-- lumi:
  summary: A schedule. Sections, milestones, dependencies
  keywords: gantt mermaid schedule timeline chart plan
  order: 150
-->
```mermaid
gantt
  title {{cursor}}
  dateFormat YYYY-MM-DD
  axisFormat %m/%d

  section Prepare
  Research  :done,   a1, 2026-09-01, 5d
  Design    :active, a2, 2026-09-08, 5d

  section Build
  Implement :        a3, after a2, 10d
  Test      :        a4, after a3, 5d

  section Release
  Release   :milestone, m1, 2026-10-01, 0d
```
