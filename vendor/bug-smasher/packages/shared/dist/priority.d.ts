import { BugPriority, BugSeverity, PriorityShape, ReportSource, ReportType } from './enums.js';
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
export declare const FEATURE_PRIORITY_META: Readonly<Record<BugPriority, BugPriorityMeta>>;
export declare function getBugPriorityMeta(priority: BugPriority): BugPriorityMeta;
export declare function getPriorityMeta(priority: BugPriority, reportType?: ReportType): BugPriorityMeta;
export declare function resolveReportType(reportType: ReportType | undefined): ReportType;
export declare function resolveReportSource(reportSource: ReportSource | undefined): ReportSource;
export declare function priorityToSeverity(priority: BugPriority): BugSeverity;
export declare function severityToPriority(severity: BugSeverity): BugPriority;
export declare function resolveBugPriority(priority: BugPriority | undefined, severity: BugSeverity | undefined): BugPriority;
