<?php
// GENERATED from server/schema/api/address-book.schema.json by server/schema/generate.ts – edit the source, run `npm run generate`.
declare(strict_types=1);

namespace Scutoons\Generated;

/**
 * One toon's address book (#477, decisions/deck.md [contract] [typeahead] [address]): every thing of the toon's catalog a typeahead may pick, with its reference, its address where something can receive one, its kind, labels and where it comes from. The server writes it (GET /api/addresses/<toon>), the creator's VN events and the deck editor filter it in one typeahead each; whether an address is valid stays the core's on save (/validate). Edit this file, run `npm run generate` (server/schema/generate.ts writes the Rust, TS and PHP types), commit the outputs.
 *
 * @phpstan-type AddressKind 'character'|'persona'|'look'|'location'|'item'|'chapter'|'group'|'variable'|'season'|'toon'|'product'|'region'|'scene'|'event'
 * @phpstan-type OriginState 'published'|'draft'
 * @phpstan-type LocaleText array<string, string>
 * @phpstan-type PlaceholderFill array{kind: list<AddressKind>, ref?: list<string>, parent?: string}
 * @phpstan-type ScenePlaceholder array{id: string, fill: PlaceholderFill, label?: LocaleText, preview?: list<string>}
 * @phpstan-type ChoiceOption array{id?: string, label: LocaleText}
 * @phpstan-type Origin array{key: string, state: OriginState}
 * @phpstan-type AddressEntry array{ref: string, address?: string, kind: AddressKind, name: string, parent?: string, labels: LocaleText, origin: Origin, moods?: list<string>, set?: string, spot?: string, version?: int, aims?: list<string>, type?: string, characters?: list<string>, excerpt?: string, options?: list<ChoiceOption>, placeholders?: list<ScenePlaceholder>}
 * @phpstan-type AddressBook array{address_book: 2, toon: string, version: string, source: string, entries: list<AddressEntry>}
 * @phpstan-type AddressBookSection array{toon: string, source: string, entries: list<AddressEntry>}
 * @phpstan-type AddressBooks array{address_book: 2, toons: list<string>, version: string, shared: list<AddressEntry>, books: list<AddressBookSection>}
 */
final class AddressBookTypes
{
    /** the format's version (`address_book`) */
    public const FORMAT = 2;
    /** @var list<AddressKind> What an entry is – the one thing a typeahead filters by: an asker takes the kinds it may pick (a VN character event: character, persona, look; unlockLocation: location; migrate: region; an item event: item; a jump: chapter, group, season, toon, product; setVariable: variable; a show cell's piece: scene). A jump's kinds are its target types (`JumpToTargetType`, a group is a chapter target with its id): `season:<number>` (the toon's season), `toon:<id>` (a toon: its page, and in the creator's jump field the way into its own book), `product:<id>` (a shop product of the toon or a shared one); XR is not listed: there is no catalog of XR targets. `region:<id>`: a region of the world map, where migrate registers someone. `scene:<id>`: a deck scene (#487, research/SCENES.md §8: `scene` means the deck scene only – never a chapter's group, a screenplay heading or a sandbox), listed only as published and only in the books of the toons its `toons` names. character / persona / look are the levels of address.rs's `Target` (`character:<id>[.<persona>[.<look>]]`); location, item and chapter are referenced `<kind>:<id>`. A chapter's group is referenced `chapter:<number>.<id>` (its `name` the group's id, as a jump stores it). A proposal the owner has not confirmed (#477): a story variable `variable:<scope>.<name>` (scope = the owning toon or `global`; its `name` the variable as written in this toon). `event:<id>` (#707, decisions/deck.md D2 of the scenes epic: form A, not under its group): a story event of one of the toon's chapters by the creator's id – a choice question is one too (type `showChoices`, with its `options`); only in the book of a content editor or the `live` role, a reader's book has none. */
    public const ADDRESS_KIND = ['character', 'persona', 'look', 'location', 'item', 'chapter', 'group', 'variable', 'season', 'toon', 'product', 'region', 'scene', 'event'];
    /** @var list<OriginState> `published`: the newest version of the origin document is the published one; `draft`: a newer draft exists (or nothing is published yet), and the entry is the draft's (an event: its chapter's). A scene is the exception: only its published version is listed (a draft never leaves the editor), so its entry is always `published`. */
    public const ORIGIN_STATE = ['published', 'draft'];
}
