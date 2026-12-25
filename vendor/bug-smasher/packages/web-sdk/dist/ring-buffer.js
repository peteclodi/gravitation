export class RingBuffer {
    items;
    maxCapacity;
    head = 0;
    count = 0;
    constructor(capacity) {
        if (!Number.isInteger(capacity) || capacity < 1) {
            throw new RangeError(`RingBuffer capacity must be a positive integer, received: ${capacity}`);
        }
        this.maxCapacity = capacity;
        this.items = new Array(capacity);
    }
    get capacity() {
        return this.maxCapacity;
    }
    get size() {
        return this.count;
    }
    push(item) {
        const writeIndex = (this.head + this.count) % this.maxCapacity;
        this.items[writeIndex] = item;
        if (this.count < this.maxCapacity) {
            this.count += 1;
        }
        else {
            this.head = (this.head + 1) % this.maxCapacity;
        }
    }
    toArray() {
        const result = [];
        for (let i = 0; i < this.count; i += 1) {
            const index = (this.head + i) % this.maxCapacity;
            const value = this.items[index];
            if (value !== undefined) {
                result.push(value);
            }
        }
        return result;
    }
    latest(limit) {
        if (!Number.isInteger(limit) || limit <= 0) {
            return [];
        }
        const entries = this.toArray();
        if (limit >= entries.length) {
            return entries;
        }
        return entries.slice(entries.length - limit);
    }
    clear() {
        this.items.fill(undefined);
        this.head = 0;
        this.count = 0;
    }
}
