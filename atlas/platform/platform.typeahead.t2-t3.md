---
id: platform.typeahead.t2-t3
title: "Address typeahead: a baked address book, or the server answers"
kind: architecture
area: platform
decision: chosen
built: integrated
as_of: 2026-12-21
rank: 66
---

# Address typeahead: a baked address book, or the server answers

- Decision: Astra, 2026-12-21 review under the owner’s delegation: chosen. Use the served book with local matching (#477), not a request per keystroke.
- Built: `server/src/Domain/Addresses/AddressBook.php` serves the book; `creator/src/lib/components/fields/address-field.svelte` matches locally (#477).
- Source: [ARCHITECTURE.md](../../agents/research/ARCHITECTURE.md) section 5, routes T2 and T3
