import { describe, expect, it } from "vitest";
import { makeFakeCore } from "../test/fakeCore";
import { flagKind, resolveWin } from "./resolveWin";

const players = [{ slot: 1, name: "Alex", alias: "Alex", game: "G" }, { slot: 2, name: "Sam", alias: "Sam", game: "G" }];
const target = { tier: "random" as const, finding_slot: 1, location_id: 77, receiving_slot: null, item_id: null, item_flags: null };

describe("resolveWin", () => {
  const store = new (makeFakeCore().Store)();
  it("classifies flags", () => {
    expect(flagKind(1)).toBe("progression"); expect(flagKind(2)).toBe("useful"); expect(flagKind(4)).toBe("trap"); expect(flagKind(0)).toBe("filler");
    expect(flagKind(0b011)).toBe("progression");
  });
  it("builds names and a Discord line", () => {
    const c = resolveWin(store, players, target, { item: 5, location: 77, player: 2, flags: 1 });
    expect(c.itemName).toBe("Sword"); expect(c.receiverName).toBe("Sam"); expect(c.locationName).toBe("Chest");
    expect(c.discord).toContain("Sword (Sam)");
  });
  it("degrades to ids when names are unknown", () => {
    const c = resolveWin(store, players, { ...target, location_id: 1 }, { item: 9, location: 1, player: 2, flags: 0 });
    expect(c.itemName).toBe("Item #9"); expect(c.locationName).toBe("Location #1");
  });
});
