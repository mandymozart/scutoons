// GENERATED from deck/protocol/schema.json by deck/protocol/generate.ts – edit the schema, run `npm run generate -w shared/live`.
// agents/research/LIVE.md B.6. One envelope per message, JSON over one WebSocket per client. The generator (deck/protocol/generate.ts) reads only the subset used here: object / string / integer / number / boolean / array / $ref / enum / const / oneOf discriminated by `kind` / anyOf of string alternatives (a pattern that starts an address prefix is TypeScript's template literal type) / additionalProperties maps. Edit this file, run `npm run generate -w shared/live`, commit both outputs.
/** LIVE.md B.2. `uplink` is the local relay connected to the hosted one (B.6 Uplink). `reader` (#90, SHOW.md §7) is a phone reading the chapter: all it sends is its `story` events, to the conductor (#527: only while it drives, `reader.drive`). `seat` (#90, SHOW.md §4) is a child conductor's relay in its parent's session, its group is the seat's id. `handheld` (#469, research/HANDHELD-CAMERA.md) is a phone as a handheld camera: it joins with the token the API hands it for one pairing code, all it sends is its `hand.*` messages, to the conductor (the storyboard editor; #1214 its `hand.motion` to the decks too), and it hears `hand.view`. */
export type Role = 'conductor' | 'output' | 'bridge' | 'performer' | 'musician' | 'audience' | 'uplink' | 'reader' | 'seat' | 'handheld';

/** Who a message reaches. Every field narrows; all missing = everyone the sender may reach. */
export interface To {
	role?: Role;
	/** a group id (B.5.3) */
	group?: string;
	/** one client id (assigned in `welcome`) */
	client?: string;
}

/** B.6: `{ v: 1, seq, at?, from, to?, kind, p }`. `seq` is per session, assigned by the relay; `at` = relay time (ms) when the effect should happen. */
export interface EnvelopeBase {
	v: 1;
	/** 0 before the relay stamped it (client → relay) */
	seq: number;
	/** relay time in ms when the effect should happen */
	at?: number;
	/** client id; `relay` for the relay's own messages */
	from: string;
	to?: To;
}
export type Envelope = EnvelopeBase & Message;

/** `kind` + its payload `p`. One entry per B.6 message; a loose payload (`Loose`) marks a kind whose shape is not fixed yet. */
export type Message =
	| { kind: 'hello'; p: Hello }
	| { kind: 'welcome'; p: Welcome }
	| { kind: 'ping'; p: Ping }
	| { kind: 'pong'; p: Pong }
	| { kind: 'state'; p: State }
	| { kind: 'cue'; p: Cue }
	| { kind: 'vote.open'; p: VoteOpen }
	| { kind: 'vote.close'; p: VoteClose }
	| { kind: 'vote.hold'; p: VoteHold }
	| { kind: 'vote.cast'; p: VoteCast }
	| { kind: 'vote.tally'; p: VoteTally }
	| { kind: 'vote.result'; p: VoteResult }
	| { kind: 'assign'; p: Assign }
	| { kind: 'panic'; p: Panic }
	| { kind: 'media.preload'; p: MediaPreload }
	| { kind: 'media.ready'; p: MediaReady }
	| { kind: 'snapshot'; p: Snapshot }
	| { kind: 'cell'; p: CellChange }
	| { kind: 'say'; p: Loose }
	| { kind: 'line'; p: Loose }
	| { kind: 'fx'; p: Loose }
	| { kind: 'colour'; p: Loose }
	| { kind: 'story'; p: Loose }
	| { kind: 'presence'; p: Presence }
	| { kind: 'ready'; p: Empty }
	| { kind: 'pickup'; p: Pickup }
	| { kind: 'react'; p: React }
	| { kind: 'device'; p: Device }
	| { kind: 'device.in'; p: DeviceIn }
	| { kind: 'devices'; p: Devices }
	| { kind: 'deck.graph'; p: DeckGraph }
	| { kind: 'deck.values'; p: DeckValues }
	| { kind: 'deck.midi'; p: DeckMidi }
	| { kind: 'deck.listen'; p: DeckListen }
	| { kind: 'deck.events'; p: DeckEvents }
	| { kind: 'deck.draft'; p: DeckDraft }
	| { kind: 'deck.draft.query'; p: DeckDraftQuery }
	| { kind: 'deck.draft.sources'; p: DeckDraftSources }
	| { kind: 'deck.story'; p: Empty }
	| { kind: 'reader.drive'; p: ReaderDrive }
	| { kind: 'scene.sync'; p: SceneSync }
	| { kind: 'deck.synced'; p: DeckSynced }
	| { kind: 'deck.quality'; p: DeckQuality }
	| { kind: 'tempo'; p: Tempo }
	| { kind: 'kick'; p: Kick }
	| { kind: 'rename'; p: Rename }
	| { kind: 'roles'; p: Roles }
	| { kind: 'seat'; p: SeatWord }
	| { kind: 'seat.state'; p: SeatState }
	| { kind: 'flash'; p: Flash }
	| { kind: 'flash.report'; p: FlashReport }
	| { kind: 'address'; p: Address }
	| { kind: 'address.answer'; p: AddressAnswer }
	| { kind: 'hand.pose'; p: HandPose }
	| { kind: 'hand.motion'; p: HandMotion }
	| { kind: 'hand.state'; p: HandState }
	| { kind: 'hand.record'; p: HandRecord }
	| { kind: 'hand.recenter'; p: Empty }
	| { kind: 'hand.view'; p: HandView }
	| { kind: 'cameras'; p: Cameras }
	| { kind: 'camera.claim'; p: CameraClaim }
	| { kind: 'camera.leave'; p: CameraLeave }
	| { kind: 'camera.force'; p: CameraForce }
	| { kind: 'camera.flash'; p: CameraFlash }
	| { kind: 'error'; p: Error };

