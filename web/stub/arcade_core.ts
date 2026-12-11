// Stand-in for the wasm-pack output, used only for local type/build checks (CORE_STUB=1).
const nope = (): never => { throw new Error("The real Rust core is not built in this environment (run wasm-pack)."); };
export default async function init(): Promise<void> {}
export const initPanicHook = (): void => {};
export const coreVersion = (): string => "stub";
export const connectPacket = nope, getDataPackagePacket = nope, scoutsPacket = nope, scoutBatchCount = nope;
export const getPacket = nope, setNotifyPacket = nope, locationChecksPacket = nope, statusUpdatePacket = nope;
export const sayPacket = nope, hintsKey = nope;
export class Store { constructor() { nope(); } }
export class Room { constructor() { nope(); } }
export class Index { static fromZip = nope; static fromZipSpoiler = nope; }
export class Picker { constructor() { nope(); } }
export class Minesweeper { constructor() { nope(); } }
export class Party { static fromSlotData = nope; }
