---
slug: editor-sign-in
title: Sign in to the deck editor
summary: The editor reads and saves your drafts
status: current
checked: 2026-12-20
who: sound, performer
where: editor
often: 1
---

## Facts

- The editor signs in by itself: it asks the server for a code and waits for you to approve it.
- The approval page is "Account" → "Decks" on scutoons.com – only creator accounts can approve.
- A restart within the hour keeps the sign-in: the token stays in the editor's cache.

## Steps

1. Open the editor. While it asks, the bar shows "signing in …"; then it shows "sign in: approve code …" beside the account icon, which turns red.
2. On scutoons.com open "Account" → "Decks" and approve the code the bar shows.
3. The account icon turns ink once the server approves the editor – click it to see the sign-in line again.
4. Signed in, the editor reads and saves your drafts; publishing stays in the creator.

## You are done when

The account icon is ink and no "sign in" line stands in the bar.

## If it doesn't work

- "signed out – …" in the bar: the server did not answer. The editor retries by itself; check your network, or click the red account icon to see the reason again.
- "Approve the code shown on Account at …": a code still waits – approve it, or click the icon to read it.