/** A payload whose shape B.6 names but this skeleton does not fix yet (say / line / fx / colour, cue actions). */
export type Loose = Record<string, unknown>;

/** B.11 (3): majority = most votes; groups = each group's majority is one vote; first = the first option to reach `n`. */
export type VoteRule = 'majority' | 'groups' | 'first';

/** conductor → relay → the voting groups. `options` are the choice event's labels (index = option). The relay tallies, closes at `seconds` by itself and sends `vote.result`. */
export interface VoteOpen {
	vote: string;
	options: string[];
	rule: VoteRule;
	/** rule first: the votes an option needs */
	n?: number;
	seconds: number;
	/** the option when nobody voted (default 0) */
	fallback?: number;
	/** which groups vote (default: all audience) */
	groups?: string[];
	/** #547: the cell's filter – the voters are every client in a role (decks too) in `groups` that passes it (the relay tests it with the facts it holds: account and approved only from the proof); only they hear the vote, are counted and may cast. None: the audience (in `groups`: also performers and musicians) */
	where?: Filter;
	/** a voter sees the tally once they have voted (never before) */
	show?: boolean;
	/** the choice event's question by locale (a phone shows its device's language, else the first); texts are locale maps */
	question?: Record<string, string>;
	/** `options` by locale, same order; `options` is the default */
	labels?: Record<string, string[]>;
	/** #552: a story question's choice – the relay copies it onto `vote.result` for the linked reader; none: a typed question */
	story?: VoteStory;
}

/** conductor → relay: close now; `override` = the conductor's option instead of the rule's. */
export interface VoteClose {
	vote: string;
	override?: number;
}

/** conductor → relay: hold the vote – the countdown stops where it is, votes are still accepted; `hold: false` runs it on. The tally says `paused`. */
export interface VoteHold {
	vote: string;
	hold: boolean;
}

/** relay → conductor every 250 ms while a vote is open (→ the audience too when the vote shows it). */
export interface VoteTally {
	vote: string;
	counts: number[];
	voters: number;
	/** ms until the vote closes by itself (stands still while held) */
	left: number;
	/** the conductor holds the countdown */
	paused?: boolean;
	/** the counts per group (conductor only) */
	groups?: Record<string, number[]>;
	/** the connected voting devices; the vote closes when all have voted */
	expected?: number;
}

/** `tie` (#558): the rule's most votes were shared – protocol vote.rs `winner` broke it (the fallback when it is tied, else the first tied option). A client that does not know a value words it as `rule`. */
export type VoteHow = 'rule' | 'fallback' | 'override' | 'tie';

/** relay → everyone: the option the conductor applies as the choice event (B.1). */
export interface VoteResult {
	vote: string;
	option: number;
	counts: number[];
	how: VoteHow;
	/** the counts per group */
	groups?: Record<string, number[]>;
	/** #552: the open vote's `story`, as it was opened – the linked reader picks `options[option]` if it stands at `event` (deck-space linked.rs `Place`) */
	story?: VoteStory;
}

/** #552 (SHOW.md §15 3): the story's choice a vote asks – the `showChoices` event's id and each option's `addChoice` id in the vote's option order ('' = that option has none: no reader can be at it). */
export interface VoteStory {
	event: string;
	options: string[];
}

/** conductor → relay → the outlet's clients on a row change: the outlet's new cell (B.5.2 `Cell`, resolved by the conductor – a deck renders it natively, #186). */
export interface CellChange {
	outlet: string;
	cell: Cell;
}

/** What a client shows when it joins / reconnects / is moved (B.6): the last state, the current cell per outlet it sees, the open vote, the last instruction (say) per group it sees. The conductor sees every outlet and group. */
export interface Snapshot {
	state?: State;
	cells?: Record<string, Cell>;
	/** the last `media.preload` per outlet it sees – a reconnecting output resolves its cell's media ids with it */
	media?: Record<string, MediaPreload>;
	vote?: VoteOpen;
	say?: Record<string, Loose>;
	/** #188: every deck's being by client id (the conductor's snapshot) */
	decks?: Record<string, DeckState>;
	/** #195: the last `scene.sync`, if it is addressed to this client (a deck joining later syncs too; the conductor always sees it) */
	sync?: SceneSync;
	/** #195: each deck's last `deck.synced` for that sync, by client id (the conductor's snapshot) */
	synced?: Record<string, DeckSynced>;
	/** #321: the show clock's last anchor (every client but a bridge) */
	tempo?: Tempo;
	/** #90: the parent's last word to this subtree (a conductor), or to this seat (a child relay) */
	seat?: SeatWord;
	/** #90: each seat's readout (the conductor's snapshot) */
	seats?: Record<string, SeatState>;
	/** #90: the last flash */
	flash?: Flash;
	/** #471: each deck's and sub conductor's last flash.report, by its path (the conductor's snapshot): the flash list of a conductor that joins later */
	reports?: Record<string, FlashReport>;
	/** #527: the reader who drives the session's story (`reader.drive`) – a reader's snapshot (also on a resume) and the conductor's; missing: nobody */
	driver?: string;
	/** the session's seq when the snapshot was taken */
	seq?: number;
}

export type Empty = Record<string, never>;

