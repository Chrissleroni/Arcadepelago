// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/preact";
import { afterEach, describe, expect, it } from "vitest";
import { makeFakeCore } from "../test/fakeCore";
import { type FakeServer, nodeSocket, startServer } from "../test/fakeServer";
import { App } from "./App";

let server: FakeServer | undefined;
afterEach(async () => { cleanup(); localStorage.clear(); await server?.close(); server = undefined; });

async function connect(items: Array<{ item: number; location: number; player: number; flags: number }> = [], opts: { noSlotData?: boolean } = {}) {
  server = await startServer({ items });
  const core = makeFakeCore([], opts);
  render(<App load={async () => core} socket={nodeSocket} />);
  const addr = await screen.findByDisplayValue(/archipelago\.gg/);
  fireEvent.input(addr, { target: { value: server.url } });
  fireEvent.input(screen.getByLabelText(/slot name/i), { target: { value: "Alex" } });
  fireEvent.click(screen.getByRole("button", { name: "Connect" }));
}

describe("App", () => {
  it("shows the connect screen once the core has loaded", async () => {
    render(<App load={async () => makeFakeCore()} socket={nodeSocket} />);
    expect(await screen.findByRole("button", { name: "Connect" })).toBeTruthy();
    expect((screen.getByRole("button", { name: "Connect" }) as HTMLButtonElement).disabled).toBe(true); // no slot name yet
  });
  it("shows an error when the core fails to load", async () => {
    render(<App load={async () => { throw new Error("no wasm"); }} socket={nodeSocket} />);
    expect(await screen.findByText(/Could not load the game engine/)).toBeTruthy();
  });
  it("warns about mixed content for ws:// on an https page", async () => {
    const orig = window.location;
    Object.defineProperty(window, "location", { value: { ...orig, protocol: "https:" }, configurable: true });
    render(<App load={async () => makeFakeCore()} socket={nodeSocket} />);
    const addr = await screen.findByDisplayValue(/archipelago\.gg/);
    fireEvent.input(addr, { target: { value: "ws://192.168.1.2:38281" } });
    expect(await screen.findByText(/browsers block plain ws/)).toBeTruthy();
    Object.defineProperty(window, "location", { value: orig, configurable: true });
  });
  it("connects, picks, plays and wins, then shows the hint card", async () => {
    await connect([{ item: 5, location: 77, player: 2, flags: 1 }]);
    await screen.findByRole("status"); // home screen status strip
    fireEvent.click(await screen.findByRole("button", { name: /Random hint/ }));
    const cells = await waitFor(() => { const c = document.querySelectorAll(".cell"); expect(c.length).toBe(9); return c; });
    fireEvent.click(cells[0]!);
    expect(await screen.findByText("You won!")).toBeTruthy();
    expect(screen.getByText("Sword")).toBeTruthy();
    expect(screen.getByText(/Hint saved on the server/)).toBeTruthy();
    expect(screen.getByRole("button", { name: /Copy for Discord/ })).toBeTruthy();
  });
  it("shows the manual-share message when the server hint fails", async () => {
    await connect([]); // server knows no items, so LocationInfo comes back empty
    fireEvent.click(await screen.findByRole("button", { name: /Random hint/ }));
    const cells = await waitFor(() => { const c = document.querySelectorAll(".cell"); expect(c.length).toBe(9); return c; });
    fireEvent.click(cells[0]!);
    expect(await screen.findByText(/could not be created/)).toBeTruthy();
  });
  it("shows a refusal on the connect screen", async () => {
    server = await startServer({ refuse: true });
    render(<App load={async () => makeFakeCore()} socket={nodeSocket} />);
    fireEvent.input(await screen.findByDisplayValue(/archipelago\.gg/), { target: { value: server.url } });
    fireEvent.input(screen.getByLabelText(/slot name/i), { target: { value: "Nobody" } });
    fireEvent.click(screen.getByRole("button", { name: "Connect" }));
    expect(await screen.findByText(/InvalidSlot/)).toBeTruthy();
  });

  describe("PartyLock side tab", () => {
    it("is optional: minimised by default, opens, connects, widens and minimises", async () => {
      await connect();
      await screen.findByRole("status");
      expect(screen.queryByLabelText("PartyLock panel")).toBeNull();           // minimised: only the edge tab
      fireEvent.click(screen.getByRole("button", { name: "Open PartyLock panel" }));
      const panel = screen.getByLabelText("PartyLock panel") as HTMLElement;
      const narrow = parseInt(panel.style.width);
      fireEvent.input(screen.getByLabelText("PartyLock slot name"), { target: { value: "Party" } });
      fireEvent.click(screen.getByRole("button", { name: "Connect PartyLock" }));
      expect(await screen.findByRole("button", { name: /Claim gifts/ })).toBeTruthy();
      expect(screen.getByText(/1\/2 open/)).toBeTruthy();
      fireEvent.click(screen.getByRole("button", { name: "Make panel wider" }));
      expect(parseInt((screen.getByLabelText("PartyLock panel") as HTMLElement).style.width)).toBeGreaterThan(narrow);
      fireEvent.click(screen.getByRole("button", { name: "Minimise panel" }));
      expect(screen.queryByLabelText("PartyLock panel")).toBeNull();
      expect(screen.getByRole("button", { name: "Open PartyLock panel" }).textContent).toContain("1/2"); // badge survives minimising
    });
    it("remembers open state and width across a reload", async () => {
      localStorage.setItem("dock", "open"); localStorage.setItem("dockw", "500");
      await connect();
      const panel = await screen.findByLabelText("PartyLock panel");
      expect((panel as HTMLElement).style.width).toBe("500px");
    });
    it("shows an error for a slot that is not PartyLock", async () => {
      await connect([], { noSlotData: true });
      fireEvent.click(await screen.findByRole("button", { name: "Open PartyLock panel" }));
      fireEvent.input(screen.getByLabelText("PartyLock slot name"), { target: { value: "Alex" } });
      fireEvent.click(screen.getByRole("button", { name: "Connect PartyLock" }));
      expect(await screen.findByText(/not a PartyLock slot/)).toBeTruthy();
    });
  });
});
