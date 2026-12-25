<!-- lumi:
  summary: A quotation whose item table repeats (enter the items one per line in the values window)
  keywords: quotation quote estimate items repeat
  order: 40
-->
# Quotation — {{Client}}

- Date: {{date}}
- Contact: {{author}}{{#if email}} ({{email}}){{/if}}
- Valid until: {{Valid until}}

| No. | Item | Qty | Unit price | Amount |
| --: | ---- | --: | ---------: | -----: |
{{#each Items}}
| {{@number}} | {{Item}} | {{Qty}} | {{Unit price}} | {{Amount}} |
{{/each}}

**Total: {{Total}}**
{{#if Notes}}

## Notes

{{Notes}}
{{/if}}