/** client → relay, the first message. Audience / performer / musician / output join with the session code (+ group from their QR); conductor and bridge with a session token. */
export interface Hello {
	code: string;
	role: Role;
	group?: string;
	/** trimmed to 24 characters by the relay */
	nick?: string;
	/** #478: what the client is – native, browser, phone … (the words of a flash report's `device`); a role's filter may ask it */
	device?: string;
	/** HMAC session token (conductor, bridge, uplink) */
	token?: string;
	/** #478: the API's signed facts of this client for this session (`GET /api/live/proof`: account roles, an approved deck) – a role's filter may ask them; none, a bad or an expired one: a guest */
	proof?: string;
	resume?: Resume;
}

export interface Resume {
	client: string;
	seq: number;
	/** the `key` of this client's `welcome`: the proof that it is the client it names */
	key?: string;
}

/** relay → client after `hello`: the snapshot of what this client should show now (B.6). On a `resume` inside the replay buffer the snapshot is empty and the missed messages follow. */
export interface Welcome {
	client: string;
	group?: string;
	snapshot: Snapshot;
	/** relay time, ms */
	now: number;
	/** this client's secret for a later `resume`; no other client ever sees it */
	key?: string;
}

/** client → relay. `t0`: the client's own clock when it sent the ping, in a unit of its choosing (the relay only echoes it; a deck sends µs – #321, the show clock's offset filter). */
export interface Ping {
	t0: number;
}

/** relay → the client: its `t0` back and the relay's time (ms) when the ping arrived – a sample of the relay's clock against the client's (deck-core `tempo::sync`). */
export interface Pong {
	t0: number;
	t1: number;
}

/** #321 (plan §3.7): the show clock's anchor – at relay ms `at` the show was at `beat`, running at `bpm` (or stopped: the beat stands), `per_bar` beats a bar. The leading deck (its picker, its scene's `lead`, or a deck on MIDI clock in – the venue's table-top clock) sends it only when its tempo line changed; the relay fills a missing `at` with now + the lead, keeps the last one for the snapshot and routes it to everyone else. The conductor may always lead; a deck leads while no other connected client does. Every deck on the show clock maps the anchor through its offset filter and follows the line. */
export interface Tempo {
	bpm: number;
	per_bar: number;
	beat: number;
	running: boolean;
	/** relay ms; the envelope's `at` when missing */
	at?: number;
	/** #90: the clock domain, a sub conductor's own time; missing = "show", the top conductor's clock. A domain stays inside its subtree: each subtree is a session of its own and a parent's anchor only reaches the child's conductor, which takes it or keeps its own */
	domain?: string;
}

/** conductor → relay on every change; folded into the snapshot. */
export interface State {
	row: number;
	slice: number;
	vars: Record<string, number>;
	inventory?: string[];
}

/** conductor → relay; the relay splits `actions` per outlet → `to`. Actions are loose until the show schema (B.5) lands. */
export interface Cue {
	id: string;
	actions: Loose[];
}

export interface VoteCast {
	vote: string;
	option: number;
}

/** B.6: conductor → relay → that client: it moves to `group` and gets its new snapshot. #478: a group is a role; "" = no role (the client stays in the session, on the idle scene). `lock` (the conductor only) holds it there, a lock from above (the cascade of 2026-11-02); any other assign frees it. A deck sends its own assign (`client` itself, no `lock`) to take a role it may take, or none, at any time – unless it is locked. */
export interface Assign {
	client: string;
	group: string;
	lock?: boolean;
}

export interface Panic {
	black?: boolean;
	stop?: boolean;
}

/** conductor → relay → the outlet's clients before doors (LIVE.md B.5.6, #186): fetch and cache these, then answer `media.ready`. The relay keeps the last one per outlet for the snapshot. */
export interface MediaPreload {
	outlet: string;
	items: MediaItem[];
}

/** #193: a set's spot carries rendered variants – a still, a rendered video, a 3D model; the Live view picks one. */
export type SpotMode = 'still' | 'video' | 'model3d';

/** One medium of a preload: `id` (what layers name as `media`) and either a `url` (show media under live/<toon>/ on the CDN, fetched with the deck token) or a set reference `set` + `spot` + `mode` (#193 – the deck resolves it: the API by id once the set model exists, today a local path / URL fallback). */
export interface MediaItem {
	id: string;
	url?: string;
	/** a set id (#193: one staging of a place, e.g. `cathedral`) */
	set?: string;
	/** a named spot of the set (missing = the set's default view) */
	spot?: string;
	mode?: SpotMode;
	/** the size, if known */
	bytes?: number;
}

/** an outlet's client → relay → conductor: what of the outlet's preload is cached (`ready`) and what is not (`missing`, the reason per id in `why`) – the conductor's ready light. Sent after each preload and again while it retries. */
export interface MediaReady {
	outlet: string;
	ready: string[];
	missing: string[];
	why?: Record<string, string>;
}

/** B.5.2: own = the cell's layers; mirror = what outlet `of` shows; black = black (a device outlet: all off). */
export type CellMode = 'own' | 'mirror' | 'black';

/** B.5.2 `Cell` on the wire: what one outlet shows for the current row, resolved by the conductor (toon picks as toon + chapter + slice index, live media by preload id, sets by set + spot + mode). `layers` back → front. */
export interface Cell {
	mode: CellMode;
	layers?: Layer[];
	/** mirror: the outlet whose cell this one shows */
	of?: string;
	/** a device outlet: the messages on row enter */
	send?: DeviceMsg[];
}

/** B.5.2 `Layer`: a source in a box of the outlet. `enter` / `exit` fade it in / out when the cell changes (missing = the outlet's default crossfade); a layer with the same id and source in both cells stays. */
export interface Layer {
	id: string;
	src: LayerSrc;
	box?: LayerBox;
	fit?: Fit;
	/** 0–1 (default 1) */
	opacity?: number;
	loop?: boolean;
	enter?: Transition;
	exit?: Transition;
}

