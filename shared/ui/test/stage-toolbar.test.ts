import { describe, it } from "node:test";
import { expect } from "./expect.ts";
import { foldGroups, groupSelected, groupValue, laneInsets, metricsOf, toolOption, type StageToolGroup } from "../src/editor/stage-toolbar.ts";
import { holdPress, toolbarWidth } from "../src/editor/tool-groups.ts";

const run = () => {};
const tools: StageToolGroup = {
  id: "tools",
  label: "Tools",
  kind: "radio",
  tools: [
    { id: "select", name: "Select", icon: "mouse-pointer", key: "V", run },
    { id: "place", name: "Place", icon: "map-pin", key: "P", on: true, run },
    { id: "route", name: "Route", icon: "share-2", key: "R", run },
  ],
};
const views: StageToolGroup = {
  id: "views",
  label: "View",
  kind: "toggles",
  tools: [
    { id: "reader", name: "Reader view", icon: "eye", on: true, run },
    { id: "phone", name: "Phone frame", icon: "smartphone", run },
  ],
};
const zoom: StageToolGroup = { id: "zoom", label: "Zoom", kind: "actions", tools: [{ id: "fit", name: "Show all", icon: "maximize", disabled: true, run, testid: "map-fit" }] };
const m = metricsOf({ button: 28, gap: 2, seam: 2, rule: 1, chrome: 8 });

describe("a stage tool as a kit option", () => {
  it("takes its key into the hover text unless it has its own", () => {
    expect(toolOption(tools.tools[0]).label).toBe("Select (V)");
    expect(toolOption(tools.tools[0]).key).toBe("V");
    expect(toolOption({ ...tools.tools[0], label: "Pick" }).label).toBe("Pick");
  });

  it("carries disabled and its test id", () => {
    const o = toolOption(zoom.tools[0]);
    expect(o.disabled).toBe(true);
    expect(o.testid).toBe("map-fit");
  });

  it("carries its settings, whether a press runs and its corner value", () => {
    const more = { label: "Grid size", kind: "radio" as const, options: [{ id: "15", name: "15", run }] };
    const grid = toolOption({ id: "snap", name: "Grid", icon: "grid", run, more, corner: "15" });
    expect(grid.more).toBe(more);
    expect(grid.runs).toBe(true);
    expect(grid.corner).toBe("15");
    expect(toolOption({ id: "zoom", name: "Zoom", icon: "zoom-in", more }).runs).toBe(false);
    expect("more" in toolOption(tools.tools[0])).toBe(false);
  });
});

describe("a press that opens settings when held", () => {
  const fakeTimers = () => {
    let pending: (() => void) | null = null;
    return { set: (fn: () => void) => ((pending = fn), 1), clear: () => (pending = null), fire: () => pending?.() };
  };

  it("a short press counts as a click and opens nothing", () => {
    const t = fakeTimers();
    const hold = holdPress(450, t);
    let opened = 0;
    hold.down(0, () => opened++);
    hold.end();
    t.fire();
    expect(opened).toBe(0);
    expect(hold.click()).toBe(true);
  });

  it("a held press opens, and its release's click does not count – the next one does", () => {
    const t = fakeTimers();
    const hold = holdPress(450, t);
    let opened = 0;
    hold.down(0, () => opened++);
    t.fire();
    expect(opened).toBe(1);
    expect(hold.click()).toBe(false);
    expect(hold.click()).toBe(true);
  });

  it("only the main button holds", () => {
    const t = fakeTimers();
    const hold = holdPress(450, t);
    let opened = 0;
    hold.down(2, () => opened++);
    t.fire();
    expect(opened).toBe(0);
  });
});

describe("a group's state", () => {
  it("radio: the tool that is on is the value", () => {
    expect(groupValue(tools)).toBe("place");
    expect(groupSelected(tools)).toBe(undefined);
  });

  it("toggles and actions: the pressed tools", () => {
    expect(groupSelected(views)).toEqual(["reader"]);
    expect(groupSelected(zoom)).toEqual([]);
    expect(groupValue(views)).toBe("");
  });
});

describe("folding by the room", () => {
  it("puts a seam, the rule and a seam between two groups", () => {
    expect(m.rule).toBe(2 * 2 + 1 - 2);
  });

  it("keeps every group expanded where all fit and folds the last ones first", () => {
    const twoZooms = { ...zoom, tools: [...zoom.tools, { id: "go", name: "Go to view", icon: "crosshair", run }] };
    const groups = [tools, views, twoZooms];
    const all = toolbarWidth(
      groups.map(g => ({ options: g.tools.length })),
      [true, true, true],
      m,
    );
    expect(foldGroups(groups, all, m)).toEqual([true, true, true]);
    expect(foldGroups(groups, all - 1, m)).toEqual([true, true, false]);
    expect(foldGroups(groups, 0, m)).toEqual([false, false, false]);
  });
});

describe("the lane inside its parent", () => {
  it("spans the parent without a cell", () => {
    expect(laneInsets({ x: 0, y: 52, w: 1440 }, null)).toEqual({ left: 0, right: 0, top: 0 });
  });

  it("spans the free cell the view shows in", () => {
    expect(laneInsets({ x: 0, y: 52, w: 1440 }, { x: 720, y: 450, w: 720 })).toEqual({ left: 720, right: 0, top: 398 });
    expect(laneInsets({ x: 0, y: 52, w: 1440 }, { x: 0, y: 0, w: 720 })).toEqual({ left: 0, right: 720, top: 0 });
  });
});
