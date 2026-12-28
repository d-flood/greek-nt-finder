/** Load once, then call findReferences(text) or locate(text) synchronously. */
export async function createFinder(source = new URL("./finder.wasm", import.meta.url)) {
  if (!(source instanceof ArrayBuffer || ArrayBuffer.isView(source))) {
    const response = await fetch(source);
    if (!response.ok) throw new Error(`Could not load the finder (HTTP ${response.status})`);
    source = await response.arrayBuffer();
  }
  const { instance } = await WebAssembly.instantiate(source);
  const wasm = instance.exports;
  const encoder = new TextEncoder();
  const decoder = new TextDecoder();
  wasm.init();

  function locate(text) {
    if (typeof text !== "string") throw new TypeError("Expected Greek text");
    const bytes = encoder.encode(text);
    const start = wasm.input(bytes.length);
    new Uint8Array(wasm.memory.buffer, start, bytes.length).set(bytes);
    const length = wasm.locate();
    const json = new Uint8Array(wasm.memory.buffer, wasm.output(), length);
    return JSON.parse(decoder.decode(json));
  }

  return { locate, findReferences: text => locate(text).references.join("\n") };
}
