Status 2026-12-11: the take's tests run the real relay (#1108 U1/U2, §7) – the editor's show host joins `relay::serve` on 127.0.0.1 through its own link and a tungstenite phone joins as a reader: the editor hears the session's camera list name the holder, and the phone's whole take (poses steering, its own Record and Stop, the panel's Record in the same session) keeps `move:take1`/`move:take2` over that socket. The real phone on a LAN with the windowed editor is still open – the owner's (F2 acceptance). Status 2026-11-19: steps 1–5 built (#605; round 1 feature/605-live-cameras, round 2 feature/605-cameras-round2, step 5 feature/605-record-take): relay claims per camera (deck/relay cameras.rs), the phone's hold and the deck camera following it (deck-space live_cameras.rs), the one handheld (@scutoons/content/storyboard `Handheld`, @scutoons/ui `HandheldStage`; the creator's /h/<code> on it), the reader's /live/cameras and /live/cameras/<id> with the phone's proof, the DOP panel's PHONES row (stored as the camera's and each shot's `phones`), the Session sheet's cameras with a QR per camera, the row word `scene:<id> > camera[:<shot>]` (the relay picks the phone by the row's filter), the native and browser decks following a held camera of their scene, §6 and §9 as delegated; Record (§7): a take kept as a move of the editor's open scene (deck-space space/dop take.rs), the PHONES row's release time.

# LIVE-CAMERAS – a phone takes a deck's camera by QR

## 1. The idea in one line
Every camera of a live session is a resource the phone can take. Scan its QR code (or pick it from a list) on the reader's camera page. If the editor's rules allow it, the phone holds that camera and steers it with its own motion, until it lets go or someone takes it over. Recording turns a take into a camera move.

## 2. Where it lives
- **Reader routes:**
  - `/live/cameras`: the cameras this person may take in the session (name, scene, who holds it now, a small view of it).
  - `/live/cameras/<id>`: the handheld page for one camera.
  - Both carry the session as `?live=<code>`, like the linked reader.
- **Camera id:** the camera's address from #582, e.g. `scene:duet > shot:close` or a scene's primary camera.
- **One handheld component** in shared/, the browser side (device orientation and motion, recenter, the pose stream). The creator's storyboard uses it, and the reader's camera page uses it. Today's `/h/<code>` handheld in the creator becomes one client of it: the storyboard's camera is just a camera with an id. No second copy of the pose code. This is the refactor the owner asked for.
- **The core** (deck-space `linked.rs`): a `camera_link` next to `reader_link`, which builds the QR's URL. The relay gets a claim per camera id, next to `reader.drive`.

## 3. QR wiring (as the linked reader does it)
- In the editor, each camera row in the DOP panel (#582) and Perform's Session panel (#531) has a **QR** with copy and "open here".
- Scanning opens `/live/cameras/<id>?live=<code>` on the phone. There is one QR for the list as well (`/live/cameras?live=<code>`).
- Same transport as now: the live road (QUIC first, WebSocket last), one relay session.

## 4. Who may take a camera
- The editor sets it **per camera**, in the DOP panel's access row, with the **one condition control** (#553), so there is no second rule language:
  - **Who:** user types (guest, member, crew) and roles (left, right, conductor …).
  - **When:** conditions such as "only while row 3 plays", "only after the vote", "only this deck's outlet", using the row addresses and cells the control already speaks.
- **The core evaluates and the relay enforces.** A claim that fails the rule is refused with the core's sentence ("this camera is for crew only"). The list on `/live/cameras` only shows cameras the person may take, plus the ones they could take later with the reason ("from row 3").

## 5. Taken: the singleton rule from the linked reader (#527/#528)
A camera has **one holder**, under the same rule we settled for one reader driving a session:
- The phone **asks first**. If someone else holds it, the question names the take-over ("Maya holds this camera – take it over?"). Only the yes claims.
- **The newest claim wins.** The holder before hears it at once ("taken over by …") and gets **Take it back**.
- **Leave** lets go. So does leaving the page, or **no pose for a set time**: the camera returns to its owner.
- **Per camera option, for shows:** "locked while held". Nobody can take it over until the holder lets go or the conductor frees it. The conductor can always free any camera.

## 5a. Persistence, flash, force (owner 2026-11-17)
- **A held camera persists.** The claim is kept for a resume, the way the reader's drive is kept (#527: the relay keeps `driver` for a resume).
  - If the phone goes offline (Wi-Fi hiccup, the browser in the background, a dead battery) and comes back, it **takes that camera again by itself**, with no question asked, as long as nobody else claimed it meanwhile.
  - The camera holds its last view while the phone is away, until the no-pose timeout returns it to its owner. A returning phone reclaims it.
  - Identity is the phone's client id plus its handheld token, kept in the browser, so a reload is the same holder. In a performance this matters most.
- **A remote camera can be flashed.** The conductor pushes a camera's settings (lens, height, which camera it is, its access rule) to the phone holding it, the way a deck is flashed: Flash sends the tree down. The phone shows what it now is.
- **Forced assignment.** The conductor can force an active phone camera to become a certain camera of the show or scene, from the Session panel or by a show row's address (`… > camera:<id>`). The phone switches at once. Its page names the new camera, and the old one returns to its owner. **So a show's cells switch the cameras on the phones:** a cell whose piece is `camera:<id>` (with the phone's role or holder as its target) fires the switch like any other cell, on its row, its moment and its quantize.

## 6. On the deck (INPUT.md's takeover rule)
- While a phone holds a camera, that camera follows the phone. The deck's own camera (a shot, a move, the editor's view) is put aside, not changed, and returns when the phone lets go. **Recenter** starts from the camera the deck had, so nothing jumps.
- Moves (#582) and the phone can both be in play: a move triggered while a phone holds the camera plays over the phone's pose for its duration, starting from the phone's view, then hands back – the phone goes on from where the move ended (orchestrator 2026-11-19, [delegated]).
- A deck follows a held camera of the scene it plays (its primary camera, or a shot: the first pose starts from that shot's view), one at a time; another phone taking it goes on from the view held now.

## 7. Recording
- **Record** – in the DOP panel's PHONES row (the selected camera), or on the camera page (`hand.record` from the camera's holder) – has the editor that has the camera's scene open in Build record the holder's poses; **Stop** keeps the take as a move of that scene's draft (readers save nothing). Leave while recording keeps what was recorded; so does leaving the scene in the editor (another tab, closing it, quitting). A take-over keeps the take going (owner 2026-12-06): the new phone continues it from the view and the moment it takes over, its Stop keeps it, the phone before is no longer heard.
- **Selecting another shot while a phone steers** (the scene's camera on Handheld) moves the phone to that shot (owner 2026-12-06), by the conductor's force (§5a): its page names the new camera, the decks follow it there, it starts from that shot's view, and Record records the shot selected. A take being recorded goes on until its Stop, then the phone goes. A shot another phone holds stays that phone's: it steers it. A shot closed to phones, or open to other people than the phone's camera, does not get the phone; the editor says so. A shot added while a phone steers takes over who may take the camera that phone holds, and its release time, so the phone goes along (owner 2026-12-07); added otherwise, it is closed to phones as before.
- The core records it as a deck follows the phone (anchored on the held camera's view, Recenter re-anchors, the follow's ease smooths) and thins it to keys (eye and look, each at its time); the times are beats while the tempo clock runs, else seconds. The move (`take<n>`, kind `take`) ends on its own shot `take<n>_end`, where the phone stopped; it starts from wherever the camera is and repeats like any move.
- A recorded take is replayed by its address (`scene:<id> > move:<id>`) like any move, so a phone performance becomes part of the show.
- The storyboard's existing recording becomes the same thing: a take is a move – not yet (the creator's /h/<code> still records its own takes).
- **Checked on the real relay, not only the loopback channel** (#1108 U1/U2): `deck/editor/src/take/relay.rs` (test-only) starts `relay::serve` on 127.0.0.1 (ports 7200–7249) and joins a tungstenite phone to `/live/TEST` as a reader (no token). `the_editor_hears_the_relays_camera_list_over_a_real_socket`: the editor's show host joins the relay by its own link, offers the scene's camera as its frame does, and hears the relay's list name the phone as the holder (the `heard_cameras` path the take's frame uses). `the_phones_whole_take_goes_through_the_real_relay`: 21 poses at a 20 ms cadence steer the stage more than 0.5 m before any Record; the phone's `hand.record` on/off keeps `scene:duet > move:take1`, first and last key eye about 1 m apart; the panel's `take_toggle` then keeps `move:take2` in the same session. F2's acceptance is still open: no real phone, LAN relay or windowed editor has run it – that step is the owner's.

## 8. Steps
1. Core and relay: camera claims per id, the singleton rule, the access check through #553. Tests as for #527.
2. The shared handheld component; the creator's `/h/<code>` moved onto it (the refactor).
3. Reader: `/live/cameras` (the list) and `/live/cameras/<id>` (handheld, Leave, Take it back).
4. Editor: the DOP panel's access row and QR, and Perform's Session panel listing the cameras and who holds them.
5. Record a take as a move (§7).

## 9. Open for the owner
- ~~The default when a camera is taken~~ – answered: the same rules as the reader (newest wins, with the warning and Take it back).
- ~~Do guests see cameras they can't take yet?~~ – only the ones they can (orchestrator 2026-11-19, [delegated]).
- ~~How long without a pose before a camera returns?~~ – no default: `release_ms` per camera (the scene stores it with `phones`; the PHONES row's "no pose for" scrub, 0 = no limit); unset, only Leave, a take-over or the conductor frees it ([delegated]).
