import { ArtifactMimeType } from './enums.js';
function startsWithBytes(bytes, prefix) {
    if (bytes.length < prefix.length) {
        return false;
    }
    for (let i = 0; i < prefix.length; i += 1) {
        if (bytes[i] !== prefix[i]) {
            return false;
        }
    }
    return true;
}
function isBinaryExecutable(bytes) {
    // Windows PE/MZ
    if (startsWithBytes(bytes, [0x4d, 0x5a])) {
        return true;
    }
    // ELF
    if (startsWithBytes(bytes, [0x7f, 0x45, 0x4c, 0x46])) {
        return true;
    }
    // Mach-O (32/64-bit, big/little endian, fat binary)
    const machoHeaders = [
        [0xfe, 0xed, 0xfa, 0xce],
        [0xfe, 0xed, 0xfa, 0xcf],
        [0xce, 0xfa, 0xed, 0xfe],
        [0xcf, 0xfa, 0xed, 0xfe],
        [0xca, 0xfe, 0xba, 0xbe],
    ];
    for (const header of machoHeaders) {
        if (startsWithBytes(bytes, header)) {
            return true;
        }
    }
    return false;
}
function decodeValidUtf8(bytes) {
    if (bytes.length === 0 || isBinaryExecutable(bytes)) {
        return null;
    }
    for (const byte of bytes) {
        if (byte === 0x00) {
            return null;
        }
    }
    try {
        return new TextDecoder('utf-8', { fatal: true }).decode(bytes);
    }
    catch {
        return null;
    }
}
export function validateMagicBytes(bytes, mimeType) {
    switch (mimeType) {
        case ArtifactMimeType.Png:
            return startsWithBytes(bytes, [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
        case ArtifactMimeType.Jpeg:
            return startsWithBytes(bytes, [0xff, 0xd8, 0xff]);
        case ArtifactMimeType.Webp:
            return (bytes.length >= 12 &&
                startsWithBytes(bytes, [0x52, 0x49, 0x46, 0x46]) &&
                bytes[8] === 0x57 &&
                bytes[9] === 0x45 &&
                bytes[10] === 0x42 &&
                bytes[11] === 0x50);
        case ArtifactMimeType.Gzip:
            return startsWithBytes(bytes, [0x1f, 0x8b]);
        case ArtifactMimeType.MiniDump:
            return startsWithBytes(bytes, [0x4d, 0x44, 0x4d, 0x50]);
        case ArtifactMimeType.Json: {
            const text = decodeValidUtf8(bytes);
            if (text === null) {
                return false;
            }
            try {
                JSON.parse(text);
                return true;
            }
            catch {
                return false;
            }
        }
        case ArtifactMimeType.TextPlain:
            return decodeValidUtf8(bytes) !== null;
        default: {
            const exhaustive = mimeType;
            return exhaustive;
        }
    }
}
