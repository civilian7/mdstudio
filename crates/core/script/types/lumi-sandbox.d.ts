// lumi-sandbox.d.ts — package import scripts (import.js, docs/110 §8) and sample transform scripts (transform.js, docs/109 §7.9).
// The script runs in a sandbox with NO capabilities: no database, files, network, `import`, `eval`/`Function`,
// `Date.now()`/`new Date()` without a value, or `Math.random()`. Dates run in UTC. Use ctx.now and ctx.random(seed).
//
// Canonical form:
//   export default {
//     plan(ctx)            { ... },   // decide what to import (pure; may run several times)
//     transform(batch, ctx){ ... },   // once per batch of rows: ctx.emit(table, row)
//     after(ctx)           { ... },   // queue follow-up actions
//   }
// Every function is optional. Sample transforms may also define begin(ctx) / end(ctx) (they can emit rows).

/** Text in both UI languages. A plain string is used for both. */
type LocalText = string | { ko?: string; en?: string };

/** Answer to a question asked with ctx.ask (choice answers are the chosen value). */
type OptionValue = boolean | string;

/** A row value. Decimals arrive as strings ("12.50"); large integers (> 2^53) as BigInt; binary as Uint8Array. */
type CellValue = null | boolean | number | bigint | string | Uint8Array;

/** A value ctx.emit accepts for a column (undefined/null = NULL, Date = ISO text, ArrayBuffer = binary). */
type EmitValue = CellValue | undefined | Date | ArrayBuffer;

interface TargetInfo {
  /** "sqlite" | "postgresql" | "mysql" | "mariadb" | "sqlserver" | "oracle" … */
  readonly dialect: string;
  readonly version: string;
  readonly schema: string | null;
  /** Tables that already exist in the target. */
  readonly tables: readonly string[];
}

interface PackageColumn {
  readonly name: string;
  /** Dialect-neutral type name from the package schema. */
  readonly type: string;
  readonly nullable: boolean;
  readonly primaryKey: boolean;
}

interface PackageTable {
  readonly name: string;
  readonly columns: readonly PackageColumn[];
  readonly rows: number;
}

interface PackageInfo {
  readonly tables: readonly PackageTable[];
}

type ConflictMode = "skip" | "replace" | "merge-by-key" | "rename";

interface Question {
  type: "bool" | "choice" | "text";
  label: LocalText;
  /** For "choice": the values (or {value, label}). */
  choices?: Array<string | { value: string; label?: LocalText }>;
  /** bool: false, text: "", choice: the first value when omitted. */
  default?: OptionValue;
}

/** Deterministic random numbers: the same seed always gives the same sequence. */
interface Random {
  /** A number in [0, 1). */
  (): number;
  /** An integer in [min, max]. */
  int(min: number, max: number): number;
  /** One element of a non-empty array. */
  pick<T>(list: readonly T[]): T;
}

/** Members every phase has. */
interface BaseContext {
  /** Fixed time of this import (ISO 8601, UTC). `new Date(ctx.now)` gives a Date. */
  readonly now: string;
  /** Answers to the questions (answer, or the default). In plan these are the raw answers given so far. */
  readonly options: Readonly<Record<string, OptionValue>>;
  /** Read-only data from the app (for samples: source, shard, lookups). */
  readonly info: unknown;
  random(seed: number | string): Random;
  /** `info.lookups[name][key]`, or null. */
  lookup(name: string, key: string | number): unknown;
}

interface PlanContext extends BaseContext {
  readonly target: TargetInfo;
  readonly package: PackageInfo;
  /** Import only these package tables (calling it several times adds). Without include, every table is imported. */
  include(names: string | readonly string[]): void;
  /** Do not import these package tables. */
  exclude(names: string | readonly string[]): void;
  /** What to do when the target table already exists. table "*" sets the default. */
  onConflict(table: string, mode: ConflictMode): void;
  /** Write a package table under another name in the target. */
  rename(from: string, to: string): void;
  /** Ask the person (drawn as an option on the import screen). Returns the answer, or the default. */
  ask(id: string, question: Question): OptionValue;
  /** Propose SQL (views, procedures, grants …). It runs only after a person approves it. */
  sql(text: string, options?: { label?: LocalText }): void;
  /** A note shown in the import summary. */
  note(message: LocalText): void;
}

interface Batch {
  /** Package (source) table name. */
  readonly table: string;
  readonly columns: readonly string[];
  /** Rows as objects (column name → value). You may change them. */
  rows: Array<Record<string, CellValue>>;
}

interface TransformContext extends BaseContext {
  /** Write a row. table: a package table (imports) or a target table (samples). Unknown tables/columns are errors.
   *  Columns you leave out get the target's default. The row is copied when emitted. */
  emit(table: string, row: Record<string, EmitValue>): void;
}

interface AfterContext extends BaseContext {
  /** Move auto-increment / sequences past the largest imported value (all imported tables when omitted). */
  resetSequences(tables?: string | readonly string[]): void;
  /** Create indexes after the data is loaded (faster). */
  createIndexes(): void;
  /** Update optimizer statistics. */
  analyze(): void;
  /** Open an ERD layout from the package (relative path ending in .erd; legacy .lerd is also accepted). */
  openErd(path: string): void;
  note(message: LocalText): void;
  /** Propose SQL; it runs only after a person approves it. */
  sql(text: string, options?: { label?: LocalText }): void;
}

interface ImportScript {
  plan?(ctx: PlanContext): void | Promise<void>;
  transform?(batch: Batch, ctx: TransformContext): void | Promise<void>;
  after?(ctx: AfterContext): void | Promise<void>;
  /** Sample transforms: before the first batch. */
  begin?(ctx: TransformContext): void | Promise<void>;
  /** Sample transforms: after the last batch. */
  end?(ctx: TransformContext): void | Promise<void>;
}

/** console output goes to the import log (limited). */
declare const console: {
  log(...values: unknown[]): void;
  info(...values: unknown[]): void;
  warn(...values: unknown[]): void;
  error(...values: unknown[]): void;
  debug(...values: unknown[]): void;
};
