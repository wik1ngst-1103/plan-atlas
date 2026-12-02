import type { FeatureSummary } from './generated/FeatureSummary';

/** "001-user-login" → "001". */
export const featureNumber = (dir: string): string => dir.slice(0, 3);

/** Flags worth a chip on a feature card (translation keys `fflag.*`). */
export const summaryFlags = (f: FeatureSummary): string[] => [
  ...(f.checklist_pending ? ['checklist_pending'] : []),
  ...(f.proposal_pending ? ['proposal_pending'] : []),
];