/** A box in % of the outlet (a panel's crop: of the slice); x, y = the top left corner. A layer without one fills the outlet. */
export interface LayerBox {
	x: number;
	y: number;
	w: number;
	h: number;
}

export type Fit = 'cover' | 'contain';

/** A layer's fade when the cell changes, `ms` long (0 = a cut). */
export interface Transition {
	ms: number;
}

/** What a layer shows (B.5.2 ToonSrc / LiveSrc, resolved). From the toon (the public library): scroll, slice, panel, surtitles. Live: video / image / model3d (a preloaded medium by id), set (a set's spot in a mode, #193), text, colour, camera. A show's cell: piece (#89). */
export type LayerSrc =
	| { kind: 'scroll'; p: ToonChapter }
	| { kind: 'slice'; p: ToonSlice }
	| { kind: 'panel'; p: ToonPanel }
	| { kind: 'surtitles'; p: Surtitles }
	| { kind: 'video'; p: MediaSrc }
	| { kind: 'image'; p: MediaSrc }
	| { kind: 'model3d'; p: MediaSrc }
	| { kind: 'set'; p: SetSrc }
	| { kind: 'text'; p: TextSrc }
	| { kind: 'colour'; p: ColourSrc }
	| { kind: 'camera'; p: CameraSrc }
	| { kind: 'piece'; p: PieceSrc };

/** SHOW.md §5, a cell is a piece plus values: the piece (a place, `scene:nave`, `rig:storm`, `character:yellowmouse`) and all its values, resolved by the conductor along the path really taken (keep, values). The deck compares: same piece, the values glide; other piece, load and crossfade. */
export interface PieceSrc {
	piece: string;
	values?: Loose;
	/** the show's stage background ({ colour } | { image } | { video }), over the piece's own; the deck's core reads it (deck-catalog `Background`) */
	background?: Loose;
	/** #1106: a show cell's pick of a story scene, resolved by the conductor – the piece is the pick's scene; the deck's core draws it with this look (deck-space pick_play.rs) */
	pick?: StoryPick;
}

/** #1106: how a picked scene is drawn (the storyfront's pick resolved): the look; the scene's lights are its own light objects (#1187) */
export interface StoryPick {
	look: 'blocking' | 'previs' | 'detail' | `generator:${string}`;
}

/** scroll: the chapter's slices running one after the other. */
export interface ToonChapter {
	toon: string;
	chapter: number;
}

/** slice: one slice; `slice` = its index in the chapter's reading order (the slices with an image, 0-based – the conductor resolves the show's pick to it). */
export interface ToonSlice {
	toon: string;
	chapter: number;
	slice: number;
}

/** panel: a crop of one slice (`crop` in % of the slice). */
export interface ToonPanel {
	toon: string;
	chapter: number;
	slice: number;
	crop: LayerBox;
}

/** surtitles: the dialog of the slice the show is on (`state.slice`, an index like ToonSlice's) in `locale`; `of` = one character's lines only. */
export interface Surtitles {
	toon: string;
	chapter: number;
	locale: string;
	of?: string;
}

/** a medium of the outlet's preload, by its id */
export interface MediaSrc {
	media: string;
}

/** #193: a set's spot in a mode – a use names set + spot, never a file. still / video = the spot's rendered variant as a picture; model3d = the set as the deck's 3D space, the camera at the spot. */
export interface SetSrc {
	set: string;
	spot?: string;
	mode: SpotMode;
}

/** text: a locale map (the deck shows its locale, else the first); `size` = the line height in % of the outlet height (default 6). */
export interface TextSrc {
	text: Record<string, string>;
	size?: number;
	colour?: string;
}

export interface ColourSrc {
	/** #rrggbb or #rrggbbaa */
	colour: string;
}

/** camera: a video input on the output machine, by name (the deck's video-in – not built yet). */
export interface CameraSrc {
	input: string;
}

/** B.6: conductor → relay: the client is told (`error` code `kicked`) and its link ends; it joins again only with a new `hello`, which the conductor can answer the same way. */
export interface Kick {
	client: string;
}

/** B.6: conductor → relay → that client. The relay cleans the nick (24 characters, the blocklist); empty = none. #478: a client renames itself too (`client` itself): its name, the conductor sees `role: name`. */
export interface Rename {
	client: string;
	nick: string;
}

/** #90, SHOW.md §4b: how a child takes its parent's rows, a child treats its parent like a reader. follow = the row fires, suggest = its operator decides, free = ignored. The local GO always works. */
export type Word = 'follow' | 'suggest' | 'free';

/** #90: what a parent's row says to its seat: `go` to a row of the child's, or `free`, it is left to itself; `none` only carries the word and the lock. */
export type Says = 'go' | 'free' | 'none';

/** #90: conductor → its relay → the child relay in that seat (`to`: role seat, group the seat's id) → the child's conductor. The last one per seat is kept: a child conductor that joins later finds it in its snapshot. */
export interface SeatWord {
	seat: string;
	word: Word;
	says: Says;
	/** with `says: go`: the child's row */
	row?: string;
	/** a lock from above: the parent's word wins over the child's own (SHOW.md §4b); only ever sent for a seat that may be locked */
	lock?: boolean;
}

/** #90: a child conductor's readout, up to its parent's relay, which keeps it per seat for the parent's presence. */
export interface SeatState {
	show?: Pinned;
	/** the row that fired last */
	row?: string;
	/** clients ready in its subtree */
	ready?: number;
	/** clients connected in its subtree */
	clients?: number;
	/** the word in force */
	word?: Word;
	locked?: boolean;
	/** the clock domain it runs on; missing = the parent's */
	clock?: string;
	/** set by the parent's relay: false = the seat's link went away */
	online?: boolean;
}

