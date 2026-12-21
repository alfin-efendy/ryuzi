// Ryuzi's own: the globals of a workflow script (chunk-dy1shxyf.js `Zs`, `dn`, `Qr` and `fs`),
// built on the private host functions of globals.rs. It runs once the body compiled and before
// the body runs. It takes those functions off the global object, so the body cannot reach
// them, and keeps its own copies of the built-ins it uses, so a body that replaces a built-in
// does not change what a global does.
(() => {
  'use strict';

  const Failure = Error;
  const WrongType = TypeError;
  const toText = String;
  const { isArray } = Array;
  const { stringify } = JSON;
  const { assign, create, defineProperty, freeze, keys } = Object;
  const { isSafeInteger } = Number;
  const { max, min } = Math;

  // The most items a helper takes, and a list the log writes out (chunk-w22kd6jb.js `Qg`).
  const ITEMS = 4096;
  // The longest delay of a timer; a longer one is cut to it (chunk-w22kd6jb.js `sAs`).
  const LONGEST = 2147483647;

  const host = create(null);
  for (const name of [
    'start', 'agent', 'workflow', 'log', 'phase', 'failed', 'spent', 'timer', 'release',
  ]) {
    host[name] = globalThis[`__ryuzi$${name}`];
    delete globalThis[`__ryuzi$${name}`];
  }
  const { total } = host.start();

  // A value as log(), phase() and agent() take it (chunk-t2cfn2f4.js `I8t`).
  const text = (value) =>
    value === null || (typeof value !== 'object' && typeof value !== 'function')
      ? toText(value)
      : `[${typeof value}]`;

  // What a failed slot reports of what it threw.
  const said = (reason) => {
    try {
      const message = reason !== null && typeof reason === 'object' ? reason.message : undefined;
      return typeof message === 'string' ? message : toText(reason);
    } catch {
      return `[${typeof reason}]`;
    }
  };

  // A copy of the list a helper was given (chunk-t2cfn2f4.js `gFi`).
  const listed = (list, helper) => {
    const length = list.length;
    if (typeof length !== 'number' || !isSafeInteger(length)) {
      throw new Failure(`${helper} could not read how long its list is.`);
    }
    if (length > ITEMS) {
      throw new Failure(`${helper} takes at most ${ITEMS} items, and this list has ${length}.`);
    }
    const copy = [];
    for (let index = 0; index < length; index++) {
      try {
        copy[index] = list[index];
      } catch {
        copy[index] = undefined;
      }
    }
    return copy;
  };

  // Starts every slot at once and waits until all of them settled (Promise.allSettled), then
  // gives their values in order. A slot that failed holds null and is reported.
  const together = async (helper, count, slot) => {
    const runs = [];
    for (let index = 0; index < count; index++) {
      runs[index] = (async () => {
        try {
          return { done: true, value: await slot(index) };
        } catch (error) {
          return { done: false, error };
        }
      })();
    }
    const ends = [];
    for (let index = 0; index < count; index++) {
      ends[index] = await runs[index];
    }
    const values = [];
    for (let index = 0; index < count; index++) {
      const end = ends[index];
      if (end.done) {
        values[index] = end.value;
      } else {
        values[index] = null;
        host.failed(helper, index, said(end.error));
      }
    }
    return values;
  };

  globalThis.agent = async function agent(prompt, opts) {
    return host.agent(text(prompt), opts);
  };

  globalThis.parallel = async function parallel(thunks) {
    // As in the reference, the caller goes on before the first slot starts.
    await undefined;
    if (!isArray(thunks)) {
      throw new WrongType('parallel() takes an array of functions.');
    }
    const thunked = listed(thunks, 'parallel()');
    if (thunked.length === 0) {
      return [];
    }
    for (let index = 0; index < thunked.length; index++) {
      if (typeof thunked[index] !== 'function') {
        throw new WrongType(
          'parallel() takes functions, not promises: give each slot as () => agent(...).',
        );
      }
    }
    return together('parallel', thunked.length, (index) => {
      const thunk = thunked[index];
      return thunk();
    });
  };

  globalThis.pipeline = async function pipeline(items, ...stages) {
    await undefined;
    if (!isArray(items)) {
      throw new WrongType('pipeline() takes an array of items as its first argument.');
    }
    const itemized = listed(items, 'pipeline()');
    const staged = listed(stages, 'pipeline()');
    if (itemized.length === 0) {
      return [];
    }
    for (let index = 0; index < staged.length; index++) {
      if (typeof staged[index] !== 'function') {
        throw new WrongType(
          'pipeline() takes a function for each stage: pipeline(items, item => ..., result => ...).',
        );
      }
    }
    return together('pipeline', itemized.length, async (index) => {
      const item = itemized[index];
      let value = await item;
      for (let step = 0; step < staged.length; step++) {
        if (value === null) {
          break;
        }
        const stage = staged[step];
        value = await stage(value, item, index);
      }
      return value;
    });
  };

  // A child workflow's run gets no workflow function (chunk-dy1shxyf.js `Mi`).
  globalThis.workflow =
    host.workflow === undefined
      ? async function workflow() {
          throw new Failure(
            'workflow() cannot run inside a child workflow: workflows nest one level deep. ' +
              "Start the inner workflow's agents from this one instead.",
          );
        }
      : async function workflow(nameOrRef, args) {
          let reference;
          if (typeof nameOrRef === 'string') {
            reference = { name: nameOrRef };
          } else if (
            nameOrRef !== null &&
            typeof nameOrRef === 'object' &&
            'scriptPath' in nameOrRef &&
            typeof nameOrRef.scriptPath === 'string'
          ) {
            reference = { scriptPath: nameOrRef.scriptPath };
          } else {
            throw new WrongType('workflow() takes the name of a workflow or { scriptPath }.');
          }
          const end = await host.workflow(reference, args === undefined ? {} : { args });
          if (end.threw !== undefined) {
            const error = new Failure(end.threw.message);
            if (end.threw.name !== error.name) {
              defineProperty(error, 'name', {
                value: end.threw.name,
                writable: true,
                configurable: true,
              });
            }
            throw error;
          }
          return end.returned;
        };

  globalThis.log = function log(message) {
    host.log(text(message));
  };

  globalThis.phase = function phase(title) {
    host.phase(text(title));
  };

  // The log's copy of a value (chunk-t2cfn2f4.js `_Fi`): its own enumerable data, without a
  // toJSON of its own, and no list longer than ITEMS.
  const tooLong = create(null);
  function plainly(key, value) {
    const original = this[key];
    if (original !== null && typeof original === 'object') {
      if (isArray(original)) {
        if (original.length > ITEMS) {
          throw tooLong;
        }
      } else if (typeof original.toJSON === 'function') {
        const copy = {};
        const names = keys(original);
        for (let index = 0; index < names.length; index++) {
          if (names[index] !== '__proto__') {
            copy[names[index]] = original[names[index]];
          }
        }
        return copy;
      }
    }
    return value;
  }

  // A value as a console method writes it (chunk-dy1shxyf.js `Qr`).
  const shown = (value) => {
    if (typeof value === 'string') {
      return value;
    }
    if (value === null || (typeof value !== 'object' && typeof value !== 'function')) {
      try {
        return stringify(value);
      } catch {
        return `[${typeof value}]`;
      }
    }
    let json;
    try {
      json = stringify(value, plainly);
    } catch (error) {
      return error === tooLong
        ? `[${typeof value}: a list of more than ${ITEMS} items is not written]`
        : `[${typeof value}]`;
    }
    if (json !== undefined && json !== '{}') {
      return json;
    }
    let own;
    try {
      own = toText(value);
    } catch {
      own = '<unprintable>';
    }
    return own === '[object Object]' || own === '<unprintable>'
      ? (json ?? `[${typeof value}]`)
      : own;
  };

  const writer = (prefix) =>
    function (...values) {
      let line = prefix;
      for (let index = 0; index < values.length; index++) {
        const part = shown(values[index]);
        line += (index === 0 ? '' : ' ') + (part === undefined ? '' : part);
      }
      host.log(line);
    };

  globalThis.console = assign(create(null), {
    log: writer(''),
    info: writer(''),
    debug: writer(''),
    error: writer('[error] '),
    warn: writer('[warn] '),
  });

  globalThis.budget = freeze({
    __proto__: null,
    total,
    spent: function spent() {
      return host.spent();
    },
    remaining: function remaining() {
      return total == null ? 1 / 0 : max(0, total - host.spent());
    },
  });

  // The script's timers (chunk-dy1shxyf.js `fs`): a callback runs once the host's clock reaches
  // its delay, unless it was cleared; what it throws is dropped.
  const timers = create(null);
  let last = 0;

  globalThis.setTimeout = function setTimeout(callback, delay) {
    const wanted =
      typeof delay === 'number' ? delay : typeof delay === 'string' ? +delay || 0 : 0;
    const id = ++last;
    timers[id] = callback;
    (async () => {
      await host.timer(id, wanted >= 0 ? min(wanted, LONGEST) : 1);
      if (!(id in timers)) {
        return;
      }
      const due = timers[id];
      delete timers[id];
      host.release(id);
      try {
        due();
      } catch {}
    })();
    return id;
  };

  globalThis.clearTimeout = function clearTimeout(id) {
    if (typeof id !== 'number' && typeof id !== 'string') {
      return;
    }
    const key = typeof id === 'number' ? id : +id;
    if (key in timers) {
      delete timers[key];
      host.release(key);
    }
  };
})();
