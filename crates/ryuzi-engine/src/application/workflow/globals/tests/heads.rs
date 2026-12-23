//! What agent() takes as `sharedHeadLength` (fixtures/background/workflow-stagger-print.json,
//! v-invalid and v-edges; chunk-dy1shxyf.js, `!Number.isSafeInteger(_)||Number(_)<0`).

use super::*;
use crate::application::workflow::journal::key;

#[test]
fn a_shared_head_length_that_is_no_whole_number_of_0_or_more_rejects_the_call() {
    let recorder = Recorder::echoing();
    let values = "[-1, 1.5, '3', null, 2 ** 53, Infinity, NaN, true, [1], {}]";
    let body = format!(
        "const out = [];\n\
         for (const value of {values}) {{\n\
           try {{ await agent('refused', {{ sharedHeadLength: value }}); out.push('ran'); }}\n\
           catch (error) {{ out.push(error.message); }}\n\
         }}\n\
         for (const value of [0, 3, 2 ** 53 - 1, undefined]) {{\n\
           out.push(await agent('taken', {{ sharedHeadLength: value }}));\n\
         }}\n\
         return out;"
    );
    let out = returned(&recorder, &body);
    let out = out.as_array().unwrap();
    let (refused, taken) = out.split_at(10);
    for message in refused {
        let message = message.as_str().unwrap();
        assert!(message.contains("sharedHeadLength"), "{message}");
    }
    assert_eq!(taken, vec![json!("taken"); 4]);
    let prompts: Vec<String> = (recorder.agents().into_iter())
        .map(|call| call.prompt)
        .collect();
    assert_eq!(prompts, ["taken"; 4], "no refused call starts an agent");
}

/// A refused call is no link of the chain: the next call's key is the one it has alone.
#[test]
fn a_refused_shared_head_length_leaves_the_replay_chain_as_it_was() {
    let recorder = Recorder::echoing();
    returned(
        &recorder,
        "await agent('a', { sharedHeadLength: -1 }).catch(() => {});\n\
         return await agent('b');",
    );
    let keys: Vec<String> = recorder.keys().into_iter().map(|(_, key)| key).collect();
    assert_eq!(keys, [key("", "b", "{}")]);
}
