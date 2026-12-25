export declare function redactPii(text: string): string;
export declare function redactHeaders(headers: Record<string, string>): Record<string, string>;
export declare function redactUrl(rawUrl: string): string;
export declare function sanitizeAttributes<T extends Record<string, string | number | boolean | null>>(attrs: T): Record<string, string | number | boolean | null>;
