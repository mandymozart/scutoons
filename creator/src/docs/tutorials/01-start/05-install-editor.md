---
slug: install-editor
title: Install the deck editor on a Mac
summary: The beta app on an Apple silicon Mac, from Terminal
status: baseline
who: sound, performer
where: editor, deck
often: 1
---

## Facts

- The beta app is "SCUTOONS Deck.app": the deck and the editor in one app, ad-hoc signed. It runs on Apple silicon (M1 or newer) with macOS 13 or newer.
- Your lead sends the download link: the app is not in a store and not on a public page.

## Before you begin

- The link for "scutoons-deck-mac.zip" from your lead
- Terminal open (Applications → Utilities)

## Steps

1. Paste the three lines your lead sent into Terminal and press Return. They download "scutoons-deck-mac.zip", unpack it into "Applications" and open the app.
2. Use Terminal, not a browser: a browser download makes macOS block the app.
3. macOS may ask once to allow devices on your local network – allow it. It asks again after each update.
4. The app opens the deck's stage. Press fn+F9 to switch into the editor (the F keys need fn on a MacBook).

## You are done when

The deck editor is open: its bar shows "Scene · Rigging · Show · Story".

## If it doesn't work

- "damaged or from an unknown developer": paste `xattr -dr com.apple.quarantine "/Applications/SCUTOONS Deck.app"` in Terminal, then open the app again.
- A report helps most with the build number: it stands top right in the deck.
- Broken once more? Send the newest files under `~/Library/Logs/SCUTOONS` and `~/Library/Logs/DiagnosticReports` with two lines on what you did.
