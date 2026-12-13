<?php
// GENERATED from server/schema/content/scene.schema.json by server/schema/generate.ts – edit the source, run `npm run generate`.
declare(strict_types=1);

namespace Scutoons\Generated;

/**
 * The stored scene document `scene:<id>` (#243; deck-space's SceneDocument, its JSON Schema written by deck-schema)
 *
 * @phpstan-type Act 'join' | 'leave'
 * @phpstan-type Anchor 'full' | 'left' | 'right' | 'top' | 'bottom'
 * @phpstan-type Arrange array{kind?: ArrangeKind, spacing?: float}
 * @phpstan-type ArrangeKind 'row' | 'cluster'
 * @phpstan-type Attach array{module: string, params?: array<string, float>, slot: string}
 * @phpstan-type Background array{colour?: string | null, image?: string | null, video?: string | null}
 * @phpstan-type BasedOn array{follow?: Follow, made_by?: MadeBy | null, on: string, seen?: int | null}
 * @phpstan-type Curve array{key?: list<Key>, next?: int, time?: TimeBase}
 * @phpstan-type Ease 'linear' | 'in' | 'out' | 'in_out' | 'whip'
 * @phpstan-type Enter 'start' | 'join'
 * @phpstan-type Fill array{kind: list<'character' | 'persona' | 'look' | 'item' | 'location'>, parent?: string | null, ref?: list<string>}
 * @phpstan-type Fillers string | list<string>
 * @phpstan-type Follow array{cameras?: FollowMode, keys?: FollowMode, pieces?: FollowMode, script?: FollowMode, timing?: FollowMode}
 * @phpstan-type FollowMode 'take' | 'ask' | 'never'
 * @phpstan-type Form 'look' | 'card' | 'being'
 * @phpstan-type Handle array{float, float}
 * @phpstan-type Holder array{arrange?: Arrange | null, at?: array{float, float, float} | null, clip?: string | null, enter?: Enter, fill?: Fill | null, form?: Form | null, id: string, label?: array<string, string> | null, max?: int | null, module?: list<Attach>, parent?: string | null, preset?: string | null, preview?: Fillers | null, ref?: string | null, rig?: RigPin | null, silent?: bool, spot?: string | null, take?: Take, values?: array<string, HolderValue>}
 * @phpstan-type HolderValue float | string
 * @phpstan-type Key array{id: int, in?: Handle, mode?: Mode, out?: Handle, time: float, value: float}
 * @phpstan-type Layer array{anchor?: Anchor, depth: float, image?: string | null}
 * @phpstan-type Length array{beats: float} | array{bars: float} | array{seconds: float}
 * @phpstan-type Lens array{focal?: float, focus?: float | null, projection?: Projection, size?: float}
 * @phpstan-type LinkDef array{from: string, map?: list<array{int, int}>, offset?: float, scale?: float, to: string}
 * @phpstan-type Listener array{character?: string | null, do: Act, id?: string | null, on: string}
 * @phpstan-type LocationPlaceholder array{fill: Fill, id: string, label?: array<string, string> | null, preview?: string | null}
 * @phpstan-type LocationSlot string | LocationPlaceholder
 * @phpstan-type MadeBy array{canvas: string, from: int, run: int, take?: int | null, version: int}
 * @phpstan-type Mode 'step' | 'linear' | 'bezier' | 'ease'
 * @phpstan-type MoveDef array{amount?: float, ease?: Ease, follow?: string | null, height?: float, id: string, kind: MoveKind, length: Length, repeat?: Repeat, rounds?: float, side?: Side, start?: Start, take?: Take2 | null, then?: string | null, to: string, turn?: Turn}
 * @phpstan-type MoveKind 'cut' | 'glide' | 'in' | 'fly' | 'crane_down' | 'crane_up' | 'spiral' | 'push' | 'pull' | 'orbit' | 'truck' | 'tilt' | 'zoom' | 'dolly_zoom' | 'whip' | 'follow' | 'shake' | 'rack' | 'take'
 * @phpstan-type NodeDef array<string, mixed>
 * @phpstan-type Overwrite array{at: list<string>, seen?: mixed, value: mixed}
 * @phpstan-type Phones array{for?: array<string, mixed> | null, release_ms?: int | null}
 * @phpstan-type Projection 'perspective' | 'orthographic'
 * @phpstan-type Recognition array{image: string, sourceHeightPx: int, sourceWidthPx: int}
 * @phpstan-type Repeat 'once' | 'loop' | 'ping_pong'
 * @phpstan-type RigPin array{bundle_version?: string | null, id?: string | null, ref: string, version?: string | null}
 * @phpstan-type SceneCamera array{height?: float, lens?: Lens, module?: list<Attach>, move?: list<MoveDef>, phones?: Phones | null, shot?: list<ShotDef>, source?: Source, track?: Track | null}
 * @phpstan-type ScenePart array{at?: array{float, float, float}, id: string, label?: string | null, parent?: string | null, scale?: array{float, float, float}, shading?: string | null, turn?: array{float, float, float}, kind: 'model', ref: string, ...} | array{at?: array{float, float, float}, id: string, label?: string | null, parent?: string | null, scale?: array{float, float, float}, shading?: string | null, turn?: array{float, float, float}, kind: 'image', ref: string, ...} | array{at?: array{float, float, float}, id: string, label?: string | null, parent?: string | null, scale?: array{float, float, float}, shading?: string | null, turn?: array{float, float, float}, kind: 'video', ref: string, ...} | array{at?: array{float, float, float}, id: string, label?: string | null, parent?: string | null, scale?: array{float, float, float}, shading?: string | null, turn?: array{float, float, float}, colour: array{float, float, float}, intensity: float, kind: 'light', shots?: list<string>, soft?: float | null, ...} | array{at?: array{float, float, float}, id: string, label?: string | null, parent?: string | null, scale?: array{float, float, float}, shading?: string | null, turn?: array{float, float, float}, kind: 'group', ...} | array{at?: array{float, float, float}, id: string, label?: string | null, parent?: string | null, scale?: array{float, float, float}, shading?: string | null, turn?: array{float, float, float}, height: float, kind: 'surface', width: float, ...} | array{at?: array{float, float, float}, id: string, label?: string | null, parent?: string | null, scale?: array{float, float, float}, shading?: string | null, turn?: array{float, float, float}, corner?: array{float, float} | null, enabled?: bool, height: float, image: string, kind: 'target', recognition?: Recognition | null, recognitionOff?: bool, width: float, ...} | array{at?: array{float, float, float}, id: string, label?: string | null, parent?: string | null, scale?: array{float, float, float}, shading?: string | null, turn?: array{float, float, float}, facing?: float | null, height?: float | null, kind: 'geo', latitude: float, longitude: float, target?: string | null, ...}
 * @phpstan-type SceneTransition 'fade' | 'cut' | 'blackout'
 * @phpstan-type SceneUse array{scene: string, with?: array<string, Fillers>}
 * @phpstan-type ShotDef array{aim?: string | null, distance: float, focus_on?: string | null, id: string, label?: array<string, string>, lens?: Lens, phones?: Phones | null, pitch: float, target: array{float, float, float}, yaw: float}
 * @phpstan-type Side 'left' | 'right'
 * @phpstan-type Source 'scene' | 'handheld'
 * @phpstan-type StageSettings array{audio_buffer?: int | null, background?: Background | null, layers?: list<Layer>, name?: string, render_scale?: float, transition?: SceneTransition, transition_secs?: float}
 * @phpstan-type Start 'now' | 'bar'
 * @phpstan-type Take 'one' | 'many'
 * @phpstan-type Take2 array{curve?: array<string, Curve>, key: list<TakeKey>}
 * @phpstan-type TakeKey array{at: array{float, float, float}, pitch: float, time: Length, yaw: float}
 * @phpstan-type TimeBase 'seconds' | 'bars' | 'beats'
 * @phpstan-type Track array{point: list<TrackPoint>}
 * @phpstan-type TrackPoint array{at: array{float, float, float}, ease?: Ease | null, handle?: array{float, float, float} | null, time?: Length | null}
 * @phpstan-type Turn 'right' | 'left'
 * @phpstan-type SceneDocument array{based?: BasedOn | null, camera?: SceneCamera | null, curve?: array<string, Curve>, format: 2, holder?: list<Holder>, id: string, item?: list<ScenePart>, link?: list<LinkDef>, listener?: list<Listener>, location?: LocationSlot | null, node?: list<NodeDef>, outputs?: array<string, mixed> | null, overwrite?: list<Overwrite>, stage?: StageSettings, toons?: list<string>, version?: int | null}
 */
final class SceneTypes
{
    /** the document's format (`format`) */
    public const FORMAT = 2;
}
