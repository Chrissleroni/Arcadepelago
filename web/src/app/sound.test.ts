// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { note, setMuted, sfx } from "./sound";

class FakeNode { connect() { return this; } start() {} stop() {} frequency = { value: 0 }; gain = { setValueAtTime() {}, exponentialRampToValueAtTime() {} }; type = "sine"; }
let oscillators = 0;
class FakeAudio {
  currentTime = 0; state = "running"; destination = {};
  createOscillator() { oscillators++; return new FakeNode(); }
  createGain() { return new FakeNode(); }
  resume() { return Promise.resolve(); }
}

describe("sound", () => {
  beforeEach(() => { oscillators = 0; (window as unknown as { AudioContext: unknown }).AudioContext = FakeAudio; localStorage.clear(); setMuted(false); });
  afterEach(() => { delete (window as unknown as { AudioContext?: unknown }).AudioContext; setMuted(false); localStorage.clear(); });

  it("plays one oscillator per tone of a sound", () => {
    sfx("win");
    expect(oscillators).toBe(4);
    sfx("click");
    expect(oscillators).toBe(5);
    note(440);
    expect(oscillators).toBe(6);
  });
  it("is silent when muted and remembers the choice", () => {
    setMuted(true);
    sfx("win");
    expect(oscillators).toBe(0);
    expect(localStorage.getItem("sound")).toBe("off");
  });
  it("never throws when there is no audio support", () => {
    delete (window as unknown as { AudioContext?: unknown }).AudioContext;
    expect(() => sfx("lose")).not.toThrow();
  });
  it("swallows errors from a broken audio context", () => {
    (window as unknown as { AudioContext: unknown }).AudioContext = class { constructor() { throw new Error("blocked"); } };
    vi.resetModules();
    expect(() => sfx("move")).not.toThrow();
  });
});
