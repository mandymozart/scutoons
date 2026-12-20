# Atlas — Platform

Read from the sources on 2026-12-20; how a record is written: [README.md](README.md).

## platform.rebuild — Consolidate the satellite services, fewer languages and frameworks
- Kind: architecture
- Decision: parked (2026-11-10, the source's section 7: the architecture stays; a rebuild only if the platform is scaled and its deployment containerized)
- Built: not built
- As of: 2026-11-10
- Work: #476
- Source: [ARCHITECTURE.md](../agents/research/ARCHITECTURE.md)

The map of sections 1–3 is measured from the code and the deploy files and stays useful as a description of that day.

## platform.typeahead.t1 — Address typeahead: the core as wasm in the creator
- Kind: architecture
- Decision: rejected (2026-11-10, the source's section 5: "rejected by the owner")
- Built: not built
- As of: 2026-11-10
- Source: [ARCHITECTURE.md](../agents/research/ARCHITECTURE.md) section 5, route T1

Wasm would answer each keystroke: 3–4 MB for a text field.

## platform.typeahead.t2-t3 — Address typeahead: a baked address book, or the server answers
- Kind: architecture
- Decision: candidate (open on 2026-11-10 by the source's line 1; not re-read since)
- Built: not established
- As of: 2026-11-10
- Source: [ARCHITECTURE.md](../agents/research/ARCHITECTURE.md) section 5, routes T2 and T3
