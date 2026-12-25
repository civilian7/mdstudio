<!-- lumi:
  summary: One request and one response
  keywords: API request response http rest json
  order: 550
-->
**Request**

```http
GET /api/items/1 HTTP/1.1
Host: example.com
```

**Response** `200 OK`

```json
{
  "id": 1,
  "name": "{{cursor}}"
}
```
