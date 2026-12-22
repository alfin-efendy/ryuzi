// Ryuzi's own: runs in a workflow run's context before the body (ADR 0088). A repeated run must
// see the same values, so the clock and the random numbers are closed, and a body may run only the
// code it was given, so nothing compiles a string. The runner compiles the body itself.
(() => {
  'use strict';

  const CODE = 'A workflow script cannot compile code from a string.';
  const CLOCK =
    'A workflow script cannot read the clock: Date.now(), Date() and new Date() without an ' +
    'argument would give a resumed run other values. Add timestamps after the workflow ' +
    'returns, or pass them in through args.';
  const RANDOM =
    'A workflow script cannot call Math.random(): a resumed run would draw other numbers. For ' +
    'several independent samples, put the index of each in its agent label or prompt.';

  const Refused = EvalError;
  const Failure = Error;
  const construct = Reflect.construct;
  const define = Object.defineProperty;
  const prototypeOf = Object.getPrototypeOf;

  // eval, Function and the async, generator and async generator function constructors.
  const closed = (name) =>
    ({
      [name]: function () {
        throw new Refused(CODE);
      },
    })[name];
  globalThis.eval = closed('eval');
  const kinds = [
    ['Function', function () {}],
    ['AsyncFunction', async function () {}],
    ['GeneratorFunction', function* () {}],
    ['AsyncGeneratorFunction', async function* () {}],
  ];
  for (const [name, sample] of kinds) {
    const prototype = prototypeOf(sample);
    const constructor = closed(name);
    constructor.prototype = prototype;
    define(prototype, 'constructor', { value: constructor });
    if (name === 'Function') {
      globalThis.Function = constructor;
    }
  }

  Math.random = function random() {
    throw new Failure(RANDOM);
  };

  const RealDate = Date;
  const now = function now() {
    throw new Failure(CLOCK);
  };
  RealDate.now = now;
  const ShimDate = function Date(...values) {
    if (!new.target || values.length === 0) {
      throw new Failure(CLOCK);
    }
    return construct(RealDate, values, new.target);
  };
  ShimDate.now = now;
  ShimDate.parse = RealDate.parse;
  ShimDate.UTC = RealDate.UTC;
  ShimDate.prototype = RealDate.prototype;
  RealDate.prototype.constructor = ShimDate;
  Object.freeze(RealDate);
  globalThis.Date = ShimDate;

  // As the reference's context, without this hook into the engine's stack traces and without
  // jobs a script queues outside its promises, which belong to no chain of replay keys
  // (globals.js).
  delete Error.captureStackTrace;
  delete globalThis.queueMicrotask;
  delete globalThis.FinalizationRegistry;
})();