/** #90: a show at an exact version. */
export interface Pinned {
	id: string;
	version: number;
}

/** #90, SHOW.md §4b: one assignment, the tree resolved to exact versions. Goes down the tree seat by seat. A lock from above wins, otherwise the nearest wins, a deck may refuse; every deck reports what it runs. */
export interface Flash {
	root: Pinned;
	/** the root first, each show once */
	shows: Pinned[];
	/** a lock from above */
	lock?: boolean;
	/** how many conductors it came through; 0 = from this conductor's own operator */
	hops: number;
	/** #91: the show of the conductor whose session it is in now, at the version the flash pins; a deck takes its outlet's cells of that one */
	here?: Pinned;
	/** #471: this flash's identity; a deck takes one flash once (a rejoin hands it the same one again) */
	id?: string;
	/** #471: who flashed, for the deck's notice */
	by?: string;
	/** #471: the paths the operator left out, relative to the session it is in now (a client id; `<show>/…` for a sub conductor's session, the show its seat sits). A deck not named here takes it, also one that joins later */
	skip?: string[];
	/** #475: what each outlet of `here` plays – the pieces its cells name, each once, by outlet. A deck checks them without reading the show document; an outlet that is not listed gets no cell. Absent: the conductor does not hold that version yet, a deck reads the show itself */
	needs?: Record<string, FlashNeed[]>;
	/** #471: the paths the prompt warned of and the operator accepted (asked not to be flashed, unsaved configuration): flashed anyway */
	force?: string[];
}

/** #475: one piece an outlet's cells name, and the first row that names it. */
export interface FlashNeed {
	piece: string;
	row: string;
}

/** #90: what a deck or conductor runs after a flash, to its conductor and on up. `from` of the envelope is the path it came along. */
export interface FlashReport {
	running: Pinned;
	accepted: boolean;
	/** why it refused */
	why?: string;
	/** #91: a deck's outlet (none: a conductor) */
	outlet?: string;
	/** #91: a deck has everything its outlet's cells name (the show and each piece); never blocks GO */
	ready?: boolean;
	/** #91: what it lacks, in words (deck-show's), one line each */
	lacks?: string[];
	/** #471: the deck asks not to be flashed, and why (a request, not a lock) */
	keep?: string;
	/** #471: the deck has configuration a flash would replace */
	unsaved?: boolean;
	/** #471: how many local mappings the deck has (they stay through a flash) */
	mappings?: number;
	/** #471: native, browser, phone … (the flash list's filter) */
	device?: string;
	/** #471: the deck's own version, kept when a flash replaced it */
	kept?: Pinned;
	/** #471: the deck runs its own kept version, not the flashed one */
	own?: boolean;
}

/** #90, #546 (SHOW.md §9, §15 2): who a row's address reaches and who a show cell's column gets (a vote's: the relay tests it). Every fact it names must hold; `account` admits any one of its values (`guest`: anyone with the code); a missing fact fails. No filter: everyone. The one rule: protocol `filter::passes`. */
export interface Filter {
	/** the group a client joined with (its QR's, a deck's outlet) */
	group?: string;
	/** browser, native, phone … (the words of a flash report's `device`) */
	device?: string;
	/** its account facts, only from the server's proof (`hello.proof`) */
	account?: Account[];
	/** an approved (paired) deck, only from the server's proof */
	approved?: boolean;
}

/** #478 (owner 2026-11-10 [role]): what a person is to the server – `guest` not signed in (only the code), `member`, `creator`, `admin`, `live` (the in-house manager, an account role only used in live use) */
export type Account = 'guest' | 'member' | 'creator' | 'admin' | 'live';

/** #478, SHOW.md §9: who may take a role. Any one fact admits; a role without a filter admits a guest, so anyone with the code. The relay tests it (`device` as the client says it in its `hello`, `group` as it joined); an account fact and `approved` admit only with the server's proof in the client's `hello.proof`. */
export interface Admits {
	account?: Account[];
	/** an approved (paired) deck */
	approved?: boolean;
	/** browser, native, phone … (the words of a flash report's `device`) */
	device?: string[];
	/** the group a client joined with (its QR's, a deck's outlet) */
	group?: string[];
}

/** #478: a role the conductor gives out – a stage outlet of its show, the group a client sits in. `for`: who may take it (none: anyone with the code); only the conductor sees it. `here`: how many are in it (the relay's count). */
export interface ShowRole {
	id: string;
	/** its name for people (none: the id) */
	label?: string;
	for?: Admits;
	here?: number;
}

/** #478: conductor → relay: the roles of its show (the relay keeps them for the session); relay → client: the roles it may take, with how many are in each – when it joins and whenever that changes (the conductor gets every one). */
export interface Roles {
	roles: ShowRole[];
	/** relay → a deck or phone: whether a conductor is in the session now (a rejoining deck whose conductor is gone waits); missing from a conductor */
	conductor?: boolean;
}

/** #478: one client as presence tells the conductor: its role (group; none = no role), its name, its device, its proven account fact, a lock from above. */
export interface Present {
	group?: string;
	nick?: string;
	device?: string;
	/** the strongest account fact its proof shows (none: guest) */
	account?: Account;
	locked?: boolean;
}

