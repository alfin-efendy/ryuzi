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
  const { assign, create, defineProperty, freeze, hasOwn, keys, setPrototypeOf } = Object;
  const { getOwnPropertyDescriptor, getPrototypeOf } = Object;
  const Seen = WeakMap;
  const get = Function.prototype.call.bind(Seen.prototype.get);
  const put = Function.prototype.call.bind(Seen.prototype.set);
  const { max, min } = Math;
  const { isSafeInteger } = Number;
  const { apply } = Reflect;
  const order = Function.prototype.call.bind(Array.prototype.sort);

  // The longest delay of a timer; a longer one is cut to it (chunk-w22kd6jb.js `sAs`).
  const LONGEST = 2147483647;

  const host = create(null);
  for (const name of [
    'start', 'turn', 'count', 'admit', 'agent', 'resolve', 'workflow', 'discard',
    'log', 'phase', 'failed', 'spent', 'timer', 'release', 'key', 'link', 'share', 'unshare',
    'replaced',
  ]) {
    host[name] = globalThis[`__ryuzi$${name}`];
    delete globalThis[`__ryuzi$${name}`];
  }
  const { total, items: ITEMS, chain: CALLERS, ignoresModel: IGNORES_MODEL } = host.start();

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

  // The chain of replay keys an agent() call extends: the run's, or that of the parallel() or
  // pipeline() slot the code runs in, across the slot's awaits. The comparator keeps it in an
  // AsyncLocalStorage (chunk-dy1shxyf.js `eo` and `go`). QuickJS has none, so each job that goes
  // on with a script's code has another right before it that enters the chain the code waited in:
  // `follow` subscribes that one to the promise just before the engine subscribes the code. The
  // engine reads `constructor` of a promise an await or then() subscribes to, which is where the
  // accessor below follows it; the runner tells of the promises an await makes for a value that
  // is no promise, and of those then() makes, whose parent the code waits for.
  //
  // A chain is its last key, `prev`. While child workflows extend it too, which run on threads of
  // their own, the host keeps that key under the number `shared`; a child's run starts in its
  // caller's chain.
  const chained = (prev, shared) => {
    const chain = {
      __proto__: null, prev, shared, children: 0, enter() { current = chain; },
    };
    return chain;
  };
  const held = (chain) => chain.shared ?? chain.prev;
  let current = chained('', CALLERS);
  const Native = Promise;
  const subscribe = Native.prototype.then;
  // The chain each promise was made in, for the job that runs a thenable's own then().
  const chains = new Seen();
  // What `follow` has then() make in the place of a promise, which nothing would wait for.
  const nothing = () => {};
  const unwaited = {
    __proto__: null,
    [Symbol.species]: function (start) { start(nothing, nothing); },
  };
  let following = false;
  const follow = (promise) => {
    following = true;
    try {
      // then() makes its result with `constructor`: another than Promise's is the script's own
      // code, which must not run here.
      const foreign = promise.constructor !== unwaited;
      if (foreign) {
        if (hasOwn(promise, 'constructor')) return;
        defineProperty(promise, 'constructor', {
          __proto__: null, value: unwaited, configurable: true,
        });
      }
      apply(subscribe, promise, [current.enter, current.enter]);
      if (foreign) delete promise.constructor;
    } catch {
      // Not a promise: Promise.prototype itself, or an object that inherits from it.
    } finally {
      following = false;
    }
  };
  defineProperty(Native.prototype, 'constructor', {
    __proto__: null,
    get() {
      if (following) return unwaited;
      follow(this);
      return Native;
    },
    enumerable: false,
    configurable: false,
  });
  const watch = (promise, parent, runs) => {
    if (runs) {
      current = get(chains, promise) ?? current;
    } else if (!following) {
      put(chains, promise, current);
      follow(parent ?? promise);
    }
  };

  // What parallel() and pipeline() do to the caller's chain (chunk-dy1shxyf.js `ho`): it goes on
  // from a fork at once, each slot starts a chain of its own, and the caller's takes in the last
  // key of each once all of them ended.
  const fork = (helper) => {
    const parent = current;
    const forked = host.link(held(parent), helper, 'fork');
    const base = forked.from;
    parent.prev = forked.to;
    const slots = setPrototypeOf([], null);
    return {
      __proto__: null,
      slot(index) {
        return (slots[index] = chained(host.link(base, helper, index).to));
      },
      join() {
        const ends = setPrototypeOf([], null);
        for (let index = 0; index < slots.length; index++) {
          ends[index] = held(slots[index]);
        }
        parent.prev = host.link(held(parent), helper, ends).to;
      },
    };
  };

  // The options of a call its key covers, written so that neither the order of an object's
  // members nor that of a tool list changes it (chunk-dy1shxyf.js `Ki` and `vs`): a tool list is
  // sorted, names a tool once and counts as none when empty. A `model` the run ignores is not
  // covered.
  const KEYED = [
    'agentType', 'bashCommandClamp', 'disallowedTools', 'effort', 'isolation', 'model', 'schema',
  ];
  const sorted = (value) => {
    if (value === null || typeof value !== 'object') return value;
    if (isArray(value)) {
      const list = setPrototypeOf([], null);
      for (let index = 0; index < value.length; index++) list[index] = sorted(value[index]);
      return list;
    }
    const members = create(null);
    const names = order(keys(value));
    for (let index = 0; index < names.length; index++) {
      members[names[index]] = sorted(value[names[index]]);
    }
    return members;
  };
  const once = (list) => {
    const inOrder = [];
    for (let index = 0; index < list.length; index++) inOrder[index] = list[index];
    order(inOrder);
    const names = setPrototypeOf([], null);
    for (let index = 0; index < inOrder.length; index++) {
      if (index === 0 || inOrder[index] !== inOrder[index - 1]) names[names.length] = inOrder[index];
    }
    return names.length === 0 ? undefined : names;
  };
  const keyed = (options) => {
    const covered = create(null);
    if (options !== null && typeof options === 'object') {
      for (let index = 0; index < KEYED.length; index++) {
        const name = KEYED[index];
        if (name === 'model' && IGNORES_MODEL) continue;
        let value = options[name];
        if ((name === 'disallowedTools' || name === 'bashCommandClamp') && isArray(value)) {
          value = once(value);
        }
        if (value !== undefined) covered[name] = sorted(value);
      }
    }
    return stringify(covered);
  };

  // A copy of the list a helper was given (chunk-t2cfn2f4.js `gFi`).
  const listed = (list, helper) => {
    const length = host.count(helper, list.length);
    const copy = setPrototypeOf([], null);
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
  const together = async (helper, split, count, slot) => {
    const runs = create(null);
    const caller = current;
    for (let index = 0; index < count; index++) {
      current = split.slot(index);
      runs[index] = (async () => {
        try {
          return { __proto__: null, done: true, value: await slot(index) };
        } catch (error) {
          return { __proto__: null, done: false, error };
        }
      })();
    }
    current = caller;
    const ends = create(null);
    for (let index = 0; index < count; index++) {
      ends[index] = await runs[index];
    }
    split.join();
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

  // The options of agent() that narrow its agent are taken as plain data alone: an own,
  // enumerable value, no object for the two names and an array for the two lists
  // (chunk-dy1shxyf.js `bs`). The name of the first option that is not, else undefined.
  const NARROWING = ['agentType', 'bashCommandClamp', 'disallowedTools', 'isolation'];
  const unreadable = (opts) => {
    if (opts === null || (typeof opts !== 'object' && typeof opts !== 'function')) {
      return undefined;
    }
    const taken = create(null);
    for (let from = opts; from !== null; from = getPrototypeOf(from)) {
      for (let at = 0; at < NARROWING.length; at++) {
        const key = NARROWING[at];
        const held = taken[key];
        if ((typeof held === 'string' || isArray(held)) && held.length > 0) continue;
        const found = getOwnPropertyDescriptor(from, key);
        if (found === undefined) continue;
        if (from !== opts || !found.enumerable || !hasOwn(found, 'value')) return key;
        const { value } = found;
        const object = value !== null && (typeof value === 'object' || typeof value === 'function');
        if (object && (key === 'agentType' || key === 'isolation' || !isArray(value))) return key;
        taken[key] = value;
      }
    }
    return undefined;
  };

  // A promise returned from an async function is resolved through its `then`, which the body
  // may have replaced; awaiting the host's promise first does not read it.
  globalThis.agent = async function agent(prompt, opts) {
    const unread = unreadable(opts);
    if (unread !== undefined) {
      // The first sentence as recorded; what follows is Ryuzi's own.
      throw new Failure(
        `agent() could not read opts.${unread} as plain data, so the agent was not started. `
          + 'Give the options as a plain object: agentType and isolation as strings, '
          + 'disallowedTools and bashCommandClamp as arrays of strings, none of them behind a '
          + 'getter, inherited or non-enumerable.',
      );
    }
    const words = text(prompt);
    const options = plainly(opts, new Seen(), 'agent');
    // A call refused here is not keyed: no later key holds it (workflow-journal-print.json, keys).
    host.admit(options);
    // Refused before the call is keyed, as the reference refuses it (chunk-dy1shxyf.js, `_`).
    const head = options?.sharedHeadLength;
    if (head !== undefined && !(isSafeInteger(head) && head >= 0)) {
      throw new Failure(
        'agent() did not start an agent: opts.sharedHeadLength takes a whole number of ' +
          'characters, 0 or more, such as head.length. Pass that, or leave the option out.',
      );
    }
    const chain = current;
    const key = host.key(held(chain), words, keyed(options));
    chain.prev = key;
    const answer = host.agent(words, options);
    // A resumed run keys what follows a result that took another's place apart from it: at the
    // call for a saved result, at the answer for a new one (chunk-dy1shxyf.js `rn`).
    const goOn = () => {
      const next = host.replaced(held(chain), key);
      if (next !== undefined) chain.prev = next;
    };
    goOn();
    const value = await answer;
    goOn();
    return value;
  };

  globalThis.parallel = async function parallel(thunks) {
    // The chain forks at the call, also for a list the helper then refuses or finds empty.
    const split = fork('parallel');
    // As in the reference, the caller goes on before the first slot starts.
    await host.turn();
    if (!isArray(thunks)) {
      throw new WrongType('parallel() takes an array of functions.');
    }
    const thunked = listed(thunks, 'parallel');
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
    return await together('parallel', split, thunked.length, (index) => {
      const thunk = thunked[index];
      return thunk();
    });
  };

  globalThis.pipeline = async function pipeline(items, ...stages) {
    const split = fork('pipeline');
    await host.turn();
    if (!isArray(items)) {
      throw new WrongType('pipeline() takes an array of items as its first argument.');
    }
    const itemized = listed(items, 'pipeline');
    const staged = listed(stages, 'pipeline');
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
    return await together('pipeline', split, itemized.length, async (index) => {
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
          const chain = current;
          let reference;
          if (typeof nameOrRef === 'string') {
            reference = { __proto__: null, name: nameOrRef };
          } else {
            const path = plainly(nameOrRef, new Seen(), 'workflow')?.scriptPath;
            if (typeof path !== 'string') {
              throw new WrongType('workflow() takes the name of a workflow or { scriptPath }.');
            }
            reference = { __proto__: null, scriptPath: path };
          }
          const id = await host.resolve(reference);
          let end;
          let sharing = false;
          try {
            let pending;
            try {
              chain.shared = host.share(id, held(chain));
              chain.children++;
              sharing = true;
              pending = host.workflow(id, {
                __proto__: null,
                args: plainly(args, new Seen(), 'workflow'),
              });
            } catch (error) {
              // A JSON conversion error before dispatch leaves the lookup unclaimed.
              host.discard(id);
              throw error;
            }
            end = await pending;
          } finally {
            if (sharing && --chain.children === 0) {
              chain.prev = host.unshare(chain.shared);
              chain.shared = undefined;
            }
          }
          // The answer's own members only: the body may have added others to Object.prototype.
          if (hasOwn(end, 'threw')) {
            const error = new Failure(end.threw.message);
            if (end.threw.name !== error.name) {
              defineProperty(error, 'name', {
                __proto__: null,
                value: end.threw.name,
                writable: true,
                configurable: true,
              });
            }
            throw error;
          }
          return hasOwn(end, 'returned') ? end.returned : undefined;
        };

  globalThis.log = function log(message) {
    host.log(text(message));
  };

  globalThis.phase = function phase(title) {
    host.phase(text(title));
  };

  // Copy the enumerable data before formatting it (chunk-t2cfn2f4.js `_Fi`). A stringify
  // replacer would run after toJSON and read each property a second time.
  const tooLong = create(null);
  function plainly(value, seen, caller) {
    if (typeof value === 'function') return undefined;
    if (value === null || typeof value !== 'object') return value;
    const found = get(seen, value);
    if (found !== undefined) return found;
    const list = isArray(value);
    const copy = list ? setPrototypeOf([], null) : create(null);
    put(seen, value, copy);
    const names = list ? undefined : keys(value);
    // A list's length is read and made a number once: a proxy may answer each read otherwise.
    const length = list ? +value.length : names.length;
    if (list && length > ITEMS) {
      if (caller) host.count(caller, length);
      throw tooLong;
    }
    for (let index = 0; index < length; index++) {
      const key = list ? index : names[index];
      if (key === '__proto__') continue;
      let item;
      try {
        item = value[key];
      } catch (error) {
        if (caller) throw error;
        if (list) copy[index] = undefined;
        continue;
      }
      copy[key] = plainly(item, seen, caller);
    }
    return copy;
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
      json = stringify(plainly(value, new Seen()));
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
    // A timer the host did not take throws here, before the script holds its id.
    const set = host.timer(id, wanted >= 0 ? min(wanted, LONGEST) : 1);
    timers[id] = callback;
    (async () => {
      await set;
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

  return watch;
})();
