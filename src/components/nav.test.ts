import { describe, expect, it } from "vitest";
import { FOOTER_ICONS, navGroups } from "./nav";

describe("navGroups", () => {
  it("lists the groups and items in spec order", () => {
    expect(navGroups().map((g) => [g.id, g.items.map((i) => i.label)])).toEqual([
      ["run", ["Services", "Sites"]],
      ["develop", ["Terminal & tools", "AI prompt"]],
      ["manage", ["Install & update", "Backup", "Settings"]],
    ]);
  });

  it("gives every item exactly one of view/action and a unique icon", () => {
    const items = navGroups().flatMap((g) => g.items);
    for (const i of items) expect(!!i.view !== !!i.action).toBe(true);
    const icons = [...items.map((i) => i.icon), ...Object.values(FOOTER_ICONS)];
    expect(new Set(icons).size).toBe(icons.length);
  });
});
