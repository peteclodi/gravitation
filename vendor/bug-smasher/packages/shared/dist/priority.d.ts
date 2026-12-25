import { BugPriority, BugSeverity, PriorityShape } from './enums.js';
export interface BugPriorityMeta {
    priority: BugPriority;
    code: string;
    label: string;
    shortLabel: string;
    description: string;
    shape: PriorityShape;
    mappedSeverity: BugSeverity;
}
export declare const BUG_PRIORITY_ORDER: readonly BugPriority[];
export declare const BUG_PRIORITY_META: Readonly<Record<BugPriority, BugPriorityMeta>>;
export declare function getBugPriorityMeta(priority: BugPriority): BugPriorityMeta;
export declare function priorityToSeverity(priority: BugPriority): BugSeverity;
export declare function severityToPriority(severity: BugSeverity): BugPriority;
export declare function resolveBugPriority(priority: BugPriority | undefined, severity: BugSeverity | undefined): BugPriority;
