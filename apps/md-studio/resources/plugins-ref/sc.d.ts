// MDStudio plugin API (sc.*) — TypeScript declarations for editor completion and checking.
// Generated from the same tables the app uses (md_studio_scripts::OPS, resources/plugins-ref/scref.toml);
// a test keeps them in sync. Put `/// <reference path="./_types/sc.d.ts" />` at the top of a plugin file
// in the plugins folder to use it in VS Code and other editors. MDStudio writes this file to
// <plugins>/_types/sc.d.ts when the plugin manager opens.

/** Permission categories for the `@permissions` header tag. */
type ScPermission =
  | 'text.read'
  | 'text.write'
  | 'document.read'
  | 'document.write'
  | 'app.read'
  | 'app.commands'
  | 'ui.status'
  | 'storage'
  | 'workspace.read'
  | 'workspace.write';

/** Events a plugin can bind with the `@event` header tag. */
type ScEvent = 'document.saved' | 'document.opened' | 'document.closed';

/** App function names for `sc.invoke(name, args)`. */
type ScOp =
  | 'document.list'
  | 'document.get'
  | 'document.new'
  | 'document.open'
  | 'document.save'
  | 'text.get'
  | 'text.selection'
  | 'text.insert'
  | 'text.replace'
  | 'lumimd.ast.get'
  | 'lumimd.outline.get'
  | 'lumimd.stats.get'
  | 'lumimd.lint.list'
  | 'lumimd.autofix.run'
  | 'lumimd.numbering.run'
  | 'lumimd.markdown.import'
  | 'lumimd.corrections.get'
  | 'app.describe'
  | 'app.command.run'
  | 'app.locale'
  | 'ui.status.set'
  | 'ui.notify'
  | 'ui.findings.add'
  | 'storage.get'
  | 'storage.set'
  | 'storage.delete'
  | 'storage.keys'
  | 'storage.clear'
  | 'workspace.files'
  | 'workspace.read'
  | 'workspace.exists'
  | 'workspace.write'
  | 'template.list'
  | 'template.expand'
  | 'template.new'
  | 'snippet.insert';

/** A position: line from 1, column in code points from 1. */
interface ScPos {
  line: number;
  column: number;
}

interface ScRange {
  start: ScPos;
  end: ScPos;
}

/**
 * Values for custom tokens (`{{Client}}`, `{{고객}}` …) and blocks of a template or snippet: name → text, or a list
 * for a repeat block `{{#each name}}…{{/each}}` — texts (`{{this}}`) or objects of field → text (`{{field}}`), no
 * nested lists, at most 500 items. A condition block `{{#if name}}…{{else}}…{{/if}}` is true when its value is
 * non-empty text or a non-empty list. Numbers and booleans become text. At most 100 names, 10,000 characters per
 * text and 200,000 characters in all. Built-in tokens (date, time, year, weekday, author, org, email, cursor and
 * their Korean names) are filled by MDStudio and cannot be given here, also not as item fields — the call throws.
 * A value is inserted as is: tokens inside a value are not expanded again.
 */
type ScTokenValues = Record<string, ScTokenText | ScTokenText[] | Record<string, ScTokenText>[]>;
type ScTokenText = string | number | boolean;

/**
 * Which custom tokens a call filled: `unfilled` stay in the text as `{{name}}` (blocks without a value repeat 0 times
 * or are false), `unknown` are names the text does not use. `repeats` (only when the text has repeat blocks) gives
 * how many times each `{{#each}}` block ran.
 */
interface ScTokenReport {
  filled: string[];
  unfilled: string[];
  unknown: string[];
  repeats?: Record<string, number>;
}

/** A repeat block (`fields` = item fields, empty = a list of texts) or a condition block of a template. */
type ScTemplateBlock = { name: string; kind: 'each'; fields: string[] } | { name: string; kind: 'if' };

/** Where `{{cursor}}` was: line and column from 1 (columns in code points), `offset` in UTF-16 units. */
interface ScCaret {
  line: number;
  column: number;
  offset: number;
}

/** One template (new document) or snippet (inserted at the cursor) — the same list as File > New from Template. */
interface ScTemplateItem {
  name: string;
  kind: 'template' | 'snippet';
  category: string;
  summary: string;
  /** Made by the user (settings folder) rather than shipped with MDStudio. */
  user: boolean;
  /** Custom token names in order of first use, outside repeat blocks (pass them in `values`). */
  tokens: string[];
  /** Repeat and condition blocks in order of first use (pass a list or a value under each name). */
  blocks: ScTemplateBlock[];
}

/** Second argument of an operation. */
interface ScContext {
  readonly signal: { readonly aborted: boolean; throwIfAborted(): void };
  progress(percent: number, text?: string): void;
}

interface ScApp {
  /** A snapshot of the app layout (permission app.read). */
  describe(part?: 'app' | 'commands' | 'menus' | 'workspace' | 'events'): Promise<any>;
  /** Queues an app command run after the plugin ends (permission app.commands). */
  run(commandId: string): Promise<{ command: string; queued: number }>;
  /** UI language code such as 'ko' or 'en' (no permission). */
  locale(): Promise<string>;
}

interface ScStatus {
  /** Sets this plugin's status bar item (permission ui.status, 60 characters). */
  set(text: string, tooltip?: string): Promise<{ text: string }>;
  clear(): Promise<{ text: string }>;
}

