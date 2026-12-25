export declare class RingBuffer<T> {
    private readonly items;
    private readonly maxCapacity;
    private head;
    private count;
    constructor(capacity: number);
    get capacity(): number;
    get size(): number;
    push(item: T): void;
    toArray(): T[];
    latest(limit: number): T[];
    clear(): void;
}
