// Types of `download.js`, for the test in `src/lib/sitedownload.test.ts`.

export interface Installers {
  links: Record<string, string | null>;
  version: string | null;
}

export const LATEST: string;
export const FILES: string[];
export function installers(release: unknown): Installers;
export function platformOf(agent: string): "windows" | "mac" | "linux" | null;
