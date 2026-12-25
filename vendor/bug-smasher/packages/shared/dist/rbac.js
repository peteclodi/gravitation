import { Permission, UserRole } from './enums.js';
export const ROLE_PERMISSIONS = {
    [UserRole.Admin]: [
        Permission.BugsRead,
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
        Permission.BugsTriage,
        Permission.BugsComment,
        Permission.ProjectsRead,
        Permission.McpPlaygroundInvoke,
    ],
    [UserRole.Viewer]: [Permission.BugsRead, Permission.ProjectsRead],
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
