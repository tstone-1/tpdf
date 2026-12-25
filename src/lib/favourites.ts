/**
 * Favourites: pages the reader marked to come back to.
 *
 * One list across every document, kept in the session (`session.rs`,
 * `Favourite`). This holds the list's rules --- one entry per page, a name
 * when the reader gives none, the next and previous in a document --- and the
 * palette entries that go to each, so `App.svelte` only wires them.
 */

import type { Command } from "./commands";
import { catalog } from "./i18n";
import { basename } from "./paths";
import type { Favourite } from "./session";

/** The palette entries' ids: one per favourite, rebuilt with the list. */
export const FAVOURITE_PREFIX = "nav.favourite.";

// Session storage applies the same limits when it loads a list (session.rs).
const MAX_FAVOURITES = 500;
const MAX_NAME_LENGTH = 200;

/** The opened spelling comes first, followed by stored paths for the same file. */
type OpenNames = readonly [string, ...string[]];
type FileNames = string | OpenNames;

function belongs(path: string, names: FileNames): boolean {
  return typeof names === "string" ? path === names : names.includes(path);
}

export class Favourites {
  private list: Favourite[];
  private readonly opened = new WeakMap<object, OpenNames>();

  /** Bind paths to this open model, so switching panes selects its own file identity. */
  rememberFile(model: object, names: OpenNames): void {
    this.opened.set(model, names);
  }

  namesFor(model: object | null, path: string): FileNames {
    return (model && this.opened.get(model)) ?? path;
  }

  constructor(list: readonly Favourite[] = []) {
    this.list = [...list];
  }

  /** Every favourite, in the order they were added. */
  get all(): readonly Favourite[] {
    return this.list;
  }

  /** Whether page `page` of `path` is a favourite. */
  has(path: FileNames, page: number): boolean {
    return this.list.some((one) => belongs(one.path, path) && one.page === page);
  }

  /**
   * Marks a page, named `name` or, with none, after the page. Marking a page
   * already marked renames it rather than adding it twice.
   */
  add(names: FileNames, page: number, name: string): Favourite {
    const matches = (one: Favourite) => belongs(one.path, names) && one.page === page;
    const at = this.list.findIndex(matches);
    const path = this.list[at]?.path ?? (typeof names === "string" ? names : names[0]);
    const added = { path, page, name: name.trim() || TEXT().page(page + 1) };
    if (at < 0 && this.list.length >= MAX_FAVOURITES)
      throw new RangeError(TEXT().full(MAX_FAVOURITES));
    if ([...added.name].length > MAX_NAME_LENGTH)
      throw new RangeError(TEXT().nameTooLong(MAX_NAME_LENGTH));
    if (at >= 0) {
      this.list[at] = added;
      this.list = this.list.filter((entry, index) => index === at || !matches(entry));
    } else this.list.push(added);
    return added;
  }

  /** Updates file page numbers after a saved reorder and drops deleted pages. */
  rebase(path: string, slotOf: (source: number) => number | undefined): boolean {
    let changed = false;
    this.list = this.list.flatMap((entry) => {
      if (entry.path !== path) return [entry];
      const page = slotOf(entry.page);
      if (page === entry.page) return [entry];
      changed = true;
      return page === undefined ? [] : [{ ...entry, page }];
    });
    return changed;
  }

  async fileNames(
    path: string,
    match: (candidates: string[]) => Promise<string | null>,
  ): Promise<[string, ...string[]]> {
    const names: [string, ...string[]] = [path];
    const others = new Set(this.list.map((entry) => entry.path));
    others.delete(path);
    while (others.size) {
      const alias = await match([...others]);
      if (alias === null || !others.delete(alias)) break;
      names.push(alias);
    }
    return names;
  }

  /** Resolve again after publication, when a replaced hard link may name a different file. */
  async rebaseAliases(
    path: string,
    slotOf: (source: number) => number | undefined,
    match: (candidates: string[]) => Promise<string | null>,
  ): Promise<boolean> {
    const matched = await this.fileNames(path, match);
    let changed = false;
    for (const name of matched) if (this.rebase(name, slotOf)) changed = true;
    return changed;
  }

  /** Unmarks a page, answering whether it was marked. */
  remove(path: FileNames, page: number): boolean {
    const before = this.list.length;
    this.list = this.list.filter((one) => !(belongs(one.path, path) && one.page === page));
    return this.list.length !== before;
  }

  /**
   * The favourite page of `path` after (`1`) or before (`-1`) `page`, or
   * `null` past the last or before the first.
   */
  step(
    path: FileNames,
    page: number,
    step: 1 | -1,
    slotOf = (source: number): number | undefined => source,
  ): number | null {
    const pages = this.list
      .filter((one) => belongs(one.path, path))
      .map((one) => slotOf(one.page))
      .filter((slot) => slot !== undefined);
    const beyond = pages.filter((one) => (step > 0 ? one > page : one < page));
    if (beyond.length === 0) return null;
    return step > 0 ? Math.min(...beyond) : Math.max(...beyond);
  }
}

/** A palette entry for each favourite, which goes to its page. */
export function favouriteCommands(
  list: readonly Favourite[],
  go: (favourite: Favourite) => void,
): Command[] {
  return list.map((favourite, index) => ({
    id: `${FAVOURITE_PREFIX}${index}`,
    selectionKey: JSON.stringify(["favourite", favourite.path, favourite.page]),
    title: TEXT().goTo(favourite.name, basename(favourite.path), favourite.page + 1),
    run: () => go(favourite),
  }));
}

const TEXT = catalog({
  "en-US": {
    full: (limit: number) =>
      `All ${limit} favorites are in use. Remove a favorite before adding another.`,
    nameTooLong: (limit: number) => `Use a name with at most ${limit} characters.`,
    page: (page: number) => `Page ${page}`,
    goTo: (name: string, file: string, page: number) =>
      `Go to favorite: ${name} (${file}, page ${page})`,
  },
  "en-GB": {
    full: (limit: number) =>
      `All ${limit} favourites are in use. Remove a favourite before adding another.`,
    goTo: (name: string, file: string, page: number) =>
      `Go to favourite: ${name} (${file}, page ${page})`,
  },
  "de-DE": {
    full: (limit: number) =>
      `Alle ${limit} Favoriten sind belegt. Vor dem Hinzufügen muss ein Favorit entfernt werden.`,
    nameTooLong: (limit: number) => `Der Name darf höchstens ${limit} Zeichen enthalten.`,
    page: (page: number) => `Seite ${page}`,
    goTo: (name: string, file: string, page: number) =>
      `Gehe zu Favorit: ${name} (${file}, Seite ${page})`,
  },
  "tr-TR": {
    full: (limit) => `${limit} sık kullanılanın tümü dolu. Yenisini eklemeden önce birini çıkarın.`,
    nameTooLong: (limit) => `En çok ${limit} karakterlik bir ad kullanın.`,
    page: (page) => `Sayfa ${page}`,
    goTo: (name, file, page) => `Sık kullanılana git: ${name} (${file}, sayfa ${page})`,
  },
});
