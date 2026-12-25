<!-- lumi:
  summary: Classes, members, relations. classDiagram
  keywords: class diagram classDiagram mermaid UML
  order: 200
-->
```mermaid
classDiagram
  class Document["{{cursor}}Document"] {
    +String title
    +save()
  }
  class Section {
    +String heading
  }
  Document "1" *-- "many" Section : contains
```
