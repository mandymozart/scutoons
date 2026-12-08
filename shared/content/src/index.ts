// @scutoons/content: the content contract (types), pure helpers and validation. No Svelte, no DOM, no app state.
export * from './enums.ts';
export * from './fx.ts';
export * from './content.ts';
export type * from './story.ts';
export * from './paint.ts';
export * from './audio.ts';
export * from './visual-novel.ts';
// #1169 flag day: the story algorithms are the core's (deck-story over wasm) – these names are the thin
// core-getters adapters with the same signatures; `core()` throws when a caller runs before install.
export {
	isExprCondition,
	testCondition,
	actionsOf,
	labelIndex,
	scriptLabels,
	targetToon,
	intoOtherToon,
	pickJumpLabel,
	formatClock
} from './core-getters.ts';
export * from './items.ts';
export * from './recurrence.ts';
export * from './respawn.ts';
export * from './albums.ts';
export * from './containers.ts';
export * from './membership.ts';
export * from './products.ts';
export * from './template.ts';
export * from './paths.ts';
export * from './accepted.ts';
export * from './languages.ts';
export * from './credits.ts';
export * from './characters.ts';
// generated tables (#477, server/schema/tables): LEGACY_CHARACTER_IDS comes through characters.ts
export { LOCALE_ORDER, pickContentText } from './tables.ts';
export * from './sensitive.ts';
export * from './layers.ts';
export * from './anchor.ts';
export * from './collage.ts';
export * from './dialog-fit.ts';
export * from './core.ts';
export * from './dialog-tail.ts';
export * from './wardrobe.ts';
export * from './substances.ts';
export * from './validate-types.ts';
export {
	validateNeutral,
	validateFile,
	validateLocales,
	sceneCastSuggestions,
	stageProblems,
	exprLevel,
	textOf,
	coreContext,
	type CoreValidateContext,
	type NeutralValidation
} from './core-getters.ts';
export * from './media.ts';
export * from './entities.ts';
export * from './neutral.ts';
export * from './neutralize.ts';
export * from './progress.ts';
export * from './group-ids.ts';
export * from './seasons.ts';
export * from './reader-link.ts';
export * from './history.ts';
export * from './history-view.ts';
export * from './canvas-view.ts';
export * from './log.ts';
export { variableKey, writtenVariable, variableRef, isStoryPath, isWrittenVariable } from './core-getters.ts';
export * from './save-game.ts';
export * from './chains.ts';
export * from './webtoon.ts';
export {
	chapterReach,
	factKey,
	factNames,
	similarVariable,
	askVariable,
	isConditional,
	triggerKey,
	runRepeat,
	neverTrue
} from './core-getters.ts';
export * from './stuck.ts';
export * from './slice-edges.ts';
export * from './flow-types.ts';
export {
	conditionText,
	scriptFaces,
	groupLayout,
	rendererOf,
	sliceImage,
	targetPictures,
	chapterFlow,
	groupFlow,
	sliceFlow,
	chapterExits,
	toonReach,
	toonFlow,
	chapterPictures,
	variablesElsewhere,
	universeFlow,
	incomingJumps,
	deadThings,
	toonFacts,
	type CoreFlowOptions,
	type CoreFacts
} from './core-getters.ts';
export * from './toon-flow-input.ts';
export * from './script.ts';
export * from './kanon.ts';
export * from './media-quality.ts';
export * from './map.ts';
export * from './homes.ts';
export * from './xr.ts';
export * from './collection-docs.ts';
export * from './map-docs.ts';
export * from './character-docs.ts';
export * from './cover.ts';
export * from './expr-types.ts';
export {
	parseText,
	parseExpression,
	evaluateText,
	evaluateExpression,
	isTruthy,
	showValue,
	analyseText,
	analyseExpression,
	didYouMean,
	exprMessage,
	exprEditDistance,
	editDistance,
	exprRegistry,
	exprFunctions,
	exprNamespaces
} from './core-getters.ts';
export * from './version-history.ts';
