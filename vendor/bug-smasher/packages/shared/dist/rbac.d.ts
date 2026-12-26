import { Permission, UserRole } from './enums.js';
export declare const ROLE_PERMISSIONS: Readonly<Record<UserRole, readonly Permission[]>>;
export declare function getPermissionsForRole(role: UserRole): Permission[];
export declare function hasPermission(role: UserRole, permission: Permission): boolean;
export declare function canAccessProject(projectIds: readonly string[] | null, projectId: string): boolean;
export interface McpKeyScopeCarrier {
    projectId: string;
    projectIds?: readonly string[] | null;
}
export declare function resolveMcpKeyProjectIds(key: McpKeyScopeCarrier): string[] | null;
export declare function canMcpKeyAccessProject(key: McpKeyScopeCarrier, projectId: string): boolean;
export declare function deriveLegacyMcpProjectId(projectIds: readonly string[] | null): string;
