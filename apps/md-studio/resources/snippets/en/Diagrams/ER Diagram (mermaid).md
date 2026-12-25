<!-- lumi:
  summary: Relationships between tables. For database design
  keywords: er erd mermaid diagram database db schema relationship
  order: 140
-->
```mermaid
erDiagram
  CUSTOMER ||--o{ ORDER : "places"
  ORDER ||--|{ ORDER_ITEM : "contains"
  PRODUCT ||--o{ ORDER_ITEM : "appears in"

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
