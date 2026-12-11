import { describe, expect, it } from "vitest";
import { parseAddress } from "./address";

describe("parseAddress", () => {
  it("uses wss for named hosts", () => expect(parseAddress("archipelago.gg:38281", true)?.url).toBe("wss://archipelago.gg:38281"));
  it("uses ws for IPs and localhost", () => {
    expect(parseAddress("192.168.1.5:38281", false)?.url).toBe("ws://192.168.1.5:38281");
    expect(parseAddress("localhost:38281", false)?.url).toBe("ws://localhost:38281");
  });
  it("flags mixed content only for ws on an https page", () => {
    expect(parseAddress("ws://1.2.3.4:38281", true)?.mixedContent).toBe(true);
    expect(parseAddress("ws://1.2.3.4:38281", false)?.mixedContent).toBe(false);
    expect(parseAddress("wss://x.example:1", true)?.mixedContent).toBe(false);
  });
  it("maps http(s) schemes and rejects junk", () => {
    expect(parseAddress("https://host.example:5", true)?.url).toBe("wss://host.example:5");
    expect(parseAddress("", true)).toBeNull();
    expect(parseAddress("ws://", true)).toBeNull();
  });
});
