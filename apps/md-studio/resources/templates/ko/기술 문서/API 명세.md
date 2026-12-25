<!-- lumi:
  summary: 엔드포인트 표·요청/응답 예제·오류 코드
  keywords: api 에이피아이 명세 rest endpoint 엔드포인트 reference
  order: 30
-->
# {{커서}} API

| 항목 | 내용 |
| ------- | ------------------------ |
| 판      | v1                       |
| 기준 주소 | `https://api.example.com/v1` |
| 인증    | Bearer 토큰              |
| 형식    | JSON (UTF-8)             |

## 인증

```
Authorization: Bearer <토큰>
```

## 엔드포인트 한눈에

| 메서드 | 경로 | 무엇 | 인증 |
| :----- | ---- | ---- | :--: |
| GET    | `/items` | 목록 | ○ |
| GET    | `/items/{id}` | 하나 | ○ |
| POST   | `/items` | 만들기 | ○ |
| DELETE | `/items/{id}` | 지우기 | ○ |

---

## GET /items

목록을 돌려줍니다.

### 요청

| 이름 | 자리 | 형 | 필수 | 무엇 |
| ---- | ---- | -- | :--: | ---- |
| `page` | 질의 | int | | 1부터. 기본값 1 |
| `size` | 질의 | int | | 최대 100. 기본값 20 |

```http
GET /v1/items?page=1&size=20
Authorization: Bearer <토큰>
```

### 응답

```json
{
  "page": 1,
  "size": 20,
  "total": 137,
  "items": [
    { "id": "it_001", "name": "이름", "createdAt": "2026-09-09T14:32:00Z" }
  ]
}
```

---

## POST /items

### 요청

```json
{
  "name": "이름"
}
```

### 응답

`201 Created`

```json
{ "id": "it_002", "name": "이름" }
```

---

## 오류

오류는 모두 같은 모양입니다.

```json
{
  "error": {
    "code": "INVALID_ARGUMENT",
    "message": "name 은 비울 수 없습니다",
    "field": "name"
  }
}
```

| 상태 | `code` | 언제 |
| ---: | ------ | ---- |
| 400 | `INVALID_ARGUMENT` | 값이 규칙에 맞지 않음 |
| 401 | `UNAUTHENTICATED` | 토큰이 없거나 만료 |
| 403 | `PERMISSION_DENIED` | 권한 없음 |
| 404 | `NOT_FOUND` | 없는 자원 |
| 429 | `RATE_LIMITED` | 호출이 너무 잦음 |
| 500 | `INTERNAL` | 서버 잘못 |

## 호출 제한

*분당 몇 회인지, 넘으면 어떤 헤더가 오는지.*

## 개정 이력

| 판 | 일자 | 작성자 | 변경 내용 |
| --- | -------- | ---------- | --------- |
| 0.1 | {{날짜}} | {{작성자}} | 최초 작성 |
