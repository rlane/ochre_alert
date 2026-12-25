/**
 * The website keeps earlier builds at `<site>/v/<commit>/`, so that players can return to a match
 * that started before an update. `<site>/version.json` names the build at the top of the site.
 */

import { commitOf } from './serverVersion';

const BUILD_PATH = /v\/[0-9a-f]{12}\/$/;

/** The top of a site that keeps several builds, or null for any other build, as in development. */
export function siteRoot(base: string = import.meta.env.BASE_URL): string | null {
  return BUILD_PATH.test(base) ? base.replace(BUILD_PATH, '') : null;
}

/** The commit of the newest published build, or null if that is unknown. */
export async function publishedCommit(root = siteRoot()): Promise<string | null> {
  if (root === null) return null;
  try {
    const response = await fetch(`${root}version.json`, { cache: 'no-store' });
    if (!response.ok) return null;
    const { commit } = (await response.json()) as { commit?: unknown };
    return typeof commit === 'string' ? commitOf(commit) : null;
  } catch {
    return null;
  }
}

/** The page of an earlier build, or null if the site no longer has it. */
export async function pageOfBuild(build: string, root = siteRoot()): Promise<string | null> {
  const commit = commitOf(build);
  if (root === null || commit === null) return null;
  const page = `${root}v/${commit}/`;
  try {
    return (await fetch(page, { method: 'HEAD' })).ok ? page : null;
  } catch {
    return null;
  }
}

/** Loads the newest published build. */
export async function openNewestBuild(root = siteRoot()): Promise<void> {
  if (root !== null) {
    // Replaces the copy in the browser's cache, which may be the old build.
    await fetch(root, { cache: 'reload' }).catch(() => undefined);
    if (window.location.pathname !== root) {
      window.location.assign(root);
      return;
    }
  }
  window.location.reload();
}
