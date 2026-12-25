const REDACTED = '[REDACTED]';
const SENSITIVE_HEADER_NAMES = new Set([
    'authorization',
    'cookie',
    'set-cookie',
    'x-api-key',
    'x-bug-smasher-key',
]);
const SENSITIVE_QUERY_PARAMS = new Set([
    'token',
    'access_token',
    'key',
    'api_key',
    'apikey',
    'secret',
    'password',
    'code',
    'auth',
    'session',
]);
const SENSITIVE_ATTR_KEYS = new Set([
    'token',
    'apitoken',
    'api_token',
    'key',
    'apikey',
    'api_key',
    'secret',
    'password',
    'passwd',
    'auth',
    'authorization',
    'session',
    'cookie',
]);
const BEARER_REGEX = /\bBearer\s+[A-Za-z0-9\-._~+/]+=*/gi;
const JWT_REGEX = /\beyJ[A-Za-z0-9_-]{4,}\.eyJ[A-Za-z0-9_-]{4,}\.[A-Za-z0-9_-]{4,}\b/g;
const EMAIL_REGEX = /\b[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}\b/g;
const CREDIT_CARD_REGEX = /\b(?:\d[ -]*?){13,19}\b/g;
function looksLikeCreditCard(candidate) {
    const digits = candidate.replace(/[ -]/g, '');
    if (digits.length < 13 || digits.length > 19) {
        return false;
    }
    let sum = 0;
    let shouldDouble = false;
    for (let i = digits.length - 1; i >= 0; i -= 1) {
        let digit = Number.parseInt(digits[i] ?? '0', 10);
        if (shouldDouble) {
            digit *= 2;
            if (digit > 9) {
                digit -= 9;
            }
        }
        sum += digit;
        shouldDouble = !shouldDouble;
    }
    return sum % 10 === 0;
}
export function redactPii(text) {
    if (text.length === 0) {
        return text;
    }
    let result = text.replace(BEARER_REGEX, `Bearer ${REDACTED}`);
    result = result.replace(JWT_REGEX, REDACTED);
    result = result.replace(EMAIL_REGEX, REDACTED);
    result = result.replace(CREDIT_CARD_REGEX, (match) => looksLikeCreditCard(match) ? REDACTED : match);
    return result;
}
export function redactHeaders(headers) {
    const sanitized = {};
    for (const [name, value] of Object.entries(headers)) {
        if (SENSITIVE_HEADER_NAMES.has(name.toLowerCase())) {
            sanitized[name] = REDACTED;
        }
        else {
            sanitized[name] = redactPii(value);
        }
    }
    return sanitized;
}
export function redactUrl(rawUrl) {
    if (rawUrl.length === 0) {
        return rawUrl;
    }
    const isRelative = rawUrl.startsWith('/');
    try {
        const parsed = new URL(rawUrl, isRelative ? 'https://placeholder.invalid' : undefined);
        if (parsed.username || parsed.password) {
            parsed.username = REDACTED;
            parsed.password = REDACTED;
        }
        for (const key of Array.from(parsed.searchParams.keys())) {
            if (SENSITIVE_QUERY_PARAMS.has(key.toLowerCase())) {
                parsed.searchParams.set(key, REDACTED);
            }
        }
        if (isRelative) {
            return `${parsed.pathname}${parsed.search}${parsed.hash}`;
        }
        return parsed.toString();
    }
    catch {
        return redactPii(rawUrl.replace(/([?&](?:token|key|secret|password|code|auth|session)=)[^&#]*/gi, `$1${REDACTED}`));
    }
}
export function sanitizeAttributes(attrs) {
    const sanitized = {};
    for (const [key, value] of Object.entries(attrs)) {
        if (SENSITIVE_ATTR_KEYS.has(key.toLowerCase())) {
            sanitized[key] = REDACTED;
        }
        else if (typeof value === 'string') {
            sanitized[key] = redactPii(value);
        }
        else {
            sanitized[key] = value;
        }
    }
    return sanitized;
}