/** #90, SHOW.md §8: `kind:id > action`, down the tree. Whoever plays it picks up; finding nobody stays silent and is logged, it never goes up to a wider address. */
export interface Address {
	/** the sender's, the answers carry it */
	id: string;
	address: string;
	action: string;
	where?: Filter;
	/** #621: the show clock's beat it plays on (a show cell's camera cut on its row's bar or phrase); none = at once */
	beat?: number;
}

/** #90: one receiver's count, up to the conductor that asked: it picked up (`reached`), passed the filter (`passed`), a handler took it (`answered`). A receiver the address does not name sends nothing. */
export interface AddressAnswer {
	id: string;
	reached: number;
	passed: number;
	answered: number;
}

/** relay → conductor: clients per group, who is ready; the decks that stream a being (#188 – a deck that left is gone from `decks`) and who sends values to whom (`routes`); each client's link (`links`, #223 – sent again when a client's rate changes); each deck's render quality (`quality`, #220 – sent again when a deck reports a change). */
export interface Presence {
	groups: Record<string, number>;
	ready: string[];
	/** client ids with a `deck.graph`, sorted */
	decks?: string[];
	/** every sender → receiver pair `deck.values` went along, sorted */
	routes?: Route[];
	/** #223: each client's link as the relay measures it, by client id (audience phones left out) */
	links?: Record<string, LinkQuality>;
	/** #220: each deck's last `deck.quality`, by client id (a client that left is gone) */
	quality?: Record<string, DeckQuality>;
	/** #90: each seat's readout, by seat id */
	seats?: Record<string, SeatState>;
	/** #90: this relay's link to its parent; missing = it has none */
	parent?: boolean;
	/** #478: who sits where under which name, by client id – every deck, and a phone in a role */
	who?: Record<string, Present>;
	/** #527: every linked reader in the session (its name, its device), by client id */
	readers?: Record<string, Present>;
	/** #527: the reader who drives the session's story (`reader.drive`); missing: nobody */
	driver?: string;
}

/** #223: one client's link: the smoothed WebSocket ping round trip, the rate the relay sends it state-like messages at (`deck.values`, `presence`, `vote.tally`, `state` – 30 = as fast as they come, down to 5 on a link that can't carry more), and how many of them it replaced before they went out (a stalled client gets the newest, not a backlog). */
export interface LinkQuality {
	/** ms; missing before the first pong */
	rtt?: number;
	hz: number;
	skipped?: number;
}

/** #188: a deck's values flow from client `from` to client `to` (the conductor's scene draws a hose between their beings). */
export interface Route {
	from: string;
	to: string;
}

export interface DeckNode {
	id: string;
	/** a deck-native node kind (`fm`, `lfo`, `space` …) */
	kind: string;
}

export interface DeckLink {
	/** `node.port` (an output) */
	from: string;
	/** `node.port` (an input) */
	to: string;
	scale?: number;
	offset?: number;
}

/** #188 phase 4: a deck → relay → the conductor, on joining and when its scene changes: its being – the stage graph's nodes and links (the body), the head's character, the body's size (m), the moods calm → wild, the exposed parameters. The relay keeps the last one per client for the conductor's snapshot. */
export interface DeckGraph {
	nodes: DeckNode[];
	links: DeckLink[];
	character?: string;
	size?: number;
	moods?: string[];
	expose?: string[];
}

/** #188 phase 4 (the stream #189's sends build on): a deck → relay → the conductor (and `to`, if set), only what changed, at most 30 / s (the relay drops the rest). `values`: a path – `node.port` (a control input, a control output, an audio output's block peak) or `node.shape` (an LFO's waveform) – → a float vector (1 … n components; one today). `mood`: the head's mood when it changed. Not kept for replay: the relay folds them into the snapshot's `decks`. */
export interface DeckValues {
	values: Record<string, number[]>;
	mood?: string;
}

/** #211: a deck → relay → the conductor (and `to`, if set): MIDI its parameters send as outputs (a mapping's target `port = "conductor"` – CC / note / pitch bend, status byte first), for the conductor to route on like device input. Only decks send it; not kept for replay (a value stream, not state). */
export interface DeckMidi {
	msgs: MidiBytes[];
}

/** #469: a handheld → relay → the conductor: the phone's own pose in its world (the editor maps it onto the shot camera). `t` = the phone's clock (ms), `p` = position (metres, 3 numbers), `q` = rotation (quaternion x y z w, 4 numbers). Latest wins: on QUIC a datagram; a pose not newer than the last one from that phone is dropped (by the relay and by the receiving client); never logged or replayed. */
export interface HandPose {
	t: number;
	p: number[];
	q: number[];
}

/** #1214: a handheld → relay → the session's decks and conductor: the phone's motion sensor. `t` = the phone's clock (ms); `status` its state; `v` = while `live` the motion channels (accel x y z in m/s² with gravity, rotation rate x y z in rad/s, orientation quaternion x y z w: 10 numbers, deck-module's `Sensor::Motion`), else empty. Latest wins: on QUIC a datagram; one not newer than the last from that phone is dropped (by the relay and by the receiving client); only a handheld (it joined with a token) sends it; never logged or replayed. */
export interface HandMotion {
	t: number;
	status: MotionStatus;
	v: number[];
}

/** #1214: a phone's motion sensor as it says it – the words of deck-module's `Status` (ctx.rs `word`) a phone can be in. */
export type MotionStatus = 'live' | 'denied' | 'unavailable';

/** #469: what the phone tracks – WebXR (position + rotation), the orientation sensor (rotation only), nothing yet. */
export type HandMode = 'xr' | 'orientation' | 'none';

/** #469: a handheld → the conductor: what it tracks and whether tracking holds; `ua` its browser. Reliable; sent again after every welcome. */
export interface HandState {
	mode: HandMode;
	tracking: boolean;
	/** at most 300 characters (the client trims it) */
	ua?: string;
}

