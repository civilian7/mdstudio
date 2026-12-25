<!-- lumi:
  summary: 표와 표 사이의 관계. DB 설계용
  keywords: er erd mermaid 머메이드 다이어그램 데이터베이스 db 스키마 관계
  order: 140
-->
```mermaid
erDiagram
  CUSTOMER ||--o{ ORDER : "주문한다"
  ORDER ||--|{ ORDER_ITEM : "담는다"
  PRODUCT ||--o{ ORDER_ITEM : "들어간다"

  CUSTOMER {
    string id PK
    string name
    string email
  }
  ORDER {
    string id PK
    string customer_id FK
    date   ordered_at
  }
  ORDER_ITEM {
    string order_id FK
    string product_id FK
    int    qty
  }
  PRODUCT {
    string id PK
    string name
    int    price
  }
```
