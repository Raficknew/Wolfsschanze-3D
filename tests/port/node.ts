// The project has no Node types (tsconfig `types: []`), so node:fs comes through a non-literal dynamic import, typed
// here by the calls the port exporters make.
export interface NodeFs {
  existsSync(path: URL): boolean;
  readFileSync(path: URL, encoding: 'utf8'): string;
  writeFileSync(path: URL, data: string): void;
  mkdirSync(path: URL, options: { recursive: true }): void;
}
const NODE_FS = 'node:fs';
export const nodeFs = async (): Promise<NodeFs> => (await import(/* @vite-ignore */ NODE_FS)) as NodeFs;
export const env = (globalThis as unknown as { process: { env: Record<string, string | undefined> } }).process.env;
