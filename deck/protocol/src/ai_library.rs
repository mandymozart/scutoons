// GENERATED from server/schema/content/ai-library.schema.json by server/schema/generate.ts – edit the source, run `npm run generate`.
//! Stored documents of the shared AI Library.
#![allow(clippy::all)]
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SkillFilePin {
	#[serde(rename = "assetId")]
	pub asset_id: String,
	pub version: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SkillDocument {
	pub name: String,
	pub description: String,
	pub text: String,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub language: Option<String>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub license: Option<String>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub compatibility: Option<String>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub metadata: Option<std::collections::BTreeMap<String, String>>,
	#[serde(rename = "allowedTools", default, skip_serializing_if = "Option::is_none")]
	pub allowed_tools: Option<String>,
	/// Paths in the skill folder mapped to pinned Library asset versions.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub files: Option<std::collections::BTreeMap<String, SkillFilePin>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PromptSlot {
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub description: Option<String>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub required: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PromptDocument {
	pub name: String,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub description: Option<String>,
	pub target: String,
	/// Prompt text. Named slots use the existing inline variable syntax, e.g. {look}.
	pub text: String,
	pub slots: std::collections::BTreeMap<String, PromptSlot>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModelTrainingSource {
	pub address: String,
	pub version: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModelWeights {
	pub location: String,
	pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModelDocument {
	pub name: String,
	pub r#type: String,
	#[serde(rename = "baseFamily")]
	pub base_family: String,
	pub driver: String,
	#[serde(rename = "triggerWords", default, skip_serializing_if = "Option::is_none")]
	pub trigger_words: Option<Vec<String>>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub training: Option<String>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub dataset: Option<Vec<ModelTrainingSource>>,
	#[serde(rename = "sampleRuns", default, skip_serializing_if = "Option::is_none")]
	pub sample_runs: Option<Vec<String>>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub license: Option<String>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub rights: Option<String>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub weights: Option<ModelWeights>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DecisionDocument {
	pub name: String,
	pub text: String,
	pub reason: String,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub replaces: Option<String>,
	pub about: Vec<String>,
}
