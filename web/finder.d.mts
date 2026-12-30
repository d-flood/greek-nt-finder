export interface Matches {
  /** Reference ranges in reading order, such as "John 1:1–3". */
  references: string[];
  /** Distinct [book, chapter, verse] entries, with books numbered from Matthew = 1. */
  verses: [book: number, chapter: number, verse: number][];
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
