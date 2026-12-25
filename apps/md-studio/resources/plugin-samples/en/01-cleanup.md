# Q4 Service Operations Review   

> Sample document. It is messy on purpose so you can try the tidy and format plugins (Tidy Whitespace, Renumber Lists, Table Align, Hangul-Latin Spacing, Punctuation and Full-width Tidy, Sort Lines and Remove Duplicates). Run one, then press Ctrl+Z and try another.



## 1. Overview   

We shipped the release and finished the rollback drill together.    
The batch jobs on Windows still need a retry, but the API integration went smoothly.
Chris (infrastructure) and Dana (development) lead the review and share the results on Friday.




The Korean sentences below are for the 「한영 사이 띄어쓰기」 (Hangul-Latin Spacing) plugin, which only works on Korean text. Run it with nothing selected.

이번Release 에서는 서버Rollback 절차와 Docker이미지 정리를 함께 진행했다.
API를 통한 연동은 문제가 없었고, Windows에서 돌리는 배치 작업만 재시도가 필요했다.

## 2. Issue order

The numbers below are out of order. Run Renumber Lists.

1. Restart the log collector
1. Tune the disk usage alert
3. Change the batch retry policy
   1. Maximum of 3 retries
   5. Retry interval of 30 seconds
7. Share the review results
7. Confirm follow-up dates

## 3. Metrics summary

Run Table Align with the caret in the table (or turn on "all tables").

|Item|This quarter|Last quarter|Change|
|:--|--:|:-:|---|
|Uptime|99.95%|99.90%|+0.05pt|
|Average response time (ms)|182|240|-58|
| Incidents | 2 | 5 |
|Deployments|41|37|+4|

## 4. Notation cleanup

Full-width characters and mixed quotes are in the paragraph below. Select it and run Punctuation and Full-width Tidy.

Ｖｅｒｓｉｏｎ １．２ and later use port ８０８０！
＂Straight quotes＂ and “curly quotes” are mixed, and so are 'single' and ‘single’.
The ellipsis appears as ... and as … in the same text.
Some words use an ideographic space　between　them.

## 5. Servers to check

Select the lines below with the mouse and run Sort Lines and Remove Duplicates (duplicates collapse and numbers sort by value).

web-10
web-2
db-primary
web-1
cache-01
db-replica
web-2
web-10
cache-01
Web-1

## 6. Closing

There are several blank lines after this paragraph too.



