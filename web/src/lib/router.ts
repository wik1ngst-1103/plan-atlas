import { readable } from 'svelte/store';

export type PlanTab = 'docs' | 'tasks' | 'flow';
/** Views of one project; overview is the default and keeps the plain `#/project/<name>` URL. */
export type ProjectTab = 'features' | 'plans';
export type FeatureTab = 'flow' | 'coverage' | 'spec' | 'plan' | 'checklist' | 'docs';
const FEATURE_TABS: FeatureTab[] = ['flow', 'coverage', 'spec', 'plan', 'checklist', 'docs'];
export type Route =
  | { page: 'home' }
  | { page: 'project'; project: string; tab?: ProjectTab }
  | { page: 'plan'; plan: string; tab: PlanTab; anchor?: string }
  | { page: 'feature'; feature: string; tab: FeatureTab }
  | { page: 'board' }
  | { page: 'map' };

const dec = (s: string) => {
  try {
    return decodeURIComponent(s);
  } catch {
    return s;
  }
};

export function parseRoute(hash: string): Route {
  const [page, a, b, c] = hash.replace(/^#\/?/, '').split('/').map(dec);
  switch (page) {
    case 'project':
      if (!a) return { page: 'home' };
      return b === 'features' || b === 'plans'
        ? { page: 'project', project: a, tab: b }
        : { page: 'project', project: a };
    case 'plan':
      if (!a) return { page: 'home' };
      // "#/plan/<id>/docs/<heading>": a link to one section of the document.
      if (b === 'tasks' || b === 'flow') return { page: 'plan', plan: a, tab: b };
      return c
        ? { page: 'plan', plan: a, tab: 'docs', anchor: c }
        : { page: 'plan', plan: a, tab: 'docs' };
    case 'feature':
      if (!a) return { page: 'home' };
      return { page: 'feature', feature: a, tab: FEATURE_TABS.find((x) => x === b) ?? 'flow' };
    case 'board':
      return { page: 'board' };
    case 'map':
      return { page: 'map' };
    default:
      return { page: 'home' };
  }
}

export function formatRoute(r: Route): string {
  const e = encodeURIComponent;
  switch (r.page) {
    case 'project':
      return `#/project/${e(r.project)}${r.tab ? `/${r.tab}` : ''}`;
    case 'plan':
      return `#/plan/${e(r.plan)}/${r.tab}${r.anchor && r.tab === 'docs' ? `/${e(r.anchor)}` : ''}`;
    case 'feature':
      return `#/feature/${e(r.feature)}/${r.tab}`;
    default:
      return `#/${r.page}`;
  }
}

/** Current route, derived from `location.hash`. */
export const route = readable<Route>(parseRoute(location.hash), (set) => {
  const on = () => set(parseRoute(location.hash));
  on();
  window.addEventListener('hashchange', on);
  return () => window.removeEventListener('hashchange', on);
});

export function navigate(r: Route) {
  location.hash = formatRoute(r);
}
