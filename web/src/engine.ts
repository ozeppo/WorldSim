// Thin wrapper over the WebAssembly simulation.
import url from './worldsim.wasm?url';

type Fn = (...a: number[]) => number;
interface Exports extends WebAssembly.Exports { memory: WebAssembly.Memory; [k: string]: any }

async function fetchModule(): Promise<ArrayBuffer | Uint8Array> {
  if (!url.startsWith('data:')) return (await fetch(url)).arrayBuffer();
  const raw = atob(url.slice(url.indexOf(',') + 1));
  const out = new Uint8Array(raw.length);
  for (let i = 0; i < raw.length; i++) out[i] = raw.charCodeAt(i);
  return out;
}

export interface Config {
  seed: number; width: number; height: number; continents: number; islands: number; land_share: number; rivers: number; forests: number; minerals: number;
  people: number; people_cap: number; productivity: number; warmth: number; ingenuity: number; disasters: number; disease: boolean; trade: boolean; war: boolean;
}

export class Engine {
  tick = 0;
  private x: Exports;
  private constructor(x: Exports) { this.x = x; }

  static async start() {
    const { instance } = await WebAssembly.instantiate(await fetchModule() as BufferSource) as unknown as WebAssembly.WebAssemblyInstantiatedSource;
    return new Engine(instance.exports as Exports);
  }
  private put(data: Uint8Array) {
    const at = (this.x.input as Fn)(data.length);
    new Uint8Array(this.x.memory.buffer, at, data.length).set(data);
  }
  create(cfg: Partial<Config>) {
    this.put(new TextEncoder().encode(JSON.stringify(cfg)));
    if (!this.x.create()) throw new Error('Nie udało się utworzyć świata.');
    this.tick = this.x.step(0);
  }
  save(): Uint8Array { const n = this.x.save(); return new Uint8Array(this.x.memory.buffer, this.x.bytes(), n).slice(); }
  load(data: Uint8Array): boolean {
    this.put(data);
    const ok = !!this.x.load();
    this.tick = this.x.step(0);
    return ok;
  }
  step(n: number) { this.tick = this.x.step(n); }
  json<T = any>(what: 'world' | 'agent' | 'settlement' | 'nation' | 'events' | 'chain' | 'history', ...a: number[]): T {
    const n = this.x['json_' + what](...a);
    return JSON.parse(new TextDecoder().decode(new Uint8Array(this.x.memory.buffer, this.x.bytes(), n)));
  }
  agentAt(x: number, y: number, r: number): number | null { const id = this.x.agent_at(x, y, r) >>> 0; return id === 0xffffffff ? null : id; }
  /** Views into WASM memory; valid only until the next call. */
  floats(what: 'agents' | 'buildings' | 'groups', ...a: number[]) { const n = this.x['draw_' + what](...a); return new Float32Array(this.x.memory.buffer, this.x.floats_ptr(), n); }
  tiles(show: number): [Uint8Array, Uint8Array] {
    const n = this.x.draw_tiles(show);
    return [new Uint8Array(this.x.memory.buffer, this.x.tiles_ptr(), n), new Uint8Array(this.x.memory.buffer, this.x.land_ptr(), n)];
  }
}
