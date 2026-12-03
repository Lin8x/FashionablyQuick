// The core worker: owns the WebAssembly core and the encrypted database in OPFS (whose
// synchronous file handles only exist in workers). The page talks to it with messages.
import init, * as fq from "./pkg/fq.js";

type Request = { id: number; op: string; args: unknown[] };

let ready: Promise<void> | null = null;
let closet: fq.Closet | null = null;

async function boot() {
  await init();
  await fq.initStorage();
}

const asBytes = (v: unknown) => (v instanceof Uint8Array ? v : v ? new Uint8Array(v as ArrayBuffer) : undefined);

async function handle(op: string, args: unknown[]): Promise<unknown> {
  ready ??= boot();
  await ready;
  switch (op) {
    case "version":
      return fq.version();
    case "newMaster":
      return fq.newMaster();
    case "wrapMaster":
      return fq.wrapMaster(asBytes(args[0])!, args[1] as string);
    case "unwrapMaster":
      return fq.unwrapMaster(asBytes(args[0])!, args[1] as string);
    case "strength":
      return JSON.parse(fq.strength(args[0] as string));
    case "palette":
      return JSON.parse(fq.palette(asBytes(args[0])!, args[1] as number, args[2] as number));
    case "pendingIdentity":
      return JSON.parse(fq.pendingIdentity(asBytes(args[0])!));
    case "signPending":
      return fq.signPending(asBytes(args[0])!, asBytes(args[1])!, args[2] as string);
    case "create":
      closet?.free();
      closet = fq.Closet.create(args[0] as string, asBytes(args[1])!, args[2] as string);
      return true;
    case "open":
      closet?.free();
      closet = fq.Closet.open(args[0] as string, asBytes(args[1])!);
      return true;
    case "join":
      closet?.free();
      closet = fq.Closet.join(args[0] as string, asBytes(args[1])!, asBytes(args[2])!, asBytes(args[3])!, asBytes(args[4])!);
      return true;
    case "close":
      closet?.free();
      closet = null;
      return true;
    case "call": {
      if (!closet) throw new Error("No closet is open.");
      const [method, a, b, c, bytes] = args as [string, string?, string?, string?, Uint8Array?];
      return closet.call(method, a, b, c, asBytes(bytes));
    }
    default:
      throw new Error("Unknown operation " + op);
  }
}

self.onmessage = async (e: MessageEvent<Request>) => {
  const { id, op, args } = e.data;
  try {
    const result = await handle(op, args);
    (self as unknown as Worker).postMessage({ id, result });
  } catch (err) {
    (self as unknown as Worker).postMessage({ id, error: err instanceof Error ? err.message : String(err) });
  }
};
