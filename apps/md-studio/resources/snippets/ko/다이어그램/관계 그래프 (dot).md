<!-- lumi:
  summary: 의존 관계. Graphviz DOT
  keywords: dot graphviz 그래프비즈 관계 의존 dependency 그래프
  order: 160
-->
```dot
digraph G {
  rankdir=LR;
  node [shape=box];

  "{{커서}}" -> "라이브러리";
  "라이브러리" -> "런타임";
  "앱" -> "설정";
}
```
