<!-- lumi:
  summary: A travel request whose schedule table is filled one line per entry; companions and notes appear only when given (repeat and condition example)
  keywords: travel request business trip schedule companions repeat
  order: 60
-->
# Travel Request — {{Destination}}

| Item | Details |
| ---- | ------- |
| Requested by | {{author}} |
| Request date | {{date}} |
| Period | {{Period}} |
| Purpose | {{Purpose}} |
| Companions | {{#each Companions}}{{this}}{{#unless @last}}, {{/unless}}{{else}}None{{/each}} |

## Schedule

| Day | Time | Place | Activity |
| --- | ---- | ----- | -------- |
{{#each Schedule}}
| {{Day}} | {{Hour}} | {{Place}} | {{Activity}} |
{{/each}}

## Estimated Cost

**Total: {{Estimated cost}}**
{{#if Notes}}

## Notes

{{Notes}}
{{/if}}