/** One finding of a check plugin — shown in the app's Check Results panel, grouped by plugin. */
interface ScFinding {
  message: string;
  /** Default 'warning'. */
  severity?: 'error' | 'warning' | 'info';
  /** Absolute path (relative = next to the document). Omit for `doc` or the active document. */
  file?: string;
  /** Document id (an open tab, also unsaved). */
  doc?: number;
  /** 1-based. */
  line?: number;
  /** 1-based, in code points. */
  col?: number;
}

/** Findings of a check plugin (no permission; 1,000 per run). Re-running replaces this plugin's group; an empty array means "no problems". */
interface ScFindings {
  add(items: ScFinding | ScFinding[]): Promise<{ added: number; total: number; dropped: number }>;
}

interface ScUtil {
  /** Turns two UTF-16 offsets into the range text.replace expects. */
  range(text: string, start: number, end: number): ScRange;
}

interface ScSecrets {
  /** Reads a secret declared with `@secret` (throws when it has no value). */
  get(name: string): string;
}

/** This plugin's small key-value store (64 KB, 256 keys). Plain text — never store secrets. */
interface ScStorage {
  get<T = any>(key: string, fallback?: T): Promise<T>;
  set(key: string, value: any): Promise<{ size: number }>;
  delete(key: string): Promise<boolean>;
  keys(): Promise<string[]>;
  clear(): Promise<boolean>;
}

interface ScFileInfo {
  path: string;
  rel: string;
  root: string;
  name: string;
  size: number;
}

/** Files in the workspace folders and the folders of open documents (permissions workspace.read / workspace.write). */
interface ScWorkspace {
  files(opts?: { folder?: string; exts?: string[]; max?: number }): Promise<{ roots: string[]; files: ScFileInfo[]; truncated: boolean }>;
  read(path: string): Promise<string>;
  exists(paths: string[]): Promise<(boolean | null)[]>;
  /** Rewrites a file read in this run; written after the run ends. */
  write(path: string, text: string): Promise<{ queued: number }>;
}

interface Sc {
  /** Registers an operation (`run` is the default one). */
  operation(name: string, fn: (args: any, ctx: ScContext) => any): void;
  /** Declares a command (informational). */
  command(spec: { name: string; caption?: string; operation?: string }): void;
  /** Templates and snippets with their custom tokens (permission app.read). `kind` omitted = both, templates first. */
  invoke(name: 'template.list', args?: { kind?: 'template' | 'snippet'; query?: string }): Promise<{ items: ScTemplateItem[] }>;
  /**
   * Expands the tokens of `text` and returns the result; no document changes (permission app.read). `{{cursor}}` is removed
   * and its place returned as `caret` (null when absent). Author, organization and e-mail are empty unless
   * Settings > MCP "Share user info with AI apps" is on. Tables are not realigned. At most 4 MB of text. Repeat and
   * condition blocks are expanded too; unbalanced block tags or a result over 1 MB throw (with line numbers) — so do
   * template.new and snippet.insert.
   */
  invoke(name: 'template.expand', args: { text: string; values?: ScTokenValues }): Promise<{ text: string; caret: ScCaret | null; tokens: ScTokenReport }>;
  /**
   * New document from a template (permission document.write); opens as a new tab after the run with the caret at `{{cursor}}`.
   * `title` (the name suggested when saving) defaults to the template's saveAs, then its name. Counts toward the 32 new documents per run.
   */
  invoke(name: 'template.new', args: { name: string; values?: ScTokenValues; title?: string }): Promise<{ doc: number; title: string; caret: ScCaret | null; tokens: ScTokenReport }>;
  /** Inserts a snippet at the cursor of `doc` (default: the active document), replacing the selection like text.insert (permission text.write). */
  invoke(name: 'snippet.insert', args: { name: string; values?: ScTokenValues; doc?: number }): Promise<{ doc: number; range: ScRange; caret: ScCaret; tokens: ScTokenReport }>;
  /** Calls an app function. Permissions come from `@permissions`. */
  invoke(name: ScOp | string, args?: object): Promise<any>;
  /** Shows a notification after the run (info, success, warning, error; 5 per run). */
  notify(text: string, level?: 'info' | 'success' | 'warning' | 'error'): Promise<{ shown: boolean }>;
  /** `throw new sc.UsageError(text)` reports an unusable situation (cursor outside a table …) as guidance: one info notification, not a failure. */
  readonly UsageError: new (message: string) => Error;
  readonly app: ScApp;
  readonly status: ScStatus;
  /** Findings for the Check Results panel (check plugins). */
  readonly findings: ScFindings;
  readonly util: ScUtil;
  readonly secrets: ScSecrets;
  readonly storage: ScStorage;
  readonly workspace: ScWorkspace;
}

declare const sc: Sc;

/** HTTP request; only hosts listed with `@network` are reachable. */
declare function fetch(
  url: string,
  init?: { method?: string; headers?: Record<string, string> | [string, string][]; body?: string; signal?: any; timeout?: number },
): Promise<{
  status: number;
  statusText: string;
  ok: boolean;
  url: string;
  headers: { get(name: string): string | null };
  text(): Promise<string>;
  json(): Promise<any>;
  arrayBuffer(): Promise<ArrayBuffer>;
}>;
