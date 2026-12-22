//! The replay key each agent() call of a run carries (chunk-dy1shxyf.js `Ws`, `Ki`, `mr` and
//! `ho`; fixtures/background/workflow-journal-print.json): what of a call its key covers, the
//! recorded keys of the recorded scripts, and the chain that follows a script's awaits, so that
//! the key does not depend on the order calls end in.

use super::*;
use crate::application::workflow::journal::{key, link, Entry, Link, Replay};

fn recorded(name: &str) -> Value {
    let recorded: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/background/workflow-journal-print.json"
    ))
    .unwrap();
    let cases = recorded["cases"].as_array().unwrap();
    cases
        .iter()
        .find(|case| case["case"] == name)
        .unwrap()
        .clone()
}

/// The recorded script's body after its `meta` line and its wait on a timer.
fn body(case: &Value) -> String {
    let script = case["script"].as_str().unwrap();
    let (_, body) = script.split_once('\n').unwrap();
    let lead = "await new Promise((done) => setTimeout(done, 1500));\n";
    body.strip_prefix(lead).unwrap().to_owned()
}

/// The keys of the recorded calls, in the order the journal first names each, with the label it
/// names it by (a call that failed before it started has none).
fn recorded_keys(case: &Value) -> Vec<(String, String)> {
    let mut keys: Vec<(String, String)> = Vec::new();
    for entry in case["expect"]["journal"].as_array().unwrap() {
        let Some(key) = entry["key"].as_str() else {
            continue;
        };
        if !keys.iter().any(|(_, seen)| seen == key) {
            let label = entry["label"].as_str().unwrap_or_default();
            keys.push((label.to_owned(), key.to_owned()));
        }
    }
    keys
}

/// Every call of the recorded `keys` script gets the recorded key, whatever its options: the
/// keys are chained, so each one also holds those before it. The two calls the comparator
/// refuses for their bashCommandClamp entries before it keys them are left out of the script:
/// Ryuzi does not refuse them yet (ticket 49).
#[test]
fn the_recorded_calls_get_the_recorded_keys() {
    let case = recorded("keys");
    let body: String = body(&case)
        .lines()
        .filter(|line| !line.contains("bashCommandClamp: ['git status'"))
        .filter(|line| !line.contains("label: 'k10'"))
        .collect::<Vec<_>>()
        .join("\n");
    let recorder = Recorder::echoing();
    let mut run = Run::launch(&recorder, &body, None, TEST, Stop::default());
    run.returned();
    let mut keys: Vec<String> = recorder.keys().into_iter().map(|(_, key)| key).collect();
    // The comparator refuses k16's remote isolation after it keyed the call: its journal holds
    // no entry of it, and the next call's key holds it.
    let remote = recorder
        .agents()
        .iter()
        .position(|call| call.options.as_ref().is_some_and(|o| o["label"] == "k16"))
        .unwrap();
    keys.remove(remote);
    let expected: Vec<String> = recorded_keys(&case).into_iter().map(|(_, k)| k).collect();
    assert_eq!(keys, expected);
}

/// The recorded `chain` script, with parallel() in a pipeline() stage and calls between a fork
/// and its join, gets the recorded keys.
#[test]
fn the_recorded_chain_script_gets_the_recorded_keys() {
    let case = recorded("chain");
    let recorder = Recorder::echoing();
    returned(&recorder, &body(&case));
    let mut keys = recorder.keys();
    keys.sort();
    let mut expected = recorded_keys(&case);
    expected.sort();
    assert_eq!(keys, expected);
}

/// The key of one call of `agent(<arguments>)` alone in a run.
fn alone(arguments: &str) -> String {
    let recorder = Recorder::echoing();
    returned(&recorder, &format!("return await agent({arguments});"));
    recorder.keys().pop().unwrap().1
}

