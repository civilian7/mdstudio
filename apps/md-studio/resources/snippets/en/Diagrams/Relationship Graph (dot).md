<!-- lumi:
  summary: Dependencies. Graphviz DOT
  keywords: dot graphviz relationship dependency graph
  order: 160
-->
```dot
digraph G {
  rankdir=LR;
  node [shape=box];

  "{{cursor}}" -> "Library";
  "Library" -> "Runtime";
  "App" -> "Settings";
}
```
