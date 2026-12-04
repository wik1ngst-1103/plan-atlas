import { derived, writable } from 'svelte/store';
import { ALL, boardFilter } from './board';
import { knownPlans } from './planProject';
import { route, type Route } from './router';

const KEY = 'plan-atlas.scope';

function initial(): string | null {
  try {
    return localStorage.getItem(KEY) || null;
  } catch {
    return null;
  }
}

/** The project the user last chose in the switcher; null means all projects. */
const chosen = writable<string | null>(initial());

/** The project a route belongs to, when the route itself says so. */
export function routeProject(r: Route, plans: Record<string, { project: string }>): string | null {
  if (r.page === 'project') return r.project;
  if (r.page === 'plan') return plans[r.plan]?.project ?? null;
  if (r.page === 'feature') return plans[r.feature]?.project ?? null;
  return null;
}

/**
 * The project the workspace is scoped to: the one the open page belongs to,
 * else the last one chosen. The overview of all projects clears it.
 */
export const scope = derived([route, knownPlans, chosen], ([$r, $plans, $chosen]) =>
  $r.page === 'home' ? null : (routeProject($r, $plans) ?? $chosen),
);

export function setScope(project: string | null) {
  chosen.set(project);
  try {
    if (project) localStorage.setItem(KEY, project);
    else localStorage.removeItem(KEY);
  } catch {
    /* storage unavailable: the choice lasts for this visit */
  }
  boardFilter.update((f) => ({ ...f, project: project ?? ALL }));
}

/** Remember the scope a page implies, so Board and Map stay on that project. */
export function followRoute(project: string | null) {
  if (project) chosen.set(project);
}
