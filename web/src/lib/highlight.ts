import { writable } from 'svelte/store';

/**
 * Requirement id ("FR-003", "SC-001") the Spec tab should scroll to and flash, or null.
 * Set it with `highlightRequirement(id)` from anywhere (a flow node, a task chip). The Spec tab
 * reacts when mounted and clears it after the flash; navigate to
 * `#/feature/<id>/spec` first when the tab is not open.
 */
export const highlightedRequirement = writable<string | null>(null);

export const highlightRequirement = (id: string) => highlightedRequirement.set(id);
