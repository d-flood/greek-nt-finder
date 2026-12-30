/** Where the input quotes a verse, from its first to its last matching letter. */
export interface Position {
  /** Single verse, such as "John 1:1". */
  reference: string;
  verse: [book: number, chapter: number, verse: number];
  /** String index of the first matching letter. */
  start: number;
  /** String index just past the last matching letter, as in text.slice(start, end). */
  end: number;
}

export interface Matches {
  /** Reference ranges in reading order, such as "John 1:1–3". */
  references: string[];
  /** Distinct [book, chapter, verse] entries, with books numbered from Matthew = 1. */
  verses: [book: number, chapter: number, verse: number][];
  /** Location of each verse in reading order, with one entry per quotation. */
  positions: Position[];
  /** Close competing matches or short isolated passages to review. */
  alternatives: string[];
  /** Reported verses supported by fewer than eight matching letters. */
  fragments: string[];
  /** Fraction of the normalized input inside matched spans. */
  coverage: number;
}

export interface Finder {
  locate(text: string): Matches;
  /** Return newline-separated reference ranges, or an empty string. */
  findReferences(text: string): string;
}

/** Load once per page or worker. */
export function createFinder(source?: string | URL | ArrayBuffer | ArrayBufferView): Promise<Finder>;
