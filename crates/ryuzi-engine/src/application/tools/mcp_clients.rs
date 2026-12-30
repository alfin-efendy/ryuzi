//! The clients of the tool servers a conversation can call: the Session's, and those that the
//! definitions of the sub-agents it runs in have of their own
//! (fixtures/background/agent-mcp-servers-print.json). Every conversation of the Session shares
//! a client, whichever thread it runs on, so a server has one process.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, Weak};

use serde_json::Value;

use super::mcp::Mcp;

/// The number of the Session's client.
pub(super) const SESSION: u64 = 0;

/// Starts the server of a definition by its name and its declaration, in the Session's
/// Workspace: its client, or none when it did not start.
pub type StartServer = Arc<dyn Fn(&str, &Value) -> Option<Box<dyn Mcp>> + Send + Sync>;

/// A client as its conversations share it.
pub(super) struct Client {
    pub(super) number: u64,
    /// Unset until the servers were started, and none when they did not start.
    held: OnceLock<Option<Mutex<Box<dyn Mcp>>>>,
    /// The full names of the tools that list changes of its servers added since the start. Each
    /// conversation takes up by itself those it does not have yet.
    added: Mutex<Vec<String>>,
}

impl Client {
    fn unstarted(number: u64) -> Self {
        Self {
            number,
            held: OnceLock::new(),
            added: Mutex::default(),
        }
    }

    /// The client itself, for as long as nobody else is to use it: a call that may take a while
    /// runs apart from it ([`Mcp::start_call`]).
    pub(super) fn lock(&self) -> Option<MutexGuard<'_, Box<dyn Mcp>>> {
        let held = self.held.get()?.as_ref()?;
        Some(held.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// Takes up what the calls that ended left: the tools their servers listed again.
    pub(super) fn settle(&self) {
        let more = self.lock().map(|mut client| client.take_added());
        let mut added = self.added.lock().unwrap_or_else(PoisonError::into_inner);
        added.extend(more.unwrap_or_default());
    }

    /// The names of the tools added since the start.
    fn added(&self) -> Vec<String> {
        self.settle();
        let added = self.added.lock().unwrap_or_else(PoisonError::into_inner);
        added.clone()
    }
}

/// How a conversation holds a client.
#[derive(Clone)]
enum Hold {
    /// The servers run for at least as long as it does.
    Kept(Arc<Client>),
    /// They end with the conversation that keeps the client.
    Lent(Weak<Client>),
}

impl Hold {
    fn client(&self) -> Option<Arc<Client>> {
        match self {
            Hold::Kept(client) => Some(client.clone()),
            Hold::Lent(client) => client.upgrade(),
        }
    }
}

/// The clients of a conversation, each with how many of the tools added to it the conversation
/// took up.
#[derive(Clone, Default)]
pub(super) struct Clients(Vec<(Hold, usize)>);

impl Clients {
    /// The Session's client alone.
    pub(super) fn of_session(client: Box<dyn Mcp>) -> Self {
        let session = Client::unstarted(SESSION);
        let _ = session.held.set(Some(Mutex::new(client)));
        Self(vec![(Hold::Kept(Arc::new(session)), 0)])
    }

    /// The clients for a conversation on a thread of its own. The Session's servers end with the
    /// main conversation, which keeps them, and a definition's with the last sub-agent that can
    /// call them.
    pub(super) fn lent(&self) -> Self {
        let lent = self.0.iter().map(|(hold, taken)| match hold {
            Hold::Kept(client) if client.number == SESSION => {
                (Hold::Lent(Arc::downgrade(client)), *taken)
            }
            hold => (hold.clone(), *taken),
        });
        Self(lent.collect())
    }

    /// These clients and those of a definition's servers, each once: a sub-agent within one of its
    /// own type has the outer one's (inline-nested-same).
    pub(super) fn with(&self, own: &[Arc<Client>]) -> Self {
        let mut all = self.clone();
        for client in own {
            if all.get(client.number).is_none() {
                all.0.push((Hold::Kept(client.clone()), 0));
            }
        }
        all
    }

    pub(super) fn get(&self, number: u64) -> Option<Arc<Client>> {
        let mut clients = self.0.iter().filter_map(|(hold, _)| hold.client());
        clients.find(|client| client.number == number)
    }

    /// What the servers of all these clients say of their tools, for the Model. Of two servers of
    /// one name the later client's speaks: a definition's own, not the Session's
    /// (inline-same-name).
    pub(super) fn guidance(&self) -> Vec<String> {
        let mut told: Vec<(String, String)> = Vec::new();
        let clients = self.0.iter().filter_map(|(hold, _)| hold.client());
        for (name, text) in clients.flat_map(|client| client.guidance()) {
            told.retain(|(known, _)| *known != name);
            told.push((name, text));
        }
        told.into_iter().map(|(_, text)| text).collect()
    }

    /// Whether a conversation on another thread can use the client `number` now.
    pub(super) fn shares(&self, number: u64) -> bool {
        self.0.iter().any(|(hold, _)| match hold {
            Hold::Kept(client) => client.number == number && Arc::weak_count(client) > 0,
            Hold::Lent(client) => client.upgrade().is_some_and(|c| c.number == number),
        })
    }

    /// The names of the tools that list changes added since this conversation last asked, by
    /// client.
    pub(super) fn take_added(&mut self) -> Vec<(Arc<Client>, Vec<String>)> {
        let mut news = Vec::new();
        for (hold, taken) in &mut self.0 {
            let Some(client) = hold.client() else {
                continue;
            };
            let added = client.added();
            if added.len() > *taken {
                let new = added[*taken..].to_vec();
                *taken = added.len();
                news.push((client, new));
            }
        }
        news
    }
}

/// The client of a server, while a sub-agent has it, under its name and declaration.
type Running = (String, Weak<Client>);

/// The servers of the Session's definitions that run now. Sub-agents of one type that run at the
/// same time share one process, and a later one gets a new one (inline-parallel and
/// inline-resume there).
#[derive(Clone)]
pub(super) struct OwnServers {
    start: StartServer,
    running: Arc<Mutex<Vec<Running>>>,
}

impl OwnServers {
    pub(super) fn new(start: StartServer) -> Self {
        Self {
            start,
            running: Arc::default(),
        }
    }

    /// The client of the server `name` with the declaration `entry`, started unless it runs. It
    /// waits for the start, also one that another sub-agent began. None when the server did not
    /// start.
    pub(super) fn get(&self, name: &str, entry: &Value) -> Option<Arc<Client>> {
        static NEXT: AtomicU64 = AtomicU64::new(SESSION + 1);
        let key = format!("{name}\n{entry}");
        let client = {
            let mut running = self.running.lock().unwrap_or_else(PoisonError::into_inner);
            running.retain(|(_, client)| client.strong_count() > 0);
            let known = running.iter().find(|(known, _)| *known == key);
            match known.and_then(|(_, client)| client.upgrade()) {
                Some(client) => client,
                None => {
                    let client = Client::unstarted(NEXT.fetch_add(1, Ordering::Relaxed));
                    let client = Arc::new(client);
                    running.push((key, Arc::downgrade(&client)));
                    client
                }
            }
        };
        let started = (client.held).get_or_init(|| (self.start)(name, entry).map(Mutex::new));
        started.is_some().then_some(client)
    }
}
