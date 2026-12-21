export type RouteName =
  | 'home'
  | 'library'
  | 'instance'
  | 'create'
  | 'discover'
  | 'accounts'
  | 'settings';

export interface Route {
  name: RouteName;
  /** Instance page: instance id. */
  id?: string;
  /** Instance page: active tab. */
  tab?: string;
  /** Discover: preselected install target instance. */
  instanceId?: string;
  /** Discover: open this project in the detail drawer. */
  project?: string;
  /** Discover: initial project type filter. */
  type?: string;
  /** Settings: section anchor. */
  section?: string;
}

const NAMES: RouteName[] = ['home', 'library', 'instance', 'create', 'discover', 'accounts', 'settings'];

export function parseHash(hash: string): Route {
  const raw = hash.replace(/^#\/?/, '');
  const [pathPart, queryPart = ''] = raw.split('?');
  const segments = pathPart.split('/').filter(Boolean);
  const name = (segments[0] ?? 'home') as RouteName;
  if (!NAMES.includes(name)) return { name: 'home' };
  const params = new URLSearchParams(queryPart);
  const route: Route = { name };
  if (name === 'instance' && segments[1]) {
    route.id = decodeURIComponent(segments[1]);
    if (params.get('tab')) route.tab = params.get('tab') ?? undefined;
  }
  if (name === 'discover') {
    if (params.get('instance')) route.instanceId = params.get('instance') ?? undefined;
    if (params.get('project')) route.project = params.get('project') ?? undefined;
    if (params.get('type')) route.type = params.get('type') ?? undefined;
  }
  if (name === 'settings' && params.get('section')) route.section = params.get('section') ?? undefined;
  return route;
}

export function toHash(route: Route): string {
  switch (route.name) {
    case 'instance': {
      const q = route.tab ? `?tab=${encodeURIComponent(route.tab)}` : '';
      return `#/instance/${encodeURIComponent(route.id ?? '')}${q}`;
    }
    case 'discover': {
      const params = new URLSearchParams();
      if (route.instanceId) params.set('instance', route.instanceId);
      if (route.project) params.set('project', route.project);
      if (route.type) params.set('type', route.type);
      const q = params.toString();
      return `#/discover${q ? `?${q}` : ''}`;
    }
    case 'settings': {
      return route.section ? `#/settings?section=${encodeURIComponent(route.section)}` : '#/settings';
    }
    default:
      return `#/${route.name}`;
  }
}

class Router {
  route = $state<Route>(parseHash(typeof window !== 'undefined' ? window.location.hash : ''));

  constructor() {
    if (typeof window !== 'undefined') {
      window.addEventListener('hashchange', () => {
        this.route = parseHash(window.location.hash);
      });
    }
  }

  navigate(route: Route, opts: { replace?: boolean } = {}) {
    const hash = toHash(route);
    if (window.location.hash === hash) {
      this.route = route;
      return;
    }
    if (opts.replace) {
      window.history.replaceState(null, '', hash);
      this.route = route;
    } else {
      window.location.hash = hash;
    }
  }

  back() {
    if (window.history.length > 1) window.history.back();
    else this.navigate({ name: 'home' });
  }
}

export const router = new Router();
