/**
 * The stage toolbar's groups as a workspace fills them, and the pure part of folding them: the measures read from the
 * page's CSS, which groups stay expanded in the room the toolbar's cell leaves. Drawn by stage-toolbar.svelte.
 */
import { expandedGroups, type ToolbarMetrics } from "./tool-groups.ts";
import type { ToolGroupOption } from "./tool-group.svelte";

export interface StageTool {
  id: string;
  icon: string;
  /** The localized short name (the folded menu's line) */
  name: string;
  /** The hover text; the name and its key when left out */
  label?: string;
  /** The keyboard shortcut, shown in the menu; the workspace's key handler owns it */
  key?: string;
  on?: boolean;
  disabled?: boolean;
  /** What a press does; without it a press opens `more` */
  run?: () => void;
  /** Settings the tool opens in a small menu: a press without `run`, else a 450 ms hold, a right click, `corner` or → */
  more?: StageToolMore;
  /** A short value in the tool's corner (the grid's size) */
  corner?: string;
  testid?: string;
}

export interface StageToolMore {
  label: string;
  /** A value read out at the menu's top (the zoom's percent) */
  readout?: string;
  /** `radio`: one option is on (a choice closes the menu) · `actions`: commands (the menu stays open) */
  kind: "radio" | "actions";
  options: readonly StageMoreOption[];
  testid?: string;
}

export interface StageMoreOption {
  id: string;
  name: string;
  label?: string;
  icon?: string;
  on?: boolean;
  disabled?: boolean;
  run: () => void;
  testid?: string;
}

export interface StageToolGroup {
  id: string;
  /** The localized group name (its menu and hover text) */
  label: string;
  /** `radio`: one of the tools is on · `toggles`: each on or off · `actions`: plain commands (some may show pressed) */
  kind: "radio" | "toggles" | "actions";
  tools: readonly StageTool[];
  /** The folded button's icon for toggles and actions (radio shows its active tool's) */
  icon?: string;
  /** The folded button's test id */
  testid?: string;
}

/** A tool as the kit's ToolGroup takes it */
export const toolOption = (tool: StageTool): ToolGroupOption => ({
  value: tool.id,
  name: tool.name,
  label: tool.label ?? (tool.key ? `${tool.name} (${tool.key})` : tool.name),
  icon: tool.icon,
  ...(tool.key ? { key: tool.key } : {}),
  ...(tool.disabled ? { disabled: true } : {}),
  ...(tool.testid ? { testid: tool.testid } : {}),
  ...(tool.more ? { more: tool.more, runs: !!tool.run } : {}),
  ...(tool.corner !== undefined ? { corner: tool.corner } : {}),
});

/** The radio group's value: the tool that is on, else '' (the first shows) */
export const groupValue = (group: StageToolGroup): string => (group.kind === "radio" ? (group.tools.find(t => t.on)?.id ?? "") : "");

/** The pressed tools of a toggles or actions group (undefined for radio) */
export const groupSelected = (group: StageToolGroup): string[] | undefined => (group.kind === "radio" ? undefined : group.tools.filter(t => t.on).map(t => t.id));

/** What the CSS of a toolbar measures (px): a button, the gap inside a group, the pill's seam, the rule's width, the pill's padding + line */
export interface ToolbarMeasures {
  button: number;
  gap: number;
  seam: number;
  rule: number;
  chrome: number;
}

/** The fold math's metrics from the measures: between two groups sit a seam, the rule and a seam */
export const metricsOf = (m: ToolbarMeasures): ToolbarMetrics => ({
  button: m.button,
  gap: m.gap,
  rule: 2 * m.seam + m.rule - m.gap,
  chrome: m.chrome,
});

/** Which groups stay expanded in `available` px (the first ones first, the last ones fold first) */
export const foldGroups = (groups: readonly StageToolGroup[], available: number, m: ToolbarMetrics): boolean[] =>
  expandedGroups(
    groups.map(g => ({ options: g.tools.length })),
    available,
    m,
  );

/** Where the toolbar's lane sits inside its parent (px) so it spans `cell` (both on the screen): left, right, top */
export const laneInsets = (parent: { x: number; y: number; w: number }, cell: { x: number; y: number; w: number } | null): { left: number; right: number; top: number } =>
  cell
    ? {
        left: Math.max(0, cell.x - parent.x),
        right: Math.max(0, parent.x + parent.w - (cell.x + cell.w)),
        top: Math.max(0, cell.y - parent.y),
      }
    : { left: 0, right: 0, top: 0 };
