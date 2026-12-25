<!-- lumi:
  summary: Paste rows of three cells copied from Excel to get a table (row repeat example)
  keywords: table paste excel rows repeat
  order: 100
-->
| Item | Details | Notes |
| ---- | ------- | ----- |
{{#each Rows}}
| {{Item}} | {{Details}} | {{Notes}} |
{{/each}}
