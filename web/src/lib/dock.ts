import { writable } from 'svelte/store';

const KEY = 'plan-atlas.dock';

function initial(): boolean {
  try {
    return localStorage.getItem(KEY) !== 'closed';
  } catch {
    return true;
  }
}

/** Whether the live-activity dock beside the page is open (wide screens only). */
export const dockOpen = writable<boolean>(initial());

export function setDock(open: boolean) {
  dockOpen.set(open);
  try {
    localStorage.setItem(KEY, open ? 'open' : 'closed');
  } catch {
    /* storage unavailable */
  }
}
