// A list that always gives the one with the least `all` first.

// The nearest one is always the first, and each one is before those at twice its place
export function push<T extends { all: number }>(heap: T[], it: T) {
  heap.push(it);
  for (let at = heap.length - 1; at > 0; ) {
    const up = (at - 1) >> 1;
    if (heap[up]!.all <= heap[at]!.all) break;
    [heap[up], heap[at]] = [heap[at]!, heap[up]!];
    at = up;
  }
}

export function pop<T extends { all: number }>(heap: T[]): T {
  const first = heap[0]!;
  const last = heap.pop()!;
  if (heap.length > 0) {
    heap[0] = last;
    for (let at = 0; ; ) {
      let least = at;
      for (const under of [2 * at + 1, 2 * at + 2]) if (under < heap.length && heap[under]!.all < heap[least]!.all) least = under;
      if (least === at) break;
      [heap[at], heap[least]] = [heap[least]!, heap[at]!];
      at = least;
    }
  }
  return first;
}