/** #469: a handheld → the conductor: Record (`on`) or Stop. Reliable (`hand.recenter`: Recenter, no payload). */
export interface HandRecord {
	on: boolean;
}

/** #469: the conductor (the storyboard editor) → its handhelds: the shot it films, whether the handheld camera is on for it, recording and for how long (s). Reliable; sent again after every welcome. */
export interface HandView {
	shot?: string;
	on: boolean;
	recording: boolean;
	seconds: number;
}

/** #527 (agents/research/SCENE-EVENTS.md §6.4): one linked reader drives a session's story at a time, the newest claim wins – the relay's rule (relay session.rs), no reader key. A reader → relay, `{}`: it drives from now on (deck-space relay.rs `Client::drive`, sent only after the person said yes). Relay → every reader of the session, kept for a resume: who drives now, on each claim and when the driver leaves (`driver` missing: nobody) – the reader before it hears it was taken over, a newcomer that it would take over. The welcome's snapshot carries the same `driver`, presence the conductor's (`readers`, `driver`). A reader joins without driving: only the driver's `story` goes on. */
export interface ReaderDrive {
	/** the driving reader's client id (relay → reader only) */
	driver?: string;
}

/** (agents/research/LIVE-CAMERAS.md) a camera of the live session a phone can hold. `id` its address (`scene:<id> > shot:<id>`, a scene's primary camera); `for` who may take it (the one condition control, any one fact; none: anyone with the code), only the conductor sees it; `release_ms` how long without a pose before it returns to its owner (none: only Leave, a take-over or the conductor frees it). The relay adds who holds it now (`holder`, its name `nick`) and whether that phone is away (`away`: it dropped; its claim is kept for its return). */
export interface LiveCamera {
	id: string;
	/** its name for people (none: the id) */
	label?: string;
	for?: Admits;
	release_ms?: number;
	/** the holding phone's client id (relay → client) */
	holder?: string;
	/** the holder's name, if it has one (relay → client) */
	nick?: string;
	/** the holder dropped and has not come back yet (relay → client) */
	away?: boolean;
}

/** conductor → relay: the session's cameras (the relay keeps them). Relay → client, when it joins and whenever its view changed: the conductor every camera with its filter, a reader the cameras it may take, a deck every camera – each with who holds it now. */
export interface Cameras {
	cameras: LiveCamera[];
}

/** a reader → relay: it takes the camera `camera` (sent after the person said yes; the newest claim wins, the holder before hears it in `cameras` and may take it back). `key`: the phone's own secret kept in its browser – a phone that comes back (a drop, a reload) claims with `resume`, which the relay grants only while the camera's holder is still this key. A phone holds one camera: a claim lets its other one go. */
export interface CameraClaim {
	camera: string;
	key: string;
	resume?: boolean;
}

/** a reader → relay: it lets the camera go (Leave). */
export interface CameraLeave {
	camera: string;
}

/** conductor → relay: the phone `client` holds the camera `camera` from now on, whoever held it (its old camera returns to its owner); `camera` empty: the conductor frees what the phone holds. `client` empty (a show row's `camera` word): the relay picks the phone – the first, by client id, that holds another camera and passes `where` (its group, device and proven account, the one filter). */
export interface CameraForce {
	client: string;
	camera: string;
	where?: Filter;
}

/** conductor → relay → the phone holding `camera`: the camera's settings (lens, height, its name, its rule …) as the deck is flashed. The relay keeps the last one per camera and sends it to each new holder. */
export interface CameraFlash {
	camera: string;
	settings: Loose;
}

/** #442: a deck → relay → the group `decks`: the absolute addresses its far world nodes name (deck-space rig/address.rs: `/deck:<name>/scene:<id>/character:<id>/<track>:<node>.<port>`), sent on each welcome and again every 10 s while it has any (a subscription not refreshed for 30 s lapses). The deck whose name and rig the address names answers with `deck.events` to this client; the relay never parses an address. Ordered, not kept for replay. */
export interface DeckListen {
	addresses: string[];
}

/** #442: a deck → relay → one subscriber (`to.client`): what left the event outputs it asked for, in order, as deck-events events by name – the world node's `listen` filters them on arrival. Ordered, never merged or replayed (a value stream, not state). */
export interface DeckEvents {
	events: DeckEvent[];
}

/** A deck's current hosted draft canvas addresses, sent only to its relay. An empty canvas list withdraws the offer. */
export interface DeckDraft {
	deck: string;
	chapter: string;
	canvases: DeckDraftCanvas[];
}

export interface DeckDraftCanvas {
	scene: string;
	representation: string;
}

/** Ask for hosted drafts available from the destination chapter's toon. */
export interface DeckDraftQuery {
	chapter: string;
}

/** The relay's private response to a draft query. Each returned draft passed the signed toon grant for both chapter toons. This response is never in the session snapshot or replay. */
export interface DeckDraftSources {
	chapter: string;
	drafts: DeckDraft[];
}

export interface DeckEvent {
	/** the absolute address the subscriber asked for */
	address: string;
	/** the event's name (`music.note`, `story.cue`) */
	name: string;
	/** its numeric props by key (`pitch`, `vel`, `key`, `glide` …) */
	props: Record<string, number>;
	/** a note's length in seconds (beats become seconds on the sender's tempo map); missing = a moment */
	dur_s?: number;
	/** #1194: a canvas event (`deck:<deck>/story:<chapter>/<scene>/<rep>#<event>`): the name of the deck it left (its `deck.toml` name); missing on a rig's event */
	origin?: string;
	/** #1194: a canvas event: the opaque ids (FNV-1a 64, hex, made with the deck's name) of the wire ends its chain already fired, so a loop through several decks stops where it closes. No canvas, scene or spore name leaves a deck; only that deck can tell an id from a stranger's */
	trail?: string[];
	/** #1194: a canvas event: how often each loop spore (opaque id) let the chain through, so a loop's rounds count across decks */
	rounds?: Record<string, number>;
}

