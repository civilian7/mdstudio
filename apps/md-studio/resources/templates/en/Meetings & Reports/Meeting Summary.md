<!-- lumi:
  summary: A meeting summary built from attendees, agenda items and action items entered one per line (repeat and condition example)
  keywords: meeting summary recap attendees agenda decisions action items repeat
  order: 50
-->
# {{Meeting}} Summary

- When: {{date}} ({{weekday}})
- Attendees: {{#each Attendees}}{{this}}{{#unless @last}}, {{/unless}}{{else}}(not recorded){{/each}}
- Notes by: {{author}}

## Agenda and Outcomes

| No. | Topic | Outcome |
| --: | ----- | ------- |
{{#each Agenda}}
| {{@number}} | {{Topic}} | {{Outcome}} |
{{/each}}

## Action Items

{{#each Action items}}
- [ ] {{Task}} — {{Owner}}, {{Due}}
{{else}}
- No action items were set.
{{/each}}
{{#if Next meeting}}

## Next Meeting

{{Next meeting}}
{{/if}}
