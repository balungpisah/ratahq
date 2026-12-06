// Shared browser encoding, randomness and signing primitives for the shell's pages.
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

  // 16 CSPRNG bytes as 32 lowercase hex characters, as the Rust client generates them.
  function newIdempotencyKey() {
    return randomHex(16);
  }

  // A compact EdDSA JWS over `header` and `claims` with the 32-byte Ed25519 `seed`, through the
  // vendored noble-ed25519 bundle (loaded after this file, so looked up at call time). The JSON
  // property order of both objects is the signed byte order.
  async function signCompactJws(header, claims, seed) {
    const ed = globalThis.nobleEd25519 || globalThis.window?.nobleEd25519;
    if (!ed || typeof ed.sign !== "function") throw new Error("noble-ed25519 is unavailable");
    const utf8 = new TextEncoder();
    const input = `${base64urlEncode(utf8.encode(JSON.stringify(header)))}.${base64urlEncode(utf8.encode(JSON.stringify(claims)))}`;
    const signature = await ed.sign(utf8.encode(input), seed);
    return `${input}.${base64urlEncode(signature)}`;
  }

  function bytesToHex(bytes) {
    return [...bytes].map((byte) => byte.toString(16).padStart(2, "0")).join("");
  }

  async function sha256Digest(bytes) {
    const subtle = globalThis.crypto?.subtle;
    if (!subtle || typeof subtle.digest !== "function") {
      throw new Error("Web Crypto SHA-256 is unavailable");
    }
    const digest = new Uint8Array(await subtle.digest("SHA-256", bytes));
    return `sha256:${bytesToHex(digest)}`;
  }

  // Raw Ed25519 signature over `bytes` with 32-byte `seed`, returning both hex and `sha256:` digest
  // of the raw 64-byte signature (matching `ratahq-consumer-client` evidence signing).
  async function signEd25519(bytes, seed) {
    const ed = globalThis.nobleEd25519 || globalThis.window?.nobleEd25519;
    if (!ed || typeof ed.sign !== "function") throw new Error("noble-ed25519 is unavailable");
    const signature = new Uint8Array(await ed.sign(bytes, seed));
    return {
      signatureHex: bytesToHex(signature),
      signatureSha256: await sha256Digest(signature),
    };
  }

  const api = Object.freeze({
    base64urlEncode,
    base64urlDecode,
    bytesToHex,
    randomHex,
    newIdempotencyKey,
    sha256Digest,
    signEd25519,
    signCompactJws,
  });
  globalThis.ratahqWire = api;
  if (globalThis.window) globalThis.window.ratahqWire = api;
})();
