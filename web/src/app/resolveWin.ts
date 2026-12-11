import type { LockedTarget, NetworkItem, PlayerSummary, StoreApi } from "../core/types";

export interface WinCard {
  finderName: string; locationName: string; itemName: string; receiverName: string;
  kind: "progression" | "useful" | "trap" | "filler";
  discord: string;
}

export function flagKind(flags: number): WinCard["kind"] {
  if (flags & 0b001) return "progression";
  if (flags & 0b100) return "trap";
  if (flags & 0b010) return "useful";
  return "filler";
}

/** Names come from the cached data packages; unknown ids degrade to "#id" rather than failing. */
export function resolveWin(store: StoreApi, players: PlayerSummary[], t: LockedTarget, item?: NetworkItem): WinCard {
  const byslot = (s: number) => players.find((p) => p.slot === s);
  const finder = byslot(t.finding_slot);
  const recvSlot = item?.player ?? t.receiving_slot ?? 0;
  const recv = byslot(recvSlot);
  const itemId = item?.item ?? t.item_id ?? 0;
  const flags = item?.flags ?? t.item_flags ?? 0;
  const loc = finder ? store.locationName(finder.game, t.location_id) : undefined;
  const itm = recv ? store.itemName(recv.game, itemId) : undefined;
  const card = {
    finderName: finder?.alias ?? `Slot ${t.finding_slot}`,
    locationName: loc ?? `Location #${t.location_id}`,
    itemName: itm ?? `Item #${itemId}`,
    receiverName: recv?.alias ?? `Slot ${recvSlot}`,
    kind: flagKind(flags),
  };
  return { ...card, discord: `**Hint:** ${card.itemName} (${card.receiverName}) is at ${card.locationName} in ${card.finderName}'s world.` };
}