/** #195: conductor → relay → the decks (the group `decks`, or only the client ids in `decks`): fetch what this scene needs into the cache – the same scene-content request (`GET /api/library/scene-content`) and cache as a deck's own scene, skipping what is there – and answer `deck.synced`. Only the conductor sends it; the relay logs it and keeps the last one for the snapshot, so a deck that joins later syncs too. */
export interface SceneSync {
	/** the scene / show id the sync is for (`deck.synced` names it back) */
	scene: string;
	/** set ids – each deck fetches the set's 3D at its own quality */
	sets?: string[];
	/** character ids – every portrait the API lists */
	characters?: string[];
	/** #513: published scenes, `scene:<id>` or `scene:<id>@<v>` – each deck fetches the document and what it needs through the core's loader (deck-space published.rs) into its cache, and the scene's sets and characters as if the push named them; nothing plays. Its item is the reference as written */
	scenes?: string[];
	/** #191: lent beings – reserved, no deck reads it yet */
	beings?: string[];
	/** only these client ids (missing = every deck) */
	decks?: string[];
}

/** #195: syncing = files still to settle; ready = every item is in the cache; missing = settled, but some item is not there (`why`); offline = the API can't be reached and some item is not in the cache. */
export type SyncState = 'syncing' | 'ready' | 'missing' | 'offline';

/** #220: a deck's render quality level, cheapest first – the hardware tiers S / M / L / XL (deck/HARDWARE.md). */
export type QualityLevel = 'low' | 'medium' | 'high' | 'ultra';

/** #220: a deck → relay, when its quality changes (at once) and its frame time moved (at most every 2 s): the level it renders at now, the render scale (× the screen; > 1 supersamples), whether the governor steps it (`auto`) and the mean frame interval (ms). The relay keeps the last one per client and hands it to the conductor in presence (`quality`), next to the link. */
export interface DeckQuality {
	level: QualityLevel;
	scale: number;
	auto: boolean;
	/** ms, the mean of the last half second */
	frame: number;
	/** the level chosen (the governor steps at most up to it); missing = `level` */
	ceiling?: QualityLevel;
}

/** #195: a deck → relay → the conductor, while it works on a `scene.sync` (progress) and when it is done – like `media.ready`. Items are `scene:<id>[@<v>]` (#513), `set:<id>` and `character:<id>`; one in neither list is still syncing. The relay keeps each deck's last one for the conductor's snapshot (`synced`) and marks a deck ready in presence once its state is ready. */
export interface DeckSynced {
	scene: string;
	state: SyncState;
	/** files settled (fetched, cached or failed) */
	done?: number;
	/** files the items need */
	total?: number;
	/** bytes downloaded for this sync */
	bytes?: number;
	ready: string[];
	missing: string[];
	/** the reason per missing item */
	why?: Record<string, string>;
}

/** A deck's being in the conductor's snapshot: its graph and its latest values (all of them, folded). */
export interface DeckState {
	graph: DeckGraph;
	values: Record<string, number[]>;
	mood?: string;
}

export interface Pickup {
	item: string;
	placement: string;
}

export interface React {
	kind: string;
}

/** One message for a device, resolved against the venue patch. `midi`: raw bytes (status + data). `osc`: address + typed args. `dmx`: channel values of the outlet's universe (a look resolves to one per fixture). */
export type DeviceMsg =
	| { kind: 'midi'; p: MidiBytes }
	| { kind: 'osc'; p: OscMessage }
	| { kind: 'dmx'; p: DmxMessage };

export interface MidiBytes {
	bytes: number[];
}

/** One OSC argument, typed (JSON alone cannot tell 2 from 2.0). On the wire: int32, float32, string, bool. Blobs / timetags come when something needs them. */
export type OscArg =
	| { kind: 'int'; p: number }
	| { kind: 'float'; p: number }
	| { kind: 'string'; p: string }
	| { kind: 'bool'; p: boolean };

/** An OSC message (in or out): the address pattern and its arguments. Bundles are flattened by the adapter. */
export interface OscMessage {
	/** `/like/this` */
	address: string;
	args: OscArg[];
}

/** DMX out (#187): `values` from channel `ch` on (1-based; ch + values − 1 ≤ 512) in the outlet's universe; `fade` ms from the current values (missing / 0 = at once). Several ranges = several messages in `msgs`. */
export interface DmxMessage {
	ch: number;
	values: number[];
	fade?: number;
}

/** relay → bridge: play `msgs` on `outlet` at `at`. */
export interface Device {
	outlet: string;
	msgs: DeviceMsg[];
	at?: number;
}

/** bridge → conductor: MIDI / OSC in, mapped to actions there. */
export interface DeviceIn {
	outlet: string;
	msg: DeviceMsg;
}

export interface Port {
	/** midi · osc · dmx-artnet · … */
	adapter: string;
	name: string;
	direction: 'in' | 'out';
}

/** bridge → relay: the ports the bridge sees, for the patch UI. */
export interface Devices {
	ports: Port[];
}

/** relay → client (not in B.6; the relay's refusals: bad hello, unknown kind, rate limit). */
export interface Error {
	code: string;
	message: string;
}

export const PROTOCOL_VERSION = 1 as const;
