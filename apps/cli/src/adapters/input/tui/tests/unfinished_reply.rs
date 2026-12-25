//! A reply the Provider's safety check stopped, in the shell: the Turn says that it goes on, and
//! a second one ends it with the reason instead of a completed Turn. The requests are compared
//! with the recording in tests/print/unfinished_reply.rs.
use super::*;
use crate::application::chat::Catalog;
use crate::application::retry::Interrupt;
use crate::domain::turn::{Event as Part, Reply};

/// A Provider whose first `refused` replies are stopped by its safety check.
struct Refusing {
    provider: Arc<Recording>,
    refused: usize,
}

impl Provider for Refusing {
    fn id(&self) -> &str {
        self.provider.id()
    }

    fn name(&self) -> &str {
        self.provider.name()
    }

    fn connect(&self, key: &Credential) -> Result<Catalog, String> {
        self.provider.connect(key)
    }

    fn stream(
        &self,
        request: &Request,
        key: &Credential,
        delta: &mut dyn FnMut(Delta),
        event: &mut dyn FnMut(Part),
        stop: &Interrupt,
    ) -> Result<Reply, TurnError> {
        let mut reply = self.provider.stream(request, key, delta, event, stop)?;
        if self.provider.requests().len() <= self.refused {
            reply.refused = true;
            reply.stop_reason = Some("refusal".into());
        }
        Ok(reply)
    }
}

/// A shell with a journal whose Provider refuses the first `refused` of the replies `turns`.
fn refusing<'a>(
    boot: &'a mut Boot,
    journal: &WaitingJournal,
    refused: usize,
    turns: Vec<Vec<Content>>,
) -> (Shell<'a>, Arc<Recording>) {
    let provider = anthropic().turns(turns).shared();
    let store = Memory::default().with("anthropic", Credential::api_key(ANTHROPIC_KEY));
    let refusing = Refusing {
        provider: provider.clone(),
        refused,
    };
    let mut chat = Chat::new(vec![Arc::new(refusing)], Box::new(store));
    chat.login("anthropic").unwrap();
    let effects: Box<dyn Effects + Send> = Box::new(MemoryEffects {
        ran: Arc::default(),
        held: None,
        files: Arc::default(),
        ended: Arc::default(),
    });
    let actions = Actions::new(allow_bash(), read_places(), effects)
        .for_client(ClientCapabilities::all(), Entrypoint::Shell);
    let conversation = talk(chat)
        .0
        .with_actions(Arc::new(Mutex::new(actions)), Box::new(|_| {}));
    let mut shell = shell(boot, conversation);
    shell.conversation.open_journal(
        Recorder::new(Box::new(journal.clone())),
        &Reopened::default(),
    );
    shell.transcript.clear();
    (shell, provider)
}

/// The rows of `shell`'s screen, joined.
fn drawn(shell: &mut Shell<'_>) -> String {
    let rows = shell.screen();
    let rows: Vec<_> = rows.iter().map(|row| row.trim()).collect();
    rows.join(" ")
}

#[test]
fn a_refused_reply_says_that_the_turn_goes_on() {
    let mut boot = Boot::default();
    let journal = WaitingJournal::default();
    let turns = vec![text("Half a repo"), text("The whole report.")];
    let (mut shell, provider) = refusing(&mut boot, &journal, 1, turns);
    shell.prompt("Report.");
    let screen = drawn(&mut shell);
    let notice = "safeguards stopped the response above · continuing once with that noted";
    let (above, below) = screen.split_once(notice).expect(&screen);
    assert!(above.contains("Half a repo"), "{screen}");
    assert!(below.contains("The whole report."), "{screen}");
    assert_eq!(provider.requests().len(), 2);
    // The next prompt's request holds what the Turn left, live and reopened.
    let reopened = journal::reopen(journal.records.lock().unwrap().clone());
    assert!(reopened.repairs.is_empty());
    shell.prompt("Next.");
    let sent = provider.requests()[2].messages.clone();
    assert_eq!(sent[..sent.len() - 1], reopened.history);
}

#[test]
fn a_second_refused_reply_shows_why_the_turn_failed() {
    let mut boot = Boot::default();
    let journal = WaitingJournal::default();
    let turns = vec![text("Half a repo"), text("Half again"), text("Here.")];
    let (mut shell, provider) = refusing(&mut boot, &journal, 2, turns);
    shell.prompt("Report.");
    let screen = drawn(&mut shell);
    assert!(
        screen.contains("safeguards flagged this message"),
        "{screen}"
    );
    assert!(
        screen.contains("Try rephrasing the request in a new session"),
        "{screen}"
    );
    assert_eq!(provider.requests().len(), 2);
    let records = journal.records.lock().unwrap().clone();
    assert!(
        matches!(records.last(), Some(Record::TurnError { text, .. })
            if text.contains("safeguards flagged this message")),
        "{records:#?}"
    );
    let reopened = journal::reopen(records);
    assert!(reopened.repairs.is_empty());
    shell.prompt("Next.");
    let sent = provider.requests()[2].messages.clone();
    assert_eq!(sent[..sent.len() - 1], reopened.history);
}
