const objects = new Map();
let last = 0;

export function hold(object) {
  last += 1;
  objects.set(last, object);
  return last;
}

export const held = (id) => objects.get(id);

export function release(id) {
  const object = objects.get(id);
  objects.delete(id);
  object?.released?.();
}
