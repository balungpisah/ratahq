// Shared browser encoding and randomness primitives for the demo surfaces.
// Every generated idempotency value comes from the Web Crypto CSPRNG; callers
// may choose their byte length for a different protocol purpose.

"use strict";

(() => {
  function requireCrypto() {
    if (!globalThis.crypto || typeof globalThis.crypto.getRandomValues !== "function") {
      throw new Error("Web Crypto randomness is unavailable");
    }
    return globalThis.crypto;
  }

  function base64urlEncode(bytes) {
    let binary = "";
    for (const byte of bytes) binary += String.fromCharCode(byte);
    return btoa(binary).replaceAll("+", "-").replaceAll("/", "_").replace(/=+$/, "");
  }

  function base64urlDecode(text) {
    if (typeof text !== "string" || !/^[A-Za-z0-9_-]*$/.test(text) || text.length % 4 === 1) {
      throw new Error("invalid base64url");
    }
    const padded = text.replaceAll("-", "+").replaceAll("_", "/").padEnd(Math.ceil(text.length / 4) * 4, "=");
    const binary = atob(padded);
    const bytes = new Uint8Array(binary.length);
    for (let i = 0; i < binary.length; i += 1) bytes[i] = binary.charCodeAt(i);
    return bytes;
  }

  function randomHex(bytes) {
    const raw = new Uint8Array(bytes);
    requireCrypto().getRandomValues(raw);
    return [...raw].map((byte) => byte.toString(16).padStart(2, "0")).join("");
  }

  function newIdempotencyKey() {
    return randomHex(16);
  }

  const api = Object.freeze({
    base64urlEncode,
    base64urlDecode,
    randomHex,
    newIdempotencyKey,
  });
  globalThis.ratahqWire = api;
  if (globalThis.window) globalThis.window.ratahqWire = api;
})();
