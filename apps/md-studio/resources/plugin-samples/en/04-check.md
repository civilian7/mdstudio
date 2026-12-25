# New Hire Guide

> Sample document. It contains problems on purpose for the check plugins (Check Document Structure, Check Links in Document, Check Images, Check External Links, Frequent Typos). Open the report and use its line numbers to fix them. This file is saved, so relative path and image checks work.

## Getting started

On your first day read [equipment requests](#equipment-request) and [leave policy](#leave-policy) first. Some links below point to nothing.

- Heading exists: [equipment request](#equipment-request)
- Heading is missing: [security training](#security-training)
- File is missing: [design spec](design/spec.md), [budget sheet](./budget.md#total)
- File exists: [structure guide](02-structure.md), [conversion samples](03-convert.md)
- Link with empty text: [](https://example.com/empty-text)
- Link with empty address: [contact]()

## Equipment request

You get a laptop on your first day. Talk to your manager about the specs you need.

## Equipment request

(Another heading with the same name at the same level.)

### Monitor layout

![Seating plan](images/ok.png)
![Diagram](images/diagram.png)
![](images/ok.png)

The first image exists, the second file is missing and the third has empty alt text. `images/unused.png` is not used by any document (Check Images reports it as unused).

##### Security rules

The heading level jumped from `###` to `#####`.

# Leave policy

(A second level-1 heading.)

You earn 15 days of leave after one year. Half days are split into morning and afternoon.

## External links

Check External Links really connects to the internet. The first address below opens and the second does not (a reserved test domain), so only one should show up in the report.

- Opens: <https://example.com/>
- Does not open: [vanished page](https://example.invalid/missing)

## Frequent typos

「자주 틀리는 표현」 (Frequent Typos) only works on Korean text. Run it first with mode `report`, then with `fix`.

이 서류는 오늘 안에 제출해야 되요. 안되요 라고 하면 곤란하다. 몇일 걸리는지 알려 주면 금새 처리하겠다. 내일은 일찍 올께. 오랫만에 만나서 반가웠다. 웬지 오늘은 일이 잘 풀린다. 어떻해 해야 할지 모르겠다. 왠만하면 오늘 끝내자.

Code is left alone: `되요`, and so are links: [되요](https://example.com/되요).
