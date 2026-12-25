<!-- lumi:
  summary: 요청 한 벌과 응답 한 벌
  keywords: API 요청 응답 http rest json
  order: 550
-->
**요청**

```http
GET /api/items/1 HTTP/1.1
Host: example.com
```

**응답** `200 OK`

```json
{
  "id": 1,
  "name": "{{커서}}"
}
```
