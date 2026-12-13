# API – accounts, codes, items, content, admin

The shared contract (concept, catalog format, every request/response) is `agents/ITEMS.md` in the monorepo – including
"Backend implementation notes" and the "Admin API" section. It must not change without updating that file. This page
describes how the server implements it. Setup: [../README.md](../README.md); code structure:
[ARCHITECTURE.md](ARCHITECTURE.md); settings: [CONFIGURATION.md](CONFIGURATION.md).

Email login (a port of osct `Auth/LoginMail/Mailer/Smtp/Progress`; mails go through the email module, see "Emails" below): a login request mails a 6-digit one-time code and a
magic link; confirming either creates the account (first time, with the `member` role and the starter items) and returns
a session token (Bearer) – and, for the SCUTOONS apps, the same session as the HttpOnly cookie `scutoons_sid`: one
sign-in for every app (see "Single sign-on"). Tokens and codes are only stored as hashes. **New accounts only with a signup code** (a
SCUTOONS product or a promo code) – see "Signup rule".

## Hosts

Base `https://api.scutoons.com/api`. `https://qr.scutoons.com/api` is NOT an alias any more: the qr app's `PROXY_FULL_API`
(the old viewer's transition) is off since 2026-10-05 – only the paths below are proxied there.
Locally `http://localhost:9000/api` (`VITE_API_URL`; the qr app on :9001). Public on qr forever (qr app): `/?c=`,
`/verify.html`, and – proxied – `/api/validate/`, `/api/keys/keys.php`. The qr app is a **trusted proxy**: with
`X-Scutoons-Proxy-Secret` = `QR_PROXY_SECRET` the API takes the client IP / device id from `X-Scutoons-Client-Ip` /
`X-Scutoons-Device-Id` (rate limits, statistics); without the secret those headers are ignored.

## Endpoints (base `/api`)

| Method | Path | Auth | Notes |
|---|---|---|---|
| GET | `/health/` | – | `{ status, db, version, git_sha, built_at }` (`composer.json` version, deploy's `version.json`; locally `git_sha: "dev"`) |
| GET | `/items/` | – | item catalog `{ version, slots, items, recipes, albums, stats }` (tables `catalog_items` / `_recipes` / `_albums`; `slots` / `stats` from code – see "Catalog"); any origin (`*`), cached 5 min |
| GET | `/items/<id>/score/<musicxml\|pdf>[?part=<name>]` | – / session | `{ url, expires }` – a short-lived signed URL of a score's file or of one of its parts (`Domain\Catalog\ProtectedFiles`, `no-store`); the PDF only for a signed-in owner (`401`, `403 not_owner`); the MusicXML's answer also carries `collage: { pieces }` placed on that score / part, a piece that names a custom collage preset baked with the published `colorations` (its drawn `style`, no `preset` – agents/research/COLLAGE.md §12.3) · `404 unknown_item\|no_score\|no_part\|no_file` |
| GET | `/editions/` (`?toon=`), `/toons/` | – | public lists (tables `catalog_editions`, `toons`) |
| GET | `/products/` | – | shop catalog (`{ version:2, currency, checked_at, source, products:[…] }`, type `ProductCatalog` in `@scutoons/content`; table `catalog_products` + meta `products`, the shape of the old `config/products.json`); any origin (`*`), cached 5 min; other methods 405 |
| GET | `/products/featured/` | – | the landing page's editions (`[{ product, variant? }]`, table `catalog_featured`, chosen in the admin app: `/admin/featured`); same headers but `max-age=60` |
| GET | `/stockists/?product=&country=` | – | the public "Where to buy" list (scutoons.com/stores): the Embassy's listed stores (`store`, `record_shop`) carrying ≥ 1 product, public fields only → `{ stores: [{ id, name, type, independent, city, country, address, website, opening, carries: [product id] }], products: { <product id>: <stores> }, countries: [ISO] }` (independent first, then country, city, name; `products` / `countries` over all listed stores, unfiltered) · any origin (`*`), `max-age=300` + ETag (304), 600 requests / IP / hour · `400 invalid_country\|invalid_product` – see "Embassy" → "Stores" |
| POST | `/auth/request/` | – | `{ email, code?, item_id?, variant?, locale?, marketing_opt_in?, dispute? }` → `{ status:"sent", expires_at }` (always; new accounts only with a signup code). `dispute: true` + a product code registered to someone else = an account to file an ownership claim (nothing claimed; `/auth/verify/` answers `dispute: true`; `503 not_available` before migration `2026-10-02-ownership-signup`) |
| POST | `/auth/verify/` | – | `{ email, otp }` or `{ token }` (+ `marketing_opt_in?`) → session + claims the request's code if claimable · `403 signup_code_required`; from an `ALLOWED_ORIGINS` app also the session cookie. `token` is also a newsletter's sign-in link (`?signin=`, #65): single use, NEWSLETTER_SIGNIN_DAYS; its `422 choose_item` carries the `code` |
| POST | `/auth/logout/` | session | `{ all?: true }` → ends this session (= every app; `all`: every session of the account) and clears the cookie |
| GET | `/auth/session/` | optional | `{ status, user \| null, via: "cookie" \| "bearer" \| null }` – who is signed in; renews the cookie |
| POST | `/auth/session/` | Bearer | the same session as the cookie (an app moves its stored token once) → `{ status, user, via: "cookie" }` · `400 bearer_required` · `403 csrf_rejected` |
| GET | `/me/` | session | `{ user, access, memberships, inventory, avatar, stats, effects, received }` – `received` = gifts / codes moved here not seen yet (`[{ id, kind: gift\|claim\|admin, item_id, variant, qty, code, from (the giver's email, gifts only), created_at }]`; `[]` before the ownership migration) – `user: { id, email, created_at, roles, marketing_opt_in, hide_sensitive, media_quality }`, `access: { permissions, unlocked, expires_at, codes, signup_code, access_token? }` (owned codes + the valid signup code) |
| PUT | `/me/` | session | `{ marketing_opt_in?: bool, hide_sensitive?: bool, media_quality?: "auto"\|"low"\|"medium"\|"high" }` (at least one) → `{ status, user, avatar }` · `400 invalid_body`. `media_quality` = "Media quality" (default `auto`, agents/DESIGN.md "Media quality"; the reader picks the video file per level). `hide_sensitive` = "Hide sensitive content" (default `true`, agents/ITEMS.md "Sensitive content"; it blurs and mutes slices marked sensitive) |
| GET/POST | `/access/` | optional | `{ code }` / `?c=` → device access: `type, expires_at, permissions, claimable, signup, claimed, claimed_by_me?, access_token?` (never the owner); per-IP limit; logs `access`; send `X-Device-Id` |
| GET | `/code/?c=CODE` | optional | items/options/edition, `claimable`, `signup` of a code, `claimed_by_me` when signed in; per-IP limit (`&scan=1` from the qr app: logs a `scan`, own per-IP scan limit – see "Rate limits") |
| POST | `/inventory/claim/` | Bearer | `{ code, item_id?, variant? }` |
| POST | `/inventory/craft/` | Bearer | `{ recipe_id }` |
| POST | `/inventory/grant/` | Bearer | `{ item_id, source:"story"\|"scan", ref?, respawn?, visit? }` – `respawn` (a placed item that reappears, `Domain\Catalog\ItemRespawn`): checked against the item's range, the server appends the period to the ref (`@m<minutes>:<bucket>` / `@v:<visit>`) · `422 respawn_out_of_range\|respawn_not_allowed`, `400 invalid_respawn\|visit_required\|ref_required` |
| POST | `/inventory/import/` | Bearer | `{ items:[{ item_id, qty }] }` |
| POST | `/inventory/gift/` | session | `{ entry_id \| item_id (+ variant), qty?, to: email }` → `{ status, gift: { item_id, variant, qty, code, to, transfer_id }, inventory }` – a code-bound piece moves its whole code · `400 invalid_email\|self_gift\|invalid_qty\|invalid_entry` · `403 not_giftable` · `404 recipient_not_found\|not_found` · `409 worn\|cooldown { retry_after }\|max_reached { max }` · `422 missing` · `429 daily_limit\|rate_limited` · `503 not_available` (see "Ownership, claims, gifting") |
| POST | `/inventory/received/seen/` | session | `{ ids? }` → `{ status, seen }` – marks `/me/ received` notices seen (all without ids) |
| POST | `/claims/` | session | `{ code, statement }` → `201 { status, claim }` – "This is mine" on a code registered to someone else · `400 statement_required\|invalid_code` · `404` · `409 not_registered\|already_yours\|claim_open { claim }` · `422 not_claimable` · `429 rate_limited` |
| GET | `/claims/` | session | `{ status, items: [claim] }` my claims, newest first – `claim = { id, code, status: open\|transferred\|rejected\|withdrawn, statement, files: [{ id, name, type, size }], created_at, decided_at }` (never the owner) |
| POST | `/claims/{id}/files?name=` | session | the raw file as the body (JPEG, PNG, WebP or PDF – checked by its first bytes) → `{ status, claim }` · `400 empty_file` · `409 claim_closed\|too_many_files` · `413 file_too_large` · `415 unsupported_type` |
| POST | `/claims/{id}/withdraw` | session | → `{ status, claim }` · `409 claim_closed` |
| GET/PUT | `/avatar/` | Bearer | GET → `{ status, avatar: { slots, body, unlocked } }`; PUT `{ slots?:{ <slot instance id>: entryId\|null }, body?: { character, look }\|null }` (at least one) – `body` must be unlocked and have an A-pose image (`422 locked\|no_apose`, `400 invalid_body`); the removed `naked` look (and any look still marked `sensitive: true` in the registry) is ignored – a body stored with it reads as the character's default look; every slot may be empty; `slots` are keyed by the **slot instances** of the current body (the A-pose look's `slots` in the registry, e.g. `torso-left`/`torso-right` on a duo; a body without slots = one per catalog type, id = type) and GET lists every instance (`null` = empty); `422 invalid_slot` (not an instance of this body, + `slots`) / `wrong_slot` (item type ≠ instance type, + `slot_type`); on a body switch worn items keep the same instance id, else move to the first free instance of their type, else come off; `unlocked` = `[{ character, looks, source }]` (defaults from `AVATAR_DEFAULT_UNLOCKS` first); `body: null` = the first unlocked default |
| GET/PUT | `/progress/<toonId>/` | Bearer | `{ state, updated_at }` last write wins |
| GET | `/library/toons`, `/library/toons/<toon>[/seasons/<n>\|/chapters/<n>\|/cast\|/credits]`, `/events/` | – / creator | the reader's entities composed from the content store – see "Library" |
| GET | `/library[?toon=&place=&type=&kind=…]`, `/library?at=<address>` | creator, admin, live; a deck token | things and files in one list, a thing stepped into, ETag / 304 – see "The extended Library" |
| GET | `/entities?toon=`, `/entities/<key>[?draft=1\|?version=<id>][&wrap=1]`, `/entities/<key>/versions` | creator | the content store by entity key – see "Entities" |
| GET | `/entities/<key>?only=version`, `/scenes/<id>?only=version`, `/shows/<id>?only=version` | as reading the item; a deck token | the newest version's id, `ETag` / `If-None-Match` → 304 – see "Is there a newer version" |
| PUT | `/entities/<key>` | creator | `{ content, message?, base? }` → new draft version |
| POST | `/entities/<key>/publish`, `/unpublish`, `/restore` | creator | make a version live / nothing live / old version → new draft · publish / unpublish `403 review_required` when the account needs a review for the toon – see "Reviews" |
| GET/POST | `/reviews`, `/reviews/publish`, `/reviews/return` | creator | review before publish – see "Reviews" |
| GET/POST/DELETE | `/me/tokens`, `/me/tokens/{id}` | session (members) | the member's AI connections (personal tokens `sct_…`) – see "AI connections" |
| POST | `/decks/request`, `/decks/challenge`, `/decks/token` | none (the deck's key) | a cyberdeck's handshake – see "Decks" |
| GET/POST/DELETE | `/me/decks`, `/me/decks/pending`, `/me/decks/approve`, `/me/decks/{id}` | session (every member) | the member's paired decks – see "Decks" |
| GET | `/decks/lan-cert` | a deck token | the venue certificate for `deck-tls` – see "The venue certificate" |
| GET | `/decks/media?path=live/<toon>/<file>` | a deck token or a sign-in | a show medium as a short signed link (#470, #484) – see "Decks" |
| GET | `/addresses/<toon>` | creator, admin, live; a deck token | the toon's address book (#477): the document of `server/schema/api/address-book.schema.json` itself, `ETag` = its `version`, `If-None-Match` → 304; `404 unknown_toon` (Domain\Addresses\AddressBook); a scene entry carries its `placeholders` (#504), a template (a scene with no toon, the core's `is_template`) is in every book |
| GET | `/addresses?toons=<a>,<b>` | the same | several toons' books in one answer (#708, `AddressBooks` of the same schema): one scan, what every one holds alike (regions, toons, templates, variables, shared items and products) once in `shared` as the home writes it, a section per toon in the asked order (the first is the home), one `ETag` over all; `400 invalid_toons` (none, more than 8, a bad id) · `404 unknown_toon` |
| GET/POST | `/validate/` | – | PUBLIC URL (printed): legacy, backwards compatible – success for any existing, unexpired, unrevoked code (claimed or not); CORS `*` |
| GET | `/keys/keys.php` | – | PUBLIC URL (printed): the public key of the certificate signatures |
| * | `/admin/*` | admin | the admin API – see "Admin API" |

Errors: `{ status:"error", error:"<code>", message }` (+ `options`, `missing`, `slot`, `retry_after`, `role` where
noted); unknown paths `404 not_found` "Unknown endpoint.". CORS: `ALLOWED_ORIGINS`, with credentials (the session
cookie). "Bearer" / "session" in the table = the Bearer header or the session cookie.

## Single sign-on (2026-10-01)

One session for every app on `*.scutoons.com` (viewer, creator, admin, shop, embassy): signed in on one = signed in on
all (as far as the account's roles allow, each app checks them – `@scutoons/auth` `APP_ROLES`), signed out on one =
signed out on all. Code: `Http\SessionCookie`, `Http\Middleware\Session`, `Http\CurrentSession`, `AuthController`;
browser side `shared/auth` (`@scutoons/auth`).

- **The cookie**: `scutoons_sid=<session token>; Path=/api; Max-Age=<SESSION_TTL_DAYS>; HttpOnly; SameSite=Lax; Secure;
  Domain=scutoons.com` – `Domain` only when the API host is `SESSION_COOKIE_DOMAIN` or below it (api.scutoons.com and,
  during the transition, qr.scutoons.com/api); other hosts get a host-only cookie (localhost: cookies ignore ports, so
  the dev apps on :8000…:13000 share it). `Secure` always except plain http on a loopback host. `Path=/api` keeps it
  off page, asset and CDN requests of the subdomains. The value is a normal session token (one `sessions` row).
- **Set** by `POST /auth/verify/` when the request's `Origin` is in `ALLOWED_ORIGINS` (a form on another site cannot
  sign a browser into its account). The answer still carries `session_token` (old clients); the new apps check the
  cookie with `GET /auth/session/` and then forget the token (they keep it in localStorage only if the browser refused
  the cookie). `GET /auth/session/` renews the cookie's lifetime.
- **Accepted** next to Bearer everywhere; the Bearer header wins when both are sent (old builds keep working unchanged).
- **CSRF**: `SameSite=Lax` keeps the cookie off cross-site subrequests and cross-site POSTs, but all subdomains of
  scutoons.com are *same-site*. So a cookie on `POST`/`PUT`/`DELETE`/`PATCH` counts only when the `Origin` header is one
  of `ALLOWED_ORIGINS`; otherwise the request is anonymous (`user()` = null) and endpoints that need a user answer
  `403 csrf_rejected` (logout too). Public endpoints that only look at the user optionally (`/access/`, the printed
  `/validate/`) keep working for everybody. Reads (`GET`) are left to CORS: a foreign origin never gets
  `Access-Control-Allow-Origin`, so the browser hides the answer. Bearer requests need no Origin (the token is not
  ambient). The apps' requests are JSON with `X-Device-Id`, i.e. CORS-preflighted, which a foreign origin fails anyway.
- **Logout** (`POST /auth/logout/`) deletes the session row and clears the cookie → every app is signed out (the open
  ones notice on the next request or when their tab gets the focus). `{ all: true }` = every session of the account.
- **Migration** (`POST /auth/session/` with Bearer, from an app Origin): a token an app stored before single sign-on
  becomes the cookie (same session, no new row); the app checks `GET /auth/session/` and deletes its copy.
- **qr app**: its proxy forwards only `scutoons_sid` of the browser's cookies (transition: apps on
  `qr.scutoons.com/api`). The QR landing page itself needs no session – "Add to my account" goes to
  `<viewer>/account?code=`, where the viewer has the shared session.
- **Browsers**: first-party cookies (api. and the apps are the same site), so no third-party cookie blocking. Safari ITP
  caps cookies that *JavaScript* writes to 7 days, not HttpOnly server cookies – but it also caps server cookies to 7
  days when the API's IP address differs from the page's (CNAME/IP check, Safari 16.4+): keep api.scutoons.com on the
  same host as the apps (all-inkl) or expect a weekly sign-in on Safari if the apps move to a CDN. Installed iOS
  home-screen apps (PWA) have their own cookie jar: signed in once inside the PWA (the 6-digit code; a magic link from
  the mail opens Safari, not the PWA). localStorage tokens were also wiped by ITP after 7 days without a visit – the
  cookie is the better store.

## Admin API (`/api/admin/*`, role `admin`)

Full contract: agents/ITEMS.md "Admin API". Session (Bearer) + `RequireRole(admin)` → `401 unauthorized` /
`403 forbidden { role:"admin" }`. Lists follow the admin-app convention `?page=&page_size=&sort=&q=&<filter>=` →
`{ status, items, pagination:{ total, page, pageSize } }`.

| Method | Path | What |
|---|---|---|
| GET | `/dashboard?days=30&edition_id=` | KPIs: totals, period counts, per edition (codes, claimed, revoked, signed + activity), daily scan/access/claim/signup/… (zero-filled), daily per edition |
| GET | `/codes` (`?format=csv`) | codes + statistics; filters `edition_id` (`none`), `type`, `status` (claimed, unclaimed, revoked, expired, active, signed, unsigned), `q`; CSV of the filtered list |
| POST | `/codes` | create one code `{ redirect_to, type, code?, email?, expires_at?, edition_id? }` → 201 · `409 code_exists` |
| GET | `/codes/{code}` · `/codes/{code}/events` | detail (no email/owner id) · timeline |
| POST | `/codes/{code}/revoke` `{ reason? }` · `/codes/{code}/unrevoke` | |
| PUT | `/codes/{code}/expiry` `{ expires_at: date \| null }` | change or remove the expiry (server time; event `expiry`) → `{ code, expires_at, expired }` · `400 invalid_expires_at` |
| GET/PUT | `/codes/{code}/signature` | read / store the certificate signature |
| GET | `/codes/{code}/history` | ownership history (table `item_transfers`), newest first: `{ items: [{ id, kind: claim\|gift\|admin, code, item_id, variant, qty, from, to, by, claim_id, note, created_at }] }` – accounts as `{ id, email }` (admin only) |
| POST | `/codes/{code}/transfer` | `{ to: email \| account id, note, item_id?, variant? }` – move the code to another account outside a claim (kind `admin`); mails the previous and the new owner → `{ code, from, to, entries, history }` · `400 note_required\|invalid_recipient` · `404 not_found\|unknown_user` · `409 already_owner` · `422 not_claimable\|choose_item` |
| GET | `/claims` | ownership claims, list: sort `created_at` (default `-created_at`), `decided_at`, `status`, `code`; filters `status` (open\|transferred\|rejected\|withdrawn), `code`, `user` (claimant or owner at filing); `q` = part of the code or the claimant's email → items `{ id, code, status, claimant, owner, owner_changed, edition_id, edition_number, files, statement (140 chars), created_at, decided_at }` + `open` (count) · `400 invalid_status` |
| GET | `/claims/{id}` | `{ claim: { …, statement, claimant, owner, admin, admin_note, files }, code (= GET /codes/{code}), current_owner, legacy_registration, certificate (the certificate check of the code), history, other_claims }` |
| POST | `/claims/{id}/transfer` · `/claims/{id}/reject` | `{ note }` (required; `item_id?`, `variant?` for a never-registered code with options) → the detail · transfer moves the code to the claimant (mails both owners), reject keeps it (mails the claimant; the note stays internal) · `400 note_required` · `409 claim_closed\|already_owner` |
| GET | `/claims/{id}/files/{fileId}` | an evidence file, inline, `X-Content-Type-Options: nosniff`, sandbox CSP, `no-store` |
| GET/POST | `/batches` | list · create `{ edition_id, count?, start_number?, force? }` (reserves codes, `409 batch_complete`) |
| GET/PUT | `/batches/{filename}` · GET `/batches/{filename}/zip` | manifest · progress · ZIP |
| GET/PUT | `/files/{type}/{filename}` | batch output (svgs, certificates, signatures, batch, zips) |
| GET | `/users` · `/users/{id}` · `/roles` | accounts (emails shown here), detail (incl. `reading`: the member's chapter checkpoints, last read first – `{ toon, chapter, position, finished, group, slice, started_at, read_at }` – and the sizes of their save game; null = none on the server), roles |
| GET | `/reading?toon=` | where the members are (BACKLOG 10.69): per chapter `{ toon, chapter, started, finished, reading, stops[10], last_read_at }` + `readers` (members with a save game; guests are not on the server) · `400 invalid_toon` |
| PUT/DELETE | `/users/{id}/roles/{role}` | grant / revoke |
| PUT | `/users/{id}/characters/{character}` | unlock an avatar-body character `{ looks?, source?: default\|code\|item\|story\|admin (admin), ref? (admin:<email>) }` → `{ changed, characters }` · `400 unknown_character\|invalid_look\|invalid_source\|invalid_body` · 404 |
| DELETE | `/users/{id}/characters/{character}[/looks/{look}]` | revoke the character (with its looks) or one look → `{ changed, characters }`; a worn body that is no longer unlocked is reset; defaults can't be revoked per account |
| GET | `/events` | activity log (filters code, event list, edition_id, toon, from, to) |
| GET | `/proposals?status=open\|applied\|dismissed` | changes an admin's own AI proposed – see "Proposals" below |
| GET | `/catalog` · `/keys` | items, editions, toons, permissions map in one answer (read-only; editing: "Catalog" below) · the ML-DSA-65 keypair for client-side signing |
| GET | `/content?toon=` | content store overview, every toon: per stored file the newest version (+ status, time), the published version, the version count (read-only; platform P2a) |
| GET | `/content/old-versions?before=YYYY-MM-DD` | purge dry run (#154, `VersionPurge`): history versions saved before the day per document (`{ before, cutoff, documents, versions, bytes, items:[{ key, kind, toon, remove, keep, bytes, oldest, newest }] }`) – never a key's published / newest version or one a review pins; 422 `invalid_date` (not a day, in the future) |
| POST | `/content/old-versions/purge` | `{ before, documents, versions }` (the dry run's counts) → deletes them: `{ documents, deleted, bytes }`; 409 `plan_changed { documents, versions }` when the counts moved |
| GET/PUT | `/settings` | runtime settings (table `settings`): `GET` → `{ status, items: [{ key, value, default, min, max, stored, updated_at, updated_by }] }`; `PUT { key: int\|null, … }` (or `{ settings: {…} }`) → `{ status, changed, items }` – integer `min…max` (0…1000000), `null` = back to the config default; only changed values are written, `updated_by` = `admin:<email>` · `400 invalid_setting { key, min, max }\|unknown_setting { settings }\|invalid_settings`. Keys: `scan_limit_per_hour`, `lookup_limit_per_hour` (see "Rate limits") |
| GET/PUT | `/featured` | the landing page's editions (`Domain\Catalog\FeaturedProducts`, table `catalog_featured`; one `catalog_history` row `replace` per change): `GET` → `{ status, items, updated_at, updated_by, max: 12 }`; `PUT { items: [{ product, variant? }] }` → `{ status, changed, …same }` – products / variants of the shop catalog, no duplicates, ≤ 12, the order is the page's; `[]` = nothing featured (there is no default list since 10.30) · `400 invalid_featured\|unknown_product { product, products }\|unknown_variant { product, variant, variants }\|duplicate_featured` |
| GET | `/emails/templates` | the email module's registry: `{ status, locales: ["de","en"], transport, items: [{ id, audience: member\|admin, description, vars: { name: type }, sample }] }` |
| GET | `/emails/templates/{id}/preview?locale=de\|en` | `{ status, id, locale, subject, text, html }` rendered with the template's sample vars · `404 not_found` · `400 invalid_locale` |
| GET | `/emails/log` | the sent-mail log (table `mail_log`), list: sort `created_at` (default `-created_at`), `template`, `status`, `recipient`; filters `template`, `status` (`sent`\|`failed`), `recipient`, `from`, `to` (`YYYY-MM-DD`, UTC); `q` = part of the address → items `{ id, template, recipient, locale, status, transport, error, created_at }` · `400 invalid_template\|invalid_status\|invalid_date\|invalid_sort`. Recipient addresses are shown here (admin only, like `/users`) |
| GET | `/server-errors` | the newest entries of a PHP error log, newest first (BACKLOG 10.11): `source` = `api` (`LOG_PATH`, default) \| `qr` (`QR_LOG_PATH`, the qr app's `qr/logs/error.log`), `day` (`YYYY-MM-DD`), `q` (text), `limit` (≤ 500, default 200) → `{ source, sources: [{ id, configured }], exists, size, truncated, days, entries: [{ at, day, level, message, detail }] }` (level `fatal`\|`error`\|`warning`\|`notice`) · `400 invalid_source\|invalid_day`. Only the last 512 KB are read; messages only – e-mail addresses, tokens / keys / hashes, passwords and header values are masked, the server's folder is cut from paths |
| GET/PUT | `/emails/recipients` | admin notification addresses (setting `mail_admin_recipients`, default `MAIL_ADMIN_TO`): `GET` → `{ status, items, default, stored, updated_at, updated_by, max: 10 }`; `PUT { items: [email] \| null }` → `{ status, changed, …same }` (lower-cased, deduplicated; `[]` = nobody; `null` = back to the default) · `400 invalid_recipients` |
| GET | `/versions` | the deployed version of every app: `{ status, checked_at, api: { app, version, git_sha, built_at }, apps: [{ app, url, ok, http_status, version?, git_sha?, built_at?, shared?, error? }] }` – each app's `version.json` (`VERSION_URLS`) fetched in parallel, 4 s timeout (platform P3) |

The legacy `generate/` SPA and its static-token endpoints were removed 2026-10-09 (the admin app does all of it). Two
of its URLs stay, public and unchanged, because the verify page and printed certificates use them:
`GET /generate/get-signature.php?code=` and `GET /generate/files/signatures/SIGNATURE-<code>.json`
(`Legacy/SignatureController`).

### Proposals (2026-10-09, migration `2026-10-09-mcp-drafts`)

Changes an admin's own AI proposes (MCP `propose_changes`: catalog fields, calendar entries, an asset swapped in place);
the admin opens `/proposals/<id>` in the admin app, reads before → after and applies them there through the normal admin
API (catalog history + undo, the calendar as a draft) – or dismisses. Nothing changes here but the proposal's status.
Code: `Domain\Admin\Proposals` (table `admin_proposals`). The only admin write a token may do is `POST /proposals`.

| Method | Path | Notes |
| --- | --- | --- |
| GET | `/proposals?status=open\|applied\|dismissed` | `{ status, items: [{ id, title, count, status, author, created_at, … }] }` · `400 invalid_status` |
| POST | `/proposals` | `{ title, changes, calendar_base?, source? }` → `201 { status, proposal, url }` · `400 title_required\|title_too_long\|changes_required\|invalid_change` · `413 too_large` |
| GET | `/proposals/{id}` | `{ status, proposal, url }` · 404 |
| PUT | `/proposals/{id}` | `{ status: applied \| dismissed }` → `{ status, proposal }` · `409 decided` (not open any more) · `400 invalid_status` |

Before the migration the endpoints answer `503 not_available`.

### Catalog (2026-10-04, migration `2026-10-04-catalog` – agents/CATALOG.md)

The catalog lives in database tables, one row per entry with its definition as JSON in the shape of the old
`server/config/*.json` files (`data`), its order (`position`) and lookup columns (`toon`, `item_id`, `edition_id`,
`product_id`, `variant_id`). Production is the catalog; a local database gets it with the production seed
(docs/DATABASE.md "Production seed"), tests from `tests/fixtures/catalog`. An item's respawn rule is its `respawn`
field (edited with `PUT /catalog/items/<id>`).
`slots` and `stats` are code (`Domain\Avatar\AvatarSlots`, `Domain\Reader\ReaderStats` = `@scutoons/content`
`AVATAR_SLOTS`, `READER_STATS`) and are still served in `GET /api/items/`.

`<kind>` = `items` · `recipes` · `albums` · `products` · `editions` · `featured` (`{ product, variant? }`, id
`<product>[:<variant>]`) · `permissions` (data = the description string) · `code-types` (`{ claimable, signup,
grants }`; id `default` = types not listed) · `toons` (`{ id, name, redirectUrl }`) · `meta` (`items` `{ version }`,
`products` `{ version, currency, checked_at, source }`, `permissions` `{ version }`) · `home-scenes` · `airlift-carriers` ·
`instruments` · `presets` (id `<a>.<b>` with dots) · `rigs` (id = the subject `character.<id>[.<persona>]` / `item.<id>`,
data without `id`) – the last three are deck-space's serde forms (#258), **validated by the Rust core** (#313): every
write of them (a publish, an admin write, an undo) asks the build service's `POST /validate` (`MODULE_BUILD_URL` +
`MODULE_BUILD_TOKEN`, `Domain\Rigs\CoreValidator`) with the document and what it names by value (a code rig, one with a `policy`,
also sends `modules`: the descriptor of its policy's `module:<id>` document, which the compile service wrote into it, and the presets
the policy's `@preset` outputs choose from; a module that is not in the catalog, not compiled yet or misnamed is a 422 problem of the
API's own, the core is not asked; #414); its problems come back
unchanged as `422 invalid_catalog { problems }`; without the service `503 no_build_service` (not set up) /
`503 build_unavailable` (no answer), `502 build_failed` (an answer that is none) – nothing is written. A draft (`PUT
/entities/<key>`) is saved without the service (only the ids and a rig's subject = its id are checked; agents/CATALOG.md). Kinds that are catalog documents (items, recipes,
albums, products, editions, home scenes, airlift carriers, instruments, presets, rigs) are written in the creator:
here `PUT` / `DELETE` / undo → `409 edited_in_creator`.

| Method | Path | What |
|---|---|---|
| GET | `/catalog/<kind>` | `{ status, kind, items: [{ id, position, data, updated_at, updated_by }] }` in order |
| GET | `/catalog/<kind>/<id>` | `{ status, entry }` · `404 not_found` |
| PUT | `/catalog/<kind>/<id>` | `{ data, note? }` → create (201) or update (200) `{ status, created, changed, entry, history_id }` – validated (`Domain\Catalog\CatalogValidator`: id pattern, `data.id` = the id, required fields, slots / stats, item ↔ product ↔ edition, recipe items, scan_object grants, respawn rules, album ↔ format, featured product / variant (≤ 12), code type grants ↔ permissions, toon id / redirectUrl) · `422 invalid_catalog { problems, kind, id }` · `400 missing_data`. Objects stay objects (`{}`). A new toon also gets its content index entry `toon:<id>` (draft) when the creator has none – it then shows in the creator's toon list |
| DELETE | `/catalog/<kind>/<id>` | `{ status, deleted, history_id }` · `409 in_use { uses }` while anything refers to it (recipes, products, featured, scan grants, items' edition / product / album, code types' grants, codes / inventory rows, a toon's content; meta never) |
| POST | `/catalog/<kind>/reorder` | `{ ids: [...] }` – those first, the rest after them in their order → `{ status, changed, ids, history_id }` · `400 invalid_order` |
| GET | `/catalog/history?kind=&id=&limit=50` | `{ status, items: [{ id, kind, entry_id, action: create\|update\|delete\|reorder\|replace, before, after, position, undo_of, note, by, at }] }` newest first (≤ 500); `entry_id` `''` = the whole kind (reorder / replace) |
| POST | `/catalog/history/<n>/undo` | `{ force? }` – the entry (or the kind's order / list) goes back to that change's `before`; recorded as a change itself (`undo_of`, so an undo can be undone) → `{ status, undone, history_id, entry? / ids? }` · `409 changed_since { current }` (changed again since – undo the later changes first, or `force`) · the same validation / `in_use` checks as a write · `404 not_found` |

Writes refresh the asset usage index (source `catalog`, ref `<kind>:<id>` with the singular kind: `item:camera`,
`product:dago_hoodie`, `album:awakening` …); an asset relink / rename updates the rows (validated, with history).

## Access model: viewing vs. owning

(ITEMS.md "Access model", final, 2026-09-30.)

- **Viewing is device-level.** Anyone holding an existing, unexpired, unrevoked code whose type grants `catalog` may
  read everything on that device – also when the code is owned by someone else. The viewer asks `/api/access/` and
  keeps the answer (and its `access_token`) in the browser. Nothing is stored on the server except the activity
  event. Codes are meant to be shareable (no device limits).
- **Owning is an account action.** Claiming (item in the inventory, edition number), avatar, synced progress need an
  email login. One owner per code applies only here.

### One owner per code (ownership)

1. **API** – `CodeService::claim` runs in a transaction (`SELECT … FOR UPDATE`)
   and binds with `UPDATE qr SET claimed_by = ? … WHERE claimed_by IS NULL`; a second account gets 409
   `already_claimed` (it can still read with the code). Codes claimed by the old email-only form can only be claimed by
   an account with that email (409 `email_required`). The owner claiming again is a no-op (`already_yours`).
2. **Database** – triggers (`2026-09-30-code-owner-guard`) refuse re-assigning `qr.claimed_by` to another account and
   refuse inventory rows whose `code` belongs to someone else, even for writes outside the API. Releasing a code
   (support case) = set `claimed_by` to NULL and delete its inventory rows.

Tests: `CodeServiceTest`, `WardrobeTest::testTwoSignupsAtOnceDoNotBlockEachOther` (InnoDB locking). `/access/`
+ `/code/` share a per-IP limit (120/hour) – against the dev DB use
`DELETE FROM rate_limits WHERE bucket LIKE 'lookup:%'` or raise the limit (admin app → Settings).

### Rate limits (code lookups, QR scans)

Every attempt counts (also unknown codes – against code enumeration); over the limit → `429 rate_limited
{ retry_after: 3600 }`, and the qr app shows its "Too many codes checked" page (429). Per client IP and hour, in two
buckets of `rate_limits`:

| Bucket | Counts | Limit (runtime setting → config default) |
|---|---|---|
| `lookup:<ip hash>` | direct `/access/` + `/code/` calls (viewer, API) | `lookup_limit_per_hour` → `ACCESS_MAX_PER_IP_HOUR` (120) |
| `qrscan:<ip hash>` | `/code/?scan=1` from the qr app (trusted proxy, forwarded client IP) = QR landing-page scans | `scan_limit_per_hour` → `SCAN_MAX_PER_IP_HOUR` (1000) |

Scans have their own, higher limit because at an event everybody scans over one Wi-Fi (one public IP). `0` = no limit
(nothing is counted). The owner changes both in the admin app (Settings → `PUT /api/admin/settings`); a stored value
applies to the next request. `scan=1` without the proxy secret is an ordinary lookup.

## Permissions map – how to change what a code type unlocks

The tables `catalog_permissions` + `catalog_code_types` (server-only, never served to readers; since 2026-10-04 –
until then `config/permissions.json`). `Domain\Access\Permissions::map()` builds the old file's shape:

```json
{
  "version": 1,
  "permissions": { "catalog": "Read every chapter of every toon" },
  "types": {
    "membership": { "claimable": true,  "signup": true,  "grants": ["catalog"] },
    "promo":      { "claimable": false, "signup": true,  "grants": ["catalog"] },
    "page":       { "claimable": false, "signup": false, "grants": [] },
    "event":      { "claimable": false, "signup": false, "grants": [] },
    "xr":         { "claimable": false, "signup": false, "grants": [] }
  },
  "default":      { "claimable": false, "signup": false, "grants": [] }
}
```

- `claimable`: the code can be owned by one account (goes into its inventory). `grants`: permission ids for anyone
  holding the code (device) and for its owner (account) while it is neither expired nor revoked. `signup`: a new
  account can be created with a code of this type (see "Signup rule").
- Types not listed use `default`. The viewer checks `catalog` today; ids like `toon:catpope` or `chapter:catpope:2` can
  be added later without code changes on this server.
- To change it: the admin API (`PUT /api/admin/catalog/permissions/<id>` with the description, `PUT
  /api/admin/catalog/code-types/<type>` with `{ claimable, signup, grants }` – grants must be known permissions; a
  permission still granted or a type with codes can't be deleted; every change in `catalog_history`, undoable). No
  deploy, no migration. Tests may point `Permissions::useFile()` at a map file instead of the tables.

## Signup rule, promo codes

(ITEMS.md "Roles, signup rule, promo codes", 2026-09-30.)

- **A new account needs a signup code**: a code whose type has `"signup": true` (today `membership` and `promo`),
  existing, not expired, not revoked. A claimable code (membership = a product) must also still be free (or registered
  to this email by the old form) – it is claimed in the same step. `CodeService::signupRefusal()` decides.
- `POST /auth/request/` for an email **without** an account and **without** a usable signup code still answers
  `{ status:"sent" }` (no user enumeration), but the mail (template `signup_without_code`, de/en, texts in
  `templates/mail/texts.php`) has no link and no one-time code: it says there is no account yet and how to get one.
  The request is stored only for the hourly limits (hashes of values nobody knows – it can never be confirmed).
- `POST /auth/verify/` checks the rule again for a new account → `403 signup_code_required`, nothing created. Existing
  accounts sign in with or without a code.
- **Signup with a product code is atomic** (`LoginService::confirm`, `CodeService::claimInTransaction`): creating the
  account and claiming its code happen in one transaction. If the claim fails, nothing is created and the login request
  stays unused: `409 already_claimed`, `422 choose_item` (+ `options`; confirm again with the same one-time code plus
  `item_id`/`variant`), `422 invalid_item`.
- **Promo accounts read on every device**: `/me/ access` also counts the grants of the account's `signup_code` while it
  exists, is not expired or revoked and its type grants something – without owning it. `access.signup_code` names it
  when it contributes (else `null`); revoking the promo code ends that access.
- At signup: `users.signup_code`, `users.marketing_opt_in` (+ `marketing_opt_in_at`), role `member`, event `signup`. An
  existing account that sends `marketing_opt_in: true` while signing in is opted in (never opted out there).
- **Promo codes are never owned**: claim → `422 not_claimable`; `/auth/verify/` with a promo code only creates/signs in.
  Landing page: "Promo code – no item to collect" with **Continue** and **Create account** (→ `<viewer>/account?code=`).
- Login requests get time-ordered ids (`Support\Ids::uuid7()`), so "the newest request of this address" is exact also
  within one second.

## Roles

Tables `roles` (seeded: 1 `member` – every account, 2 `admin` – the admin app and `/api/admin/*`, 3 `creator` – the
creator app and the content API, 4 `liaison` and 5 `ambassador` – the Embassy app and `/api/embassy/*`, 6 `developer` –
the migrations, `/api/dev/*`; above admin: only a developer grants or revokes it, the last one stays – `409
last_developer`) and `user_roles (user_id, role_id, granted_at, granted_by)`. `granted_by`: `signup`,
`migration`, `admin` (legacy SPA), `admin:<email>` (admin API), `cli`. `/me/` and `/auth/verify/` return `user.roles`.

**Content editors – for now creator OR admin** (owner 2026-10-01): one rule, `Roles::CONTENT_EDITORS` = `creator`,
`admin`, checked by `Roles::canEditContent()` / `requireContentEditor()` for every content endpoint (`/entities/*`,
library `?draft=1`); the 403 keeps saying `role: "creator"`. The creator app gates with `@scutoons/auth`
`APP_ROLES.creator` (same two roles). To narrow it later, change those two lists only.

In code (`src/Domain/Roles/Roles.php`): `has($user, 'creator')`, `of($userId)`, `require($user, 'creator')`
(401 / 403 `forbidden { role }`), `grant($userId, $role, $by)`, `revoke($userId, $role)`; routes use the
`RequireRole` middleware. Granting: admin API `PUT|DELETE /api/admin/users/{id}/roles/{role}`, the legacy SPA "Users"
view (`generate/users.php`, `generate/user-roles.php`), or `php bin/console roles grant|revoke|list <email> [role]`.

## Crafts (2026-11-24, #826 – migrations `2026-11-24-crafts`, `2026-11-24-seed-crafts`)

What a member does (show runner, illustrator, video editor, writer, translator, animator, sound designer, developer) and
so which creator workspaces they start with – access stays with the roles. Not the catalog recipes' "crafting": in code
`Domain\Crafts\Crafts`, tables `crafts (id, position, name locale map, icon, workspaces = creator workspace ids)`,
`member_crafts (user_id, craft_id, source invite|admin|member)`, `member_invites`, `users.crafts_asked_at`.

| Method | Path | |
|---|---|---|
| GET | `/crafts` | `{ crafts: [{ id, name, icon, workspaces }] }` (signed in) |
| GET | `/me/crafts` | `{ crafts, invited, workspaces, ask, can_edit }` – `workspaces` resolved by the server, in the crafts' order |
| PUT | `/me/crafts` | `{ crafts: [id] }` – the member's own answer only while `ask` (first login), else admins only: `403 crafts_locked`; not with an AI connection |
| PUT | `/admin/users/{id}/crafts` | `{ crafts }` → `{ crafts: [{ id, source }] }`; the member's question stays open if it was |
| GET/POST | `/admin/member-invites` | list · `{ email, crafts }` → 201 `{ invite }` (one per address, a second replaces; `409 has_account`) |
| DELETE | `/admin/member-invites/{id}` | only while open (`409 accepted`) |

An invite signs no one up (the address still needs a signup code, #837); when that address's account is created or signs
in, the invite is accepted and gives the member its crafts (`source: invite`, shown as "from your invite"). No invite mail yet.

The seed's `workspaces` per craft: show_runner toon · chapter · flow · scene · illustrator character · storyboard · chapter ·
video_editor storyboard · scene · sound · writer text · chapter · storyboard · translator text · chapter · animator
character · scene · storyboard · sound_designer sound · scene · character · developer catalog · map · flow · scene. No craft
lists `experience` (XR) or `generate`. The crafts only pick the creator's bar row (theirs, plus the used and the open
ones); every workspace – those two too – stays reachable from the row's ⌄, the switcher and Search, with or without crafts (#887).

## Workspace layouts (2026-11-24, #827 – migration `2026-11-24-workspace-layouts`)

A member's saved creator workspaces: what Reset goes back to and a new device starts from; a row with a `name` is an own
workspace made from another one (`kind`). `Domain\Layouts\WorkspaceLayouts`, tables `member_layouts (user_id, workspace,
kind, name, layout, saved_at)` and `craft_layouts (craft_id, workspace, layout)` – a craft's default, configuration in the DB.
The layout is the creator's floating panels' JSON `{ places, tabs, stage }`: the server checks only that outer shape (no
other key, each an object) and ≤ 32 KB; the creator's readers check the inside when they load it. Own rows only.

| Method | Path | |
|---|---|---|
| GET | `/me/layouts` | `{ available, layouts: [{ workspace, kind, name, layout, saved_at }], defaults: [{ workspace, craft, layout }] }` – `defaults` per workspace from the member's first craft (crafts' order) that has one; before the migration `available: false`, empty |
| PUT | `/me/layouts/{workspace}` | `{ layout, name?, kind? }` → `{ layout }`; a new own workspace needs `name` + `kind`; at most 60 rows (`409 too_many_layouts`); `400 bad_layout`, `413 layout_too_large`; not with an AI connection; `503 not_available` before the migration |
| DELETE | `/me/layouts/{workspace}` | `{ deleted }` – back to the default (an own workspace is gone); not with an AI connection |

## Resume across devices (2026-11-24, #838 – migration `2026-11-24-member-sessions`)

The creator's resume state per member and device (open items, their workspaces, panels, views, scroll), so another device
can offer to continue. `Domain\Layouts\DeviceSessions`, table `member_sessions (user_id, device_id, device_name, state,
updated_at)`; the device id is random and kept in the browser. The server checks only that `state` is an object and
≤ 256 KB; at most 12 devices per member (the oldest goes). Own rows only.

| Method | Path | |
|---|---|---|
| GET | `/me/session?device=<id>[&app=<word>]` | `{ available, mine: { device, name, state, updated_at } \| null, other: … \| null[, app: … \| null] }` – `other` is the newest other device's creator row (a state naming an `app` – the deck's, `server/schema/tables/deck-link.json` – is never offered); with `app`, `app` is that app's newest row of another device; before the migration `available: false`; `400 bad_device` / `bad_app` |
| PUT | `/me/session` | `{ device, name, state }` → `{ session }`; `400 bad_device` / `bad_state`, `413 state_too_large`; not with an AI connection; `503 not_available` before the migration |

## Thumbnails (2026-11-26, #842 – migration `2026-11-26-thumbnails`)

One standard for thumbnails – the deck editor's still made shared (deck/editor/src/library.rs `STILL`): a **264 × 168 WebP**,
centre-cut (`fitted`), taken once the thing has settled, keyed by what it shows. `Domain\Thumbnails\Thumbnails`, table
`thumbnails (owner, thumb_key, path, stamp, stale, origin, size, taken_at, taken_by)`.

| Key | What | File | Who uploads |
|---|---|---|---|
| `asset:<id>` | an asset | its `thumb` rendition `<slug>.thumb.webp` on the current version (replaced in place, purged) | images and video frames: the server (an `assets:jobs` `thumb` job, queued on every new version); 3D models and what only a renderer draws: the creator or the deck |
| `<address>` | an item, scene, character, chapter, toon … (`item:camera`, `scene:<id>`, A14 addresses) | `.thumbs/shared/<random>.webp` (a new name per upload) | whoever renders it (creator, deck editor) |
| `workspace:<id>` | a member's creator workspace as they left it | `.thumbs/members/<random>.webp` | the member; listed only to them |

`stamp` = what the still was taken from: an asset's version number (set by the server when not given), an address's
`updated_at` / hash as the uploader knows it. `stale: true` = the row was marked (a new asset version) or, for an asset, its
stamp is not the current version – make it again. Files live in the primary asset storage (local in dev, bunny in production);
`.thumbs/` is never registered as assets. The asset list (`GET /assets`) leaves the `thumb` rendition out (the detail keeps it), and Unused never offers a used
asset's still. Stills of what was there before: `php bin/console assets:jobs --thumbs[=N]` queues the missing / stale ones, then
`assets:jobs` makes them (ffmpeg). The extended Library answers the stills as `picture` (an asset's `thumb` rendition; an
address's still for a thing without a picture of its own); the creator's switcher shows the member's `workspace:` stills.

| Method | Path | |
|---|---|---|
| GET | `/thumbs?keys=a,b,…` | signed in (a deck / editor token too) → `{ available, thumbs: { <key>: { url, stamp, stale, origin, taken_at } } }` – missing keys left out, workspace keys only the member's own; ≤ 100 keys (`400 too_many_keys`), `400 bad_key`; before the migration `available: false` |
| PUT | `/thumbs?key=&stamp=` | raw body = the WebP → `{ thumb: { key, url, stamp, stale, origin, taken_at } }`; shared keys: content editors (the native editor's token too), workspace keys: any member, own; `400 bad_thumb` (not a WebP / not 264 × 168), `413 thumb_too_large` (> 256 KB), `404` unknown asset, `503 not_available` before the migration |

## Embassy (`/api/embassy/*`, roles `liaison` / `ambassador`)

The partner network app (embassy.scutoons.com, agents/EMBASSY.md). Domain rules: `src/Domain/Embassy/Embassy.php`,
endpoint list: `src/Http/Controllers/EmbassyController.php`. Migration `2026-10-01-embassy` (tables `embassy_orgs`,
`embassy_people`, `embassy_leads`, `embassy_activities`; roles 4 `liaison`, 5 `ambassador`).

- Access: `ambassador` or `admin` = everything; `liaison` = read all, edit organisations and people, work own and
  unowned leads (`403 not_your_lead` otherwise). Import, deleting and assigning a lead to somebody else need an
  ambassador (`403 forbidden { role: "ambassador" }`). No role → `403 forbidden { role: "liaison" }`.
- One lead per organisation × track (`live`, `vinyl`, `booking`, `promo`): `stage` (`research`, `ready`, `contacted`,
  `in_conversation`, `won`, `not_now`, `no`, `dormant`), `owner_id`, `next_at` (YYYY-MM-DD, local date).
- `POST /orgs/{id}/activities` with a `track` moves the lead on (and anything but a note makes the user owner of an unowned lead): `mail_out` → contacted + call in 6 days; `call`
  `reached` / `mail_in` / `meeting` → in conversation + 10 days; `voicemail` / `no_answer` → 3 days (weekend dates move to Monday); `call_back` needs
  `next_at`; `declined` → stage `no`, no date. `stage` / `next_at` in the body override.
- `GET /orgs?quiet=1` (or `quiet=<days>`, default 90): "answered before, quiet now" – organisations with a lead (or an
  entry without a track) that had a reply, a meeting or a reached call, then no entry for that many days, no next date
  ahead, stage not `no`, organisation not do-not-contact. Nothing is ever sent automatically (owner 2026-10-04).
- `GET /today?owner=me|all|none|<id>`: leads due today or earlier (not do-not-contact), with organisation, people and
  the last activity; `unscheduled` = leads in research/ready without a date.
- Duplicates: same normalized name (`Embassy::nameKey`) and same city (or country): `POST /orgs` → `409 duplicate
  { id }` unless `force: true`; `POST /import` merges (fills empty fields, unites lists, adds new people and tracks,
  never overwrites). `dry_run: true` reports without writing.
- Activities (in `GET /orgs/{id}`, `/today`, the log answers): `{ id, org_id, lead_id, track, person_id, kind, outcome,
  note, by_email, at, subject, mail_from, mail_to, message_id }` – the last four only for mails sent from the app / read
  back from the inbox (else `null`). `GET /me` adds `mail: { from, inbox }` (the sender address; `inbox` = the sync is
  configured) and `pace` (see "Pace": `null` = not onboarded yet, or the migration is missing).

### Mail (2026-10-04, migration `2026-10-04-ask-embassy-mail`)

People send one-to-one mails from the app (owner 2026-10-04): from the shared mailbox `EMBASSY_MAIL_FROM`
(hello@scutoons.com, name `EMBASSY_MAIL_FROM_NAME`), its own SMTP account (`EMBASSY_SMTP_USER` / `_PASS`, else
`SMTP_USER` / `_PASS`; server and `MAIL_TRANSPORT` as for every mail – `log` locally). Every Embassy role may send (no
approval step). The member's AI only drafts ("Mail drafts" below) – a token is refused here (`403 not_for_ai`); the
browser calls this when the person clicks Send.
Code: `Domain\Embassy\EmbassyMail`.

**`POST /embassy/orgs/{id}/mail`** `{ to, person_id?, track?, subject, text, reply_to_activity_id?, language?, draft_id? }` →
`201 { status, activity, lead }` (like `POST /orgs/{id}/activities`; `lead` null without a `track`)

- `to` = the organisation's address or one of its people's (case-insensitive) – else `400 invalid_recipient`.
  `person_id` (else the person `to` belongs to) must be one of the organisation's people (`400 invalid_person`).
- Do-not-contact on the organisation, the person or the owner of `to` → `409 do_not_contact` (checked before every send).
- `subject` 1–300 characters (line breaks become spaces; `400 subject_required|subject_too_long`), `text` 1–20000
  (`400 text_required|text_too_long`), `track` one of the tracks (`400 invalid_track`); a liaison on somebody else's
  lead → `403 not_your_lead` – all checked before anything goes out.
- The server always ends the text with the opt-out line (unless the text has it already), German or English: `language`
  (`de` | `en`) if given, else the person's `language`, else German for organisations in DE / AT / CH / LI, else English:
  `—` + "Keine weiteren Nachrichten von uns? Einfach mit „Stopp“ antworten." / "Rather not hear from us? Just reply
  “stop”.".
- Plain text, UTF-8, quoted-printable; `Reply-To` = the sender; our own `Message-ID: <uuid@scutoons.com>`;
  `reply_to_activity_id` = a mail activity (`mail_in` / `mail_out`) of this organisation → `In-Reply-To` / `References`
  (`400 invalid_reply_to` otherwise).
- Then: a `mail_log` row (template `embassy`, admin app → Emails), the `mail_out` activity (note = the text as sent,
  `subject`, `mail_from`, `mail_to`, `message_id`, by the user; cadence as above: contacted + call in 6 days) and – when
  `EMBASSY_IMAP_SENT` is set – a copy in that IMAP folder (best effort; a failure there never fails the send).
- The transport refused it → `502 mail_failed` (message = the short reason), logged as `failed` in `mail_log`, nothing on
  the organisation. Before the migration the mail is sent and logged without the mail fields.

### Mail drafts (2026-10-09, migration `2026-10-09-mcp-drafts`)

The member's own AI (MCP `draft_mail`) saves a draft; the member opens its link, edits and sends it (agents/MCP.md
"Draft → link"). Code: `Domain\Embassy\EmbassyDrafts` (table `embassy_mail_drafts`). Every Embassy member sees an
organisation's drafts; only the author sends one; the author or an ambassador discards it. Nothing is sent from here.

| Method | Path | Notes |
| --- | --- | --- |
| POST | `/embassy/orgs/{id}/drafts` | `{ to, person_id?, track?, subject, text, reply_to_activity_id?, source? }` → `201 { status, draft, url }` – checked like a send (recipient of the organisation, do-not-contact, subject, text, track, reply-to: the same errors as "Mail"), never sent; `url` = `<EMBASSY_URL>/orgs/<org>?draft=<id>`; `source` `agent` \| `person` |
| GET | `/embassy/drafts` | `{ status, items }` – every open draft |
| GET | `/embassy/drafts/{id}` | `{ status, draft, url }` · 404 |
| DELETE | `/embassy/drafts/{id}` | `{ status }` – its author or an ambassador (`403 forbidden`) · 404 |
| GET | `/embassy/orgs/{id}` | also returns `drafts` (the organisation's open drafts) |
| POST | `/embassy/orgs/{id}/mail` | with `draft_id`: only the draft's author (`403 forbidden`; `400 invalid_draft` for another organisation's draft); the draft is deleted once the mail went out |

Before the migration the draft endpoints answer `503 not_available`.

### Inbox (2026-10-04, migration `2026-10-04-ask-embassy-mail`)

Replies are read back by IMAP from the INBOX of the hello@ mailbox – the same login (`EMBASSY_SMTP_USER` / `_PASS`) on the
same server (`SMTP_HOST`); `EMBASSY_IMAP_*` only override that for an unusual mailbox (`Domain\Embassy\EmbassyInbox`,
`Infrastructure\Mail\Imap` – no ext-imap needed; `bin/console embassy:inbox` for a cron job). Where it stopped is kept
per folder in `embassy_mail_state` (UIDVALIDITY + last UID; a new UIDVALIDITY starts over, already logged mails are
not logged twice). The first run reads the last 30 days; at most 200 mails per run.

- Matching: In-Reply-To / References name one of our `mail_out` mails → its organisation, track and person (the sender
  when they are another person of that organisation); else the sender's address is a person's or an organisation's →
  that one, track = the organisation's latest `mail_out`. **Unknown senders are skipped and nothing about them is
  stored** (only counted); so are our own address, automatic replies (`Auto-Submitted`, `X-Autoreply`, `Precedence:
  bulk|list|junk|auto_reply`) and bounces (`mailer-daemon@`, `postmaster@`). A Message-ID already logged → skipped.
- A match → a `mail_in` activity (by `inbox`, no user; `at` = the mail's Date in UTC; `subject`, `mail_from`,
  `message_id`, `in_reply_to`; note = the reply text without the quoted mail – `>` lines, "On … wrote:", "Am …
  schrieb …:", "-----Original Message-----", Outlook's "Von: / Gesendet:" block – at most 4000 characters). The cadence
  moves the lead to in conversation + 10 days: the sequence stops. No lead is created by the sync.
- First line of the reply just `stop` / `stopp` / `unsubscribe` / `abmelden` (any case, punctuation ok) → do-not-contact
  on the person (or, from the organisation's address, on the organisation + lead stage `no`), no next date, noted in the
  activity. Respected forever: every later send answers `409 do_not_contact`.

| Method | Path | Body → answer |
|---|---|---|
| GET | `/embassy/inbox` | `{ status, configured, synced_at, error }` (`synced_at` ISO UTC of the last attempt, `error` its error or null) |
| POST | `/embassy/inbox/sync` | `{ force? }` → `{ status, configured: true, synced_at, matched, skipped, new_activities, error, throttled }` – runs unless the last run is younger than 2 minutes (then `throttled: true`, counts 0); `force: true` skips that for ambassadors / admins. Not configured (no `EMBASSY_IMAP_HOST`) → `{ status, configured: false }`. A mailbox error is answered in `error` (200) and stored. `503 not_available` before the migration |

### Pace (2026-10-05, migration `2026-10-05-embassy-pace`)

The Embassy work is done by part-time liaisons at their own pace (owner 2026-10-05). Each person sets how many contacts a
week they take on and a reminder mail **to themselves**; every 4 weeks the app asks whether the pace is right.
Ambassadors / admins see everyone's pace, answers and numbers. Nothing here ever mails a contact. Code:
`Domain\Embassy\EmbassyPace` (pace, portion, team), `Domain\Embassy\EmbassyReminders` (cron + mails). Tables
`embassy_pace` (one row per person: `per_week`, `reminder`, `onboarded_at`, `asked_at`, `reminded_at`) and
`embassy_checkins` (every answer with the pace before / after). Before the migration: `GET /me` says `pace: null`, every
endpoint below answers `503 not_available`, the cron URL runs only the inbox sync (`reminders: null`).

`pace` = `{ per_week, reminder, onboarded_at, asked_at, checkin_due }` – `per_week` 1–100 (preset 10), `reminder`
`weekly` (Monday mail, the preset) | `daily` (every working day Mon–Fri) | `off`, times ISO UTC, `checkin_due` = now ≥
(`asked_at` ?? `onboarded_at`) + 28 days. `null` = not onboarded: the app shows the onboarding.

| Method | Path | Body → answer |
|---|---|---|
| PUT | `/embassy/pace` | `{ per_week?, reminder? }` → `{ status, pace }` – the first call is the onboarding (`onboarded_at` = `asked_at` = now; missing values = 10 / `weekly`), later calls change what is given. `per_week` a whole number 1–100 (`400 invalid_pace { field, min, max }`), `reminder` (`400 invalid_reminder { field, allowed }`) |
| POST | `/embassy/pace/checkin` | `{ answer: less \| fine \| more }` → `{ status, pace }` – per week −5 / 0 / +5 (floor 1, cap 100), `asked_at` = now, the answer stored in `embassy_checkins`. `400 invalid_answer`, `409 not_onboarded` |
| GET | `/embassy/portion?owner=me\|<user id>` | the person's weekly portion (below). Somebody else's only for ambassadors / admins (`403 forbidden { role }`; unknown user `404`) |
| GET | `/embassy/team/pace` | ambassadors / admins (`403 forbidden` otherwise) → `{ status, items: [{ user: { id, email, access }, pace \| null, owned, weeks: [{ start, done }] (the last 4 weeks, oldest first, this week last), last_checkin: { at, answer, per_week_before, per_week_after } \| null }] }` – everyone with an Embassy role, by email |
| GET, POST | `/embassy/cron?key=…` | the host's daily job (no session) → `{ status, inbox, reminders }` (below) |

**The weekly portion** (`GET /embassy/portion`):

```
{ status, today: "YYYY-MM-DD",
  week: { start: "YYYY-MM-DD" (Monday), end (Sunday), pace, done, left },
  today_count, today_done,
  items: [{ group: "due" | "quiet" | "first", hint: { kind, … }, lead, org, people, last_activity }],
  more: { due, quiet, first },
  owned }
```

- The week is Monday–Sunday in the API's time zone (like `next_at`). `pace` = the person's `per_week` (10 when not
  onboarded). `done` = distinct organisations the person contacted this week (`mail_out`, `call` of any outcome, `dm`,
  `meeting` logged by them – mails sent from the app count; notes and replies don't). `left` = max(0, pace − done).
- `items`: at most `left`, **one per organisation** (an organisation with several leads shows once, with its most urgent
  lead), never a do-not-contact organisation, only the person's own leads, in this order: (1) `due` – next date today or
  earlier, oldest first; (2) `quiet` – "answered before, quiet now" (the `quiet` list filter, 90 days); (3) `first` –
  stage research / ready, never contacted (no mail_out / call / dm / meeting on the lead), no date ahead; tier A first.
  `lead`, `org`, `people` (those that may be contacted), `last_activity` = the same shape as `GET /today`'s items.
  `more` = what did not fit this week, per group (counted once per organisation).
- `today_count` = how many of `items` (from the top) are today's slice: what was left this morning (pace − done before
  today), spread over the working days left incl. today (Mon–Fri; ceil), minus what was done today (`today_done`) –
  so the slice shrinks as the person works and does not refill the same day. Saturday / Sunday: everything left. Capped
  at the number of items.
- `owned` = all leads the person owns (0 → the app says "add your first contacts, or take unowned ones").
- `hint` – why the item is on the list, for the app to say in de / en (the reminder mail renders the same):

| `kind` | fields | when |
|---|---|---|
| `due` | `date` (the next date) | due, no more specific reason (no activity yet, a reached call, a meeting, a DM, a note) |
| `mail_no_answer` | `days`, `subject?` | the last entry is our mail (`subject` when sent from the app) |
| `voicemail` | `days` | the last entry is a call → voicemail |
| `no_answer` | `days` | the last entry is a call → no answer |
| `call_back` | `date` | the last entry is a call → call back on `date` |
| `replied` | `days`, `subject?` | the last entry is their reply |
| `answered_then_quiet` | `date`, `days` | group `quiet`: their last reply / meeting / reached call |
| `no_contact_yet` | – | group `first` |

`days` = whole days from that entry's local date to today.

**Reminders + cron.** `GET|POST /api/embassy/cron?key=<EMBASSY_CRON_KEY>` – or the key as the HTTP Basic password (the
host's cron calls a URL and cannot set headers; compared in constant time). `EMBASSY_CRON_KEY` empty → `404` (off);
missing / wrong key → `403 forbidden`. All-inkl: KAS → Tools → Cronjobs → URL
`https://api.scutoons.com/api/embassy/cron?key=…`, daily at 07:00. Locally: `php bin/console embassy:cron` (same job).
It runs (a) the inbox sync (`inbox` = like `POST /inbox/sync`, no throttle; `null` when no IMAP host is configured) and
(b) the due reminder mails: `reminders: { sent, skipped, failed }` (`null` before the migration).

- `weekly`: on Monday – or the first run of the week when Monday's was missed; `daily`: Mon–Fri; `off`: never. At most
  one mail per local day (daily) / week (weekly) (`reminded_at`; a failed send is tried on the next run). Only people
  who still have an Embassy role. No mail when the portion has no items and no check-in is due (`skipped`).
- The mail: template `embassy_portion` (admin app → Emails; from `MAIL_FROM`, in the account's language de / en, a
  `mail_log` row): "This week: X of Y contacts done", the items as "• organisation · person – hint" (weekly: the week's
  items; daily: today's slice), "+N more if you have time", the check-in line when due, a button to the Today page
  (`EMBASSY_URL`), and how to change the reminder (on Today).

### Stores (2026-10-02, migration `2026-10-02-embassy-stores`)

Organisation type `store` (new) and `record_shop` are **stockists** (`Embassy::STOCKIST_TYPES`): they sell to readers.
Fields on `embassy_orgs` (in every organisation answer, edited with `POST/PUT /orgs`): `listed` (bool, "show on
scutoons.com"), `independent` (bool, small / independent vendor – listed first), `address`, `opening` (free text ≤ 255),
`carries` (product ids of the shop catalog; unknown → `400 invalid_product { allowed }`; the import unites them).
`GET /embassy/me` adds `stockist_types`. The public read is `GET /api/stockists/` (`Domain\Embassy\Stockists`,
endpoint table above): only `listed` stockists with at least one product still in the catalog, only `id, name, type,
independent, city, country, address, website (http(s) only), opening, carries` – never people, email, phone, notes, tags,
tier, source, leads or activities. Before the migration ran it answers an empty list. Local fake data:
`php bin/console sample-stores [--remove]` (local dev database only).

## Access tokens

`/access/` (when the code grants `catalog`) and `/me/` `access` (when unlocked) include `access_token`:
`base64url(payload) "." base64url(HMAC-SHA256(payload part))`, payload `{ v:1, perms, exp, sub }`,
`exp = min(code expiry, now + 30 days)`, `sub = "code:<keyed hash of the code>"` or `"user:<id>"`. The key is derived
from `AUTH_SECRET` with its own label; rotating `AUTH_SECRET` invalidates all tokens. `AccessTokens::verify($token)`
returns the payload or null – for a later server-side content gate (nothing checks the token yet).

## Revoke + activity statistics

- **Revoke** one code (admin API `POST /api/admin/codes/{code}/revoke`, or the legacy SPA "Stats"): a revoked code
  answers `410 revoked` in `/access/`, `/code/`, `/validate/` and claims; `/me/` access ignores it; the landing page says
  "This code is no longer valid". Unrevoke restores it. Both are logged as events.
- **Events** (`code_events`, append-only, `src/Domain/Events/EventLog.php`): `scan` (landing page: the qr app's `/code/?c=&scan=1`, trusted proxy only, also for expired / revoked codes), `access` (at most
  once per code + device per UTC day), `claim`, `claim_refused`, `login` (one per owned code at sign-in), `signup`,
  `revoke`, `unrevoke`, `expiry` (an admin changed the expiry). Logging never breaks a request.
- **Admin views**: `/api/admin/dashboard`, `/api/admin/codes`, `/api/admin/events` (and the legacy `generate/stats.php`,
  `code-events.php`, `revoke.php`).

### Privacy

Per event: the code, the event type, the time (UTC), optionally the toon, the account id for `claim`/`claim_refused`/
`login`/`signup`/signed-in `access`, `device_hash` = HMAC of the browser's random `X-Device-Id`, `ip_hash` = HMAC of the
IP with a **daily** salt derived from `AUTH_SECRET` + UTC date. Never stored: raw IP, email, user agent, the device id
itself. Code views and statistics show no emails or user ids (only "account: yes"); the users views are the place for
emails.

Accounts store the email, the signup code and the news opt-in (`marketing_opt_in`, unchecked by default, with the time
of the last change as consent record). Export the opted-in addresses with
`SELECT email FROM users WHERE marketing_opt_in = 1` when sending news. Retention suggestion: delete events older than
13 months (`DELETE FROM code_events WHERE created_at < NOW() - INTERVAL 13 MONTH`).

## Entities (the content store, creator)

Every toon-related document (toon entry and settings, seasons, chapters, VN scenes, map, cast, credits, characters,
moods, wanted images, people, roles, events) as versions in `entity_versions`, keyed by **entity key** (agents/DATA.md §2):
`toon:<toon>`, `toon-settings:<toon>:<l>`, `season:<toon>:<n>:<l>`, `chapter:<toon>:<n>:<l>`,
`scene:<toon>:<chapter>:<name>:<l>`, `locations:<toon>:<l>`, `routes:<toon>:<l>`, `cast:<toon>`, `credits:<toon>`,
`characters`, `moods`, `asset-requests`, `people`, `roles`, `events`, `colorations` (the custom collage presets),
`script:<toon>:<l>` and `storyboard:<toon>:<n>` (creator only – "Storyboard" below). Every
save is a new version; per key at most **one** version is `published`, the newest is the working copy. Readers use the
library (below); everything here needs a content editor: role `creator` – or, **for now** (owner 2026-10-01), `admin`
(`Roles::CONTENT_EDITORS`, see "Roles"); otherwise `401` / `403 forbidden { role: "creator" }`.

Hosted chapter drafts (#301) use the signed-in account's toon scope, including for a paired deck. `draft=1`, an
explicit version and the newest-version check require access to the chapter's toon. The creator's chapter index and
bulk reads include only chapters in that scope. Wrapped reads and history also require the content editor role.
Library chapter previews use the same toon scope. Public chapter reads use the library's publication rules.

Admins can read or replace an account's list with `GET` or `PUT /api/admin/users/{id}/toon-grants`. The request to
replace it is `{ "grants": [{ "toon": "<id>", "access": "use" }] }`. `access` is `use` or `owner`, and an empty
list revokes all entries. Admins can read every toon. Creators can read both kinds of entry on their list. Other
signed-in accounts can read their `owner` entries. A request outside the scope returns `403 toon_access_required`.

**Clearance (#1247, epic #1147).** A clearance rule on the account lets paid spores run: `paid` = may run paid services
registered through a driver (gen-AI services, a rented GPU). An admin switches it on at the user with
`PUT /api/admin/users/{id}/clearances/paid` and off with `DELETE` (both answer `{ changed, clearances }`; `400
unknown_clearance`, `404` unknown account, `403 not_for_ai` for a token). `GET /api/admin/users/{id}` carries
`clearances`. The one check is `GET /api/me/clearances` → `{ clearances: ["paid"], paid: true }` for the signed-in
member (a session, a paired deck or editor, a token; `401` signed out). The rule holds while it is on; nobody holds it
by role, admins included. The spore runner (deck-spores `clearance`) asks it: without `paid` a paid spore does not run
and its card says why; free and local spores need none. No budget yet (#1147).

- **Validation** (minimal, the creator checks the TypeScript types): a valid key (`400 invalid_key`), body JSON object
  or array, `CONTENT_MAX_BYTES` (default 2 MB). JSON is decoded as objects and stored re-encoded (unescaped
  unicode/slashes), so `{}` stays `{}`.

| Method | Path | Body / query → answer |
|---|---|---|
| GET | `/entities?toon=<toon>` | `{ entities: [{ key, kind, toon, locale, latest, published, versions, latest_at?, latest_message?, latest_author? }] }` (`toon=` empty: the platform-wide ones; no `toon`: all; `latest_*` only for a key whose newest version is not published – the creator's "publish down the tree", BACKLOG 10.60) |
| GET | `/entities/<key>` | the published version as raw JSON (`no-store`, `X-Content-Version`/`X-Content-Status`) · 404 when nothing is published |
| GET | same `?draft=1` / `?version=<id>` | the newest version / that version · 404 |
| GET | same `…&wrap=1` | `{ status, version: meta, published: { id, created_at } \| null, content }` |
| PUT | `/entities/<key>` | `{ content, message?, base? }` → `{ status, unchanged, version: meta }`; `base` not the newest → **409 `conflict`** `{ latest: meta }`; a chapter / scene that adds placements of a catalog item over its `placements` (every toon together) → **422 `item_limit`** `{ problems }` (BACKLOG 10.39) |
| GET | `/catalog/items/<id>/placements` | (creator) `{ status, item, limits: { placements, max_world }, placements: [{ key, toon, count }], total, owners }` – where the item is placed (each chapter / scene with the more of its newest and its published version; neutral documents only) and how many accounts own it · 404 `unknown_item` |
| GET | `/entities/<key>/versions?limit=` | `{ versions: [{ id, status, created_at, author, author_email, message, size }] }` newest first |
| POST | `/entities/<key>/publish` | `{ version? }` (default: newest) → `{ version }` · 404 for a version of another key |
| POST | `/entities/publish` | `{ versions: [{ key, version? }], partial: true, with_dependencies? }` → `{ published: [{ key, version }], refused: [{ key, code, reason }], review: [key], added: [{ key, needed_by }] }` – every Publish of the creator (#803): dependency order (`PublishOrder`: modules → instruments → presets → rigs → … → content → deck scenes through the core's check), each unit on its own, what depends on a refusal skipped with the reason; `with_dependencies` takes the unpublished draft dependencies along (`PublishDependencies`). Without `partial`: all or nothing, no scenes |
| POST | `/entities/publish/plan` | `{ versions: [{ key, version? }] }` → `{ entities: [index row + needed_by], refused: [{ key, code, reason }] }` (a key the server does not read is named in `refused`, the rest is planned) – the unpublished draft dependencies a Publish of these takes along, transitively (a scene → its modules, fillers, rigs, rig presets; a rig → instruments, presets, policy module; a preset → instrument, parent; an instrument → modules); factory modules, removals and drafts equal to the published document are never named |
| POST | `/entities/<key>/unpublish` | → `{ unpublished: n }` |
| POST | `/entities/<key>/restore` | `{ id, message? }` → `{ version }` – that version (of this key) as the newest **draft** |

`meta = { id, key, kind, toon, locale, status, created_at, author, author_email, message, size }`. Errors:
`400 invalid_key|invalid_toon|invalid_json|missing_content`, `413 content_too_large`, `422 invalid_content`,
`401 unauthorized`, `403 forbidden` (`role: "creator"`).

### Is there a newer version (2026-11-24, #858 – RULES H19; no migration)

One question for every app that holds an item open (the creator's editors, the deck's show): "is the version I hold
still the newest?" – asked when the window gets the focus and every 30 s while it is visible, the answer is the Reload
notice. `Http\NewestVersion`; tests `NewestVersionApiTest`.

| Method | Path | Who (the item route's own read rights, never wider) |
|---|---|---|
| GET | `/entities/<key>?only=version` | a content editor (creator, admin); `show:` → 403 (go to `/shows`), `scene:` → 400 `wrong_route` |
| GET | `/scenes/<id>?only=version` | a content editor (the newest of a scene is a draft) |
| GET | `/shows/<id>?only=version` | role `live` |

- **Request:** the member's session (cookie or Bearer) or a deck's token `Authorization: Bearer scd_…` (a deck reads with
  its paired member's roles, "Decks"), plus `If-None-Match: "<id>"` – the version id the client holds, in double quotes
  (a list and `W/"<id>"` are taken too). Other query parameters are ignored.
- **`200`** `{ "status": "success", "key": "<entity key>", "version": <id> }` – `version` is the id of the key's newest
  version, draft or published (the same id as `version.id` of `?draft=1&wrap=1`, `/shows/<id>?draft=1`, and of a save's
  answer). Headers `ETag: "<id>"`, `Cache-Control: private, no-cache`, `Access-Control-Expose-Headers: ETag`.
- **`304 Not Modified`**, no body, the same `ETag`: the held id is the newest.
- **A newer version** = a `200` whose `version` differs from the held id: a save, restore or revert anywhere (another
  window, another member, the MCP). A publish changes no id (it marks a version live), so it brings no notice. After its
  own save a client holds the id the save answered, so its own save never answers 200.
- **Errors** as reading the item: `401 unauthorized` · `403 forbidden` (missing role; `not_for_deck` never – it is a GET) ·
  `404 not_found` nothing stored under the key · `400 invalid_key`.
- **The client** (`@scutoons/api` `newestVersion(client, key, held)` → `{ state: "same" }` | `{ state: "newer", version }`;
  `itemPath(key)` picks the route by the key's kind): a
  newer version is never loaded by itself – the app says "A newer version is there" with Reload; unsaved local changes
  are not dropped without a confirm. The refused save (`409 conflict`) stays the backstop.

**Seeding / interchange** – a local database gets production's content from the production seed (docs/DATABASE.md);
`php bin/console import-content <folder> [--toon=] [--only=<kinds>] [--update] [--dry-run] [--sql]`, `export-content <dir>` (see [DATABASE.md](DATABASE.md)); the path ↔ key mapping of the
JSON folder layout is `Console\ContentFiles`. Migration `2026-09-30-entity-keys` created `entity_versions` from the
former path-keyed `content_versions` (same ids).

## Flow index (the creator's SCUTOONS-wide Flow, 2026-10-06)

`GET /api/creator/flow-index` (role creator, `Domain\Content\FlowIndex`) – from the NEWEST version of every chapter /
scene / season / toon document (drafts included; a legacy per-locale chapter only when it has no neutral document;
ref groups read through their scenes):
`{ toons: [{ id, title, status, seasons: [{ number, chapters: [{ number, status }] }] }], edges: [{ source: { toon,
chapter, group }, target: { type, value, label?, anyOf? }, kind: 'jump' | 'choice' | 'end', label? }], dead: { <toon>:
{ unread, unset, points, labels } } }`. `edges` = every jumpTo event, choice that jumps and authored group end (group
scripts, slice triggers, item taps); `dead` = @scutoons/content `deadThings`' rules (variables set but never read / read
but never set, script points and group labels nothing jumps to). Cached under the version ids it was built from (the
library's cache, nothing to invalidate).

`GET /api/creator/story-events` (roles creator, admin or `live` – #555; `401` / `403 forbidden`; `FlowIndex::storyEvents`) – per toon and
chapter the story events of the NEWEST chapter version (#521: `{ id|null, type, characters, excerpt|null, group|null, groupIndex }`)
and the questions of its PUBLISHED version (#550: `choices: [{ event|null, group|null, options: [{ id|null, label: { <locale>: text } }],
version }]` – a showChoices with the addChoices before it; none while never published). Read by the deck editor's show rows.

## Storyboard (2026-10-20, #120 / #121 – migrations `2026-10-20-storyboard-generations`, `2026-10-20-storyboard-import`, `2026-10-21-storyboard-provider-jobs`)

The storyboard's data on the server (agents/research/STUDIO-IN-CREATOR.md §2.2). Content editors (creator, admin:
`401` / `403 forbidden { role: "creator" }`); an AI connection reads and writes all of it (only the admin's emptying is
refused). Code: `Domain\Storyboard\{Generations, GenerationJobs, GenerationBudget, EuroRates, RefLinks, WorkStorage}`,
`Domain\Storyboard\Generators\*`, `StoryboardController`.

- **The document** is an entity: `storyboard:<toon>:<n>` (the chapter's number, language-neutral) = `{ storyboard: 2, toon,
  chapter, scenes: [scene] }` (the type: @scutoons/content `storyboard/`, #119; not schema-checked on the server yet).
  Creator only like the screenplay (`EntityKey::CREATOR_ONLY_KINDS`: no library endpoint, never in a snapshot or the
  production seed), versions + drafts through `/api/entities` ("Entities") – the MCP's `read_entity` / `save_draft`.
  The import migration stored catpope 3 / 4 / 5 from `storyboards/catpope/s1c*/scene-*.json` (scenes by `source.scene`) as
  published versions, `import (2026-10-20-storyboard-import)`; generated by `server/tools/storyboard-import/main.ts`
  (`--check`: the committed file still matches the files). Only where the toon exists; a stored storyboard is kept.
- **Generations** (`storyboard_generations`, one row per still / video – the budget ledger and the review): `generation =
  { id, toon, chapter, shot, kind: image|video, take, parents: [id], inputs, generator, model, mode, job, status:
  queued|running|succeeded|failed|cancelled, progress, prompt, seed, ratio, duration, ms, estimate, cost, currency, file,
  file_hash, machine, work_path, result_url, result, work_url, mark: review|rejected|null, marked_at, approved, dataset,
  note, error, params, created_by, author, via, created_at, updated_at }` – `file` = the name in the member's workspace
  folder, `machine` = where it is (a member's label, or `work` = the work storage, then `work_path` names it), `via` = the
  AI connection's name. A **record** (`POST` with `file` / `machine` / `status`) is a finished local / uploaded
  generation; `job` or a queued / running status there is `422 invalid_generation`. **Provider jobs** below.
- **Provider jobs** (#121, research/STUDIO-IN-CREATOR.md §2.5) – PAID, started by the server, no worker. Generators
  (`GET /storyboard/generators`): `luma-image` (Luma Agents API, uni-1 / uni-1-max, USD per image: 0.0404 / 0.1000 from
  text, 0.0434 / 0.1030 with one input image, + 0.0030 per more, ≤ 9; a `still` reference = `image_edit`), `runway`
  (gen4_turbo 5 · gen4.5 12 credits/s image → video 2–10 s; aleph2 28 credits/s, ≥ 56, video → video ≤ 30 s; 1 credit =
  0.01 USD), `gemini-image` (listed, `unavailable`: its answer is the image inline – nothing to poll, nowhere to keep
  it). A provider without its key: `configured: false` + `setting` (the key's name – never the key).
  `POST /storyboard/generations` with `{ toon, chapter, shot, generator: luma-image|runway, model, prompt?, references?:
  [{ role: still|control|keyframe|reference|character|style, work: <a work-storage file> | url: <public https, a CDN
  asset> }], params?, aspect? (the shot's – the ratio snaps to the provider's), take?, parents?, note? }` (no `file` /
  `machine` / `status` – that is a record) → **the budget gate** → the row (`queued`, `estimate` + `currency` reserved) →
  the provider's start call, exactly once (never retried) → `job` = its task id → `201`. A refused start: `502
  provider_failed { item }` (the row `failed`, cost 0); no answer: the same, but the estimate is booked (it may have been
  billed). `GET …/{id}` and the list ask the provider about open jobs (the list: at most 10 per call) at most once per
  `GENERATION_POLL_SECONDS` (5) – `running` + `progress`; `succeeded` books `cost` (the provider's when it reports it –
  Runway's credits –, else the estimate: Luma reports none) and stores `result_url` (Luma's expires after 1 h, Runway's
  after 24–48 h); `failed` books the provider's cost (Luma refunds content_moderated / generation_failed /
  output_not_found = 0), else the estimate. `GET …/{id}/result` streams the provider's result through the API (browsers
  the provider's CORS blocks) – nothing is stored; the MCP's `check_generation` saves it into the member's workspace
  folder and `PUT`s `file` + `file_hash` + `machine`. `POST …/{id}/cancel`: Runway only (Luma `409 not_cancellable`); a
  queued job costs 0, a running one its estimate. Tokens (AI connections) may start paid jobs (owner 2026-10-20); the row
  says who (`created_by`, `via`).
- **The budget gate** (owner 2026-10-09, research/STORYBOARD.md §7 "Budget"): the runtime setting `generation_budget`
  (whole euros, admin → Settings; default `GENERATION_BUDGET`). Spent = every booked `cost` (records too), reserved =
  the `estimate` of the open jobs; a job starts only when spent + reserved + its estimate ≤ budget – under a database
  lock, so two starts can't share the last euros. Else `402 budget_exhausted { spent, reserved, budget, estimate,
  currency: EUR }` (nothing is started, nothing booked); **no budget (0, the default) = `402 no_budget`: paid jobs are
  off until the owner sets one.** Raising it opens the gate at once; running jobs always finish. Money stays in the
  provider's currency in the rows (a row without one counts as USD); the gate and the display convert at the ECB's
  euro reference rate (`EuroRates`: fetched from `ECB_RATES_URL` at most once a day, cached; the fixed fallback of
  2026-10-19, 1 EUR = 1.1225 USD, until the ECB answers – `rate.source`).
- **Signed reference links**: the work storage is private, the providers fetch references by URL – a `work` reference
  goes to the provider as `<API_URL>/api/storyboard/ref/<toon>/<chapter>/<name>?expires=&sig=` (no session; an HMAC of
  toon, chapter, name and expiry with a key derived from `AUTH_SECRET`; GET only; `STORYBOARD_REF_MINUTES`, 15). A bad
  or expired link is a plain 404. The row's `inputs` keep `{ role, work | url }`, never the signed link.
- **The work storage**: files members share for review, on the API host's disk under `STORYBOARD_WORK_PATH` (default
  `storage/storyboard-work/<toon>/<chapter>/<name>` – outside the web root and `media/`, never the CDN, protected from the
  deploy), served only through the API to content editors (`Cache-Control: private, no-store`). png / jpeg / webp / mp4 / webm,
  checked by name, `Content-Type` and the first bytes; at most `STORYBOARD_WORK_MAX_BYTES` (256 MB; a raw `PUT` body, so
  PHP's `post_max_size` doesn't apply – the host's request body limit and its disk do). A changed file gets a new name.

| Method | Path | Body / query → answer |
|---|---|---|
| GET | `/storyboard/generations?toon=&chapter=[&shot=]` | `{ status, items: [generation] }` oldest first (at most 5000) · `400 invalid_toon\|invalid_chapter` |
| POST | `/storyboard/generations` | a record: `{ toon, chapter, shot, kind, generator, file, machine, file_hash?, work_path?, take?, parents?, inputs?, model?, mode?, status?: succeeded\|failed\|cancelled, prompt?, seed?, ratio?, duration?, ms?, estimate?, cost?, currency?, mark?, approved?, dataset?, note?, error?, params? }` → `201 { status, item }` · `422 invalid_generation { field }` (also an unknown field; `file` + `machine` required when succeeded; `work_path` must exist) |
| POST | `/storyboard/generations` | a **paid provider job**: `{ toon, chapter, shot, generator, model, prompt?, references?, params?, aspect?, take?, parents?, note? }` → `201 { status, item }` (queued, `job`) · `402 no_budget\|budget_exhausted { spent, reserved, budget, estimate, currency }` · `409 generator_not_configured { generator, setting }` · `422 unknown_generator\|generator_unavailable\|invalid_job { field }\|invalid_generation { field }` · `502 provider_failed { item }` |
| POST | `/storyboard/generations/estimate` | the job body → `{ status, estimate: { amount, currency, kind, mode, model, ratio, duration, seed, note, generator, budget } }` – nothing started or booked |
| GET | `/storyboard/generators` | `{ status, generators: [{ id, label, configured, setting, paid, unavailable, kinds, models: [{ id, label, kind, mode, refs, ratios?, durations?, price }] }], budget }` |
| GET | `/storyboard/budget` | `{ status, budget: { currency: EUR, budget, spent, reserved, left, rate: { eur_per_usd, usd_per_eur, date, source: ecb\|fallback } } }` (also in `GET/PUT /admin/settings`) |
| POST | `/storyboard/generations/{id}/cancel` | `{ status, item }` · `409 not_open\|not_cancellable` · `502 provider_failed` |
| GET | `/storyboard/generations/{id}/result` | the provider's result passed through (`Cache-Control: private, no-store`) · `409 no_result` · `410 result_gone` (the provider's link ran out) · `502 provider_failed` |
| GET | `/storyboard/ref/{toon}/{chapter}/{name}?expires=&sig=` | (no session – the signed link) a work file for a provider, `Range` like the work storage · 404 |
| GET | `/storyboard/generations/{id}` | `{ status, item }` (an open provider job asked about first) · 404 |
| PUT | `/storyboard/generations/{id}` | `{ mark?, approved?, dataset?, note?, machine?, work_path?, file?, file_hash? }` → `{ status, item }` (`marked_at` set with the mark) · 422 as above (`status` / `job` are the generator's) |
| PUT | `/storyboard/work?toon=&chapter=&name=` | raw body → `201 { status, file: { name, type, size, sha256, url, created } }`; the same bytes again `200` (`created: false`) · `409 exists` · `400 invalid_name` · `422 invalid_type\|content_mismatch\|empty_file` · `413 file_too_large` |
| GET | `/storyboard/work?toon=&chapter=` | `{ status, items: [{ name, type, size, modified_at, url }] }` |
| GET | `/storyboard/work/{toon}/{chapter}/{name}` | the file; `Range: bytes=…` → `206` (at most 8 MB per answer), `416` past the end · 404 |
| DELETE | `/admin/storyboard/work/{toon}/{chapter}` | (admin, not an AI connection) → `{ status, deleted, bytes }` – after the chapter's release |

Before the migration the generation endpoints answer `503 not_available`.

### Handheld pairing (#126, #469 – migration `2026-11-10-storyboard-pairings-relay`)

The handheld camera's phone and the member's PC meet in ONE relay session on the live road (QUIC first, the WebSocket
last; agents/research/HANDHELD-CAMERA.md): a PC asks for a one-time code and gets with it a fresh relay session (`H` + 11 characters) and its own `conductor`
token for it; the phone claims the code and gets the session and a `handheld` token for it. Both tokens are the relay's
HMAC tokens (`LIVE_TOKEN_SECRET`, LiveSessions; `dev` without a secret) and last 12 hours (`Pairings::TOKEN_HOURS`); the
relay refuses a handheld without one (deck/relay `check_token`). The poses never pass PHP. The phone has **no session**:
the code (22 characters base64url, 128 bits, case-sensitive) is its only right – ONE claim; nothing else of the API opens
with it. A code lives 10 minutes (`Pairings::MINUTES`); a wrong or expired code is a plain 404, a used one `409 claimed`;
a new pairing sweeps the expired rows; a member holds at most 10 unclaimed pairings. The claim counts against
`pairing:<ip>` (1200 per hour). Code: Domain\Storyboard\Pairings, Http\Controllers\StoryboardPairingsController.

| Method | Path | Body / query → answer |
|---|---|---|
| POST | `/storyboard/pairings` | (content editor) `{ toon, chapter, shot? }` → `201 { status, pairing: { code, toon, chapter, shot, expires_at, session, token, dev } }` · `400 invalid_toon\|invalid_chapter` · `422 invalid_pairing { field }` · `429 rate_limited` (10 open) |
| POST | `/storyboard/pairings/{code}/claim` | (no session) → `{ status, claim: { shot, session, token } }` · `409 claimed` · 404 |
| DELETE | `/storyboard/pairings/{code}` | (its creator) → `{ status }` – Disconnect / a new code |

Before the migration the pairing endpoints answer `503 not_available`.

## AI connections (personal access tokens, 2026-10-09 – migration `2026-10-09-api-tokens`)

A member's own AI (Claude Desktop / Claude Code running the SCUTOONS MCP server, tools/mcp/README.md, agents/MCP.md §3)
signs in with a personal token from the account page ("AI connections"). Code: `Domain\Auth\ApiTokens`,
`ApiTokensController`, `Http\ApiTokenScope`.

- `Authorization: Bearer sct_…` – taken like a session (`CurrentSession`): the account's CURRENT roles, so every role
  check applies unchanged. Only the SHA-256 is stored; the token is shown once. `last_used_at` at most once a minute.
- **Members only** (owner 2026-10-09): creating one needs creator / liaison / ambassador / admin (`403 no_member_role`);
  a token stops working (401) once its account has none of those roles left. At most 20 per account (`409 too_many`).
- **Refused for a token** (`403 not_for_ai` – the member does it in the app): `POST /entities/<key>/publish|unpublish`,
  the batch `POST /entities/publish` (#100), `PUT /assets/replace` (new bytes under a live file), `POST /reviews/publish|return`,
  `POST /embassy/orgs/{id}/mail`, `DELETE /embassy/orgs/{id}`, `POST /embassy/import`, every `/admin/*` call but GET /
  HEAD and `POST /admin/proposals`, `POST /auth/session|logout`, `/me/tokens*`, `/me/decks*`. The path is matched decoded, as the router
  sees it (`%61dmin` = `admin`). Invites and gifts are allowed – what the admin's campaigns and the limits allow the
  member (owner 2026-10-21).
- A save through a token is signed "(AI: <connection name>)" in the version message.
- **Six months** (owner 2026-10-09, migration `2026-10-09-tokens-expire`): `expires_at` = made / last renewed + 182 days;
  expired → 401. Renewing (`POST /me/tokens/{id}/renew`, a real sign-in) moves the SAME token six months on – nothing to
  set up again. Used within its last 14 days, its member gets ONE mail per period (`ai_token_expiring`, `reminded_at`) –
  no cron: a token nobody uses needs no reminder.
- Before the migration the endpoints answer `503 not_available`.

| Method | Path | Notes |
| --- | --- | --- |
| GET | `/me/tokens` | `{ status, member, items: [{ id, name, created_at, last_used_at, expires_at, expired }] }` – `member`: the account may have tokens (readers can't; `items` empty then) |
| POST | `/me/tokens` | `{ name }` → `201 { status, token, item }` – `token` only here · `400 name_required` · `403 no_member_role` · `409 too_many` |
| POST | `/me/tokens/{id}/renew` | → `{ status, item }` – six more months from now (also an expired one) |
| DELETE | `/me/tokens/{id}` | → `{ status }` – revoked: the next call with it answers 401 |

A real session only (cookie or a session Bearer); CORS allows DELETE there.

## Decks (cyberdecks, 2026-10-29, #180 – migration `2026-10-29-decks`)

Handshake, then approval, then data (agents/research/CYBERDECKS.md §9). Code: `Domain\Decks\Decks`, `DecksController`,
`Http\DeckTokenScope`; the deck's client: `deck/link` (Rust).

- **Identity:** every deck has its own Ed25519 key pair (made at first boot, the private key never leaves it). One row per
  public key; `public_key` = 32 bytes as hex.
- **Request:** the deck sends its key (+ build, class, hostname) and shows the code (6 characters from
  `ABCDEFGHJKMNPQRSTUVWXYZ23456789`, shown `K7Q-42M`; typed in any case, dashes / spaces ignored). A pending request ends
  after 10 minutes (expired rows are swept); asking again while it waits gives the same code. 30 requests per client IP
  and hour (`deckreq:`), polling and tokens 1200 (`deckpoll:`).
- **Approval:** a signed-in member – **every member, readers included** – approves the code on the account page; the
  deck becomes theirs (`mapping` member; role / Live session later). Lifetime set there like the AI connections:
  `days` 1–182 (default 182), optional `idle_days` (ends when the deck was not seen that long); renew moves it `days` on
  from now (also an expired one), one reminder mail per period (`deck_expiring`) when the deck renews within its last
  14 days. Wrong codes: 20 per member and hour (`deckcode:`), then 429. At most 50 decks per member (`409 too_many`).
- **Tokens:** within the approval the deck asks for a challenge (single use, 2 minutes) and signs
  `scutoons-deck-token:v1:<challenge hex>:<public key hex>` → a token `scd_…` for 1 hour (only its SHA-256 stored, one
  per deck). `Authorization: Bearer scd_…` = the member's account, **read-only** (`DeckTokenScope`, `403 not_for_deck`):
  GET / HEAD only, never `/me/decks*`, `/me/tokens*`, `/auth/*` (the write scope `rigs` and column `decks.scopes` are gone, #302).
  The handshake routes ignore the session.
- **The native editor** asks the same way with `kind: "editor"` in `/decks/request` (default `deck`; a key that asks as the
  other kind starts over). Pending and listed items carry `kind`; only a creator or an admin approves an editor (`403
  forbidden`). Its token is `sce_…` (`EditorTokenScope`, `403 not_for_editor`): reads like a deck, plus the draft saves
  `PUT /entities/<key>` and `PUT /shows/<id>`; no publish, no other write. It stops when the member loses the creator role.
- **Revoke / expiry:** the token stops at once (401); the next challenge answers `401 revoked | expired`, an unknown key
  `401 unknown_deck`, an expired request `401 request_expired` → the deck asks again (the same row goes back to pending,
  nothing of the old approval stays).
- Managing decks is a real sign-in (session cookie or session Bearer): AI connections get `403 not_for_ai`.
- Before the migration the endpoints answer `503 not_available`.

| Method | Path | Notes |
| --- | --- | --- |
| POST | `/decks/request` | `{ public_key, build?, class?, hostname? }` → `201 { status, deck: { status: pending, id, code, expires_at } }`, or `200 { deck: { status: approved, id } }` while its approval holds · `400 invalid_public_key` · `429` |
| POST | `/decks/challenge` | `{ public_key }` → `202 { deck: { status: pending, id, code, expires_at } }` · `200 { deck: { status: approved, challenge, expires_at } }` · `401 unknown_deck / request_expired / revoked / expired` |
| POST | `/decks/token` | `{ public_key, challenge, signature }` (64 bytes hex) → `{ status, token, expires_at, approval_expires_at, deck: { id, name } }` · `401 bad_challenge / bad_signature / not_approved / revoked / expired` |
| GET | `/me/decks` | `{ status, items: [{ id, name, hostname, build, class, mapping, approved_at, last_seen_at, expires_at, lifetime_days, idle_days, expired }] }` |
| GET | `/me/decks/pending?code=` | `{ status, deck: { code, hostname, build, class, expires_at } }` – the pairing page shows it before approving · `404 unknown_code` |
| POST | `/me/decks/approve` | `{ code, days?, idle_days?, name? }` → `{ status, item }` · `400 invalid_days / invalid_idle_days` · `404 unknown_code` · `409 too_many` |
| POST | `/me/decks/{id}/renew` | → `{ status, item }` |
| DELETE | `/me/decks/{id}` | → `{ status }` – revoked |

## Live: shows and sessions (2026-11-10, #90 – migration `2026-11-10-live-role`, role `live`)

`ShowsController`. One show document per conductor, the seats saved in the parent's (agents/research/SHOW.md §4b), stored as
`show:<id>` in entity_versions; `/api/entities` refuses `show:` keys (403, `role: live`) – creator and admin do not imply `live`.
- `GET /api/shows` every show with its newest draft · `GET /api/shows/<id>[?draft=1]` published / newest, wrapped ·
  `GET /api/shows/<id>?v=<n>` the document at the version a seat pins (404 `unknown_version`) · `GET /api/shows/<id>/versions`
- `GET /api/shows/published[?toon=<toon>]` → `{ shows: [{ key, content }] }`: the published shows (with `?toon=` those whose home – the first of `toons`, #708 – it is), public like the published
  scenes (a deck's Play lists them and plays one on its own, #686); never a draft, no `live` role needed
- `PUT /api/shows/<id> { content, base?, message? }` a new draft; `content.id` must be `<id>` (422); the server stamps
  `content.version` (1, then +1 on every change; an unchanged document keeps its number)
- `POST /api/shows/<id>/publish { version? }` asks the Rust core (deck-show, the build service's `POST /validate` with
  `kind: shows` and every show the tree names by value, as for rigs): 422 `invalid_show { problems }`, 503 without the service
- `POST /api/live/sessions { show? }` → `{ code, token, tokens: { bridge, seat, uplink }, dev }`: a 6-character code and the
  relay's HMAC tokens (`LIVE_TOKEN_SECRET`, deck/relay/src/token.rs, one shared test vector); unset secret = `dev` (the relay's
  dev mode takes any token). 24 h.
- `GET /api/live/proof?session=<code>` (#478, `LiveProofController`; any signed-in member or an approved deck's own token,
  normal CORS) → `{ status, proof, expires_in: 3600, dev }`, `Cache-Control: no-store`: a client's facts for that one session,
  which the deck sends in its `hello.proof` and the relay checks (a role's filter: `account`, `approved`). The proof is signed
  like the tokens (`base64url(payload JSON) "." base64url(HMAC-SHA256)`, `LIVE_TOKEN_SECRET`) over
  `{ session, facts: { account: [member|creator|admin|live …], approved }, exp }` – a member's roles among those four (a
  session cookie or Bearer), or `approved: true` and the roles of the member the deck is paired to for a deck token (#481,
  owner 2026-11-11: a paired deck's rights are its account's; before: no account fact). A deck reads its own facts from the payload too: with `live` its person may reject a flash. Nothing about who it is (no id, no
  name, no mail). A client asks again at half of `expires_in`. No secret: signed with the empty key, `dev: true` (the relay's
  dev mode takes the facts as stated; a relay with a secret refuses them – the client is a guest). `401` nobody signed in (a
  guest needs no proof) · `403 not_for_ai` · `400 invalid_session` (letters, digits, `-`, `_`; 1–64). The shared test vector
  with the relay: `deck/protocol/fixtures/live-proof.json`.
- A proof can also carry `facts.draft_toons` with `all` (boolean) and `toons` (list of ids). The API resolves these
  rights using the chapter draft policy before signing. Before forwarding hosted draft canvas metadata, the relay
  must check the receiver's verified scope against every involved toon. Missing, expired or development-mode proofs
  grant no draft discovery. Updates to grants affect API reads and new proofs immediately. A proof already accepted by
  the relay can authorize reads of metadata until it expires or the client supplies a replacement.

## Scenes (2026-11-11, #243; format 2 2026-11-12, #489 – migration 2026-11-12-scene-format-2)

`ScenesController`, `Domain\Live\Scenes`. A deck scene (agents/research/SCENES.md §3, §9.3) is `scene:<id>` in entity_versions,
**format 2** (deck/space/src/scene_document.rs; its schema `server/schema/content/scene.schema.json` is written by deck-schema,
the TS / PHP types by `npm run generate`): `format: 2`, `id`, `version`, `toons`, a `location` (`location:<id>`, or a
placeholder `{ id, fill, label?, preview? }`; then no `set` on the `space` node), `holder[]` (`id`, `spot?`, a filler `ref` **or**
a placeholder's `fill` – `{ kind: [character | persona | look | item], ref?: [..], parent? }`, every fact must hold –, `take:
one | many` with `arrange { kind: row | cluster, spacing }` and `max` for a spawn zone, `rig { ref: "rig:<subject>", version? }`,
`values` by address, `label?`, `preview?`, `enter: start | join`), `stage`, `node`, `link`, `outputs`; the being's look is no
field any more (a character holder brings its own). Format 1 is refused on save (422 `invalid_content`); the migration moved
any stored format-1 version (`scene:nave`: one holder `catpope`, its `space` node alone). What a deck plays is the core's
resolve step (deck-space `scene_resolve.rs`: a use's fillers checked against each `fill`, spawn zones arranged, the holders'
rigs flattened in). `/api/entities` refuses `scene:` keys (400 `wrong_route`). Proposals of SCENES.md §7 built on: published
scenes public, `toons` a list (may be empty).
- `GET /api/scenes` the published scenes `[{ key, content }]` (public); a content editor (creator, admin): every scene with its
  newest draft (as `GET /api/entities?kinds=`) · `GET /api/scenes/<id>` the published one `{ scene }` (public, 404 none) ·
  `GET /api/scenes/<id>?v=<n>` the document at a stamped version (public only the published one; 404 `unknown_version`) ·
  `GET /api/scenes/<id>?draft=1` the newest, wrapped · `GET /api/scenes/<id>/versions` – the last two for content editors
- `PUT /api/scenes/<id> { content, base?, message? }` a new draft by a content editor (an AI connection too, signed "(AI: …)");
  checked against the schema (422 `invalid_content { problems }`); `content.id` must be `<id>`; the server stamps `content.version`
  as a show's · `POST /api/scenes/<id>/restore { id, message? }` an older version as the newest draft, stamped anew
- `POST /api/scenes/<id>/publish { version? }` asks the Rust core (the build service's `POST /validate` with `kind: scenes`:
  the document's form, its checks – location, holders, filters, a template's previews –, the graph resolved with the
  previews, the browser engine's split): 422 `invalid_scene { problems }`, 503 without the service; never with an AI
  connection's token (403 `not_for_ai`)
- Clients (#490): `@scutoons/api` `createScenesApi`; the MCP's `list_scenes` / `read_scene` / `list_scene_versions` /
  `save_scene_draft` (drafts only, agents/MCP.md §12); the creator's Scenes area `/scenes/<id>` (facts, versions, restore,
  Publish with the problems listed)
- **The first real scene `scene:nave`** (the cathedral set, one holder: Cat Pope with her rig): `server/tests/fixtures/scenes/nave.json`,
  written and checked by deck-space (`UPDATE_FIXTURES=1 cargo test -p deck-space scene_resolve`; it resolves to the scene it
  played as format 1: the core rig `character.catpope` flattened, staged as the cathedral sandbox). Production gets it once,
  by a content editor (RULES E3: no file seed): in the creator, signed in, the browser console: `await fetch('<api>/api/scenes/nave',
  { method: 'PUT', credentials: 'include', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ content:
  <nave.json>, message: 'scene:nave (#243)' }) })`, then `POST <api>/api/scenes/nave/publish` the same way. A `scene:nave`
  created before #489 (format 1) is moved by the migration; nothing to redo.
- **The four templates** (SCENES.md §9.5; placeholder scenes with no toon): `scene:place`, `scene:solo`, `scene:stage`,
  `scene:avatar-home` = `server/tests/fixtures/scenes/templates/<id>.json` (checked by deck-space's `scene_resolve` and
  `validate` tests). Not seeded (RULES E3): created once by hand like `scene:nave` – the same PUT with `/api/scenes/<id>` and
  that file's content (`message: 'template scene:<id> (#489)'`), then its publish – after the deploy that carries #489 (the
  API and the build service). Since #504 every toon's address book lists them: a scene with no toon is a template (the
  core's `SceneDocument::is_template`, #509), each scene entry with its `placeholders` (copied from the stored slots; the
  core's projection `SceneDocument::placeholders` and the book are held equal by the shared vectors
  `server/tests/fixtures/scenes/book-entries.json`).
- **A use** (#504, SCENES.md §9.2): `{ scene, with }` – `SceneUse` in scene.schema.json's definitions (from deck-space's
  `scene_resolve::Use`; TS `@scutoons/api` `SceneUse`, PHP `SceneTypes`), `with` keyed by a placeholder's `id`. Its validity
  is decided once, on save, by the core (RULES A6 [contract]): `Domain\Live\SceneUses::check($toon, $use)` sends the use, its
  scene's published document and the toon's book references to the build service's `POST /validate` (kind `uses`,
  `CoreValidator::useProblems`; scene_resolve.rs `Use::problems`) → 422 `invalid_use { problems }` in the core's words, 503
  without the service; the requests and answers are the shared vectors `server/tests/fixtures/scenes/uses.json`. No save
  carries a use yet: the creator fields of 2·6 (a group's Scene in `chapter:` documents, a location's Default scene in
  `place:`, a character's Home scene, a show cell's piece) call `check` before their store writes.

## The venue certificate (2026-10-31, #201 – agents/research/LIVE.md B.4)

A phone on https://scutoons.com may not open `ws://192.168.…`, so a deck's relay answers as
`wss://<ip-with-dashes>.lan.scutoons.com:7700` (deck/relay `tls.rs`). Code: `Domain\Lan\LanCert`, `LanController`.

- **Names – none to register, the API never touches DNS** (owner 2026-10-31: no KAS access in the app): the zone
  `lan.scutoons.com` lives at bunny DNS (one NS delegation at all-inkl), and its wildcard is a script
  (`deploy/bunny/lan-dns.js`) that answers `192-168-1-116.lan.scutoons.com` with `192.168.1.116` – only RFC 1918
  addresses (10/8, 172.16/12, 192.168/16), nothing for any other name. A deck's name follows from its LAN IP
  (`deck-tls --status`). Many home routers drop DNS answers with private addresses (DNS rebind protection): the
  FritzBox needs `lan.scutoons.com` as an exception (Heimnetz → Netzwerk → Netzwerkeinstellungen → DNS-Rebind-Schutz).
- **Certificate:** the wildcard `*.lan.scutoons.com` (Let's Encrypt, DNS-01 at bunny) – `.github/workflows/lan-cert.yml`
  issues / renews it monthly with acme.sh (`dns_bunny`; the bunny API key is a GitHub secret only) and hands it over
  with the deploy key; stored as files in `LAN_CERT_PATH` (`storage/lan-cert`: fullchain.pem, privkey.pem 0600,
  meta.json – never in the DB, so no dump carries the key). On upload (ext-openssl) it must name `*.lan.scutoons.com`,
  not be expired, and the key must be its key.
- **Who reads it:** an approved deck with its own token (`Bearer scd_…`, "Decks" above; `deck-tls`) – nothing else
  (owner 2026-10-31: no admin tokens on decks). A session or an AI connection, an admin's too, gets `403 deck_only`; no
  token, a pending, revoked or expired deck `401`. A laptop that runs a venue relay pairs with `deck-link` like a deck.

| Method | Path | Notes |
| --- | --- | --- |
| GET | `/decks/lan-cert` | a deck token: `{ status, domain: "lan.scutoons.com", names, expires, stored_at, fullchain, privkey }` (`no-store`) · `?format=pem` → the chain, then the key, as one `application/x-pem-file` text (`deck-tls`) · `404 no_certificate` · `401` · `403 deck_only` |
| GET | `/decks/media?path=live/<toon>/<file>` | a deck with an account (#470, #484) – a paired deck's token, or the sign-in of a browser deck's user: `{ status, url, expires }` (`no-store`) – a show medium in the vault as a signed link on the protected pull zone for 10 minutes (`ProtectedFiles::showMedium`; no key = the plain CDN URL, dev). Only `live/<toon>/…` (≤ 5 folders, no `.`/`..`), never another vault file · `400 invalid_path` · `401` · `403 deck_only` (an AI connection). Show media go into the vault with `PUT /assets/protected?show=<toon>&file=media` (a content editor; the type from the bytes: MP4, WebM, .glb, PNG, JPEG, WebP, WAV, Ogg, FLAC, MP3 → `201 { path: live/<toon>/<hash>.<ext>, type }`) |
| PUT | `/deploy/lan-cert` | no session: `X-Migrate-Key: <MIGRATE_KEY>` (the workflow), `{ fullchain, privkey }` → `{ status, names, expires, stored_at }` · `422 invalid_body / invalid_certificate / invalid_key / wrong_certificate / expired_certificate / key_mismatch` · `403` wrong key · `404` when `MIGRATE_KEY` is empty |
| PUT | `/deploy/live-cert` | the same for the hosted relay's `live.scutoons.com` (#441) |
| GET | `/relay/live-cert` | no session: `X-Relay-Key: <RELAY_CERT_KEY>` (the hosted relay, `deck/relay/src/cert.rs`) → the chain, then the key, as one `application/x-pem-file` text (`no-store`) · `404 no_certificate` · `403` wrong key · `404` when `RELAY_CERT_KEY` is empty |

## Developer API (`/api/dev/*`, role `developer` – BACKLOG 10.61)

The migrations through the API instead of phpMyAdmin (docs/DATABASE.md "Migrations"): a session or the developer's AI
connection (their agents over MCP). Only the files that came with the deploy run – never SQL from a request.
`DevController`, `Domain\Dev\Migrations`.

| Method | Path | Notes |
| --- | --- | --- |
| GET | `/dev/migrations` | `{ status, database, base_schema, pending, files: [{ name, applied_at, sha256 }], runs: [the latest 10] }` |
| POST | `/dev/migrations/plan` | the dry run, stored → `201 { status, run }` · `409 busy` · `409 no_schema` |
| GET | `/dev/migrations/runs/{id}` | `{ status, run }` – `run.plan`: per file `{ name, sha256, kind, dry_run, error, statements: [{ sql, kind, rows, skipped, backup }] }` |
| POST | `/dev/migrations/runs/{id}/apply` | → `{ status, run }` with `run.status` applied / failed, `log`, `error`, `backup` · `409 not_planned` · `409 plan_stale` (older than a day, or the pending files changed) · `409 busy` |
| POST | `/dev/migrations/run` | plan + apply in one go → `{ status, run }`; `run: null` = nothing pending |
| POST | `/deploy/migrate` | **no session**: header `X-Migrate-Key: <MIGRATE_KEY>` (the deploy) – like `/dev/migrations/run`; HTTP 500 when the run failed · `403` wrong key · `404` MIGRATE_KEY not set |

## Reviews (review before publish, 2026-10-04 – migration `2026-10-04-reviews`)

Owner 2026-10-04 (agents/CUTOVER.md 10.28 "Review levels"): who may publish without a review is **not a role** but a
relation per toon, set by an admin like GitHub reviewers (`content_review_rules`, `toon` = a toon id or `*` = every toon):

- `needs_review` – the account may save drafts, restore and submit, but `POST /entities/<key>/publish|unpublish` of
  that toon answers **`403 review_required { toon }`**. Without the rule an account publishes directly (as before).
- `reviewer` – gets the `review_requested` mail, publishes a submitted version or sends it back. Never their own submit.

Reviewed levels: every **toon-level** entity (a toon in its key: `toon`, `toon-settings`, `season`, `chapter`, `scene`,
`cast`, `credits`, `script`, …). Platform-wide entities (`characters`, `moods`, `people`, `roles`, `events`, `map`,
`asset-requests`) publish directly for every creator. The API decides, so the creator app and agents (the MCP server
calls with the creator's token) get the same answer. `Domain\Content\Reviews`.

A submit (`content_reviews`) is **pinned to one version**: the reviewer publishes exactly that version, newer drafts stay
drafts (`newest` > `version` shows them). A newer submit for the same key **annuls** the open one. Several files go in one
call (a chapter = every language + its scenes) and every person gets one mail per call.

| Method | Path | Body → answer |
|---|---|---|
| GET | `/reviews` | `{ needs_review: [toon\|*], reviewer_of: [toon\|*], to_review: [review], mine: [review] }` – to_review = open submits of the toons this account reviews (not its own), mine = its last 50 |
| POST | `/reviews` | `{ items: [{ key, version? }], note? }` (version default the newest) → `{ reviews, reviewers: [email] }`; mails `review_requested` to each reviewer · `400 invalid_items` · `404 not_found` · `409 already_published` (that version is live) · **`409 no_reviewer { toon }`** (nobody reviews that toon – ask an admin) · `422 review_not_needed` (platform-wide) |
| POST | `/reviews/publish` | `{ ids, note? }` → `{ reviews, keys }` – publishes each pinned version; mails `review_published` to each author |
| POST | `/reviews/return` | `{ ids, note? }` → `{ reviews, keys }` – sends them back (entities unchanged); mails `review_returned` |

`/reviews/publish|return`: `400 invalid_ids` · `404 not_found` · `409 review_closed { state }` · `403 not_reviewer { toon }`
(not a reviewer of that toon, or the own submit); all-or-nothing. A reviewer who publishes the submitted version through
`/entities/<key>/publish` closes the review too (no mail). `review = { id, key, toon, locale, version, newest, state
(pending | published | returned | annulled), note, author: { id, email }, created_at, decided_by, decided_at, decision_note }`.

Admin (`/api/admin`): `GET /review-rules` → `{ items: [{ toon, rule, user: { id, email }, created_at, created_by }] }`,
`PUT|DELETE /users/{id}/review-rules/{toon}/{rule}` → `{ changed, review_rules }` (`400 invalid_toon|invalid_rule`);
`GET /users/{id}` includes `review_rules`. Mails name the toon (its catalog name) and link to the creator dashboard `CREATOR_URL/` ("To review" / "Your submissions").

## Modules – rig modules, Rust compiled to wasm (2026-11-02, #281 – migration `2026-11-02-modules`)

An instrument written as a Rust module against the SDK `deck/module` (agents/research/RIG-EDITING.md §4–7). Code:
`Domain\Modules\{ModuleSource, ModuleCompiler}`, `ModulesController`. The sources are versioned documents
(factory: `module:<id>`, the catalog kind `modules`, table `catalog_modules` – drafts, versions, review, publish like the
instruments; the admin reads the kind and answers `409 edited_in_creator` to writes). A **document** is `{ id, name?, factory?, origin?, files, descriptor?, wasm? }`; `descriptor` + `wasm` come only from a compile.
- **Factory modules** (#350, migration `2026-11-05-factory-modules`; owner 2026-11-03 "factory modules should be protected by
  read-only"): `walk`, `analog`, `fixture` – the repository's `deck/modules/<id>/src/*.rs` – with `factory: true`. Read-only:
  a draft (PUT / batch), a restore, a publish, a compile into it and an admin write or delete answer **`403 factory_module`**
  ("module:<id> is a factory module and read-only – derive a module of your own from it."); no document may set `factory`
  itself. A **derivative** is a module of one's own (a new `module:<id>` draft) with `origin: "<factory id>"`. The one write
  a factory module takes is its **build**: an admin's `POST /modules/compile { factory }` without `files` compiles its
  stored sources and writes descriptor + wasm straight into the catalog entry (a published version, no draft) – how the
  migration's modules (sources only) get their wasm, once, after the deploy. Whether a factory update reaches its
  derivatives is open (#350).
- **Sources**: `files` = `{ "lib.rs": "…", "osc.rs": "…" }` – 1–32 files named `[a-z0-9_]+.rs`, a `lib.rs`, each at most 256 KB,
  together at most 512 KB. Factory ids `[a-z0-9][a-z0-9_-]{0,31}`.
- **The wasm** is stored on the CDN as `modules/<sha256>.wasm` (content-addressed, so immutable; the platform's own folder
  outside the asset registry: `StorageKey::SYSTEM_PREFIXES` – uploads refuse it, the importer skips it); `wasm.url` in the
  answers is its public address. `descriptor` = the module's name, version, ABI, parameters and ports as the build service read them
  from the wasm's `deck.module` section.
- **Compile** = the creators' (`403 creator_only` for everyone else): the API forwards the sources to the build service
  (`MODULE_BUILD_URL` + the secret `MODULE_BUILD_TOKEN` as `X-Build-Token`, docs/CONFIGURATION.md; either unset: `503 no_build_service`),
  checks what comes back (a wasm of at most 4 MB, its hash, the descriptor's shape) and stores it. One compile at a time, none while a
  show is live (the service refuses: `503 live_show`; `503 build_busy` when the queue is full or the wait too long).
- Auth: a session; reads also with a paired deck's token. Readers save no modules (#302): sources are the creators' documents.

| Method | Path | Notes |
| --- | --- | --- |
| GET | `/kinds` | `{ status, catalog_version, kinds: [Descriptor] }` (#315) – the node-kind catalog: every built-in kind (generated `Domain\Rigs\kinds.json` from deck/catalog; the Rust types are the source – `deck/catalog/schema.json`, `shared/live/src/catalog.ts`) with its ports (type, direction, channels, doc) and parameters (range, curve, unit, default, choices, doc), plus the **published** modules as `module:<id>` (their module ABI v2 descriptors, the same shape; a module of another ABI is left out until it is recompiled – `bin/console modules:rebuild`, #343). A session or a deck token |
| GET | `/modules/{id}` | `{ status, module: { id, name?, files, descriptor?, wasm?: { hash, bytes, toolchain?, url } } }` – a **published** factory module by its id · `404 not_found` |
| POST | `/modules/compile` | `{ files?, factory?: "<id>" }` – `factory`: writes a new draft of `module:<id>` (sources of its newest version unless `files`; `404` without either; `400 invalid_target`); a **factory module**: `403 factory_module`, except an admin without `files` (its build, into the catalog entry). → `{ status, hash, descriptor, wasm: { hash, bytes, toolchain, url }, warnings, module?, version? }` · `422 compile_failed { errors: [{ file, line, column, level, message }] }` · `503 live_show \| build_busy \| no_build_service \| build_unavailable` · `502 build_failed` (the service answered with something that is no module) |

### Catalog documents and the `physical` rule (2026-10-12 draft, migration `2026-10-12-catalog-docs` – agents/CATALOG-IN-CREATOR.md)

Every item, recipe, album, product and edition is also a versioned entity: `item:<id>`, `recipe:<id>`, `album:<id>`,
`product:<id>`, `edition:<id>` (no toon segment; ids as in the catalog, upper case allowed) – so are home scenes,
airlift carriers and (#258) `instrument:<id>`, `preset:<id>` (dots allowed), `rig:<subject>` (`rig:character.catpope`), (#281) `module:<id>` ("Modules"). `/entities` works on them like
on content: `PUT` stores a draft (checked as a catalog entry: `422 invalid_catalog { problems }`; a reference to an entry
that is only a draft passes), `publish` makes the version the published one AND writes it into the catalog table
(`catalog_history` note `published v<n>`; `422 invalid_catalog` rolls back), `restore` as usual, **`unpublish` →
`422 not_supported`**. Removing (D5): never published → `POST /entities/batch { deletes: [key] }` (409 `published`
when it is in the catalog); published → a version = the document + `removed: true` (not validated again), publishing
it deletes the table entry (`409 in_use` while anything uses it); `entries[].removed` marks it. `GET /catalog/docs/<kind>` (kind = items | recipes | albums | products | editions | home-scenes | airlift-carriers | instruments | presets | rigs | modules | experiences, role creator)
→ `{ kind, entries: [{ id, key, latest, published, live, draft, versions, latest_at, latest_author, latest_message,
physical, toons, content }] }`. An admin write to the table (`/admin/catalog/…`, undo, relink) becomes the entry's
published version; a delete leaves it unpublished.

Reviews apply to them with the entry's toon (`toon` field; a recipe: its output item's; none = `*` – only the `*` rules grant, but `needs_review` on ANY toon restricts a cross-toon entry too).
A **physical** change – the entry before or after is an item with `kind: physical` / `edition_id` / `product` (a
variant's too) / `max_world`, a recipe whose output is such an item, an album with `owners` access, any product or
edition; a change readers don't see (an accepted warning) is not – is published only by an account with the third rule
**`physical`** for every toon it touches; everyone else gets `403 review_required { toons, physical: true }` and submits.
Its submits go to (and are decided only by) the `physical` accounts (`409 no_reviewer { toon, rule: physical }` when
there is none); `GET /reviews` adds `physical_of`. The admin's direct catalog writes of these five kinds (`PUT|DELETE /admin/catalog/<kind>/<id>`,
an entry's undo) are refused: **`409 edited_in_creator`** (D6); list, get, history and reorder stay.

## Library (the reader's entities, agents/DATA.md)

Public GETs composed from the content store's **published** documents (the configuration format of `@scutoons/content`
is the format of every answer). Implementation: `Domain\Library\Library` + `LibraryController`.

| GET | Answer |
|---|---|
| `/library/toons` | `ToonIndex[]`: every `toon:<toon>` entry with `status: published` + every unpublished one whose toon settings say `announce: true` (marked `announced: true`; its pages stay 404) (creation order); each with the settings' `tile` when set. Drafts only with `CONTENT_SHOW_DRAFTS` / `?draft=1`; the dev-only sandbox never publicly |
| `/library/toons/<toon>?locale=` | `{ entry, toon, seasons: SeasonOverview[], locations, routes }` – the toon layout in one request |
| `/library/toons/<toon>/seasons/<n>?locale=` | `SeasonOverview = { number, season, chapters: ChapterSummary[] }` – listed chapters (readable + coming-soon); a summary is the chapter file without `groups` / `audio` / `status` + the season's `type`, `number`, `status` |
| `/library/toons/<toon>/chapters/<n>?locale=` | the chapter with every `ref` group replaced by its scene file (a missing scene keeps its `ref` group + `X-Content-Missing`); a slice's collage piece that names a custom preset of `colorations` arrives baked – `style` = its drawn style, no `preset` (the published presets, `?draft=1` the newest; code looks stay for the renderer – agents/research/COLLAGE.md §12.3) |
| `/library/toons/<toon>/chapters/<n>/files?locale=` | "save to device" (PWA phase 3, `Domain\Library\ChapterFiles`): `{ toon, chapter, locale, version, gated, files: [{ path, size, kind, levels?, group? }] }` – every image / audio / video the chapter needs (the chapter as answered above + the portraits / avatars of the personas its VN puts on stage + the icons of the items it names), paths from the CDN root, `size` from the asset registry (null = unknown); a media with quality variants yields per level the file `pickQualityVariant` plays (`levels`, one `group` per media), no `levels` = every level; `gated` = not a free preview. Same gates as the chapter (403 / 404), never draft |
| `/library/toons/<toon>/cast[?chapter=<n>]` | `{ registry, cast }`: `characters` reduced to the toon's cast (or the characters the chapter references; legacy ids mapped) + `cast:<toon>`; `null` where missing. Resolve with `resolveCast()` |
| `/library/toons/<toon>/credits` | `{ credits, people, roles }`: `credits:<toon>`, the referenced people (+ `merged_into` targets), the roles · 404 without credits |
| `/library/characters` | the whole character registry (entity `characters`), e.g. the avatar bodies |
| `/library/scene-content?sets=<id,…>&locations=<id,…>&characters=<id,…>&items=<id,…>&presets=<id,…>` | what a deck's scene needs (#195, #258, #270, `Domain\Library\SceneContent`): `{ sets: { <id>: { name, model: { low, medium, high }, video: { … }, still: { … } } }, locations: { <id>: { set } }, characters: { <id>: { character, persona, look, portraits: { <mood>: … }, full: { <mood>: … }, rig } }, items: { <id>: { rig, picture } }, instruments: { <id>: { id, version, data } }, presets: { <id>: { id, version, data } }, missing: { sets, locations, characters, items, presets } }`, each file `{ path, size }` (CDN root, `size` from the asset registry or null). #495: `full` = the look's full view per mood and `picture` = the catalog item's `icon` (null without one) – what a stage shows as a member's 2D card; an item with a picture but no rig is answered with `rig: null`. Sets = the catalog's home scenes, their media per rung of the render ladder (research/SCENES.md §9.4): `model` (rung 1, `.glb`, `src` = medium), `video` (rung 2, the loop), `still` (rung 3, the home scene's `image`, `src` = 1080p) – a level without a variant gets `src`, none = `{}`. **Built (#512) `locations=`**: each place's `set` (`place:<id>`, a home scene id; owner 2026-11-10 [live]: a location is exactly one set) as `locations.<id>.set` (null: it names none), its set answered in `sets` beside the asked ones; a place with no published document (or removed) is in `missing.locations`. Which set a scene plays is the deck core's resolve step (deck-space scene_resolve.rs; `push::Content::set_of`), not this answer's; a character = a registry id, an old VN id (`plf`) or `<character>-<persona>` → that persona's default look. **Rigs:** a character's `rig` = the catalog's `character.<id>.<persona>`, else `character.<id>`, else `null`; an item's = `item.<id>` (none = `missing.items`). A rig is `{ id, version, data, instruments: [ids], presets: [ids] }` – `data` = deck-space's `Rig`, the presets every one it names **with their ancestors** (root first); each instrument / preset once in the top-level maps, `data` = its `Instrument` / `Preset`. `version` = 16 hex of the stored data's SHA-256 (a deck's cache skips what it has). `{ rig: data, instrument: [...], preset: [...] }` is a `deck_space::rig::Bundle` (deck-space's `the_servers_scene_content_reads_as_bundles` reads `tests/fixtures/rigs/scene-content.json`, written by SceneContentRigsTest). **Code rigs** (#414): a rig with a `policy` also has `modules: [id]` (absent otherwise) and the top-level `modules: { <id>: { id, version, data } }` (absent when no rig has one) holds the policy module's **descriptor** as `data` (`Bundle.module`; never its sources) – a module that is gone or not compiled yet is left out; the presets its `@preset` outputs choose from come with the rig's `presets` (`scene-content-code-rig.json`). **Rig presets** (#677): a rig with published `rig-preset:<id>` documents of its own also has `rig_presets: [documents]` (absent otherwise, `Bundle.rig_preset`), and its `version` covers them. **`presets=`**: more factory presets for the map, each with its ancestors (and their instruments); an unknown id lands in `missing.presets`. Maps stay objects, `1.0` stays `1.0`. ≤ 32 ids each, `400 invalid_ids`. Public; a deck token passes (DeckTokenScope) |
| `/library/device-presets` | the catalog's device presets (#633, `Domain\Library\DevicePresets`): `{ presets: [{ version, document }] }` – `document` = deck-space's `DevicePreset`, `version` = the published `device-preset:<id>` version's id (it only grows: a deck naming an older one is offered the newer; 0 = an admin write without a document). The factory presets are not in it: they ship with the deck. Public; ETag |
| `/library/experiences/<id>` | an XR experience for the reader's `/xr/<id>` (#482, `Domain\Library\Experiences`): `{ experience, updatedAt }` – `experience` = the published `experience:<id>` (catalog `experiences`: `{ id, type, title, toons, source?, assets, configuration, plugins }`, `assets` = the CDN-root folder its files lie below (the engine's base; every file there counts as used by it), `configuration` = OSCT's game configuration unchanged, `plugins[].code` = a compiled ES module as text), `updatedAt` = when it was published · 404 until published. Public; ETag |
| `/events/` | the entity `events` |

- **Locale** `?locale=xx` (default: the toon's `sourceLanguage`): per document the asked locale, else the source
  language, else another language of the toon → `Content-Language` = the served one, `X-Content-Fallback: 1` when it
  differs. Language-neutral answers (cast, credits, events, the list) have no `Content-Language`.
- **Visibility**: index entry + toon settings must be `published` (else `404 not_found`); a chapter's status is its season
  `sequence[].status`: `coming-soon` → `403 coming_soon { chapter: ChapterSummary }`, `draft` or not in any season →
  `403 not_public`. `CONTENT_SHOW_DRAFTS=1` (local development) makes `draft` readable.
- **`?draft=1`** (a content editor: `creator`, for now also `admin`; `401` / `403 forbidden` otherwise): the newest version of every document, no gates,
  `Cache-Control: private, no-store`.
- **Headers**: `Cache-Control: public, max-age=60`, `ETag` (`304` on `If-None-Match`), `Access-Control-Allow-Origin`
  = the allowed origin or `*`, exposed `ETag, Content-Language, X-Content-Fallback, X-Content-Missing`.
- **Server cache** (`CACHE_DRIVER`, `CACHE_PATH`): answers are cached under endpoint + the ids of every published
  version of the toon and of the platform-wide entities – a publish changes the key, so nothing is ever invalidated; drafts are never
  cached. APCu when enabled, else files in `storage/cache/library/` (pruned by age).
- Errors: `400 invalid_toon|invalid_locale|invalid_chapter`, `404 not_found`, `403 coming_soon|not_public`.

## The extended Library (2026-11-24, #864 – agents/research/redesign/lap2/LIBRARY.md; no migration)

One server answer for the creator's Library (#865–#867) and the deck's (#874): **things and files in one list**, a thing
**stepped into**, **places** as filters of the same route. The server resolves everything – type, kind, name, picture,
toons, used in – the apps only read and draw (no grouping, kind map or picture rule of their own). Implementation:
`Domain\Library\UniverseIndex` (what exists, cached per fingerprint) + `ExtendedLibrary` (places, rights, pages, ETag),
`Http\Controllers\ExtendedLibraryController`. The shapes: `server/schema/api/library.schema.json` → generated
`shared/api/src/library-types.ts` and `server/src/Generated/LibraryTypes.php` (`npm run generate`; a Rust output for the
deck is one more line in server/schema/generate.ts, #874). The file cases every reader holds to:
`server/schema/api/library.vectors.json`. Tests: `ExtendedLibraryApiTest`. Reader: `@scutoons/api` `library(client, query, held?)`,
`libraryEntries(client, query)` (every page); MCP `read_library`.

| GET | Answer |
|---|---|
| `/library[?toon=&place=&type=&subtype=&kind=&from=&locale=&cursor=&limit=]` | `LibraryList` – a page of one place: `{ library: 1, version, toon, place, locale, entries: LibraryEntry[], total, next, counts }` |
| `/library?at=<address>[&locale=]` | `LibraryStep` – the thing (or file) stepped into: `{ library: 1, version, locale, at: LibraryEntry, levels, files, uses, usedIn }` |

**Query** (each optional; a wrong word → `400`):
- `toon` – a toon id (`404 unknown_toon` when there is none); absent = the universe (every toon the member reads – today every toon).
- `place` – default `toon` with a toon, else `all`:
  `toon` This toon (entries whose `toons` hold it; needs `toon`) · `all` Everything · `recent` Recently added (changed in the
  last 7 days – the shelf's RECENT_DAYS; within the toon when one is given) · `unused` files no document uses (within the toon) ·
  `item:<address>` This item – the things and files a thing uses (`404` when the member cannot read it); a chapter or a
  season (`item:chapter:<toon>:<n>`, `item:season:<toon>:<n>`) is no entry, but answers what its document uses (a
  season: its cast's characters and the files it names; `404` when there is no such document) · `cast:<season>` a
  season's cast – its characters and their files (needs `toon`; `404` when the cast has no such season).
  There is no "To do", "Wanted" or "Missing" place (RULES H17): a picture that does not exist is `null`, never a flag.
- `from=uploaded|imported|generated` – From: files only, by their main file's origin (things drop out).
- `type=<ThingType>[,…]`, `subtype=recipe|product|edition|album|home-scene` (items only), `kind=<FileKind>[,…]` – the type
  filter: types only → those things, kinds only → those files, both → both. `counts` stays the place's (before this filter).
- `locale` – two letters, default `en`: the names in the one locale order (asked › the toon's source › en › any).
- `limit` 1–5000, default 1000 · `cursor` = the last page's `next` (opaque; `400 invalid_cursor` otherwise).

**Order:** things first, in ThingType's order (toon, character, scene, show, place, item, module, instrument, rig, generator,
kanon, person), then files in FileKind's order (image, audio, video, model, animation, file), each by address. The cursor is
keyed on that order, so a page never repeats or skips an entry when others are added before it.

**`LibraryEntry`** – `{ address, type | kind, subtype?, name, picture, parent?, toons, usedIn, updated, origin? }`:
- a **thing** has `type` (ThingType): `toon` · `character` · `scene` (a deck scene) · `show` · `place` · `item` (+ `subtype`
  for a recipe, product, edition, album or home scene) · `module` · `instrument` · `rig` · `generator` (the storyboard's
  providers) · for now `kanon` (one per text and language) · `person` (for credits). Its `address` is its entity key:
  `toon:catpope`, `character:catpope`, `scene:nave`, `show:duet`, `place:dom`, `item:camera`, `recipe:x`, `product:x`,
  `edition:x`, `album:x`, `home-scene:x`, `module:walk`, `instrument:cathedral_voice`, `rig:character.catpope`,
  `kanon:character.catpope:de`; `generator:<id>`, `person:<id>`. The deck's 13 kinds are covered (Module, Instrument, Rig,
  Scene, Character, Item, Place = types; Image, Audio, Video, Model, Animation, File = kinds); new for the deck: toon, show,
  generator, kanon, person and the item subtypes.
- a **file** has `kind` (FileKind) and `origin`: the registry's asset (current version; map tiles left out), `address` =
  `<kind>:<main path>` (CDN-root path, as the Library opens it: `image:characters/catpope/catpope_avatar-neutral.webp`);
  `archive`, `document`, `font`, `other` are a `file`.
- `name` – a thing's label (`name` / `title` / a scene's stage name), else its id; a file's title, else its slug.
- `picture` – a thumbnail URL on the CDN or `null`: a file's still (its `thumb` rendition, any kind – "Thumbnails"),
  else its smallest image rendition (an image's, a video's poster; an image without renditions: its own file; audio,
  models, files: null); a character's first persona's default look (its neutral mood, else the first: avatar › portrait ›
  full); a toon's tile (else avatar, thumbnail); a place's image; an item's `icon` (`image`, `cover`…). A path a
  document names is answered with the picture of its file in the registry. A thing without a picture of its own (a
  scene, a show, a place without an image …) answers its address's still (`PUT /thumbs?key=scene:<id>`); none yet: `null`.
- `parent` – a rig's character or item (`rig:character.catpope` → `character:catpope`), a Kanon text's subject.
- `toons` – the toons it belongs to; `[]` = shared. A character: the casts listing it + its `own_toon`; scene / show /
  place: their `toons`; an item: its catalog `toon`; a rig, a Kanon text: their parent's; a person: the toons whose credits
  name them; a file: the toons of what uses it + its folder's toon.
- `usedIn` – how many things / documents use it (counted as the member may read them). `updated` – ISO 8601 UTC.

**Stepping in** (`at`): `levels` (parents first; each `{ address, level, name, picture, parent, mood? }`) – a character's
`persona` › `look` › `mood` (`character:catpope.human` › `character:catpope.human.helmet`; a mood keeps its look's address
and names itself in `mood` – the address grammar ends at the look, space rig/address.rs), a toon's `season` › `chapter`
(`season:catpope:1` › `chapter:catpope:3`; a chapter no season lists hangs under the toon); other things: none. `files` – the
files it uses (asset usages of its document) · `uses` – the things it uses · `usedIn` – `LibraryLink { address, type?, name,
as }`: who uses it and how – `cast` (a season's cast lists the character: `season:<toon>:<n>`), `credits` (a toon's credits
name the person), `rig` (a character or item plays the rig; a rig plays the instrument / module), `reference` (a scene or
show names its address, a chapter's events name the character or item, a recipe / product names the item, a document uses
the file). Documents that are no entry (a season, a chapter) are linked too, without `type`. A file's `at` answers its
entry and the documents that use it.

**Caching:** `ETag: "<version>"` on every answer (`version` in the body is the same without quotes), `Cache-Control:
private, no-cache`, `Access-Control-Expose-Headers: ETag`. `If-None-Match: "<version>"` (a list and `W/"…"` too) → `304`, no
body – answered without building the list. The version covers the index's fingerprint (entity versions saved and
published, the catalog tables, the asset registry and its usage index, the generators), the member's rights, the query
and the locale (`recent`: also the hour). The index is built once per fingerprint and cached (`CACHE_DRIVER`), each answer
once per version – nothing to invalidate. A reader polls with its held version as #858's `?only=version` does.

**Rights** – the same as reading each thing today, never wider: a signed-in member's session (cookie or Bearer; an AI
connection with its member's roles) or a deck's token `Bearer scd_…` (with its paired member's roles). `401 unauthorized`
signed out; `403 forbidden` without a content editor's role (`creator`, `admin`) or `live`. Content editors read every
thing but shows, every file, Kanon texts, people and generators; `live` reads shows; both read toons, characters, scenes,
places, items, modules, instruments and rigs. What the member cannot read is left out everywhere – as an entry, in `uses`,
`usedIn` and its counts – and `at` on it is `404 not_found`. There are no per-toon rights today: every toon is readable to
these roles.

**Sizes** (today's production seed, 2026-11-24, one `php -S` worker): Cat Pope's place `toon` 2 378 entries (2 258 images),
630 KB in one page of 5 000 (a page of 1 000 ≈ 256 KB); the universe 2 758 entries, 727 KB; `at=character:catpope` 104
levels, 239 files, 26 used in, 107 KB. First answer after a change ≈ 220 ms (the index built), then ≈ 50–80 ms, a 304
≈ 40–60 ms (mostly the request's start-up). The seed's registry holds 3 582 assets (1 012 map tiles); production's ~11 400
come in pages.

Errors: `400 invalid_toon|invalid_address|invalid_place|invalid_type|invalid_subtype|invalid_kind|invalid_from|invalid_locale|invalid_cursor|invalid_limit`,
`401 unauthorized`, `403 forbidden`, `404 unknown_toon|not_found`.

## Ownership, claims, gifting (2026-10-02)

Contract and rules: agents/ITEMS.md "Ownership, claims, gifting". Code: `Domain\Ownership\OwnershipTransfers` (the
transfer core + history + admin transfer + `received` notices + the two ownership mails), `OwnershipClaims`,
`Gifts`. Tables (migration `2026-10-02-ownership`): `ownership_claims`, `ownership_claim_files` (files under
`FILES_PATH/claims/`, never served directly), `item_transfers`; `login_requests.dispute` (`2026-10-02-ownership-signup`).

- **Transfer core** (`moveCode`, one transaction): the owner guard `qr_owner_immutable` forbids A → B in one UPDATE,
  so the code goes A → NULL → B; every inventory row with that code moves (source `qr`, `gift` for gifts), the
  previous owner's avatar slots wearing them are cleared, `qr.email` / `claimed_at` follow. A never-registered code
  (or one registered by the old email form) is claimed for the new owner instead (its items are added). The previous
  owner keeps reading with the code (device access is not ownership).
- **A deleted account** (`DELETE FROM users`; no API for it): the trigger `users_release_codes` (migration
  `2026-10-07-account-deletion-frees-codes`) frees its codes (`claimed_by` NULL, `email` '') and withdraws its open
  claims; the foreign keys remove its inventory. The next person claims the code as usual (ITEMS.md "Item limits").
- **Before the migrations ran** (production runs the code first): `GET /me/` (`received: []`), the code history and
  the admin claims list keep working; gift / claim / transfer answer `503 not_available`; a `dispute` sign-in too.
- Settings: `CLAIM_MAX_PER_DAY` (5), `CLAIM_FILES_MAX` (5), `CLAIM_FILE_MAX_BYTES` (5 MB), `GIFT_MAX_PER_DAY` (10),
  `GIFT_LOOKUPS_PER_DAY` (30), `GIFT_COOLDOWN_HOURS` (24), `ADMIN_URL` (link in the admin mail).

## Emails (the email module, 2026-10-02)

The API is the only sender of email (the qr app, the frontends and scripts send none). Every platform mail goes through
`Domain\Mail\Mailer::send($templateId, $to, $locale, $vars)`; the one exception are the mails people write in the Embassy
app (`Domain\Embassy\EmbassyMail`, "Embassy" → "Mail": same transport, logged in `mail_log` as template `embassy`):

- **Registry** `Domain\Mail\MailTemplates` – template ids with audience, description, variables, sample values (the
  admin preview), the body as blocks (`p`, `button`, `code`, conditional with `if`) and the fine print. Registered:
  `login_code` (sign-in link + one-time code), `signup_without_code` (no account and no usable signup code), and the
  ownership mails (agents/ITEMS.md "Ownership, claims, gifting"): `ownership_claim_received` (claimant),
  `ownership_claim_admin` (admins), `ownership_claim_rejected` (claimant), `ownership_transferred_from` /
  `ownership_transferred_to` (previous / new owner), `gift_received` (recipient).
- **Texts** `templates/mail/texts.php` – `[locale][template id][key]`, de + en, `{var}` placeholders, `subject`
  required; `_layout.signature`. **HTML frame** `templates/mail/layout.html.php` (one layout for every mail).
  `MailRenderer` builds subject, text and HTML from the same blocks.
- **Transport** `Infrastructure\Mail\Transport` (`MAIL_TRANSPORT` = `smtp` | `log` → `MAIL_LOG_PATH` | `mail`); the log
  file format is unchanged (the contract suites and `scripts/dev/test-user.mjs` read one-time codes there).
- **Sent-mail log** table `mail_log` (`MailLog`): template, recipient, locale, `sent` | `failed`, transport, error,
  time – never the subject, text or variables. Kept `MAIL_LOG_DAYS` (180). A failed send is logged and throws
  `MailFailed` (the login request answers `502 mail_failed` as before).
- **Admin recipients** `MailRecipients` (setting `mail_admin_recipients`, default `MAIL_ADMIN_TO`) for
  `Mailer::sendToAdmins($templateId, $vars)` in `MAIL_ADMIN_LOCALE`.
- Admin app → **Emails** (`/emails` log, `/emails/templates` previews + recipients); admin API above.

## Gift invites, campaigns, segments (2026-10-14, migrations `2026-10-14-campaigns`, `2026-10-14-segments-batches` – agents/ITEMS.md "Gift invites")

Member (session):

| Method | Path | Body | Answer |
|---|---|---|---|
| GET | `/invites/` | – | `{ campaign: offer \| null, invites, address_needed }` (offer: id, ends_at, wait_until, gift own \| campaign, item_id, variant, physical, payer, price_cents, currency, left) |
| POST | `/invites/` | `{ to, entry_id \| item_id (+ variant), qty? }` (a campaign item: only `to`) | `{ invite, inventory }` · 403 no_campaign · 400 code_needs_account / container_needs_account · 409 has_account / already_invited · 410 sold_out · 429 campaign_limit / daily_limit |
| POST | `/invites/{id}/recall/` | – | `{ invite, inventory }` · 409 not_open (accepted or ended) |
| PUT | `/invites/{id}/address/` | `{ name, address, country }` | as GET · 400 invalid_address / invalid_country · 409 shipped |
| GET\|POST | `/invites/cron?key=CAMPAIGN_CRON_KEY` | – | `{ result: { returned, unpaid } }` (empty key → 404) |

`POST /inventory/gift/` → `404 recipient_not_found` carries `invite` (the offer) while a campaign runs for the giver.

Giveaways – "Verschenken" (2026-10-20, migration `2026-10-20-campaign-giveaways` – agents/research/CAMPAIGN-GIFTS.md,
`Domain\Campaigns\Giveaways`): a campaign of kind `giveaway` gives its item to the recipients of a newsletter.

| Method | Path | Body | Answer |
|---|---|---|---|
| GET | `/gift/?t=<token>&locale=` | – (no session needed) | `{ gift: { state: open \| claimed \| not_started \| ended \| sold_out \| other_account, item: { id, variant, name, physical }, starts_at, until, left, claim: { status, created_at } \| null } }` · 404 invalid_token |
| POST | `/gift/` | `{ t, locale? }` (session) | `{ gift }` · 403 other_account · 409 already_claimed / max_reached · 410 not_started / ended / sold_out |
| GET | `/me/shipping/` | – (session) | `{ address: { name, address, country } \| null, waiting: [{ id, item, countries, until }] }` |
| PUT | `/me/shipping/` | `{ name, address, country }` (all empty = remove) | as GET; waiting physical gifts whose countries fit move on to `ship` · 400 invalid_address / invalid_country |

Token = `base64url("<campaign id>|<email>") . "." . base64url(HMAC-SHA256 truncated to 16 bytes)` (label
`campaign-gift`): only the account with that email claims it. A claim: virtual → `claimed` (the inventory, the item's own
`max`); physical → `address` → `ship` → `shipped`, or `lapsed` without an address 30 days after the campaign's end.

Admin (`/api/admin`): `GET|POST /campaigns`, `GET|PUT|DELETE /campaigns/{id}` (DELETE only without invites),
`POST /campaigns/{id}/start|stop`, `GET /campaigns/{id}/accounts` (?q, page, page_size + the account filters) and
`PUT …/accounts` (`{ all }` · `{ segment_id }` · `{ add, remove }` · `{ add_matching: true, q, filters }`),
`GET /campaigns/{id}/invites?status=…|to_ship`, `GET /campaigns/{id}/stats`, `POST /campaigns/invites/{id}/paid`,
`POST /campaigns/invites/{id}/shipped { note? }`; a giveaway: `GET /campaigns/{id}/claims` (`{ counts, physical }`),
`POST /campaigns/claims/{id}/shipped`. Segments: `GET|POST /segments`, `PUT|DELETE /segments/{id}`,
`POST /segments/{id}/members` (`{ ids }` or `{ matching: true, q, filters }`), `POST /segments/{id}/members/remove`.
Account filters (Users list too): `signup` membership | promo | invite | none, `edition`, `batch`, `campaign` +
`campaign_role` invited | joined, `segment` (an id or none). `POST /batches { type: promo, name, count, toon_id?,
expires_at? }` makes a promo batch; `POST /codes { …, batch }` sets `qr.batch`; `GET /codes?batch=…`.

## Newsletter (2026-10-07, migration `2026-10-07-newsletter` – agents/NEWSLETTER.md)

Mass mails to members and contacts, sent in batches through the SMTP account (`Domain\Newsletter`). Not a
`MailTemplates` template: the text is written in the admin; same HTML frame, logged in `mail_log` as `newsletter`.

Public (no session):

| Method | Path | |
|---|---|---|
| GET | `/newsletter/unsubscribe?t=<token>` | HTML page in the token's language with one "Unsubscribe" button (a GET changes nothing – mail scanners open links); invalid token → a page that says so |
| POST | `/newsletter/unsubscribe?t=<token>` | unsubscribes (`mail_suppressions` reason `unsubscribe`, a member's `marketing_opt_in` → 0) → HTML "done"; also the mail client's one-click (`List-Unsubscribe-Post`, RFC 8058); 400 for an invalid token |
| GET / POST | `/newsletter/cron?key=<NEWSLETTER_CRON_KEY>` | one batch → `{ result }` (below); key also as the HTTP Basic password; empty key → 404, wrong → 403 |

Token = `base64url("<locale>|<email>") . "." . base64url(HMAC-SHA256 truncated to 16 bytes)`, key derived from
`AUTH_SECRET` (label `newsletter-unsubscribe`); nothing stored, never expires.

Admin (`/api/admin/newsletter/*`, role `admin`):

| Method | Path | |
|---|---|---|
| GET | `status` | `{ transport, cron, per_hour, sent_last_hour, queued }` |
| GET | `audiences[?selected=a,b]` | `{ items: [{ id, kind, source, count, missing_locale }], selected?: { count, missing_locale, locales } }` – ids `members_opted_in`, `members_all`, `contacts`, `contacts:<source>`; counts without suppressed / invalid addresses, each address once |
| GET | `contacts?q=&source=&locale=de\|en\|none&sort=&page=&page_size=` | list + `sources: [{ source, count, missing_locale }]`; a row: `id, email, name, locale, source, consented_at, created_at, created_by, member, suppressed` |
| POST | `contacts/import` | `{ text, source, consented_at?, locale?, dry_run? }` → `{ rows: [{ line, email, name, locale, status }], counts, added }` – status `new` · `exists` · `member` · `suppressed` · `duplicate` · `invalid`; only `new` is added |
| PUT | `contacts` | `{ ids, locale?, source? }` → `{ changed }` |
| PUT | `contacts/{id}` | `{ name?, locale? }` → `{ item }` |
| POST | `contacts/delete` | `{ ids }` → `{ deleted }` |
| GET | `suppressions?q=&reason=` | list `{ email, reason: unsubscribe\|bounce\|manual, detail, created_at }` |
| POST | `suppressions` · `suppressions/remove` | `{ email }` – block by hand · mail again |
| GET / POST | `campaigns` | `{ items }` · create `{ title, audiences?, subject_de?, subject_en?, body_de?, body_en?, gift_campaign_id? }` → 201 `{ item }` |
| GET / PUT / DELETE | `campaigns/{id}` | a draft changes everything, a paused one only subject / body (409 `invalid_status` otherwise); delete: draft or done |
| POST | `campaigns/{id}/preview` | `{ locale, subject?, body? }` (unsaved text) → `{ subject, text, html }` |
| POST | `campaigns/{id}/test` | `{ locale }` → the saved text to the signed-in admin, subject `[Test] …` (502 `mail_failed`) |
| GET | `campaigns/{id}/gift[?selected=a,b]` | who of the recipients gets what from its gift: `{ reach: { members, product_code, email_only } }` |
| POST | `campaigns/{id}/start` | draft → sending, recipients fixed (snapshot); 409 `no_audience` · `no_recipients` · `missing_locale` (`count`, `emails`) · `missing_text` (`locale`) · `gift_missing` (a `{gift}` line without a gift) · `gift_ended` |
| POST | `campaigns/{id}/pause` · `resume` | sending ⇄ paused |
| GET | `campaigns/{id}/recipients?status=&locale=&source=&q=` | `{ email, locale, name, source: member\|contact, status: queued\|sent\|failed\|skipped, attempts, next_attempt_at, sent_at, error }` |
| POST | `send` | one batch now → `{ result, items }` |

A newsletter item: `id, title, audiences, subject_de, subject_en, body_de, body_en, status (draft | sending | paused |
done), last_error, created_at/by, updated_at/by, started_at, finished_at, progress { queued, sent, failed, skipped,
total }, gift_campaign_id` (a giveaway campaign or null, set in the draft). A batch result: `{ status: idle | sent | limit | busy | error, sent, failed, retry, skipped, queued, per_hour,
sent_last_hour, error }`.

## Web Push (2026-10-16, migration `2026-10-16-push-subscriptions` – agents/research/PWA.md §2b)

The reader app's opt-in ("Tell me when a new chapter is out", account page) and the one push there is: "a new chapter
is out", sent by an admin's tap (admin app → Emails → Push) – never automatically (`Domain\Push`). VAPID keys from
`VAPID_PUBLIC_KEY` / `VAPID_PRIVATE_KEY` (docs/CONFIGURATION.md); payload encrypted per browser (RFC 8291
`aes128gcm`, ext-openssl only), TTL one day.

| Method | Path | |
|---|---|---|
| GET | `/push/key` | `{ key }` – the VAPID public key (base64url), null = push is off on this server |
| POST | `/push/subscribe` | `{ subscription: { endpoint, keys: { p256dh, auth } }, locale: de\|en, app?: viewer\|admin\|embassy }` → success; upsert by endpoint, the signed-in account remembered (deleted with it); `app` (default viewer) = which app's messages it gets – 400 `invalid_app` otherwise. 400 `invalid_subscription` unless https on a known push service (FCM, Mozilla, Apple, Windows) with valid keys. Per-IP limit 60/h |
| POST | `/push/unsubscribe` | `{ endpoint }` → success (deletes it) |
| GET | `/push/prefs?app=admin\|embassy` | signed in: `{ key, kinds: [{ kind, on, push }] }` – the team kinds this account may get in that tool (by role) and its switches (no row = on); `push: false` = a mail channel (`embassy.mail`). 401 / 400 `invalid_app` |
| PUT | `/push/prefs` | signed in: `{ kind, on }` → the same answer for the kind's tool; 400 `invalid_kind` / `invalid_value`, 403 when the kind isn't for this account |
| GET | `/admin/push` | `{ configured, subscribers: { total, locales, apps }, sends: [{ id, toon, chapter, test, recipients, delivered, gone, failed, sent_at }] }` (the last 20 "new chapter" sends; `total` / `locales` = the reader's browsers, `apps` = per app) |
| POST | `/admin/push/new-chapter` | `{ toon, chapter, test?, dry_run? }` → `{ notification: { de, en: { title, body, url, tag } }, recipients, sent_before, configured }` + `delivered, gone, failed` when sent. The chapter must be published (the library's 403 / 404 otherwise); `test` = only the admin's own browsers; logged in `push_sends`; 409 `push_not_configured` without keys. A push service's 404 / 410 deletes the subscription, 5 other refusals in a row too |
| POST | `/admin/push/team-test` | `{ kind }` → `{ recipients, delivered, gone, failed }` – a sample of a team kind to the admin's own browsers in that kind's tool (no switch, no "told once"); 409 `no_browser` when there are none, 400 `invalid_kind` |

**Team push** (2026-10-18, migration `2026-10-18-team-push`, agents/research/PWA-APPS.md §5 – `Domain\Push\TeamPush`;
the creator's kinds were removed with the creator PWA, #672): `embassy.due` (the Embassy reminder's push, in the person's
rhythm – `EmbassyReminders`; `embassy.mail` its mail channel) and `admin.proposals` (a new proposal → every other admin,
on create). Only to the kind's tool's browsers; never to the person who made the change; once per thing (`push_notified`);
the person's switch per kind (`push_prefs`); no quiet hours; a newer one replaces the older on the phone (the tag). Push
trouble never breaks the request that triggered it.

## Assets (the media asset layer, 2026-10-02 – agents/ASSETS.md)

Content keeps referencing CDN paths; this API manages the registry over the storage (local `media/` or the bunny.net
zone). Content editors (creator, admin):

| Method | Path | |
|---|---|---|
| GET | `/assets?q=&folder=&kind=&tag=&state=used\|unused&res=&files=&tiles=hide\|only\|all&page=&page_size=&sort=` | `{ items: [asset summary], pagination, folders, cdn, tiles_hidden }` – current versions with their renditions and use counts; `folder` = a top-level folder, or with a `/` a path prefix (`characters/catpope` = the character and its persona folders); map tiles (`<set>/<z>/<x>_<y>` below a `/map/` folder) are hidden unless `tiles=only\|all`, `tiles_hidden` counts them; `kind=shape` = the vector library (assets with a shape row), each row with `shape: { tile, mask, colors }` |
| GET | `/assets/lookup?path=` | `{ asset: detail \| null, rendition }` – the asset a CDN path belongs to |
| GET / PUT | `/assets/{id}` | detail `{ asset, versions: [{ …, renditions }], usages, jobs }` · PUT `{ title?, tags?, shape?, edits?, times?, spots? }` – `shape` an object `{ tile, mask, colors, source?, derived? }` makes / updates the shape row (422 `invalid_shape`: tile x \| y \| null, colors #RRGGBB), `null` removes it; a shape's detail has `asset.shape` · `edits` (#651, agents/ASSETS.md "Edits") an object of numbers (+ `crop`, an object of numbers) as the deck's core wrote it, `null` = none (422 `invalid_edits`), `times` `{ path: { offset, fps } }` a current file's measured time map (422 `invalid_times`); 503 `not_available` before migration 2026-11-20-asset-edits; the detail and list items carry `edits`, renditions `time: { offset, fps }` · `spots` (#724, agents/ASSETS.md "Spots") the current version's spots as the deck's core wrote them `{ file?: { nodes, bones, spots }, hand?: [..] }`, `null` = none – the core checks them before the save (422 `invalid_spots` + `problems`, the core's sentences; 503 without the build service or before migration 2026-11-21-asset-spots); each version of the detail carries its `spots` |
| PUT | `/assets/upload?path=&title=&tags=` | raw body = the file → 201 detail + `uploaded`; 409 `exists`, 422 `invalid_path` / `invalid_type` / `content_mismatch` / `unsafe_svg` / `empty_file`, 413 `file_too_large` (`ASSET_UPLOAD_MAX_BYTES`) |
| GET | `/assets/missing` · `/assets/orphans` | uses of unknown files · current files nothing uses |

Admin (`/api/admin/assets/*`): `GET storage[?stats=1]` (drivers, settings status – never secrets –, totals, 30-day
bandwidth), `POST scan`, `POST relink { from, to, publish? }` (or `{ map: { old: new, … }, publish? }` – several files in one pass, one new draft per touched document; nothing written when a target is missing), `PUT {id}/file?path=&note=` (raw body: replace in place →
`replaced, archived_as, purged, stale_renditions`), `POST {id}/rename { slug, publish? }`, `GET {id}/delete-check`,
`DELETE {id}[?force=1]` (409 `in_use` + `usages` while referenced; `force` only when drafts are the only uses),
`POST {id}/jobs { kind, params }`, `GET jobs`, `GET unused?q=&folder=&kind=&what=asset|files&tiles=all|hide|only&sort=slug|size|files&page=&page_size=[&fresh=1][&all=1]`
(the cleanup list, paged: one row per asset, a map tile set as ONE row `id: tiles:<set>, tiles: n`; `files[{ path, what:
current|old|archive, size }]` – a page carries the first 12, `file_count` all, `all=1` every matching row with every file;
`all_unused`, `assets`, `totals` (everything) + `matching` (the filters); `fresh=1` rebuilds the usage index first),
`POST cleanup { paths, rebuild? }` (re-checks every path against the index – rebuilt first unless `rebuild: false`, a bulk
delete's later batches; referenced ones are `skipped`, never deleted; an asset with every current file listed goes as a
whole → `deleted, assets_deleted, bytes, skipped, failed`). Without the migration: 503 `not_available`. A creator save / publish /
restore re-indexes the entity's uses.

## Security notes

- Sessions: HttpOnly cookie for the apps (JavaScript never stores the token; it only sees it once in the verify answer),
  CSRF by Origin for cookie writes, credentials-CORS only for `ALLOWED_ORIGINS` (never `*`) – "Single sign-on".

- `/api/keys/keys.php` serves the public key only; the private keypair (`storage/keys/keypair.json`) goes to admins only
  (`/api/admin/keys`, legacy `generate/keys.php` with the token).
- `/api/validate/`, `/api/code/`, `/api/access/` never return who claimed a code.
- The permissions map (tables `catalog_permissions` / `catalog_code_types`) is server-only (admin API only); clients only see the resulting `permissions`.
- A code is bound to one account (`qr.claimed_by`); codes claimed with the old email-only form can be taken over only
  by an account with that email.
- Grants are limited to the item's `grantable` sources; scan grants need a detecting tool and respect its cooldown.
