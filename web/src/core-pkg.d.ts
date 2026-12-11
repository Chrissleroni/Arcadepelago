declare module "@core-pkg" {
  const init: (input?: unknown) => Promise<unknown>;
  export default init;
  export const initPanicHook: () => void;
}
