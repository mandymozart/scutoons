// GENERATED from server/schema/content/ai-library.schema.json by server/schema/generate.ts – edit the source, run `npm run generate`.

export type SkillFilePin = {
	assetId: string;
	version: number;
};

export type SkillDocument = {
	name: string;
	description: string;
	text: string;
	language?: string;
	license?: string;
	compatibility?: string;
	metadata?: Record<string, string>;
	allowedTools?: string;
	/** Paths in the skill folder mapped to pinned Library asset versions. */
	files?: Record<string, SkillFilePin>;
};

export type PromptSlot = {
	description?: string;
	required?: boolean;
};

export type PromptDocument = {
	name: string;
	description?: string;
	target: string;
	/** Prompt text. Named slots use the existing inline variable syntax, e.g. {look}. */
	text: string;
	slots: Record<string, PromptSlot>;
};

export type ModelTrainingSource = {
	address: string;
	version: number;
};

export type ModelWeights = {
	location: string;
	sha256: string;
};

export type ModelDocument = {
	name: string;
	type: string;
	baseFamily: string;
	driver: string;
	triggerWords?: string[];
	training?: string;
	dataset?: ModelTrainingSource[];
	sampleRuns?: string[];
	license?: string;
	rights?: string;
	weights?: ModelWeights;
};

export type DecisionDocument = {
	name: string;
	text: string;
	reason: string;
	replaces?: string;
	about: string[];
};
