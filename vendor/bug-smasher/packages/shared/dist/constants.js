import { ArtifactMimeType } from './enums.js';
export const MAX_ARTIFACT_BYTES = 10 * 1024 * 1024;
export const MAX_BUG_TOTAL_BYTES = 25 * 1024 * 1024;
export const MAX_PROJECT_TARGETS = 20;
export const MAX_TARGET_NAME_LENGTH = 64;
export const ALLOWED_ARTIFACT_MIME_TYPES = [
    ArtifactMimeType.Png,
    ArtifactMimeType.Jpeg,
    ArtifactMimeType.Webp,
    ArtifactMimeType.Json,
    ArtifactMimeType.TextPlain,
    ArtifactMimeType.Gzip,
    ArtifactMimeType.MiniDump,
];