#[test]
fn each_option_of_the_key_changes_it_and_a_changed_prompt_does_too() {
    let plain = alone("'p'");
    assert_eq!(plain, key("", "p", "{}"));
    let changed = [
        alone("'q'"),
        alone("'p', { schema: { type: 'object' } }"),
        alone("'p', { model: 'haiku' }"),
        alone("'p', { effort: 'low' }"),
        alone("'p', { isolation: 'worktree' }"),
        alone("'p', { agentType: 'Explore' }"),
        alone("'p', { disallowedTools: ['Write'] }"),
        alone("'p', { bashCommandClamp: ['Bash(ls)'] }"),
    ];
    let mut all: Vec<&String> = changed.iter().chain([&plain]).collect();
    all.sort();
    all.dedup();
    assert_eq!(all.len(), changed.len() + 1, "{changed:?}");
    assert_eq!(changed[1], key("", "p", r#"{"schema":{"type":"object"}}"#));
}

/// The label, the phase, the stall time and members the key does not name leave it as it is; so
/// do the order of an object's keys and of a tool list, and a tool named twice or an empty list.
#[test]
fn labels_other_options_and_the_order_of_keys_and_tools_leave_the_key() {
    let plain = alone("'p'");
    for same in [
        "'p', { label: 'named', phase: 'Read', stallMs: 9000, extra: { a: 1 } }",
        "'p', { model: undefined, effort: () => 1 }",
        "'p', { disallowedTools: [], bashCommandClamp: [] }",
        "'p', {}",
        "'p', 'no options'",
    ] {
        assert_eq!(alone(same), plain, "{same}");
    }
    assert_eq!(
        alone("'p', { effort: 'low', model: 'haiku', schema: { b: { d: 1, c: 2 }, a: [3] } }"),
        alone("'p', { schema: { a: [3], b: { c: 2, d: 1 } }, model: 'haiku', effort: 'low' }"),
    );
    assert_eq!(
        alone("'p', { disallowedTools: ['Write', 'Edit', 'Write'] }"),
        alone("'p', { disallowedTools: ['Edit', 'Write'] }"),
    );
    assert_eq!(
        alone("'p', { schema: { list: [2, 1] } }"),
        key("", "p", r#"{"schema":{"list":[2,1]}}"#),
    );
}

/// A `model` option the run ignores is no part of a key, in the run's own calls and in a child
/// workflow's, whose calls are the run's (chunk-dy1shxyf.js: the child's `agent` calls the run's,
/// which takes the option out before it keys the call).
#[test]
fn a_model_option_the_run_ignores_is_left_out_of_every_key() {
    let recorder = Arc::new(Recorder {
        echo: true,
        ignores_model: true,
        ..Recorder::default()
    });
    let recorder = recorder.child(
        Reference::Name("inner".into()),
        "inner",
        "return await agent('q', { model: 'haiku' });",
    );
    returned(
        &recorder,
        "await agent('p', { model: 'haiku', effort: 'low' });
         return await workflow('inner');",
    );
    let first = key("", "p", r#"{"effort":"low"}"#);
    let second = key(&first, "q", "{}");
    assert_eq!(
        recorder.keys(),
        [("p".to_owned(), first), ("q".to_owned(), second)]
    );
}

/// Each key by its call's prompt, of a run of `body` whose agents are answered in the order of
/// `answers`.
fn keys_answered(body: &str, answers: &[&str]) -> Vec<(String, String)> {
    let recorder = Recorder::new();
    let mut run = Run::start(&recorder, body);
    for prompt in answers {
        recorder.answer(prompt).value(Some(json!(prompt)));
    }
    run.returned();
    let mut keys = recorder.keys();
    keys.sort();
    keys
}

/// The calls of a parallel() slot and of a pipeline() item extend that slot's own chain, across
/// its awaits and stages, so a call's key is the same in whatever order its siblings end; the
/// call after the helpers extends the joined chain.
#[test]
fn a_key_does_not_depend_on_the_order_the_calls_end_in() {
    let body = "await parallel(['a', 'b'].map((x) => async () => {
                  await agent(x + '1');
                  return await agent(x + '2');
                }));
                await pipeline(['c', 'd'], (x) => agent(x + '1'), (r, x) => agent(x + '2'));
                return await agent('after');";
    let forward = keys_answered(
        body,
        &["a1", "a2", "b1", "b2", "c1", "c2", "d1", "d2", "after"],
    );
    let backward = keys_answered(
        body,
        &["b1", "a1", "b2", "a2", "d1", "c1", "d2", "c2", "after"],
    );
    assert_eq!(forward, backward);
    let slot = |root: &str, helper: &str, index: u64, one: &str, two: &str| {
        let first = key(&link(root, helper, Link::Slot(index)), one, "{}");
        let second = key(&first, two, "{}");
        [first, second]
    };
    let [a1, a2] = slot("", "parallel", 0, "a1", "a2");
    let [b1, b2] = slot("", "parallel", 1, "b1", "b2");
    let parallel = link(
        &link("", "parallel", Link::Fork),
        "parallel",
        Link::Join(&[a2.clone(), b2.clone()]),
    );
    let [c1, c2] = slot(&parallel, "pipeline", 0, "c1", "c2");
    let [d1, d2] = slot(&parallel, "pipeline", 1, "d1", "d2");
    let joined = link(
        &link(&parallel, "pipeline", Link::Fork),
        "pipeline",
        Link::Join(&[c2.clone(), d2.clone()]),
    );
    let after = key(&joined, "after", "{}");
    let expected = [
        ("a1", a1),
        ("a2", a2),
        ("after", after),
        ("b1", b1),
        ("b2", b2),
        ("c1", c1),
        ("c2", c2),
        ("d1", d1),
        ("d2", d2),
    ];
    assert_eq!(
        forward,
        expected.map(|(prompt, key)| (prompt.to_owned(), key))
    );
}

/// A slot's chain follows what the slot awaits or subscribes to, as the comparator's async
/// context does (`ho`): an async function, a resolved promise, then(), catch(), finally(),
/// Promise.all, a timer, a promise that rejects and a thenable that rejects or throws. Every slot
/// here waits before it calls, while its siblings run.
#[test]
fn a_slots_chain_follows_its_awaits_thens_and_timers() {
    let body = "const nothing = async () => 'nothing';
                const fails = async () => { throw new Error('fails'); };
                return await parallel([
                  async () => { await nothing(); return agent('p0'); },
                  async () => { await Promise.resolve(); return agent('p1'); },
                  () => nothing().then(() => agent('p2')),
                  async () => {
                    await Promise.all([nothing(), nothing()]);
                    return agent('p3');
                  },
                  async () => {
                    await new Promise((done) => setTimeout(done, 0));
                    return agent('p4');
                  },
                  async () => { try { await fails(); } catch {} return agent('p5'); },
                  () => fails().catch(() => agent('p6')).finally(() => agent('p7')),
                  async () => { await (async () => { await nothing(); })(); return agent('p8'); },
                  async () => { try { await { then(_, no) { no(1); } }; } catch {} return agent('p9'); },
                  async () => {
                    try { await { get then() { throw new Error('then'); } }; } catch {}
                    return agent('p10');
                  },
                ]);";
    let recorder = Recorder::echoing();
    let mut run = Run::start(&recorder, body);
    recorder.wait("the timer's call", |state| {
        let agents = state.seen.iter();
        let agents = agents.filter(|seen| matches!(seen, Seen::Agent(_)));
        (agents.count() == 10).then_some(())
    });
    run.clock.advance(ms(0));
    run.returned();
    let mut keys = recorder.keys();
    keys.sort();
    let start = |index| link("", "parallel", Link::Slot(index));
    let mut expected: Vec<(String, String)> = [0, 1, 2, 3, 4, 5, 6, 8, 9, 10]
        .into_iter()
        .zip(0..)
        .map(|(prompt, slot)| {
            let prompt = format!("p{prompt}");
            let key = key(&start(slot), &prompt, "{}");
            (prompt, key)
        })
        .collect();
    let p6 = key(&start(6), "p6", "{}");
    expected.push(("p7".into(), key(&p6, "p7", "{}")));
    expected.sort();
    assert_eq!(keys, expected);
}

/// The recorded `awaits` script: a slot's call extends the slot's own chain whatever the slot
/// waited on before it (a value that is no promise, a thenable, Promise.all, race and
/// allSettled, a subclass of Promise, async iteration, a timer), also from inside a thenable's
/// own then(); code that goes on after an await runs in the recorded order.
#[test]
fn a_slots_chain_follows_every_recorded_kind_of_wait() {
    let case = recorded("awaits");
    let recorder = Recorder::echoing();
    let mut run = Run::start(&recorder, &body(&case));
    // Two slots wait on a timer of 20 ms; every other call is made before it fires.
    recorder.wait("the calls that wait on no timer", |state| {
        let agents = state.seen.iter();
        let agents = agents.filter(|seen| matches!(seen, Seen::Agent(_)));
        (agents.count() == 18).then_some(())
    });
    run.clock.advance(ms(20));
    let value = run.returned();
    let mut keys = recorder.keys();
    keys.sort();
    let mut expected = recorded_keys(&case);
    expected.sort();
    assert_eq!(keys, expected);
    let result = &case["expect"]["snapshot"]["result"];
    assert_eq!(value["order"], result["order"]);
}

/// What `Promise` looks like to a script is what the comparator's shows, but for what a script
/// may still replace there: the comparator froze Promise and its prototype (ADR 0088).
#[test]
fn promise_looks_to_a_script_as_recorded() {
    let case = recorded("awaits");
    let recorder = Recorder::echoing();
    let body = body(&case);
    let (_, facts) = body.split_once("const p = nothing();").unwrap();
    let body = format!(
        "class Mine extends Promise {{}}
         const nothing = async () => {{}};
         const slots = [], after = '', order = [];
         const p = nothing();{facts}"
    );
    let mut found = returned(&recorder, &body)["facts"].take();
    let mut expected = case["expect"]["snapshot"]["result"]["facts"].clone();
    for (fact, own) in [
        ("setThen", json!("set")),
        ("setOwnThen", json!("set")),
        ("frozen", json!(false)),
    ] {
        assert_eq!(found[fact].take(), own, "{fact}");
        expected[fact].take();
    }
    assert_eq!(found, expected);
}

/// Following a slot's chain runs no code of the script: a subclass's constructor runs once for
/// `new`, once for the promise its then() makes and once for the then() an await calls on it, as
/// the language has it, and leaves nothing on the promise.
#[test]
fn following_a_chain_runs_no_constructor_of_the_script() {
    let recorder = Recorder::echoing();
    let value = returned(
        &recorder,
        "let made = 0;
         class Mine extends Promise {
           constructor(start) { super(start); made++; }
         }
         const mine = new Mine((done) => done(1));
         const next = mine.then((n) => n + 1);
         const before = made;
         const two = await next;
         return [before, two, made, next instanceof Mine, Reflect.ownKeys(mine), Reflect.ownKeys(next)];",
    );
    assert_eq!(value, json!([2, 2, 3, true, [], []]));
}

/// Which calls of a run of `later` get a saved result from the journal of a run of `earlier`
/// whose agents all answered, in the order of its calls.
fn given_again(earlier: &str, later: &str) -> Vec<bool> {
    let keys = |body: &str| {
        let recorder = Recorder::echoing();
        returned(&recorder, body);
        recorder.keys()
    };
    let mut journal = String::new();
    for (prompt, key) in keys(earlier) {
        let (key, result) = (key.as_str(), json!(prompt));
        for entry in [
            Entry::Started {
                key,
                agent: "a1",
                label: &prompt,
                phase: None,
            },
            Entry::Result {
                key,
                agent: "a1",
                result: &result,
                tools: &[],
                session: "s1",
            },
        ] {
            journal += &(entry.line() + "\n");
        }
    }
    let mut replay = Replay::read(&journal);
    (keys(later).iter())
        .map(|(prompt, key)| {
            let hit = replay.hit(key);
            assert!(
                hit.is_none_or(|result| result == prompt),
                "{prompt}: {hit:?}"
            );
            hit.is_some()
        })
        .collect()
}

/// A later run of the same script takes every saved result, also when only a label, the order of
/// an option's members or code between the calls changed. A changed prompt, option or schema, a
/// changed order and an added or removed call end the reuse there: that call and all after it run
/// anew (read from source: chunk-dy1shxyf.js, the use `agent()` makes of `yKs`; unmeasured).
#[test]
fn a_later_run_takes_saved_results_up_to_the_first_changed_call() {
    let script = "await agent('one');
                  await agent('two', { model: 'haiku', schema: { a: 1, b: [2, 3] }, label: 'x' });
                  await parallel([() => agent('three'), () => agent('four')]);
                  return await agent('five');";
    let changed = |from: &str, to: &str| {
        assert!(script.contains(from), "{from}");
        given_again(script, &script.replace(from, to))
    };
    let all = vec![true; 5];
    assert_eq!(given_again(script, script), all);
    assert_eq!(changed("label: 'x'", "label: 'y', phase: 'Late'"), all);
    assert_eq!(changed("{ a: 1, b: [2, 3] }", "{ b: [2, 3], a: 1 }"), all);
    assert_eq!(
        changed("return await", "log('more'); await 1; return await"),
        all
    );
    let up_to = |hits: usize, calls: usize| (0..calls).map(|call| call < hits).collect::<Vec<_>>();
    assert_eq!(changed("'two'", "'2'"), up_to(1, 5));
    assert_eq!(changed("'haiku'", "'sonnet'"), up_to(1, 5));
    assert_eq!(changed("model: 'haiku', ", ""), up_to(1, 5));
    assert_eq!(changed("[2, 3]", "[3, 2]"), up_to(1, 5));
    assert_eq!(
        changed(
            "agent('three'), () => agent('four')",
            "agent('four'), () => agent('three')"
        ),
        up_to(2, 5)
    );
    assert_eq!(changed("'three'", "'3'"), up_to(2, 5));
    assert_eq!(
        changed("return await", "await agent('added'); return await"),
        up_to(4, 6)
    );
    assert_eq!(changed("await agent('one');", ""), up_to(0, 4));
    assert_eq!(
        changed(
            "parallel([() => agent('three'), () => agent('four')])",
            "agent('three')"
        ),
        up_to(2, 4)
    );
}

/// The recorded `child` script: a child workflow's calls extend the chain its workflow() was
/// called in, the caller's or a slot's, and the call after it goes on from there. So two runs of
/// one child with the same prompts have keys of their own.
#[test]
fn a_childs_calls_extend_the_chain_it_was_called_in() {
    let case = recorded("child");
    let file = &case["files"][0]["text"];
    let (_, inner) = file.as_str().unwrap().split_once('\n').unwrap();
    let reference = Reference::Name("journal-inner".into());
    let recorder = Recorder::echoing().child(reference, "journal-inner", inner);
    returned(&recorder, &body(&case));
    let sorted = |mut keys: Vec<(String, String)>| {
        keys.sort();
        keys
    };
    assert_eq!(sorted(recorder.keys()), sorted(recorded_keys(&case)));
}

/// Children that run at once in one chain take turns on it, as the caller's own calls do beside
/// them: no two of their calls get the same key.
#[test]
fn children_at_once_in_one_chain_share_no_key() {
    let reference = Reference::Name("inner".into());
    let inner = "await agent('p'); await parallel([() => agent('p'), () => agent('p')]);
                 return await agent('p');";
    let recorder = Recorder::echoing().child(reference, "inner", inner);
    let mut run = Run::launch(
        &recorder,
        "const children = Array.from({ length: 8 }, () => workflow('inner'));
         for (let n = 0; n < 8; n++) await agent('p');
         await Promise.all(children);
         return await agent('p');",
        None,
        BOUNDS,
        Stop::default(),
    );
    run.returned();
    let mut keys: Vec<String> = recorder.keys().into_iter().map(|(_, key)| key).collect();
    assert_eq!(keys.len(), 8 * 4 + 9);
    keys.sort();
    keys.dedup();
    assert_eq!(keys.len(), 8 * 4 + 9);
}
