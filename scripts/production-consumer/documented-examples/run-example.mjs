// Runs one JavaScript/TypeScript example as written. Usage: run-example.mjs <example.mjs>
import { pathToFileURL } from 'node:url';

import { RatahqClient } from '@ratahq/consumer-sdk';

// What an integrator already has in scope. Any other free name is a ReferenceError.
Object.assign(globalThis, {
  grantId: process.env.GRANT_ID,
  periodStart: 1700000000,
  periodEnd: 1800000000,
  occurredAt: 1798761000,
  expiresAt: 1830297600,
});

/** Reading a field the answer does not have throws instead of yielding `undefined`. */
function strict(value, path) {
  if (value === null || typeof value !== 'object') return value;
  return new Proxy(value, {
    get(target, name) {
      if (typeof name === 'string' && name !== 'then' && !(name in target)) {
        throw new Error(`the example reads ${path}.${name}, which the answer does not have`);
      }
      return strict(Reflect.get(target, name), `${path}.${String(name)}`);
    },
  });
}

for (const name of Object.getOwnPropertyNames(RatahqClient.prototype)) {
  const { value } = Object.getOwnPropertyDescriptor(RatahqClient.prototype, name);
  if (name === 'constructor' || typeof value !== 'function') continue;
  RatahqClient.prototype[name] = function call(...args) {
    const answer = value.apply(this, args);
    return answer instanceof Promise ? answer.then((body) => strict(body, name)) : answer;
  };
}

await import(pathToFileURL(process.argv[2]));
