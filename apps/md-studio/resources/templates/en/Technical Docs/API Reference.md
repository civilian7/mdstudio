<!-- lumi:
  summary: Endpoint table, request/response examples, error codes
  keywords: api reference rest endpoint specification
  order: 30
-->
# {{cursor}} API

| Item | Details |
| ------- | ------------------------ |
| Version | v1                       |
| Base URL | `https://api.example.com/v1` |
| Authentication | Bearer token      |
| Format  | JSON (UTF-8)             |

## Authentication

```
Authorization: Bearer <token>
```

## Endpoints at a glance

| Method | Path | Description | Auth |
| :----- | ---- | ---- | :--: |
| GET    | `/items` | List | ✓ |
| GET    | `/items/{id}` | Get one | ✓ |
| POST   | `/items` | Create | ✓ |
| DELETE | `/items/{id}` | Delete | ✓ |

---

## GET /items

Returns a list.

### Request

| Name | In | Type | Required | Description |
| ---- | ---- | -- | :--: | ---- |
| `page` | query | int | | Starts at 1. Default 1 |
| `size` | query | int | | Maximum 100. Default 20 |

```http
GET /v1/items?page=1&size=20
Authorization: Bearer <token>
```

### Response

```json
{
  "page": 1,
  "size": 20,
  "total": 137,
  "items": [
    { "id": "it_001", "name": "Name", "createdAt": "2026-09-09T14:32:00Z" }
  ]
}
```

---

## POST /items

### Request

```json
{
  "name": "Name"
}
```

### Response

`201 Created`

```json
{ "id": "it_002", "name": "Name" }
```

---

## Errors

All errors have the same shape.

```json
{
  "error": {
    "code": "INVALID_ARGUMENT",
    "message": "name must not be empty",
    "field": "name"
  }
}
```

| Status | `code` | When |
| ---: | ------ | ---- |
| 400 | `INVALID_ARGUMENT` | A value breaks a rule |
| 401 | `UNAUTHENTICATED` | Token missing or expired |
| 403 | `PERMISSION_DENIED` | Not allowed |
| 404 | `NOT_FOUND` | Resource does not exist |
| 429 | `RATE_LIMITED` | Too many calls |
| 500 | `INTERNAL` | Server error |

## Rate limits

*How many calls per minute, and which headers come back when the limit is exceeded.*

## Revision history

| Version | Date | Author | Changes |
| --- | -------- | ---------- | --------- |
| 0.1 | {{date}} | {{author}} | Initial version |
