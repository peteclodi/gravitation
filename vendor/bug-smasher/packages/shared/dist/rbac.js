import { Permission, UserRole } from './enums.js';
export const ROLE_PERMISSIONS = {
    [UserRole.Admin]: [
        Permission.BugsRead,
        Permission.BugsCreate,
        Permission.BugsTriage,
        Permission.BugsComment,
        Permission.ProjectsRead,
        Permission.ProjectsWrite,
        Permission.McpKeysRead,
        Permission.McpKeysWrite,
        Permission.McpPlaygroundInvoke,
        Permission.UsersRead,
        Permission.UsersManage,
    ],
    [UserRole.Triager]: [
        Permission.BugsRead,
        Permission.BugsCreate,
        Permission.BugsTriage,
        Permission.BugsComment,
        Permission.ProjectsRead,
        Permission.McpPlaygroundInvoke,
    ],
    [UserRole.Viewer]: [Permission.BugsRead, Permission.BugsCreate, Permission.ProjectsRead],
};
export function getPermissionsForRole(role) {
    return [...ROLE_PERMISSIONS[role]];
}
export function hasPermission(role, permission) {
    return ROLE_PERMISSIONS[role].includes(permission);
}
export function canAccessProject(projectIds, projectId) {
    if (projectIds === null) {
        return true;
    }
    return projectIds.includes(projectId);
}
export function resolveMcpKeyProjectIds(key) {
    if (key.projectIds !== undefined) {
        return key.projectIds === null ? null : Array.from(new Set(key.projectIds));
    }
    return key.projectId === '*' ? null : [key.projectId];
}
export function canMcpKeyAccessProject(key, projectId) {
    return canAccessProject(resolveMcpKeyProjectIds(key), projectId);
}
export function deriveLegacyMcpProjectId(projectIds) {
    if (projectIds === null) {
        return '*';
    }
    const unique = Array.from(new Set(projectIds));
    if (unique.length === 1 && unique[0]) {
        return unique[0];
    }
    return 'multi';
}
