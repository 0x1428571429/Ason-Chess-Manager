// The protocol of the Rust core compiled to WebAssembly: one JSON request in,
// one JSON reply out.

interface Exports {
  memory: WebAssembly.Memory;
  alloc(length: number): number;
  handle(pointer: number, length: number): bigint;
  free(pointer: number, length: number): void;
}

export type Core = <T>(request: object) => T;

/** Throws the core's error code when a command is refused. */
export async function loadCore(bytes: ArrayBuffer): Promise<Core> {
  const { instance } = await WebAssembly.instantiate(bytes);
  const wasm = instance.exports as unknown as Exports;
  return <T>(request: object): T => {
    const input = new TextEncoder().encode(JSON.stringify(request));
    const at = wasm.alloc(input.length);
    new Uint8Array(wasm.memory.buffer, at, input.length).set(input);
    const out = wasm.handle(at, input.length);
    const pointer = Number(out >> 32n);
    const length = Number(out & 0xffffffffn);
    const reply = JSON.parse(new TextDecoder().decode(new Uint8Array(wasm.memory.buffer, pointer, length)));
    wasm.free(pointer, length);
    if (reply.error) throw reply.error;
    return reply.ok as T;
  };
}
