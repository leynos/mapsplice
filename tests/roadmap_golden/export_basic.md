# Preamble excluded

## 1. Planning

Idea: Keep Markdown canonical (snake_case stays literal).

See:

- mapsplice-design.md

| Item | Note |
| ---- | ---- |
| A    | B    |

### 1.1. Export the roadmap

Can tools read this roadmap reliably?

- [ ] 1.1.1. Emit **stable** JSON (pretty). Requires 1.1.2.
  - [x] Compare the export without writing files.
    - Preserve nested detail order.
- [x] 1.1.2. Verify the export drift.
