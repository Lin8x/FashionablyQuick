// TypeScript types Uint8Array buffers as possibly shared; the DOM wants plain ArrayBuffers.
// Everything here is a plain buffer, so this only narrows the type.
export const view = (u: Uint8Array) => u as Uint8Array<ArrayBuffer>;
