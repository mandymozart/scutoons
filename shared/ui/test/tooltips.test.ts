import { describe, it } from "node:test";
import { expect } from "./expect.ts";
import { popoverOpen, tipPlace } from "../src/tooltips.ts";

const view = { width: 1000, height: 800 };
const tip = { width: 120, height: 24 };
// a menu of 32 px rows at x 100–244; its second row is hovered
const menu = { left: 100, top: 200, right: 244, bottom: 340 };
const row2 = { left: 104, top: 236, right: 240, bottom: 268 };

describe("a tooltip's place", () => {
  it("is below the element, inside the view", () => {
    expect(tipPlace(row2, tip, view)).toEqual({ left: 104, top: 274 });
    expect(tipPlace({ left: 950, top: 10, right: 990, bottom: 40 }, tip, view).left).toBe(1000 - 120 - 6);
  });

  it("is above the element when there is no room below", () => {
    expect(tipPlace({ left: 10, top: 760, right: 50, bottom: 790 }, tip, view).top).toBe(760 - 24 - 6);
  });

  it("is beside a side menu, level with the hovered item – never on the next item", () => {
    const at = tipPlace(row2, tip, view, menu);
    expect(at).toEqual({ left: 250, top: 240 });
    const next = { top: 268, bottom: 300, left: 104, right: 240 };
    const overlaps = at.left < next.right && at.left + tip.width > next.left && at.top < next.bottom && at.top + tip.height > next.top;
    expect(overlaps).toBe(false);
  });

  it("goes left of a side menu at the view's right edge", () => {
    const edge = { left: 820, top: 200, right: 990, bottom: 340 };
    expect(tipPlace({ ...row2, left: 824, right: 986 }, tip, view, edge)).toEqual({ left: 820 - 120 - 6, top: 240 });
  });

  it("goes left of a menu and the one it opened from (their union), never onto the first one's lines", () => {
    // the View menu at 360–500, its grid sizes beside it at 500–620, in a 744 px window: no room on the right
    const narrow = { width: 744, height: 760 };
    const union = { left: 360, top: 100, right: 620, bottom: 300 };
    const at = tipPlace({ left: 504, top: 140, right: 616, bottom: 172 }, { width: 281, height: 24 }, narrow, union);
    expect(at).toEqual({ left: 360 - 6 - 281, top: 144 });
  });

  it("goes below the menus when neither side has room", () => {
    const at = tipPlace({ left: 304, top: 140, right: 500, bottom: 172 }, { width: 400, height: 24 }, { width: 744, height: 760 }, { left: 300, top: 100, right: 520, bottom: 300 });
    expect(at).toEqual({ left: 304, top: 306 });
  });

  it("stays inside the view's height beside a menu", () => {
    expect(tipPlace({ left: 104, top: 780, right: 240, bottom: 800 }, tip, view, menu).top).toBe(800 - 24 - 6);
  });
});

describe("a popover's open state", () => {
  it("is what :popover-open says", () => {
    expect(popoverOpen({ matches: (q: string) => q === ":popover-open" })).toBe(true);
    expect(popoverOpen({ matches: () => false })).toBe(false);
  });

  it("is false – no throw – where the browser has no :popover-open", () => {
    expect(
      popoverOpen({
        matches: () => {
          throw new SyntaxError("':popover-open' is not a valid selector");
        },
      }),
    ).toBe(false);
  });
});
