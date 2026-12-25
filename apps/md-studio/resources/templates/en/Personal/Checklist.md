<!-- lumi:
  summary: A checklist that turns items entered one per line into check boxes; the due date appears only when given (repeat example)
  keywords: checklist check list packing todo items repeat
  order: 50
-->
# {{Title}}

{{#if Due}}
Due: {{Due}}

{{/if}}
{{#each Items}}
- [ ] {{this}}
{{/each}}
