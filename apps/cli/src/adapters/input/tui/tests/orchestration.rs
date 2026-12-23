//! The `ultracode` keyword in prompts the shell sends other than one at a time (F12 R70). The text
//! the Model is sent is Ryuzi's own (ADR 0079), compared by its fact: this Turn is to use the
//! Workflow tool.
use super::*;

const KEYWORD: &str = "ultracode: list the files.";

/// Whether `messages` hold the text that opts a Turn into the Workflow tool.
pub(super) fn opted_in(messages: &[Message]) -> bool {
    messages.iter().any(|message| {
        matches!(message, Message::System(text)
            if text.contains("\"ultracode\"") && text.contains("Workflow tool"))
    })
}

/// Prompts queued during a Turn go together after it. The comparator looks at the words of the
/// first of them alone (chunk-7efwbsvy.js, `ur` and `skipAttachments`; not recorded).
#[test]
fn the_first_of_the_prompts_queued_together_opts_in_by_the_keyword() {
    for (queued, opts_in) in [
        ([KEYWORD, "Say hello."], true),
        (["Say hello.", KEYWORD], false),
    ] {
        let mut boot = Boot::default();
        let (provider, release) = anthropic().gated(&["Reply."]);
        let (mut shell, record) = tool_shell_with(
            &mut boot,
            provider.shared(),
            Policy::default(),
            None,
            read_places(),
            vec![],
            true,
        );
        shell.enter("One.");
        for prompt in queued {
            shell.enter(prompt);
        }
        (0..6).for_each(|_| release.send(()).unwrap());
        shell.wait(|shell| record.provider.requests().len() == 2 && !shell.conversation.busy());
        let requests = record.provider.requests();
        assert!(!opted_in(&requests[0].messages));
        assert_eq!(opted_in(&requests[1].messages), opts_in, "{queued:?}");
    }
}
