// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/preact";
import { afterEach, describe, expect, it, vi } from "vitest";
import { debugOn } from "../app/debug";
import { makeFakeCore } from "../test/fakeCore";
import { type FakeServer, nodeSocket, startServer } from "../test/fakeServer";
import { setEngine } from "../app/engine";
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

async function startRandom() {
  fireEvent.click(await screen.findByRole("button", { name: /Random hint/ }));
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
    const openParty = async () => {
      fireEvent.click(await screen.findByRole("button", { name: "Open PartyLock panel" }));
      fireEvent.input(screen.getByLabelText("PartyLock slot name"), { target: { value: "Party" } });
      fireEvent.click(screen.getByRole("button", { name: "Connect PartyLock" }));
      await screen.findByRole("button", { name: /Claim gifts/ });
    };
    it("sends one completion check per copy when a game is marked complete, the server accepts it, and the panel shows it done by itself", async () => {
      await connect();
      await openParty();
      const buttons = await screen.findAllByRole("button", { name: /^Mark .* complete$/ });
      expect(buttons.length).toBe(1); // slot 2 is still locked
      fireEvent.click(buttons[0]!);
      await waitFor(() => expect(server!.checks).toEqual([[701, 702]])); // accepted, not just sent
      expect(await screen.findByText(/✓ done/)).toBeTruthy();           // no click needed to see it
    });
    it("claims the gifts: the server accepts them and the count drops to zero", async () => {
      await connect();
      await openParty();
      fireEvent.click(screen.getByRole("button", { name: "Claim gifts (3)" }));
      await waitFor(() => expect(server!.checks).toEqual([[10, 11, 12]]));
      expect(await screen.findByRole("button", { name: "Claim gifts (0)" })).toBeTruthy();
    });
    it("connects the PartyLock slot as a normal client, because the server refuses checks from trackers", async () => {
      await connect();
      await openParty();
      const connects = server!.received.filter((p) => p.cmd === "Connect") as Array<{ name: string; tags: string[]; game: string }>;
      const party = connects.find((c) => c.name === "Party")!;
      expect(party.tags).toEqual([]);
      expect(party.game).toBe("PartyLock");
    });
    it("shows what the server refused instead of failing silently", async () => {
      await connect();
      await openParty();
      server!.push([{ cmd: "InvalidPacket", type: "cmd", text: "Trackers can't register new Location Checks", original_cmd: "LocationChecks" }]);
      expect(await screen.findByText(/LocationChecks was refused by the server: Trackers can't/)).toBeTruthy();
    });
    it("shows a new unlock and plays the unlock sound the moment it arrives, without any click", async () => {
      const made: number[] = [];
      class FakeAudio {
        state = "running"; currentTime = 0; destination = {};
        resume() { return Promise.resolve(); }
        createOscillator() { made.push(1); return { type: "", frequency: { value: 0 }, connect() {}, start() {}, stop() {} }; }
        createGain() { return { gain: { setValueAtTime() {}, exponentialRampToValueAtTime() {} }, connect() {} }; }
      }
      (window as unknown as { AudioContext: unknown }).AudioContext = FakeAudio;
      try {
        await connect();
        await openParty();
        expect(screen.getByText(/1\/2 open/)).toBeTruthy();
        server!.push([{ cmd: "ReceivedItems", items: [{ item: 9002, location: 1, player: 2, flags: 0 }] }]);
        expect(await screen.findByText(/2\/2 open/)).toBeTruthy();
        expect(made.length).toBeGreaterThanOrEqual(6); // the fanfare is several notes
      } finally { delete (window as unknown as { AudioContext?: unknown }).AudioContext; }
    });
    it("debug mode shows its panel when switched on and removes it when switched off", async () => {
      await connect();
      await screen.findByRole("status");
      expect(screen.queryByLabelText("Debug answer")).toBeNull();
      debugOn.value = true;
      expect(await screen.findByLabelText("Debug answer")).toBeTruthy();
      debugOn.value = false;
      await waitFor(() => expect(screen.queryByLabelText("Debug answer")).toBeNull());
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

  describe("hint counters", () => {
    it("subscribes to the hint list on connect, so the server pushes hint changes", async () => {
      await connect();
      await screen.findByRole("status");
      await waitFor(() => {
        const cmds = server!.received.map((p) => p.cmd);
        expect(cmds).toContain("Get");
        expect(cmds).toContain("SetNotify");
      });
      const get = server!.received.find((p) => p.cmd === "Get") as { keys: string[] };
      expect(get.keys).toEqual(["_read_hints_0_1"]);
    });
    it("counts hints won on this page, and says what the other numbers mean", async () => {
      await connect([{ item: 5, location: 77, player: 2, flags: 1 }]);
      expect((await screen.findByRole("status")).textContent).toMatch(/Hints won here: 0/);
      await startRandom();
      fireEvent.click((await waitFor(() => { const c = document.querySelectorAll(".cell"); expect(c.length).toBe(9); return c; }))[0]!);
      await screen.findByText("You won!");
      expect(screen.getByRole("status").textContent).toMatch(/Hints won here: 1/);
      expect(screen.getByRole("status").textContent).toMatch(/Your locations left/);
    });
  });

  describe("games", () => {
    const chooseGame = (name: string) => fireEvent.click(screen.getByRole("radio", { name }));
    it("offers every game and remembers the choice", async () => {
      await connect();
      await screen.findByRole("radiogroup", { name: "Game" });
      for (const n of ["Minesweeper", "Memory match", "Lights Out", "Sliding puzzle", "Simon", "Solitaire", "Snake", "Knight's tour"]) expect(screen.getByRole("radio", { name: n })).toBeTruthy();
      chooseGame("Lights Out");
      expect(localStorage.getItem("game")).toBe("lightsout");
    });
    it.each([
      ["Memory match", ".tile.card-0"],
      ["Lights Out", ".tile.light"],
      ["Sliding puzzle", ".tile.slide"],
    ])("plays %s through to a hint", async (name, sel) => {
      await connect([{ item: 5, location: 77, player: 2, flags: 1 }]);
      await screen.findByRole("radiogroup", { name: "Game" });
      chooseGame(name);
      await startRandom();
      const tiles = await waitFor(() => { const t = document.querySelectorAll(sel); expect(t.length).toBeGreaterThan(0); return t; });
      fireEvent.click(tiles[tiles.length - 1] as HTMLElement); // the last tile is never the disabled blank
      expect(await screen.findByText("You won!")).toBeTruthy();
      expect(screen.getByText(/Hint saved on the server/)).toBeTruthy();
    });
    it("plays Solitaire: tapping a card picks it up, tapping a column moves it", async () => {
      await connect([{ item: 5, location: 77, player: 2, flags: 1 }]);
      await screen.findByRole("radiogroup", { name: "Game" });
      chooseGame("Solitaire");
      await startRandom();
      const card = await screen.findByLabelText("6 of spades"); // the fake deals card id = column id
      fireEvent.click(card);
      expect(screen.getByLabelText("6 of spades").className).toContain("picked");
      fireEvent.click(screen.getByLabelText("9 of spades")); // the fake accepts any move onto column 8
      expect(await screen.findByText("You won!")).toBeTruthy();
    });
    it("plays Snake: starts on a button press, ticks, and wins", async () => {
      await connect([{ item: 5, location: 77, player: 2, flags: 1 }]);
      await screen.findByRole("radiogroup", { name: "Game" });
      chooseGame("Snake");
      await startRandom();
      fireEvent.click(await screen.findByRole("button", { name: "Right" }));
      expect(await screen.findByText("You won!", {}, { timeout: 3000 })).toBeTruthy();
    });
    it("plays the knight's tour by jumping to a lit square", async () => {
      await connect([{ item: 5, location: 77, player: 2, flags: 1 }]);
      await screen.findByRole("radiogroup", { name: "Game" });
      chooseGame("Knight's tour");
      await startRandom();
      fireEvent.click(await screen.findByRole("button", { name: "Legal jump" }));
      expect(await screen.findByText("You won!")).toBeTruthy();
    });
    it("solves a mate-in-one by tapping the piece and then the square, and a wrong move costs a try", async () => {
      await connect([{ item: 5, location: 77, player: 2, flags: 1 }]);
      await screen.findByRole("radiogroup", { name: "Game" });
      chooseGame("Mate in one");
      await startRandom();
      fireEvent.click(await screen.findByRole("gridcell", { name: "a1 white rook" }));
      fireEvent.click(screen.getByRole("gridcell", { name: "a2" })); // legal but not mate
      expect(await screen.findByText(/not mate/i)).toBeTruthy();
      expect(screen.getByText(/Tries left: 1/)).toBeTruthy();
      fireEvent.click(screen.getByRole("gridcell", { name: "a1 white rook" }));
      fireEvent.click(screen.getByRole("gridcell", { name: "a8" }));
      expect(await screen.findByText("You won!")).toBeTruthy();
    });
    it("lets a piece be dragged onto its square", async () => {
      await connect([{ item: 5, location: 77, player: 2, flags: 1 }]);
      await screen.findByRole("radiogroup", { name: "Game" });
      chooseGame("Mate in one");
      await startRandom();
      const piece = (await screen.findByRole("gridcell", { name: "a1 white rook" })).querySelector(".pc")!;
      const target = screen.getByRole("gridcell", { name: "a8" });
      Object.defineProperty(document, "elementFromPoint", { configurable: true, value: () => target });
      piece.dispatchEvent(new MouseEvent("pointerdown", { bubbles: true, clientX: 10, clientY: 10, button: 0 }));
      window.dispatchEvent(new MouseEvent("pointermove", { clientX: 60, clientY: 90 }));
      expect(document.querySelector(".drag-ghost")).toBeTruthy();
      window.dispatchEvent(new MouseEvent("pointerup", { clientX: 60, clientY: 90 }));
      expect(document.querySelector(".drag-ghost")).toBeNull();
      expect(await screen.findByText("You won!")).toBeTruthy();
      Object.defineProperty(document, "elementFromPoint", { configurable: true, value: undefined });
      await new Promise((r) => setTimeout(r, 70)); // let the post-drag click guard expire so it cannot eat the next test's first click
    });
    it("a press that does not move is still a tap, not a drag", async () => {
      await connect([{ item: 5, location: 77, player: 2, flags: 1 }]);
      await screen.findByRole("radiogroup", { name: "Game" });
      chooseGame("Mate in one");
      await startRandom();
      const piece = (await screen.findByRole("gridcell", { name: "a1 white rook" })).querySelector(".pc")!;
      piece.dispatchEvent(new MouseEvent("pointerdown", { bubbles: true, clientX: 10, clientY: 10, button: 0 }));
      window.dispatchEvent(new MouseEvent("pointerup", { clientX: 11, clientY: 10 }));
      expect(document.querySelector(".drag-ghost")).toBeNull();
      fireEvent.click(screen.getByRole("gridcell", { name: "a1 white rook" }));
      expect(screen.getByRole("gridcell", { name: "a8" }).className).toContain("dest");
    });
    describe("chess bot sources", () => {
      const play = async () => {
        await connect([{ item: 5, location: 77, player: 2, flags: 1 }]);
        await screen.findByRole("radiogroup", { name: "Game" });
        fireEvent.click(screen.getByRole("radio", { name: "Chess vs bot" }));
        await startRandom();
        fireEvent.click(await screen.findByRole("gridcell", { name: "e2 white pawn" }));
        fireEvent.click(screen.getByRole("gridcell", { name: "e4" }));
      };
      afterEach(() => { vi.restoreAllMocks(); setEngine(undefined); });

      it("asks Stockfish for the reply and plays the move it returns", async () => {
        vi.spyOn(Math, "random").mockReturnValue(0.99); // never the random-move branch
        const asked: string[] = [];
        setEngine({ bestMove: async (fen, recipe) => { asked.push(`${fen}|${recipe.rand}`); return "e7e5"; } });
        await play();
        expect(await screen.findByText("You won!", {}, { timeout: 2000 })).toBeTruthy();
        expect(asked).toEqual(["fake-fen|0.55"]); // level 0 recipe
      });
      it("plays a random legal move on the weak levels without asking Stockfish", async () => {
        vi.spyOn(Math, "random").mockReturnValue(0); // always the random-move branch
        const bestMove = vi.fn(async () => "e7e5");
        setEngine({ bestMove });
        await play();
        expect(await screen.findByText("You won!", {}, { timeout: 2000 })).toBeTruthy();
        expect(bestMove).not.toHaveBeenCalled();
      });
      it("falls back to the built-in opponent when Stockfish cannot run, and says so", async () => {
        vi.spyOn(Math, "random").mockReturnValue(0.99);
        setEngine({ bestMove: async () => { throw new Error("no worker"); } });
        await play();
        expect(await screen.findByText(/built-in opponent answered/, {}, { timeout: 2000 })).toBeTruthy();
        expect(await screen.findByText("You won!", {}, { timeout: 2000 })).toBeTruthy(); // the fake built-in bot "wins"
      });
      it("falls back when Stockfish returns a move the rules refuse", async () => {
        vi.spyOn(Math, "random").mockReturnValue(0.99);
        setEngine({ bestMove: async () => "a1a8" }); // parses fine, but the fake game only accepts e7 pawn moves
        await play();
        expect(await screen.findByText("You won!", {}, { timeout: 2000 })).toBeTruthy(); // via the built-in fallback
        expect(document.body.textContent).not.toMatch(/built-in opponent answered/); // a refused move is not an engine failure
      });
    });
    it("drags a solitaire card onto a column", async () => {
      await connect([{ item: 5, location: 77, player: 2, flags: 1 }]);
      await screen.findByRole("radiogroup", { name: "Game" });
      chooseGame("Solitaire");
      await startRandom();
      const card = await screen.findByLabelText("6 of spades");
      const column = document.querySelector('.kcol[data-drop="8"]')!;
      Object.defineProperty(document, "elementFromPoint", { configurable: true, value: () => column });
      card.dispatchEvent(new MouseEvent("pointerdown", { bubbles: true, clientX: 5, clientY: 5, button: 0 }));
      window.dispatchEvent(new MouseEvent("pointermove", { clientX: 80, clientY: 40 }));
      window.dispatchEvent(new MouseEvent("pointerup", { clientX: 80, clientY: 40 }));
      expect(await screen.findByText("You won!")).toBeTruthy();
      Object.defineProperty(document, "elementFromPoint", { configurable: true, value: undefined });
      await new Promise((r) => setTimeout(r, 70)); // let the post-drag click guard expire so it cannot eat the next test's first click
    });
    it("plays Simon after the pattern has been shown", async () => {
      await connect([{ item: 5, location: 77, player: 2, flags: 1 }]);
      await screen.findByRole("radiogroup", { name: "Game" });
      chooseGame("Simon");
      await startRandom();
      await screen.findByText("Your turn", {}, { timeout: 4000 });
      fireEvent.click(screen.getByRole("button", { name: "Coral pad" }));
      expect(await screen.findByText("You won!")).toBeTruthy();
    });
    it("expert level gives three hints for one win", async () => {
      await connect([{ item: 5, location: 77, player: 2, flags: 1 }]);
      fireEvent.click(await screen.findByRole("button", { name: /Expert: 3 random hints/ }));
      fireEvent.click((await waitFor(() => { const c = document.querySelectorAll(".cell"); expect(c.length).toBe(9); return c; }))[0]!);
      await screen.findByText("You won!");
      expect(screen.getAllByText(/Hint saved on the server/).length).toBe(3);
      expect(server!.received.filter((p) => p.cmd === "LocationScouts" && p.create_as_hint === 2).length).toBe(3);
      expect(screen.getByRole("status").textContent).toMatch(/Hints won here: 3/);
    });
  });

  describe("sound", () => {
    it("has a mute button that remembers its state", async () => {
      await connect();
      const btn = await screen.findByRole("button", { name: "Mute sounds" });
      fireEvent.click(btn);
      expect(screen.getByRole("button", { name: "Turn sounds on" })).toBeTruthy();
      expect(localStorage.getItem("sound")).toBe("off");
      fireEvent.click(screen.getByRole("button", { name: "Turn sounds on" }));
      expect(localStorage.getItem("sound")).toBe("on");
    });
  });

  describe("zoom", () => {
    it("keeps cells one size and lets the player zoom in and out", async () => {
      await connect();
      await startRandom();
      const frame = await waitFor(() => { const f = document.querySelector(".zoomframe") as HTMLElement; expect(f).toBeTruthy(); return f; });
      expect(frame.style.getPropertyValue("--cell")).toBe("34px");
      fireEvent.click(screen.getByRole("button", { name: "Zoom in" }));
      expect(frame.style.getPropertyValue("--cell")).toBe("43px");
      fireEvent.click(screen.getByRole("button", { name: "Zoom out" }));
      fireEvent.click(screen.getByRole("button", { name: "Zoom out" }));
      expect(frame.style.getPropertyValue("--cell")).toBe("26px");
      fireEvent.click(screen.getByRole("button", { name: "Reset zoom" }));
      expect(frame.style.getPropertyValue("--cell")).toBe("34px");
      expect(localStorage.getItem("zoom")).toBe("1");
    });
    it("does not change the cell size between small and large boards", async () => {
      await connect();
      fireEvent.click(await screen.findByRole("button", { name: /Random progression/ })); // 16x16, a bigger board
      const frame = await waitFor(() => { const f = document.querySelector(".zoomframe") as HTMLElement; expect(f).toBeTruthy(); return f; });
      expect(frame.style.getPropertyValue("--cell")).toBe("34px");
    });
  });
});

describe("I feel stuck", () => {
  const advice = { status: "ok" as const, sphere: 2, total_spheres: 5, open_checks: 3, games: [{ slot: 2, checks: 2 }, { slot: 1, checks: 1 }],
    items: [{ finder: 2, receiver: 1, item_id: 5, hinted: false, location_id: null }, { finder: 1, receiver: 2, item_id: 5, hinted: true, location_id: 77 }] };

  async function connectWithZip(core: ReturnType<typeof makeFakeCore> | undefined) {
    server = await startServer({});
    render(<App load={async () => core ?? makeFakeCore()} socket={nodeSocket} />);
    fireEvent.input(await screen.findByDisplayValue(/archipelago\.gg/), { target: { value: server.url } });
    fireEvent.input(screen.getByLabelText(/slot name/i), { target: { value: "Alex" } });
    if (core) {
      const file = new File(["x"], "AP.zip"); Object.assign(file, { arrayBuffer: async () => new ArrayBuffer(1) });
      fireEvent.change(screen.getByLabelText(/Seed zip/), { target: { files: [file] } });
    }
    fireEvent.click(screen.getByRole("button", { name: "Connect" }));
    await screen.findByRole("button", { name: "I feel stuck" });
  }

  it("asks first, then reports the sphere, the games and the items with names", async () => {
    const log: string[] = [];
    await connectWithZip(makeFakeCore(log, { stuck: advice }));
    expect(screen.queryByText(/step 2 of 5/)).toBeNull(); // nothing is shown, and nothing is computed, before confirming
    expect(log.some((l) => l.startsWith("stuck:"))).toBe(false);
    fireEvent.click(screen.getByRole("button", { name: "I feel stuck" }));
    expect(screen.getByText(/Are you sure/)).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Yes, show me" }));
    expect(await screen.findByText(/step 2 of 5/)).toBeTruthy();
    expect(screen.getByText(/3 progression checks are reachable/)).toBeTruthy();
    const lines = Array.from(document.querySelectorAll(".stuck li")).map((l) => l.textContent);
    expect(lines).toContain("Hint for Sword for Alex.");
    expect(lines).toContain("Already hinted: Sword for Sam is at Chest in Alex's world.");
    const sent = JSON.parse(log.find((l) => l.startsWith("stuck:"))!.slice(6)) as [Array<[number, number[]]>, unknown];
    expect(sent[0].map((e) => e[0]).sort()).toEqual([1, 2]); // every slot's progress was gathered
  });
  it("can be cancelled without revealing anything", async () => {
    const log: string[] = [];
    await connectWithZip(makeFakeCore(log, { stuck: advice }));
    fireEvent.click(screen.getByRole("button", { name: "I feel stuck" }));
    fireEvent.click(screen.getByRole("button", { name: "No, keep playing" }));
    expect(screen.getByRole("button", { name: "I feel stuck" })).toBeTruthy();
    expect(log.some((l) => l.startsWith("stuck:"))).toBe(false);
  });
  it("explains that it needs the seed zip when none is loaded", async () => {
    await connectWithZip(undefined);
    fireEvent.click(screen.getByRole("button", { name: "I feel stuck" }));
    fireEvent.click(screen.getByRole("button", { name: "Yes, show me" }));
    expect(await screen.findByText(/Load the seed zip/)).toBeTruthy();
  });
});
