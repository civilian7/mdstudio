<!-- lumi:
  summary: 클래스·속성·관계. classDiagram
  keywords: 클래스 다이어그램 classDiagram mermaid 머메이드 UML
  order: 200
-->
```mermaid
classDiagram
  class Document["{{커서}}문서"] {
    +String 제목
    +저장()
  }
  class Section["절"] {
    +String 머리글
  }
  Document "1" *-- "여럿" Section : 담는다
```
