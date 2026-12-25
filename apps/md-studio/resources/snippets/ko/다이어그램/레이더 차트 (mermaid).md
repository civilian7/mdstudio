<!-- lumi:
  summary: 여러 항목의 균형 견주기. radar
  keywords: 레이더 차트 방사형 거미줄 차트 역량 비교 radar chart mermaid 머메이드
  order: 193
-->
```mermaid
radar-beta
  title {{커서}}팀 역량 비교
  axis a["기획"], b["개발"], c["디자인"], d["운영"], e["영업"]
  curve x["팀 A"]{80, 65, 70, 90, 60}
  curve y["팀 B"]{60, 85, 75, 70, 80}
  max 100
  min 0
```