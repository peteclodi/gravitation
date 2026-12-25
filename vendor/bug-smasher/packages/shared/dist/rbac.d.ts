import { Permission, UserRole } from './enums.js';
export declare const ROLE_PERMISSIONS: Readonly<Record<UserRole, readonly Permission[]>>;
export declare function getPermissionsForRole(role: UserRole): Permission[];
export declare function hasPermission(role: UserRole, permission: Permission): boolean;
export declare function canAccessProject(projectIds: readonly string[] | null, projectId: string): boolean;
