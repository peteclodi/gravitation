import { BugPriority, BugSeverity, PriorityShape } from './enums.js';
export const BUG_PRIORITY_ORDER = [
    BugPriority.P1,
    BugPriority.P2,
    BugPriority.P3,
    BugPriority.P4,
    BugPriority.P5,
];
export const BUG_PRIORITY_META = {
    [BugPriority.P1]: {
        priority: BugPriority.P1,
        code: 'P1',
        label: 'Critical',
        shortLabel: 'Critical',
        description: 'App crash, data loss, or complete blocker with no workaround.',
        shape: PriorityShape.Octagon,
        mappedSeverity: BugSeverity.Critical,
    },
    [BugPriority.P2]: {
        priority: BugPriority.P2,
        code: 'P2',
        label: 'High',
        shortLabel: 'High',
        description: 'Major feature broken or severe degradation affecting core workflows.',
        shape: PriorityShape.Triangle,
        mappedSeverity: BugSeverity.High,
    },
    [BugPriority.P3]: {
        priority: BugPriority.P3,
        code: 'P3',
        label: 'Medium',
        shortLabel: 'Medium',
        description: 'Functional issue with a reasonable workaround; standard triage priority.',
        shape: PriorityShape.Diamond,
        mappedSeverity: BugSeverity.Medium,
    },
    [BugPriority.P4]: {
        priority: BugPriority.P4,
        code: 'P4',
        label: 'Low',
        shortLabel: 'Low',
        description: 'Minor visual glitch or edge-case annoyance with minimal impact.',
        shape: PriorityShape.Circle,
        mappedSeverity: BugSeverity.Low,
    },
    [BugPriority.P5]: {
        priority: BugPriority.P5,
        code: 'P5',
        label: 'Trivial',
        shortLabel: 'Trivial',
        description: 'Cosmetic polish, typo, or nice-to-have enhancement.',
        shape: PriorityShape.Square,
        mappedSeverity: BugSeverity.Low,
    },
};
export function getBugPriorityMeta(priority) {
    return BUG_PRIORITY_META[priority];
}
export function priorityToSeverity(priority) {
    return BUG_PRIORITY_META[priority].mappedSeverity;
}
export function severityToPriority(severity) {
    switch (severity) {
        case BugSeverity.Critical:
            return BugPriority.P1;
        case BugSeverity.High:
            return BugPriority.P2;
        case BugSeverity.Medium:
            return BugPriority.P3;
        case BugSeverity.Low:
            return BugPriority.P4;
    }
}
export function resolveBugPriority(priority, severity) {
    if (priority !== undefined) {
        return priority;
    }
    if (severity !== undefined) {
        return severityToPriority(severity);
    }
    return BugPriority.P3;
}
