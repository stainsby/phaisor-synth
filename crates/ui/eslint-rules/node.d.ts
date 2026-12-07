// The parts of Node that the page's lint rules, their tests and the lint configuration use,
// declared with Node's own signatures, narrowed to the forms used here. Node's full declarations
// are not among the check's tools.

interface ImportMeta {
  /** The directory of the module being run. */
  readonly dirname: string;
}

declare module "node:assert" {
  export function deepStrictEqual(actual: unknown, expected: unknown, message?: string): void;
  export function throws(run: () => unknown, error: RegExp, message?: string): void;
}

declare module "node:fs" {
  interface Stats {
    /** When the file last changed, in milliseconds since the epoch. */
    mtimeMs: number;
  }
  export function readdirSync(path: string, options: { recursive: boolean }): string[];
  export function readFileSync(path: string, encoding: "utf8"): string;
  export function statSync(path: string): Stats;
}

declare module "node:path" {
  const path: {
    dirname(path: string): string;
    join(...paths: string[]): string;
    relative(from: string, to: string): string;
    resolve(...paths: string[]): string;
  };
  export default path;
}

declare module "node:test" {
  export function describe(name: string, run: () => void): Promise<void>;
  export function it(name: string, run: () => void): Promise<void>;
}
