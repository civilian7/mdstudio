<!-- lumi:
  summary: Enter task, owner and due date one per line to get a check box list (repeat example)
  keywords: action items list todo task owner due checklist repeat
  order: 50
-->
{{#each Action items}}
- [ ] {{Task}} — {{Owner}}, {{Due}}
{{/each}}
