//! Provider model listings and isolated connection and inference checks.

pub mod cache;
pub mod go;
#[cfg(feature = "testing")]
pub mod terminal;

use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fmt::Write as _;
use std::io::Read as _;
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};

use super::anthropic::identity as claude;
use super::credentials::{Protect, Protected};
use super::http::{self, Endpoint, Response};
use super::openai::identity as openai;
use super::opencode::identity as opencode;
use super::sse::read_events;
use crate::application::chat::{Credential, CredentialStore, NO_EFFORT};
use crate::application::retry::Interrupt;
use crate::domain::model::ModelRef;
use crate::domain::turn::{ModelLimits, TurnError};
#[cfg(test)]
use crate::identity::USER_AGENT;

const PROMPT: &str = "Reply with OK.";
const MAX_OUTPUT: u32 = 32;
const MAX_LISTING_BYTES: u64 = 8 * 1024 * 1024;

/// ADR 0034 leaves the levels, default and explicit substitutions to the Model.
/// A provider-qualified key keeps identically named Models independent.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Levels {
    pub choices: Vec<String>,
    pub max_output_tokens: Option<u64>,
    codex: CodexInfo,
    pub betas: Option<String>,
    default: Option<String>,
    saved: Option<String>,
    caps: BTreeMap<String, String>,
}

#[derive(Clone, Default, PartialEq, Eq)]
struct CodexInfo {
    context_window: Option<u64>,
    max_context_window: Option<u64>,
    priority: Option<i32>,
    image_input: Option<bool>,
    supports_parallel_tool_calls: Option<bool>,
    supports_reasoning_summaries: Option<bool>,
    supports_reasoning_summary_parameter: Option<bool>,
    use_responses_lite: Option<bool>,
}

impl Levels {
    fn codex(row: &Value) -> Self {
        let window = |name: &str| u64::try_from(row[name].as_i64()?).ok().filter(|n| *n > 0);
        let image_input = row["input_modalities"].as_array().and_then(|items| {
            items
                .iter()
                .all(Value::is_string)
                .then(|| items.iter().any(|item| item == "image"))
        });
        let mut levels = Self::parse(row);
        levels.codex = CodexInfo {
            context_window: window("context_window"),
            max_context_window: window("max_context_window"),
            priority: row["priority"].as_i64().and_then(|p| p.try_into().ok()),
            image_input,
            supports_parallel_tool_calls: row["supports_parallel_tool_calls"].as_bool(),
            supports_reasoning_summaries: row["supports_reasoning_summaries"].as_bool(),
            supports_reasoning_summary_parameter: row["supports_reasoning_summary_parameter"]
                .as_bool(),
            use_responses_lite: row["use_responses_lite"].as_bool(),
        };
        levels
    }

    fn parse(row: &Value) -> Self {
        let first = |keys: &[&str]| keys.iter().find_map(|key| row.get(key));
        let levels = first(&[
            "effortLevels",
            "effort_levels",
            "supported_reasoning_levels",
        ]);
        let mut choices = Vec::new();
        const LEVELS: [&str; 7] = ["none", "minimal", "low", "medium", "high", "xhigh", "max"];
        let valid = |level: &str| LEVELS.contains(&level);
        for entry in levels.into_iter().flat_map(items) {
            if let Some(level) = entry.as_str().or_else(|| entry["effort"].as_str()) {
                if valid(level) && !choices.iter().any(|item| item == level) {
                    choices.push(level.to_owned());
                }
            }
        }
        let capability = &row["capabilities"]["effort"];
        if levels.is_none() && capability["supported"] == true {
            choices.extend(
                LEVELS
                    .into_iter()
                    .filter(|level| capability[*level]["supported"] == true)
                    .map(str::to_owned),
            );
        }
        let default = first(&["defaultEffort", "default_effort", "default_reasoning_level"])
            .and_then(Value::as_str)
            .map(str::to_owned);
        let caps = first(&["effortCaps", "effort_caps"])
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
            .filter(|(key, _)| valid(key))
            .filter_map(|(key, value)| Some((key.clone(), value.as_str()?.to_owned())))
            .collect();
        let max_output_tokens = first(&["maxOutputTokens", "max_output_tokens"])
            .and_then(Value::as_u64)
            .filter(|&v| v > 0);
        let betas = row["betas"].as_array().and_then(|values| {
            let items = values
                .iter()
                .map(|v| {
                    v.as_str().filter(|s| {
                        !s.is_empty()
                            && s.bytes()
                                .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
                    })
                })
                .collect::<Option<Vec<_>>>()?;
            (!items.is_empty()).then(|| items.join(","))
        });
        Self {
            codex: CodexInfo::default(),
            max_output_tokens,
            betas,
            choices,
            default,
            saved: row["effortLevel"]
                .as_str()
                .filter(|s| valid(s))
                .map(str::to_owned),
            caps,
        }
    }

    /// The levels the comparator's program itself gives a first-party `claude-*` Model when no
    /// listing or setting names any (2.1.337, `vT`, `cMt` and `Vze` in its effort module; recorded
    /// in fixtures/print/effort-levels.json and effort-and-budget.json): none for the 3.x
    /// Models, Opus 4 and 4.1, Sonnet 4 and 4.5 and Haiku 4.5; otherwise low, medium and high,
    /// with xhigh except on Opus 4.5, 4.6 and Sonnet 4.6, and max except on Opus 4.5. A level
    /// the Model lacks is sent as high (ADR 0034). For the default see `comparator_default`.
    fn follow_comparator(&mut self, model: &str) {
        let id = model.to_ascii_lowercase();
        let id = id.strip_suffix("[1m]").unwrap_or(&id);
        // An ID is the named version alone or with a date after it.
        let is = |name: &str| {
            id.strip_prefix(name)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('-'))
        };
        // `claude-opus-4`, `-4-0` and `-4-20250514` are version 4.0; `-4-1` and `-4-5` are not.
        let first = |family: &str| {
            id.strip_prefix(family).is_some_and(|rest| {
                rest.is_empty()
                    || rest.strip_prefix('-').is_some_and(|rest| {
                        rest.starts_with('0')
                            || rest.bytes().take_while(u8::is_ascii_digit).count() != 1
                    })
            })
        };
        if !id.starts_with("claude-")
            || id.contains("claude-3-")
            || first("claude-opus-4")
            || is("claude-opus-4-1")
            || first("claude-sonnet-4")
            || is("claude-sonnet-4-5")
            || is("claude-haiku-4-5")
        {
            return;
        }
        let max = !is("claude-opus-4-5");
        let xhigh = max && !is("claude-opus-4-6") && !is("claude-sonnet-4-6");
        self.choices = ["low", "medium", "high"].map(str::to_owned).into();
        for (level, taken) in [("xhigh", xhigh), ("max", max)] {
            if taken {
                self.choices.push(level.into());
            } else {
                self.caps.insert(level.into(), "high".into());
            }
        }
    }

    /// The level the comparator sends a Model that `follow_comparator` gave levels when none was
    /// asked for and settings name no default (2.1.337's effort module; recorded in
    /// fixtures/print/effort-levels.json, the case without an option): medium for Opus, Sonnet
    /// and Haiku 5.5, Fable and Mythos 5.2, xhigh for Opus 4.7, otherwise high. Medium for Opus
    /// and Sonnet 5.6 too, as Anthropic documents them (ADR 0099).
    fn comparator_default(&mut self, model: &str) {
        if self.default.is_some() || self.choices.is_empty() {
            return;
        }
        let id = model.to_ascii_lowercase();
        let id = id.strip_suffix("[1m]").unwrap_or(&id);
        let is = |name: &str| {
            id.strip_prefix(name)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('-'))
        };
        let built_in = if [
            "claude-opus-5-5",
            "claude-sonnet-5-5",
            "claude-haiku-5-5",
            "claude-fable-5-2",
            "claude-mythos-5-2",
            "claude-opus-5-6",
            "claude-sonnet-5-6",
        ]
        .into_iter()
        .any(is)
        {
            "medium"
        } else if is("claude-opus-4-7") {
            "xhigh"
        } else {
            "high"
        };
        self.default = Some(built_in.into());
    }

    fn resolve(&self, requested: &str) -> Option<String> {
        let requested = match requested {
            "med" => "medium",
            "ultra" => "max",
            other => other,
        };
        self.choices
            .iter()
            .find(|level| *level == requested)
            .or_else(|| {
                self.choices
                    .iter()
                    .find(|level| self.caps.get(requested) == Some(level))
            })
            .cloned()
    }
}

/// Shared by one invocation's input and output adapters.
#[derive(Clone, Default)]
pub struct Effort(Arc<Mutex<EffortState>>);

#[derive(Default)]
struct EffortState {
    go: Vec<go::Model>,
    go_scope: Option<go::Scope>,
    skip_go_warning: bool,
    #[cfg(any(test, feature = "testing"))]
    go_port: Option<u16>,
    settings: BTreeMap<String, Levels>,
    listed: BTreeMap<String, Levels>,
    codex: BTreeMap<String, CodexCatalog>,
    active_codex: Option<String>,
    selected: Option<(ModelRef, String)>,
}

struct CodexCatalog {
    options: Vec<String>,
    entries: BTreeMap<String, Levels>,
}

/// Prefer the local account identity, just as Codex requests do. Never key a
/// listing by a display label or a rotating access token.
pub fn codex_account(key: &Credential) -> Option<&str> {
    if !key.is_plan() {
        return None;
    }
    key.account_id
        .as_deref()
        .or_else(|| key.authorization.as_deref()?["chatgpt_account_id"].as_str())
}

impl Effort {
    #[cfg(any(test, feature = "testing"))]
    pub fn go_loopback(&self, port: u16) {
        self.0.lock().unwrap().go_port = Some(port);
    }

    pub fn user() -> Self {
        super::settings::user_settings_file()
            .and_then(|file| std::fs::read(file).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .map(|settings| Self::from_settings(&settings))
            .unwrap_or_default()
    }

    pub fn from_settings(settings: &Value) -> Self {
        let skip_go_warning = settings["skipOpenCodeGoUsageWarning"] == true;
        let entries = || settings["modelSettings"].as_object().into_iter().flatten();
        let mut settings: BTreeMap<_, _> = entries()
            .filter(|(key, _)| key.contains("::"))
            .map(|(key, row)| (key.clone(), Levels::parse(row)))
            .collect();
        // A compatibility write may supply just the level, alongside
        // Provider-qualified capabilities for the same ID.
        for (id, row) in
            entries().filter(|(key, _)| key.starts_with("claude-") && !key.contains("::"))
        {
            let level = Levels::parse(row);
            settings
                .entry(format!("anthropic::{id}"))
                .and_modify(|known| {
                    if known.saved.is_none() {
                        known.saved.clone_from(&level.saved);
                    }
                })
                .or_insert(level);
        }
        Self(Arc::new(Mutex::new(EffortState {
            settings,
            skip_go_warning,
            ..Default::default()
        })))
    }

    pub fn refresh(&self, provider: &str, listing: BTreeMap<String, Levels>) {
        let mut state = self.0.lock().unwrap();
        if provider == "openai" {
            state.active_codex = None;
        }
        let prefix = format!("{provider}::");
        state.listed.retain(|key, _| !key.starts_with(&prefix));
        state.listed.extend(
            listing
                .into_iter()
                .map(|(id, levels)| (format!("{prefix}{id}"), levels)),
        );
    }

    pub fn refresh_codex(
        &self,
        account: String,
        options: Vec<String>,
        entries: BTreeMap<String, Levels>,
    ) {
        let mut state = self.0.lock().unwrap();
        state.active_codex = Some(account.clone());
        state
            .codex
            .insert(account, CodexCatalog { options, entries });
    }

    pub fn activate_codex(&self, account: &str) -> Option<Vec<String>> {
        let mut state = self.0.lock().unwrap();
        state.active_codex = Some(account.to_owned());
        Some(state.codex.get(account)?.options.clone())
    }

    pub fn active_codex(&self) -> Option<String> {
        self.0.lock().unwrap().active_codex.clone()
    }

    pub fn forget_codex(&self, account: &str) {
        self.0.lock().unwrap().codex.remove(account);
    }

    pub fn levels(&self, provider: &str, model: &str) -> Levels {
        let state = self.0.lock().unwrap();
        Self::lookup(&state, provider, model, state.active_codex.as_deref())
    }

    fn lookup(state: &EffortState, provider: &str, model: &str, account: Option<&str>) -> Levels {
        let key = format!("{provider}::{model}");
        let mut settings = state.settings.get(&key).cloned().unwrap_or_default();
        if provider == "opencode-go" {
            let row = state.go.iter().find(|row| row.id == model);
            return Levels {
                choices: row.map(|m| m.effort.clone()).unwrap_or_default(),
                max_output_tokens: row.and_then(|m| m.limits.max_output_tokens),
                saved: settings.saved,
                ..Levels::default()
            };
        }
        let listing = match (provider, account) {
            ("openai", Some(id)) => state.codex.get(id).and_then(|c| c.entries.get(model)),
            _ => state.listed.get(&key),
        };
        if let Some(listed) = listing {
            settings.codex.clone_from(&listed.codex);
            if !listed.choices.is_empty() {
                settings.choices.clone_from(&listed.choices);
                settings.default.clone_from(&listed.default);
                settings.caps.clone_from(&listed.caps);
            }
            settings.max_output_tokens = listed.max_output_tokens.or(settings.max_output_tokens);
        }
        // Neither names a level: the comparator's own rule answers for its Models, their
        // default included unless settings name one.
        if settings.choices.is_empty() && provider == "anthropic" {
            settings.follow_comparator(model);
            settings.comparator_default(model);
        }
        // Between launches a saved level may be the only known capability
        // until the next successful listing.
        if settings.choices.is_empty() && matches!(provider, "anthropic" | "openai") {
            settings.choices.extend(settings.saved.clone());
        }
        if provider == "antigravity" {
            // No effort field is supported, even if a user lists choices.
            settings.choices.clear();
        }
        settings
    }

    pub fn remember(&self, model: &ModelRef, level: Option<String>) {
        self.0
            .lock()
            .unwrap()
            .settings
            .entry(model.qualified())
            .or_default()
            .saved = level;
    }

    pub fn saved(&self, provider: &str, model: &str) -> Option<String> {
        let levels = self.levels(provider, model);
        levels.resolve(levels.saved.as_deref()?)
    }

    pub fn select(&self, provider: &str, model: &str, requested: &str) -> Result<String, String> {
        let levels = self.levels(provider, model);
        if levels.choices.is_empty() {
            return Err(format!("Effort not supported for {model}"));
        }
        let level = levels.resolve(requested).ok_or_else(|| {
            format!(
                "Unsupported effort for {model}. Choose {}.",
                levels.choices.join(", ")
            )
        })?;
        let target = ModelRef {
            provider: provider.into(),
            id: model.into(),
        };
        self.0.lock().unwrap().selected = Some((target, level.clone()));
        Ok(level)
    }

    pub fn clear(&self) {
        self.0.lock().unwrap().selected = None;
    }

    /// Only explicit shell switches carry an override to a compatible sibling Model.
    pub fn switch(&self, active: Option<&ModelRef>) {
        let previous = self.0.lock().unwrap().selected.take();
        if let (Some((old, level)), Some(model)) = (previous, active) {
            if old.provider == model.provider {
                let _ = self.select(&model.provider, &model.id, &level);
            }
        }
    }

    pub fn selected(&self, provider: &str, model: &str) -> Option<String> {
        self.0
            .lock()
            .unwrap()
            .selected
            .as_ref()
            .filter(|(target, _)| target.provider == provider && target.id == model)
            .map(|(_, level)| level.clone())
    }

    /// A fallback gets its own default. Recheck a selection after a catalog refresh.
    pub fn level(&self, provider: &str, model: &str) -> Result<Option<String>, String> {
        let levels = self.levels(provider, model);
        self.resolve(provider, model, &levels)
    }

    /// The level a request to `model` asks for when `asked` names one of its levels, as a
    /// sub-agent's call, type or RYUZI_SUBAGENT_EFFORT does; otherwise [`Effort::level`]
    /// (fixtures/background/subagent-model-print.json, the e cases, x-e-inherit and x-e-bad).
    /// [`NO_EFFORT`] asks for no level.
    pub fn level_asked(
        &self,
        provider: &str,
        model: &str,
        asked: Option<&str>,
    ) -> Result<Option<String>, String> {
        if asked == Some(NO_EFFORT) {
            return Ok(None);
        }
        let levels = self.levels(provider, model);
        match asked.and_then(|asked| levels.resolve(asked)) {
            Some(level) => Ok(Some(level)),
            None => self.resolve(provider, model, &levels),
        }
    }

    /// The level a request to OpenAI's `model` asks for: `asked` where it names one of the
    /// Model's levels, else the one in force. Until a launch reads the listing of a Codex
    /// account, the last one saved tells which levels its Models take. [`NO_EFFORT`] asks for no
    /// level, by OpenAI's own word for it where the Model lists that.
    pub(super) fn openai_level(
        &self,
        model: &str,
        key: &Credential,
        asked: Option<&str>,
    ) -> Result<Option<String>, String> {
        let account = codex_account(key);
        let (levels, unread) = {
            let state = self.0.lock().unwrap();
            let unread = account.is_some_and(|id| !state.codex.contains_key(id));
            (Self::lookup(&state, "openai", model, account), unread)
        };
        if asked == Some(NO_EFFORT) {
            return Ok(levels.resolve("none"));
        }
        let saved = |asked: &str| {
            let levels = unread.then(|| saved_levels(model, key)).flatten()?;
            levels.resolve(asked)
        };
        match asked.and_then(|asked| levels.resolve(asked).or_else(|| saved(asked))) {
            Some(level) => Ok(Some(level)),
            None => self.resolve("openai", model, &levels),
        }
    }

    pub(super) fn codex_limits(&self, model: &str, key: &Credential) -> ModelLimits {
        let state = self.0.lock().unwrap();
        let entry = codex_account(key)
            .and_then(|id| state.codex.get(id))
            .and_then(|catalog| catalog.entries.get(model));
        entry.map_or_else(Default::default, |entry| ModelLimits {
            context_window: entry
                .codex
                .context_window
                .or(entry.codex.max_context_window),
            max_output_tokens: entry.max_output_tokens,
        })
    }

    fn resolve(
        &self,
        provider: &str,
        model: &str,
        levels: &Levels,
    ) -> Result<Option<String>, String> {
        self.selected(provider, model)
            .as_ref()
            .or(levels.saved.as_ref().filter(|_| !levels.choices.is_empty()))
            .or(levels.default.as_ref())
            .map(|level| {
                levels
                    .resolve(level)
                    .ok_or_else(|| format!("Unsupported effort for {model}."))
            })
            .transpose()
    }
}

/// The levels the Codex `model` takes by the listing last saved for the account of `key`.
fn saved_levels(model: &str, key: &Credential) -> Option<Levels> {
    let cache = Protected::open().catalog_cache()?;
    let mut listing = cache.read("openai", key, &Default::default())?;
    listing.effort.remove(model)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Provider {
    Anthropic,
    OpenAi,
    Zen,
    Antigravity,
}

impl Provider {
    fn parse(id: &str) -> Result<Self, String> {
        match id {
            "anthropic" => Ok(Self::Anthropic),
            "openai" => Ok(Self::OpenAi),
            "opencode-free" => Ok(Self::Zen),
            "antigravity" => Ok(Self::Antigravity),
            _ => Err(format!("Unsupported catalog provider: {id}.")),
        }
    }

    fn id(self) -> &'static str {
        match self {
            Self::Anthropic => "anthropic",
            Self::OpenAi => "openai",
            Self::Zen => "opencode-free",
            Self::Antigravity => "antigravity",
        }
    }

    fn base(self) -> (&'static str, &'static str) {
        match self {
            Self::Anthropic => ("ANTHROPIC_BASE_URL", claude::DEFAULT_BASE_URL),
            Self::OpenAi => ("OPENAI_BASE_URL", openai::DEFAULT_BASE_URL),
            Self::Zen => ("", opencode::ZEN_BASE),
            Self::Antigravity => ("", super::antigravity::identity::BASE_URL),
        }
    }

    fn key_env(self) -> &'static str {
        match self {
            Self::Anthropic => "ANTHROPIC_API_KEY",
            Self::OpenAi => "OPENAI_API_KEY",
            Self::Zen | Self::Antigravity => "",
        }
    }

    fn endpoint(self, var: &impl Fn(&str) -> Option<String>) -> Result<Endpoint, String> {
        let (name, default) = self.base();
        let configured = (!name.is_empty()).then(|| var(name)).flatten();
        let base = configured.as_deref().filter(|value| !value.is_empty());
        Endpoint::parse(base.unwrap_or(default))
            .ok_or_else(|| format!("{name} is not a valid HTTP or HTTPS base URL."))
    }

    fn models_path(self) -> &'static str {
        match self {
            Self::Anthropic => claude::MODELS,
            Self::OpenAi | Self::Zen => "/models",
            Self::Antigravity => super::antigravity::identity::MODELS_PATH,
        }
    }

    fn credential<P: Protect>(
        self,
        store: &Protected<P>,
        label: Option<&str>,
        var: &impl Fn(&str) -> Option<String>,
    ) -> Result<Credential, String> {
        if self == Self::Zen {
            if label.is_some() {
                return Err("OpenCode Free uses public access.".into());
            }
            return Ok(Credential::api_key(opencode::PUBLIC_KEY));
        }
        if let Some(label) = label {
            return store.named(self.id(), label).map_err(|error| error.0);
        }
        if let Some(key) = self.environment_key(var) {
            return Ok(key);
        }
        store
            .load(self.id())
            .map_err(|error| error.0)?
            .ok_or_else(|| format!("Not logged in to provider: {}.", self.id()))
    }

    fn environment_key(self, var: &impl Fn(&str) -> Option<String>) -> Option<Credential> {
        var(self.key_env())
            .filter(|key| !key.is_empty())
            .map(Credential::api_key)
    }
}

#[derive(Clone, Copy)]
enum Operation<'a> {
    List,
    Refresh,
    Connection,
    Test(&'a str),
    TestAll,
}

fn options<'a>(args: &[&'a str]) -> Result<(Operation<'a>, Option<&'a str>), String> {
    let mut operation = Operation::List;
    let mut account = None;
    let mut args = args.iter().copied();
    while let Some(arg) = args.next() {
        if arg == "--account" && account.is_none() {
            account = Some(
                args.next()
                    .filter(|arg| operand(arg))
                    .ok_or("Missing account label.")?,
            );
            continue;
        }
        if !matches!(operation, Operation::List) {
            return Err("Select one catalog operation.".into());
        }
        operation = match arg {
            "--refresh" => Operation::Refresh,
            "--connection" => Operation::Connection,
            "--test-all" => Operation::TestAll,
            "--test" => Operation::Test(
                args.next()
                    .filter(|arg| operand(arg))
                    .ok_or("Missing model ID.")?,
            ),
            _ => return Err(format!("Unknown catalog option: {arg}.")),
        };
    }
    Ok((operation, account))
}

fn operand(arg: &str) -> bool {
    !arg.trim().is_empty() && !arg.starts_with("--") && !arg.chars().any(char::is_control)
}

fn env_value(name: &str) -> Option<String> {
    env::var(name).ok()
}

/// Runs an auth catalog operation. Base URLs and environment credentials come from the process.
pub fn run(provider: &str, args: &[&str]) -> Result<String, String> {
    let provider = Provider::parse(provider)?;
    let (operation, account) = options(args)?;
    let store = Protected::open();
    if matches!(operation, Operation::Refresh) && account.is_none() && provider != Provider::Zen {
        return refresh_accounts(provider, &store, &env_value);
    }
    let credential = provider.credential(&store, account, &env_value)?;
    dispatch(
        provider,
        &credential,
        operation,
        &Interrupt::default(),
        &mut BTreeMap::new(),
        &env_value,
    )
}

fn dispatch(
    provider: Provider,
    credential: &Credential,
    operation: Operation<'_>,
    stop: &Interrupt,
    effort: &mut BTreeMap<String, Levels>,
    var: &impl Fn(&str) -> Option<String>,
) -> Result<String, String> {
    if provider == Provider::Antigravity {
        return antigravity_catalog(credential, operation, stop);
    }
    let endpoint;
    let mut client = if credential.is_plan() {
        let base = match provider {
            Provider::Anthropic => claude::DEFAULT_BASE_URL,
            Provider::OpenAi => openai::CODEX_BASE,
            Provider::Zen => return Err("OpenCode Free uses public access.".into()),
            Provider::Antigravity => unreachable!("handled above"),
        };
        endpoint = Endpoint::parse(base).expect("fixed subscription endpoint");
        let key = Protected::open().plan_key(provider.id(), credential, stop)?;
        if stop.is_set() {
            return Err("Cancelled.".into());
        }
        Client::plan(provider, &endpoint, &key)?
    } else if credential.authorization.is_some() {
        return Err(
            "This account was signed in with the removed ChatGPT sign-in. Sign in again with the Codex subscription method."
                .into(),
        );
    } else {
        endpoint = provider.endpoint(var)?;
        Client::new(provider, &endpoint, credential)?
    };
    client.interrupt = stop.clone();
    if client.plan && provider == Provider::OpenAi {
        return responses_catalog(&client, operation, effort);
    }
    match operation {
        Operation::List | Operation::Refresh => client.list_with_effort(effort),
        _ => client.run(operation),
    }
}

fn antigravity_catalog(
    credential: &Credential,
    operation: Operation<'_>,
    stop: &Interrupt,
) -> Result<String, String> {
    use super::antigravity;
    if !credential.is_plan() {
        return Err(
            "Antigravity sign-in required. Run ryuzi auth login antigravity --method oauth.".into(),
        );
    }
    let key = Protected::open().plan_key(Provider::Antigravity.id(), credential, stop)?;
    let project = antigravity::project_for(&key, stop)?;
    let list = || antigravity::models(key.secret(), &project, stop);
    let test = |id: &str| {
        if stop.is_set() {
            return Err("Cancelled.".into());
        }
        antigravity::probe(key.secret(), &project, id, stop)
            .map(|_| format!("antigravity::{id}: OK.\n"))
    };
    match operation {
        Operation::List | Operation::Refresh => Ok(list()?
            .iter()
            .map(|id| format!("antigravity::{id}\n"))
            .collect()),
        Operation::Connection => {
            list()?;
            Ok("Antigravity: connection OK.\n".into())
        }
        Operation::Test(id) => test(model_id(Provider::Antigravity, id)?),
        Operation::TestAll => report(list()?.into_iter().take_while(|_| !stop.is_set()).map(
            |id| {
                let result = test(&id);
                (id, result)
            },
        )),
    }
}

#[cfg(test)]
pub(super) fn openai_test_catalog(base: &str, key: &Credential) {
    let endpoint = Endpoint::parse(base).unwrap();
    let api = Client::new(Provider::OpenAi, &endpoint, key).unwrap();
    let plan = Client::plan(Provider::OpenAi, &endpoint, key).unwrap();
    let _ = api.model_page(Provider::OpenAi.models_path());
    for client in [&api, &plan] {
        for format in [Format::Chat, Format::Responses] {
            let _ = client.test_model("model", format);
        }
    }
    let _ = responses_catalog(&plan, Operation::Test("model"), &mut BTreeMap::new());
}

fn responses_catalog(
    client: &Client<'_>,
    operation: Operation<'_>,
    effort: &mut BTreeMap<String, Levels>,
) -> Result<String, String> {
    let endpoint = client.endpoint;
    let owned = openai::models_path();
    let path = if client.plan {
        owned.as_str()
    } else {
        "/models"
    };
    let catalog = read_json(response(http::discovery(
        endpoint,
        path,
        &client.headers(false),
        None,
        Some(&client.interrupt),
    ))?)?;
    let mut models = responses_models(&catalog)?;
    let test = |id: &str| {
        if client.interrupt.is_set() {
            return Err("Cancelled.".into());
        }
        let body = json!({"model":id,"input":[{"role":"user","content":PROMPT}],"instructions":"Answer briefly.","store":false,"stream":true});
        let reply = response(http::discovery(
            endpoint,
            openai::RESPONSES_PATH,
            &client.headers(true),
            Some(body.to_string().as_bytes()),
            Some(&client.interrupt),
        ))?;
        check_stream(reply, Format::Responses)?;
        Ok(format!("openai::{id}: OK.\n"))
    };
    match operation {
        Operation::Connection => Ok("Codex: connection OK.\n".into()),
        Operation::List | Operation::Refresh => {
            for row in items(&catalog["models"]).filter(|row| row["visibility"] == "list") {
                if let Some(id) = row["slug"].as_str().filter(|id| valid_id(id)) {
                    effort.insert(id.to_owned(), Levels::codex(row));
                }
            }
            models.sort_by_key(|id| effort[*id].codex.priority.unwrap_or(i32::MAX));
            Ok(models.iter().map(|id| format!("openai::{id}\n")).collect())
        }
        Operation::Test(id) => {
            let id = model_id(Provider::OpenAi, id)?;
            if !models.contains(&id) {
                return Err("Model unavailable for the selected Codex account.".into());
            }
            test(id)
        }
        Operation::TestAll => report(
            models
                .into_iter()
                .take_while(|_| !client.interrupt.is_set())
                .map(|id| (id.to_owned(), test(id))),
        ),
    }
}

fn responses_models(catalog: &Value) -> Result<Vec<&str>, String> {
    let models: Vec<_> = items(&catalog["models"])
        .filter(|v| v["visibility"] == "list")
        .filter_map(|v| v["slug"].as_str().filter(|id| valid_id(id)))
        .collect();
    if models.is_empty() {
        return Err("No available Codex models for this account.".into());
    }
    Ok(models)
}

fn refresh_accounts<P: Protect>(
    provider: Provider,
    store: &Protected<P>,
    var: &impl Fn(&str) -> Option<String>,
) -> Result<String, String> {
    let mut results = Vec::new();
    let list = |credential: &Credential| {
        dispatch(
            provider,
            credential,
            Operation::List,
            &Interrupt::default(),
            &mut BTreeMap::new(),
            var,
        )
    };
    if let Some(key) = provider.environment_key(var) {
        results.push(("environment".into(), list(&key)));
    }
    match store.accounts(provider.id()) {
        Ok(accounts) => {
            for account in accounts {
                let credential = if account.id == "default" {
                    store.named(provider.id(), &account.label)
                } else {
                    store.by_id(provider.id(), &account.id)
                };
                results.push((
                    format!("account {}", account.label),
                    credential
                        .map_err(|error| error.0)
                        .and_then(|key| list(&key)),
                ));
            }
        }
        Err(error) => results.push(("saved accounts".into(), Err(error.0))),
    }
    if results.is_empty() {
        return Err(format!("Not logged in to provider: {}.", provider.id()));
    }
    report(results)
}

fn report(
    results: impl IntoIterator<Item = (String, Result<String, String>)>,
) -> Result<String, String> {
    let mut text = String::new();
    let mut some_succeeded = false;
    for (name, result) in results {
        match result {
            Ok(value) => {
                some_succeeded = true;
                let _ = writeln!(text, "{name}");
                text.push_str(&value);
            }
            Err(error) => {
                let _ = writeln!(text, "{name}: {error}");
            }
        }
    }
    if some_succeeded {
        Ok(text)
    } else {
        Err(text)
    }
}

/// Fresh Zen model IDs and the exact wire format declared for each free model.
pub fn free_models() -> Result<Vec<(String, String)>, String> {
    #[cfg(feature = "testing")]
    if let Ok(rows) = env::var("RYUZI_TEST_FREE_MODELS") {
        return serde_json::from_str(&rows).map_err(|_| "Invalid terminal Free catalog.".into());
    }
    let provider = Provider::Zen;
    let endpoint = provider.endpoint(&env_value)?;
    let credential = Credential::api_key(opencode::PUBLIC_KEY);
    let models = Client::new(provider, &endpoint, &credential)?.models()?;
    Ok(models
        .into_iter()
        .map(|(id, format)| (id, format.name().to_owned()))
        .collect())
}

/// Only the integration-test build can supply a terminal proof profile.
pub fn terminal_store(_effort: &Effort) -> Option<super::credentials::Memory> {
    #[cfg(feature = "testing")]
    return terminal::store(_effort);
    #[cfg(not(feature = "testing"))]
    None
}

#[derive(Default)]
struct Listing {
    models: BTreeMap<String, Format>,
    effort: BTreeMap<String, Levels>,
}

#[cfg(test)]
pub(super) fn exercise_zen(endpoint: &Endpoint, args: &[&str]) {
    let key = Credential::api_key(opencode::PUBLIC_KEY);
    let client = Client::new(Provider::Zen, endpoint, &key).unwrap();
    client.run(options(args).unwrap().0).unwrap();
}

#[cfg(test)]
pub(super) fn exercise_anthropic(endpoint: &Endpoint) {
    let key = Credential::api_key("synthetic");
    for client in [
        Client::new(Provider::Anthropic, endpoint, &key).unwrap(),
        Client::plan(Provider::Anthropic, endpoint, &key).unwrap(),
    ] {
        client.run(Operation::List).unwrap();
        client.run(Operation::Test("fixture")).unwrap();
    }
}

struct Client<'a> {
    provider: Provider,
    endpoint: &'a Endpoint,
    auth: String,
    plan: bool,
    account: Option<String>,
    codex: openai::CodexClient,
    interrupt: Interrupt,
}

impl<'a> Client<'a> {
    fn new(
        provider: Provider,
        endpoint: &'a Endpoint,
        credential: &Credential,
    ) -> Result<Self, String> {
        let secret = credential.secret();
        if secret.is_empty() || secret.chars().any(char::is_control) {
            return Err("The API key is invalid.".into());
        }
        let auth = if provider == Provider::Anthropic {
            secret.to_owned()
        } else {
            format!("Bearer {secret}")
        };
        Ok(Self {
            provider,
            endpoint,
            auth,
            plan: false,
            account: None,
            codex: openai::CodexClient::new(),
            interrupt: Interrupt::default(),
        })
    }

    fn plan(provider: Provider, endpoint: &'a Endpoint, key: &Credential) -> Result<Self, String> {
        if !key.secret().bytes().all(|b| b.is_ascii_graphic()) {
            return Err("Invalid subscription access token.".into());
        }
        let mut client = Self::new(provider, endpoint, key)?;
        if provider == Provider::Anthropic {
            client.auth.insert_str(0, "Bearer ");
        }
        client.plan = true;
        client.account = key
            .authorization
            .as_deref()
            .and_then(|grant| grant["chatgpt_account_id"].as_str())
            .map(str::to_owned);
        Ok(client)
    }

    fn headers(&self, stream: bool) -> Vec<(&str, &str)> {
        if self.provider == Provider::Anthropic {
            return claude::catalog_headers(&self.auth, self.plan, stream);
        }
        if self.provider == Provider::OpenAi {
            return openai::catalog_headers(
                &self.auth,
                stream,
                self.plan.then_some(&self.codex),
                self.account.as_deref(),
            );
        }
        opencode::catalog_headers(&self.auth, stream)
    }

    fn run(&self, operation: Operation<'_>) -> Result<String, String> {
        match operation {
            Operation::List | Operation::Refresh => self.list(),
            Operation::Connection => {
                self.model_page(self.provider.models_path())?;
                Ok(format!("{}: connection OK.\n", self.provider.id()))
            }
            Operation::Test(id) => {
                let id = model_id(self.provider, id)?;
                let format = match self.provider {
                    Provider::Anthropic => Format::Messages,
                    Provider::OpenAi => Format::Chat,
                    Provider::Zen => self
                        .models()?
                        .remove(id)
                        .ok_or("Model has no verified free Zen route.")?,
                    Provider::Antigravity => Format::Messages,
                };
                if self.interrupt.is_set() {
                    return Err("Cancelled.".into());
                }
                self.test_model(id, format)?;
                Ok(format!("{}::{id}: OK.\n", self.provider.id()))
            }
            Operation::TestAll => {
                let models = self.models()?;
                if models.is_empty() {
                    return Err("The catalog has no models to test.".into());
                }
                report(
                    models
                        .into_iter()
                        .take_while(|_| !self.interrupt.is_set())
                        .map(|(id, format)| {
                            let name = format!("{}::{id}", self.provider.id());
                            let outcome =
                                self.test_model(&id, format).map(|()| "  OK.\n".to_owned());
                            (name, outcome)
                        }),
                )
            }
        }
    }

    fn list(&self) -> Result<String, String> {
        self.list_with_effort(&mut BTreeMap::new())
    }

    fn list_with_effort(&self, effort: &mut BTreeMap<String, Levels>) -> Result<String, String> {
        let listing = self.listing()?;
        *effort = listing.effort;
        let models = listing.models;
        if models.is_empty() {
            return Ok(format!(
                "{}: no eligible models listed.\n",
                self.provider.id()
            ));
        }
        let mut text = String::new();
        for (id, format) in models {
            if self.provider == Provider::Zen {
                let _ = writeln!(text, "{}::{id} ({})", self.provider.id(), format.name());
            } else {
                let _ = writeln!(text, "{}::{id}", self.provider.id());
            }
        }
        Ok(text)
    }

    fn models(&self) -> Result<BTreeMap<String, Format>, String> {
        Ok(self.listing()?.models)
    }

    fn listing(&self) -> Result<Listing, String> {
        let base = self.provider.models_path();
        let mut path = base.to_owned();
        let mut cursors = BTreeSet::new();
        let mut models = BTreeMap::new();
        let mut effort = BTreeMap::new();
        loop {
            let page = self.model_page(&path)?;
            let rows = page["data"].as_array().expect("model_page checks data");
            for row in rows {
                let Some(id) = row["id"].as_str().filter(|id| valid_id(id)) else {
                    continue;
                };
                let format = match self.provider {
                    Provider::Anthropic => Some(Format::Messages),
                    Provider::OpenAi => Some(Format::Chat),
                    Provider::Zen => zen_format(row),
                    Provider::Antigravity => None,
                };
                if self.provider != Provider::Zen {
                    let levels = Levels::parse(row);
                    if !levels.choices.is_empty() || levels.max_output_tokens.is_some() {
                        effort.insert(id.to_owned(), levels);
                    }
                }
                models
                    .entry(id.to_owned())
                    .and_modify(|seen| {
                        if *seen != format {
                            *seen = None;
                        }
                    })
                    .or_insert(format);
            }
            if self.provider != Provider::Anthropic || page["has_more"] != true {
                break;
            }
            let cursor = page["last_id"]
                .as_str()
                .filter(|id| !id.is_empty())
                .ok_or("Model listing omitted its next page cursor.")?;
            if !cursors.insert(cursor.to_owned()) {
                return Err("Model listing repeated its page cursor.".into());
            }
            path = format!("{base}?after_id={}", encode_component(cursor));
        }
        let models = models
            .into_iter()
            .filter_map(|(id, format)| Some((id, format?)))
            .collect();
        Ok(Listing { models, effort })
    }

    fn model_page(&self, path: &str) -> Result<Value, String> {
        let reply = response(http::discovery(
            self.endpoint,
            path,
            &self.headers(false),
            None,
            Some(&self.interrupt),
        ))?;
        let page = read_json(reply)?;
        if !page["data"].is_array() {
            return Err("The provider sent an invalid model listing.".into());
        }
        Ok(page)
    }

    fn test_model(&self, id: &str, format: Format) -> Result<(), String> {
        let stream = self.provider == Provider::Zen;
        let body = format.request(id, stream).to_string();
        let mut headers = self.headers(stream);
        if self.provider == Provider::Zen && format == Format::Messages {
            headers.push(claude::VERSION_HEADER);
        }
        let path = if self.plan && self.provider == Provider::Anthropic {
            claude::PLAN_MESSAGES
        } else {
            format.path(self.provider)
        };
        let reply = response(http::discovery(
            self.endpoint,
            path,
            &headers,
            Some(body.as_bytes()),
            Some(&self.interrupt),
        ))?;
        if stream
            && reply
                .header("content-type")
                .is_some_and(|name| name.starts_with("text/event-stream"))
        {
            return check_stream(reply, format);
        }
        let json = read_json(reply)?;
        if let Some(error) = zen_refusal(&json) {
            return Err(error.into());
        }
        if format.has_text(&json) {
            Ok(())
        } else {
            Err("The model returned no text.".into())
        }
    }
}

/// The TUI has already asked about environment keys. Never re-read them here.
pub fn interactive(
    provider: &str,
    args: &[&str],
    selected: Result<Option<Credential>, crate::application::chat::StoreError>,
    stop: &Interrupt,
    effort: &mut BTreeMap<String, Levels>,
) -> Result<String, String> {
    let provider = Provider::parse(provider)?;
    let (operation, label) = options(args)?;
    if stop.is_set() {
        return Err("Cancelled.".into());
    }
    let credential = if label.is_some() || provider == Provider::Zen {
        provider.credential(&Protected::open(), label, &|_| None)?
    } else {
        selected
            .map_err(|e| e.0)?
            .ok_or("Select a connected account first.")?
    };
    dispatch(provider, &credential, operation, stop, effort, &env_value)
}

/// Encode one path segment or query value, leaving only unreserved bytes.
pub(super) fn encode_component(value: &str) -> String {
    let mut encoded = String::new();
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            encoded.push(char::from(byte));
        } else {
            let _ = write!(encoded, "%{byte:02X}");
        }
    }
    encoded
}

fn valid_id(id: &str) -> bool {
    !id.is_empty() && !id.chars().any(|ch| ch.is_control() || ch.is_whitespace())
}

fn model_id(provider: Provider, selector: &str) -> Result<&str, String> {
    let id = match selector.split_once("::") {
        Some((name, id)) if name == provider.id() => id,
        Some(_) => return Err("The model belongs to a different provider.".into()),
        None => selector,
    };
    if !valid_id(id) {
        return Err("Invalid model ID.".into());
    }
    Ok(id)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Format {
    Messages,
    Chat,
    Responses,
}

impl Format {
    fn name(self) -> &'static str {
        match self {
            Self::Messages => "messages",
            Self::Chat => "chat",
            Self::Responses => "responses",
        }
    }

    fn path(self, provider: Provider) -> &'static str {
        match self {
            Self::Messages if provider == Provider::Anthropic => claude::MESSAGES,
            Self::Messages => "/messages",
            Self::Chat => "/chat/completions",
            Self::Responses => "/responses",
        }
    }

    fn request(self, model: &str, stream: bool) -> Value {
        let messages = json!([{"role": "user", "content": PROMPT}]);
        match self {
            Self::Messages => {
                json!({"model": model, "messages": messages, "max_tokens": MAX_OUTPUT, "stream": stream})
            }
            Self::Chat => {
                json!({"model": model, "messages": messages, "max_completion_tokens": MAX_OUTPUT, "stream": stream})
            }
            Self::Responses => {
                json!({"model": model, "input": PROMPT, "max_output_tokens": MAX_OUTPUT, "stream": stream, "store": false})
            }
        }
    }

    fn has_text(self, json: &Value) -> bool {
        match self {
            Self::Messages => items(&json["content"])
                .any(|part| part["type"] == "text" && nonempty(&part["text"])),
            Self::Chat => {
                items(&json["choices"]).any(|choice| nonempty(&choice["message"]["content"]))
            }
            Self::Responses => items(&json["output"])
                .flat_map(|item| items(&item["content"]))
                .any(|part| part["type"] == "output_text" && nonempty(&part["text"])),
        }
    }

    fn has_delta(self, json: &Value) -> bool {
        match self {
            Self::Messages => {
                (json["type"] == "content_block_delta"
                    && json["delta"]["type"] == "text_delta"
                    && nonempty(&json["delta"]["text"]))
                    || (json["type"] == "content_block_start"
                        && json["content_block"]["type"] == "text"
                        && nonempty(&json["content_block"]["text"]))
            }
            Self::Chat => {
                items(&json["choices"]).any(|choice| nonempty(&choice["delta"]["content"]))
            }
            Self::Responses => {
                json["type"] == "response.output_text.delta" && nonempty(&json["delta"])
            }
        }
    }
}

fn items(value: &Value) -> impl Iterator<Item = &Value> {
    value.as_array().into_iter().flatten()
}

fn nonempty(value: &Value) -> bool {
    value.as_str().is_some_and(|text| !text.trim().is_empty())
}

fn zen_format(row: &Value) -> Option<Format> {
    let costs: Vec<_> = ["pricing", "cost"]
        .into_iter()
        .filter_map(|key| row.get(key))
        .collect();
    let free = row.get("free").and_then(Value::as_bool);
    if free == Some(false)
        || (costs.is_empty() && free != Some(true))
        || !costs.into_iter().all(zero_cost)
    {
        return None;
    }
    let api = match row.get("api") {
        None => None,
        Some(value) => {
            let entries = value.as_object()?;
            if entries.len() != 1 {
                return None;
            }
            let (name, metadata) = entries.iter().next()?;
            let format = declared_format(&Value::String(name.clone()))?;
            let expected = match format {
                Format::Chat | Format::Responses => opencode::DECLARED_OPENAI_BASE,
                Format::Messages => opencode::DECLARED_ANTHROPIC_BASE,
            };
            if metadata["base_url"] != expected {
                return None;
            }
            Some(format)
        }
    };
    let mut declarations = ["format", "protocol", "endpoint"]
        .into_iter()
        .filter_map(|key| row.get(key));
    let format = match api {
        Some(f) => f,
        None => declared_format(declarations.next()?)?,
    };
    declarations
        .all(|value| declared_format(value) == Some(format))
        .then_some(format)
}

fn zero_cost(value: &Value) -> bool {
    let Some(costs) = value.as_object() else {
        return false;
    };
    if let Some(text) = costs.get("text") {
        fn free_tree(v: &Value) -> bool {
            match v {
                Value::Object(fields) => !fields.is_empty() && fields.values().all(free_tree),
                Value::Number(n) => n.as_f64() == Some(0.0),
                _ => false,
            }
        }
        return text["input"]["price"].as_f64() == Some(0.0)
            && text["output"]["price"].as_f64() == Some(0.0)
            && free_tree(value);
    }
    let input = costs.get("input").or_else(|| costs.get("prompt"));
    let output = costs.get("output").or_else(|| costs.get("completion"));
    input.is_some()
        && output.is_some()
        && costs.values().all(|cost| match cost {
            Value::Number(number) => number.as_f64() == Some(0.0),
            Value::String(text) => {
                !text.is_empty()
                    && text.bytes().any(|ch| ch == b'0')
                    && text.bytes().all(|ch| ch == b'0' || ch == b'.')
                    && text.bytes().filter(|&ch| ch == b'.').count() <= 1
            }
            _ => false,
        })
}

fn declared_format(value: &Value) -> Option<Format> {
    let name = value.as_str()?;
    // A declaration selects a codec. The request still uses Ryuzi's fixed Zen base URL.
    let name = name
        .strip_prefix("/zen/v1")
        .or_else(|| name.strip_prefix("/v1"))
        .unwrap_or(name);
    match name {
        "messages" | "anthropic-messages" | "/messages" => Some(Format::Messages),
        "chat"
        | "chat-completions"
        | "chat_completions"
        | "openai-chat-completions"
        | "/chat/completions" => Some(Format::Chat),
        "responses" | "openai-responses" | "/responses" => Some(Format::Responses),
        _ => None,
    }
}

fn response(result: Result<Response, http::Failure>) -> Result<Response, String> {
    let reply = result.map_err(|error| match error {
        http::Failure::Connect(error) => format!("Could not connect: {error}."),
        http::Failure::Exchange(error) => format!("HTTP exchange failed: {error}."),
    })?;
    if (200..300).contains(&reply.status) {
        return Ok(reply);
    }
    let status = reply.status;
    let error = read_json_limited(reply, 64 * 1024).ok();
    let error = error
        .as_ref()
        .and_then(|v| zen_refusal(v).or_else(|| inference_error(v)));
    Err(match error {
        Some(refusal) => format!("HTTP {status}: {refusal}."),
        None => format!("HTTP {status}."),
    })
}

/// Keep only known codes and event types. Upstream messages can echo input or credentials.
fn inference_error(event: &Value) -> Option<&'static str> {
    let failure = &event["response"]["error"];
    for error in [failure, &event["error"], event] {
        let code = error["code"].as_str().or_else(|| error["type"].as_str());
        let hint=match code {
            Some("subscription_sharing_usage_limit_exceeded")=>"subscription_sharing_usage_limit_exceeded. Check ChatGPT Settings → Usage for app or plan limits",
            Some("subscription_sharing_user_not_eligible")=>"subscription_sharing_user_not_eligible. Check workspace and plan eligibility",
            Some("subscription_sharing_usage_unavailable")=>"subscription_sharing_usage_unavailable. ChatGPT cannot check usage right now",
            Some("subscription_sharing_unsupported_capability")=>"subscription_sharing_unsupported_capability. Check model and request options",
            Some("subscription_sharing_route_not_supported")=>"subscription_sharing_route_not_supported",
            Some("invalid_request_error")=>"invalid_request_error",
            Some("model_not_found")=>"model_not_found",
            Some("invalid_api_key")=>"invalid_api_key",
            Some("insufficient_quota")=>"insufficient_quota",
            Some("rate_limit_exceeded")=>"rate_limit_exceeded",
            Some("server_error")=>"server_error",
            Some("response.failed")=>"response.failed",
            Some("response.incomplete")=>"response.incomplete",
            Some("response.refusal.done")=>"response.refusal.done",
            Some("response.cancelled")=>"response.cancelled",
            Some("error")=>"error",
            _=>continue,
        };
        return Some(hint);
    }
    None
}

pub(super) fn zen_refusal(json: &Value) -> Option<&'static str> {
    let error = &json["error"];
    [
        error,
        &error["type"],
        &error["name"],
        &error["code"],
        &json["type"],
        &json["name"],
        &json["code"],
    ]
    .into_iter()
    .find_map(|value| match value.as_str()? {
        "FreeUsageLimitError" => Some("FreeUsageLimitError"),
        "FreeTierError" => Some("FreeTierError"),
        _ => None,
    })
}

pub(super) fn read_json(reply: Response) -> Result<Value, String> {
    read_json_limited(reply, MAX_LISTING_BYTES)
}

fn read_json_limited(reply: Response, limit: u64) -> Result<Value, String> {
    let mut bytes = Vec::new();
    reply
        .body()
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "Could not read the provider reply.")?;
    if bytes.len() as u64 > limit {
        return Err("The provider reply exceeded the size limit.".into());
    }
    serde_json::from_slice(&bytes).map_err(|_| "The provider sent an invalid JSON reply.".into())
}

fn check_stream(reply: Response, format: Format) -> Result<(), String> {
    let mut text = false;
    let mut complete = false;
    read_events(reply.body(), |data| {
        if data == "[DONE]" {
            complete = format != Format::Responses;
            return Ok(true);
        }
        let json: Value = serde_json::from_str(data)
            .map_err(|_| TurnError::Failed("The provider sent an invalid stream event.".into()))?;
        if let Some(error) = zen_refusal(&json) {
            return Err(TurnError::Failed(error.into()));
        }
        if let Some(code) = inference_error(&json) {
            return Err(TurnError::Failed(format!("Inference failed ({code}).")));
        }
        if json.get("error").is_some_and(|error| !error.is_null())
            || matches!(
                json["type"].as_str(),
                Some("error" | "response.failed" | "response.refusal.done" | "response.incomplete")
            )
        {
            return Err(TurnError::Failed("The provider refused inference.".into()));
        }
        text |= format.has_delta(&json);
        match format {
            Format::Messages => complete |= json["type"] == "message_stop",
            Format::Chat => {
                complete |=
                    items(&json["choices"]).any(|choice| choice["finish_reason"].is_string())
            }
            Format::Responses => {
                complete |= matches!(json["type"].as_str(), Some("response.completed"));
                text |= complete && format.has_text(&json["response"]);
            }
        }
        Ok(complete && format != Format::Chat)
    })
    .map_err(|error| match error {
        TurnError::Failed(message) => message,
        _ => "Could not read the provider stream.".into(),
    })?;
    if !complete {
        return Err("The model stream ended early.".into());
    }
    if !text {
        return Err("The model returned no text.".into());
    }
    Ok(())
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write as _};
    use std::net::TcpListener;
    use std::thread;
    use std::time::Duration;

    #[test]
    fn effort_requires_qualified_levels_and_validates_the_default_and_cap() {
        let effort = Effort::from_settings(&json!({"modelSettings":{
            "same":{"effortLevels":["medium"],"defaultEffort":"medium"},
            "anthropic::same":{"effortLevels":["low","high","max"],"defaultEffort":"low",
                "effortCaps":{"xhigh":"high","medium":"bogus"}},
            "anthropic::backup":{"effortLevels":["medium"],"effortLevel":"medium"},
            "openai::broken":{"effortLevels":["low"],"defaultEffort":"max"}
        }}));
        assert!(effort.select("openai", "same", "medium").is_err());
        assert!(effort.level("openai", "broken").is_err());
        assert_eq!(effort.select("anthropic", "same", "xhigh").unwrap(), "high");
        assert!(effort.select("anthropic", "same", "medium").is_err());
        assert_eq!(
            effort.level("anthropic", "same").unwrap().as_deref(),
            Some("high")
        );
        assert_eq!(
            effort.level("anthropic", "backup").unwrap().as_deref(),
            Some("medium")
        );
        assert_eq!(effort.select("anthropic", "same", "max").unwrap(), "max");
        assert_eq!(effort.level("openai", "same").unwrap(), None);
    }

    /// A workflow agent's numeric effort asks for none, not even the level in force
    /// (fixtures/background/workflow-model-print.json, base, probe 17).
    #[test]
    fn a_request_that_asks_for_no_effort_names_no_level() {
        let effort = Effort::default();
        let level = |asked| {
            effort
                .level_asked("anthropic", "claude-opus-5-5", asked)
                .unwrap()
        };
        assert_eq!(level(Some("low")).as_deref(), Some("low"));
        assert_eq!(level(None).as_deref(), Some("medium"));
        assert_eq!(level(Some(NO_EFFORT)), None);
    }

    /// A profile with no settings and no listing: the comparator's own rule answers for a
    /// first-party Model (fixtures/print/effort-levels.json, fixtures/print/effort-and-budget.json).
    #[test]
    fn effort_of_an_anthropic_model_follows_the_comparator_rule_without_a_listing() {
        let effort = Effort::default();
        let select = |model: &str, level: &str| effort.select("anthropic", model, level);
        for model in [
            "claude-opus-5-5",
            "claude-haiku-5-5",
            "claude-fable-5-2[1m]",
            "claude-opus-5-6",
            "claude-sonnet-5-6",
        ] {
            for level in ["low", "medium", "high", "xhigh", "max"] {
                assert_eq!(select(model, level).as_deref(), Ok(level), "{model}");
            }
        }
        for model in ["claude-sonnet-4-6", "claude-opus-4-6"] {
            assert_eq!(select(model, "xhigh").as_deref(), Ok("high"), "{model}");
            assert_eq!(select(model, "max").as_deref(), Ok("max"), "{model}");
        }
        for level in ["xhigh", "max"] {
            assert_eq!(
                select("claude-opus-4-5-20251101", level).as_deref(),
                Ok("high")
            );
        }
        assert_eq!(
            select("claude-opus-4-5-20251101", "low").as_deref(),
            Ok("low")
        );
        for model in [
            "claude-haiku-4-5",
            "claude-haiku-4-5-20251001",
            "claude-sonnet-4-5-20250929",
            "claude-sonnet-4-20250514",
            "claude-opus-4-1-20250805",
            "claude-opus-4-20250514",
            "claude-opus-4-0",
            "claude-3-7-sonnet-20250219",
        ] {
            assert_eq!(
                select(model, "medium"),
                Err(format!("Effort not supported for {model}"))
            );
        }
        // Unchosen, the Model's built-in default is sent (see the test below).
        assert_eq!(
            effort.level("anthropic", "claude-fable-5-2").as_ref(),
            Ok(&Some("medium".to_owned()))
        );
        // Other Providers and IDs the rule does not know keep to the listing and settings.
        assert!(effort
            .select("openai", "claude-opus-5-5", "medium")
            .is_err());
        assert!(select("anthropic-default", "medium").is_err());
        // Levels a listing or settings name still decide.
        let named = Effort::from_settings(&json!({"modelSettings":{
            "anthropic::claude-opus-5-5":{"effortLevels":["low"]}
        }}));
        assert!(named
            .select("anthropic", "claude-opus-5-5", "medium")
            .is_err());
        named.refresh(
            "anthropic",
            [(
                "claude-opus-5-5".to_owned(),
                Levels::parse(&json!({"effort_levels":["medium"]})),
            )]
            .into(),
        );
        assert_eq!(
            named
                .select("anthropic", "claude-opus-5-5", "medium")
                .as_deref(),
            Ok("medium")
        );
        assert!(named.select("anthropic", "claude-opus-5-5", "low").is_err());
    }

    #[test]
    /// Without a chosen level or a named default, a first-party Model that takes effort gets the
    /// comparator's built-in default (fixtures/print/effort-levels.json, the case without an
    /// option); a Model without effort gets none, and a default from settings wins.
    fn effort_default_of_an_anthropic_model_follows_the_comparator_rule() {
        let effort = Effort::default();
        let level = |model: &str| effort.level("anthropic", model).unwrap();
        for model in [
            "claude-opus-5-5",
            "claude-sonnet-5-5",
            "claude-haiku-5-5",
            "claude-fable-5-2[1m]",
            "claude-mythos-5-2",
            "claude-opus-5-6",
            "claude-sonnet-5-6",
        ] {
            assert_eq!(level(model).as_deref(), Some("medium"), "{model}");
        }
        assert_eq!(level("claude-opus-4-7").as_deref(), Some("xhigh"));
        for model in [
            "claude-opus-4-6",
            "claude-sonnet-4-6",
            "claude-opus-4-5-20251101",
        ] {
            assert_eq!(level(model).as_deref(), Some("high"), "{model}");
        }
        for model in [
            "claude-haiku-4-5",
            "claude-3-7-sonnet-20250219",
            "anthropic-default",
        ] {
            assert_eq!(level(model), None, "{model}");
        }
        assert_eq!(effort.level("openai", "claude-opus-5-5"), Ok(None));
        let named = Effort::from_settings(&json!({"modelSettings":{
            "anthropic::claude-opus-5-5":{"defaultEffort":"low"}
        }}));
        assert_eq!(
            named
                .level("anthropic", "claude-opus-5-5")
                .unwrap()
                .as_deref(),
            Some("low")
        );
    }

    #[test]
    fn settings_cannot_enable_unsupported_antigravity_effort() {
        let effort = Effort::from_settings(&json!({"modelSettings":{
            "antigravity::example":{"effortLevels":["high"],"defaultEffort":"high"}
        }}));
        assert!(effort.select("antigravity", "example", "high").is_err());
        assert!(effort.level("antigravity", "example").is_err());
    }

    #[test]
    fn effort_from_anthropic_capabilities_excludes_unsupported_levels() {
        let levels = Levels::parse(&json!({"capabilities":{"effort":{
            "supported":true,"low":{"supported":true},"medium":{"supported":false},
            "high":{"supported":true},"max":{"supported":false}
        }}}));
        assert_eq!(levels.choices, ["low", "high"]);
    }

    #[test]
    fn effort_listing_controls_both_native_request_bodies() {
        use crate::application::chat::Request;
        use crate::application::retry::Interrupt;
        let (endpoint, worker) = serve(vec![
            json_reply(
                json!({"data":[{"id":"example","effort_levels":["low","high"],"default_effort":"low"}]}),
            ),
            json_reply(
                json!({"data":[{"id":"example","supported_reasoning_levels":[{"effort":"medium"}],"default_reasoning_level":"medium"}]}),
            ),
            ("400 Bad Request", "application/json", "{}".into()),
            ("400 Bad Request", "application/json", "{}".into()),
        ]);
        let key = Credential::api_key("fixture");
        let effort = Effort::default();
        for provider in [Provider::Anthropic, Provider::OpenAi] {
            let listing = Client::new(provider, &endpoint, &key)
                .unwrap()
                .listing()
                .unwrap();
            effort.refresh(provider.id(), listing.effort);
        }
        assert!(effort.select("openai", "example", "high").is_err());
        effort.select("anthropic", "example", "high").unwrap();
        let var = |name: &str| {
            name.ends_with("BASE_URL")
                .then(|| format!("http://{}/api", endpoint.host_header()))
        };
        let mut anthropic = super::super::anthropic::Anthropic::new(var);
        let mut openai = super::super::openai::OpenAi::new(var);
        anthropic.effort = effort.clone();
        openai.effort = effort;
        let request = Request {
            model: "example".into(),
            messages: vec![crate::domain::session::Message::User("Hello".into())],
            tools: vec![],
            context: Default::default(),
        };
        let adapters: [&dyn crate::application::chat::Provider; 2] = [&anthropic, &openai];
        for adapter in adapters {
            assert!(matches!(
                adapter.stream(
                    &request,
                    &key,
                    &mut |_| {},
                    &mut |_| {},
                    &Interrupt::default()
                ),
                Err(TurnError::Answered(_))
            ));
        }
        let requests = worker.join().unwrap();
        assert_eq!(requests[2].body["output_config"]["effort"], "high");
        assert_eq!(requests[3].body["reasoning_effort"], "medium");
    }

    #[test]
    fn options_accept_account_on_either_side_and_reject_conflicts() {
        assert!(matches!(
            options(&["--account", "work account", "--test", "openai::sample"]),
            Ok((Operation::Test("openai::sample"), Some("work account")))
        ));
        assert!(matches!(
            options(&["--connection", "--account", "work"]),
            Ok((Operation::Connection, Some("work")))
        ));
        assert!(options(&["--refresh", "--test-all"]).is_err());
        assert!(options(&["--account", "--connection"]).is_err());
        assert!(model_id(Provider::OpenAi, "anthropic::sample").is_err());
    }

    #[test]
    fn zen_requires_explicit_free_pricing_and_a_known_unambiguous_format() {
        for (row, expected) in [
            (
                json!({"free":true,"format":"messages"}),
                Some(Format::Messages),
            ),
            (
                json!({"cost":{"input":0,"output":0},"endpoint":"/zen/v1/responses"}),
                Some(Format::Responses),
            ),
            (
                json!({"pricing":{"prompt":"0.0","completion":"0"},"protocol":"chat"}),
                Some(Format::Chat),
            ),
            (json!({"id":"unknown-free","format":"chat"}), None),
            (json!({"id":"unknown-protocol","free":true}), None),
            (
                json!({"free":true,"format":"chat","protocol":"messages"}),
                None,
            ),
            (
                json!({"free":true,"cost":{"input":0,"output":1},"format":"chat"}),
                None,
            ),
            (
                json!({"cost":{"input":0,"output":0,"cache_read":0.1},"format":"chat"}),
                None,
            ),
            (json!({"cost":{"input":0},"format":"chat"}), None),
            (
                json!({"free":true,"endpoint":"https://example.test/responses"}),
                None,
            ),
        ] {
            assert_eq!(zen_format(&row), expected, "{row}");
        }
    }

    pub(in crate::adapters::output) struct WireRequest {
        pub(in crate::adapters::output) line: String,
        pub(in crate::adapters::output) head: String,
        pub(in crate::adapters::output) body: Value,
    }

    pub(in crate::adapters::output) fn serve(
        replies: Vec<(&'static str, &'static str, String)>,
    ) -> (Endpoint, thread::JoinHandle<Vec<WireRequest>>) {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let endpoint =
            Endpoint::parse(&format!("http://{}/api", listener.local_addr().unwrap())).unwrap();
        let worker = thread::spawn(move || {
            replies.into_iter().map(|(status, media_type, reply)| {
                let (socket, _) = listener.accept().unwrap();
                socket.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
                let mut reader = BufReader::new(socket);
                let mut line = String::new();
                assert_ne!(reader.read_line(&mut line).unwrap(), 0);
                let mut head = String::new();
                let mut length = 0;
                loop {
                    let mut header = String::new();
                    assert_ne!(reader.read_line(&mut header).unwrap(), 0);
                    if header == "\r\n" {
                        break;
                    }
                    if let Some((name, value)) = header.split_once(':') {
                        if name.eq_ignore_ascii_case("Content-Length") {
                            length = value.trim().parse().unwrap();
                        }
                    }
                    head.push_str(&header);
                }
                let mut bytes = vec![0; length];
                reader.read_exact(&mut bytes).unwrap();
                let body = if bytes.is_empty() {
                    Value::Null
                } else if head.to_ascii_lowercase().contains("content-encoding: gzip\r\n") {
                    serde_json::from_reader(flate2::read::GzDecoder::new(&bytes[..])).unwrap()
                } else {
                    serde_json::from_slice(&bytes).unwrap()
                };
                if status == "reset" {
                    // Close with a TCP reset before sending any response bytes.
                    socket2::SockRef::from(reader.get_ref()).set_linger(Some(Duration::ZERO)).unwrap();
                    return WireRequest { line, head, body };
                }
                write!(
                    reader.get_mut(),
                    "HTTP/1.1 {status}\r\nContent-Type: {media_type}\r\nContent-Length: {}\r\n\r\n{reply}",
                    reply.len()
                ).unwrap();
                WireRequest { line, head, body }
            }).collect()
        });
        (endpoint, worker)
    }

    fn json_reply(value: Value) -> (&'static str, &'static str, String) {
        ("200 OK", "application/json", value.to_string())
    }

    #[test]
    fn codex_inspection_and_effort_follow_the_request_account() {
        use super::super::{credentials::Memory, openai::OpenAi};
        use crate::application::chat::Chat;

        let adapter = Arc::new(OpenAi::new(|_| None));
        let effort = adapter.effort.clone();
        let mut chat = Chat::new(vec![adapter], Box::<Memory>::default());
        let (endpoint, worker) = serve(vec![
            json_reply(json!({"models":[{
                "slug":"shared","visibility":"list","context_window":272000,
                "max_context_window":400000,"max_output_tokens":8192,
                "supported_reasoning_levels":[{"effort":"low"},{"effort":"high"}],
                "default_reasoning_level":"high","priority":3,
                "input_modalities":["text","image"],"supports_parallel_tool_calls":false,
                "supports_reasoning_summaries":true,"supports_reasoning_summary_parameter":false
            }]})),
            json_reply(json!({"models":[{
                "slug":"shared","visibility":"list","max_context_window":64000,
                "max_output_tokens":2048,"supported_reasoning_levels":[{"effort":"low"}],
                "default_reasoning_level":"low","input_modalities":["text"]
            },{"slug":"extra","visibility":"list","context_window":1234}]})),
        ]);
        let key = |id: &str| {
            Credential::oauth(
                json!({"plan_provider":"openai","access_token":"synthetic"}),
                Some(id.into()),
            )
            .unwrap()
        };
        for id in ["one", "two"] {
            let credential = key(id).with_access_token("synthetic".into());
            let client = Client::plan(Provider::OpenAi, &endpoint, &credential).unwrap();
            let mut entries = BTreeMap::new();
            let list = responses_catalog(&client, Operation::List, &mut entries).unwrap();
            effort.refresh_codex(
                codex_account(&credential).unwrap().into(),
                list.lines().map(str::to_owned).collect(),
                entries,
            );
        }
        worker.join().unwrap();
        assert_eq!(
            effort.levels("openai", "shared").codex.image_input,
            Some(false)
        );
        // Keep the picker on two while routing to each account. Fixed counts are cached.
        for (id, window, output, default) in
            [("one", 272000, 8192, "high"), ("two", 64000, 2048, "low")]
        {
            chat.select_account("openai", id, key(id)).unwrap();
            chat.choose_headless("openai::shared").unwrap();
            let counts = chat
                .inspection()
                .unwrap()
                .count(vec![], &Interrupt::default())
                .unwrap();
            assert_eq!(counts.limits.context_window, Some(window));
            assert_eq!(counts.limits.max_output_tokens, Some(output));
            assert_eq!(
                effort
                    .openai_level("shared", &key(id), None)
                    .unwrap()
                    .as_deref(),
                Some(default)
            );
            // A short helper request asks for a level of its own.
            let asked = effort.openai_level("shared", &key(id), Some("low"));
            assert_eq!(asked.unwrap().as_deref(), Some("low"));
        }
        assert_eq!(effort.activate_codex("one").unwrap(), ["openai::shared"]);
        let entry = effort.levels("openai", "shared");
        assert_eq!(entry.choices, ["low", "high"]);
        assert_eq!(entry.codex.max_context_window, Some(400000));
        assert_eq!(entry.codex.priority, Some(3));
        assert_eq!(entry.codex.image_input, Some(true));
        assert_eq!(entry.codex.supports_parallel_tool_calls, Some(false));
        assert_eq!(entry.codex.supports_reasoning_summaries, Some(true));
        assert_eq!(
            entry.codex.supports_reasoning_summary_parameter,
            Some(false)
        );
        assert_eq!(
            effort.codex_limits("extra", &key("one")),
            ModelLimits::default()
        );
        assert_eq!(
            effort.codex_limits("shared", &key("third")),
            ModelLimits::default()
        );
        assert_eq!(
            effort
                .openai_level("shared", &Credential::api_key("key"), None)
                .unwrap(),
            None
        );
        effort.forget_codex("one");
        assert!(effort.activate_codex("one").is_none());
        assert_eq!(
            effort.activate_codex("two").unwrap(),
            ["openai::shared", "openai::extra"]
        );
    }

    #[test]
    fn invalid_codex_windows_leave_other_members_and_old_settings_intact() {
        let effort = Effort::from_settings(&json!({"modelSettings":{"openai::old":{
            "effortLevels":["low"],"defaultEffort":"low","maxOutputTokens":512
        }}}));
        assert_eq!(
            effort.level("openai", "old").unwrap().as_deref(),
            Some("low")
        );
        let old = effort.levels("openai", "old");
        assert_eq!(old.max_output_tokens, Some(512));
        assert_eq!(old.codex.context_window, None);
        for invalid in [json!(null), json!(0), json!(-1), json!("9000"), json!(1.5)] {
            let entry = Levels::codex(&json!({
                "context_window":invalid,"max_context_window":0,"max_output_tokens":2048,
                "supported_reasoning_levels":[{"effort":"low"}],"default_reasoning_level":"low",
                "supports_parallel_tool_calls":true
            }));
            assert_eq!(entry.codex.context_window, None);
            assert_eq!(entry.codex.max_context_window, None);
            assert_eq!(entry.max_output_tokens, Some(2048));
            assert_eq!(entry.choices, ["low"]);
            assert_eq!(entry.default.as_deref(), Some("low"));
            assert_eq!(entry.codex.supports_parallel_tool_calls, Some(true));
        }
    }

    #[test]
    fn codex_listing_orders_visible_models_by_priority() {
        let (endpoint, worker) = serve(vec![json_reply(json!({"models":[
            {"slug":"last","visibility":"list","priority":9},
            {"slug":"hidden","visibility":"hide","priority":0,"context_window":123},
            {"slug":"z","visibility":"list","priority":1},
            {"slug":"a","visibility":"list","priority":1}
        ]}))]);
        let key = Credential::api_key("synthetic-plan");
        let client = Client::plan(Provider::OpenAi, &endpoint, &key).unwrap();
        let mut entries = BTreeMap::new();
        let list = responses_catalog(&client, Operation::List, &mut entries).unwrap();
        worker.join().unwrap();
        assert_eq!(list, "openai::z\nopenai::a\nopenai::last\n");
        assert!(!entries.contains_key("hidden"));
        assert!(entries.contains_key("z"));
    }

    #[test]
    fn registered_codex_lists_visible_models_and_probes_only_the_selected_one() {
        let catalog = json!({"models":[{"slug":"visible","visibility":"list","supported_reasoning_levels":[{"effort":"high"}]},{"slug":"hidden","visibility":"hide"}]});
        let (endpoint, worker) = serve(vec![
            json_reply(catalog.clone()),
            json_reply(catalog),
            (
                "200 OK",
                "text/event-stream",
                concat!(
                    "data: {\"type\":\"response.output_text.delta\",\"delta\":\"OK\"}\n\n",
                    "data: {\"type\":\"response.completed\"}\n\n"
                )
                .into(),
            ),
        ]);
        let key = Credential::api_key("synthetic-plan");
        let client = Client::plan(Provider::OpenAi, &endpoint, &key).unwrap();
        let mut effort = BTreeMap::new();
        assert_eq!(
            responses_catalog(&client, Operation::List, &mut effort).unwrap(),
            "openai::visible\n"
        );
        assert_eq!(effort["visible"].choices, ["high"]);
        responses_catalog(&client, Operation::Test("visible"), &mut effort).unwrap();
        let requests = worker.join().unwrap();
        for req in &requests {
            assert!(req
                .head
                .contains("Authorization: Bearer synthetic-plan\r\n"));
            assert!(req.head.contains("User-Agent: codex_cli_rs/0.177.4 ("));
            assert!(req.head.contains("originator: codex_cli_rs\r\n"));
        }
        assert_eq!(
            requests[0].line,
            "GET /api/models?client_version=0.177.4 HTTP/1.1\r\n"
        );
        assert_eq!(requests[2].line, "POST /api/responses HTTP/1.1\r\n");
        assert_eq!(
            requests[2].body["input"],
            json!([{"role":"user","content":PROMPT}])
        );
        assert!(requests[2].body.get("tools").is_none());
        assert_eq!(requests[2].body["store"], false);
        assert_eq!(requests[2].body["stream"], true);
    }

    #[test]
    fn registered_claude_lists_and_probes_with_bearer_only() {
        let (endpoint, worker) = serve(vec![
            json_reply(json!({"data":[{"id":"fixture"}]})),
            json_reply(json!({"content":[{"type":"text","text":"OK"}]})),
        ]);
        let key = Credential::api_key("synthetic-plan");
        let client = Client::plan(Provider::Anthropic, &endpoint, &key).unwrap();
        assert_eq!(client.run(Operation::List).unwrap(), "anthropic::fixture\n");
        client.run(Operation::Test("fixture")).unwrap();
        let requests = worker.join().unwrap();
        assert_eq!(requests[0].line, "GET /api/v1/models HTTP/1.1\r\n");
        assert_eq!(
            requests[1].line,
            "POST /api/v1/messages?beta=true HTTP/1.1\r\n"
        );
        for req in &requests {
            assert!(req
                .head
                .contains("Authorization: Bearer synthetic-plan\r\n"));
            assert!(req
                .head
                .contains("anthropic-beta: claude-code-20250219,oauth-2025-04-20,"));
            assert!(!req.head.contains("x-api-key"));
            assert!(req
                .head
                .contains("User-Agent: claude-cli/2.1.337 (external, cli)\r\n"));
        }
        assert_eq!(
            requests[1].body["messages"],
            json!([{"role":"user","content":PROMPT}])
        );
        assert!(requests[1].body.get("tools").is_none());
    }

    #[test]
    fn nested_plan_errors_never_repeat_arbitrary_messages() {
        let error = json!({"type":"response.failed","response":{"error":{"code":"subscription_sharing_usage_limit_exceeded","message":"sensitive"}}});
        let hint = inference_error(&error).unwrap();
        assert!(hint.starts_with("subscription_sharing_usage_limit_exceeded"));
        assert!(!hint.contains("sensitive"));
        assert_eq!(
            inference_error(
                &json!({"type":"response.failed","response":{"error":{"code":"sensitive"}}})
            ),
            Some("response.failed")
        );
        assert_eq!(inference_error(&json!({"type":"response.completed"})), None);
    }

    #[test]
    fn plan_catalog_preserves_order_and_excludes_hidden_or_invalid_slugs() {
        let data = json!({"models":[{"slug":"z","visibility":"list"},{"slug":"hidden","visibility":"hide"},{"slug":"bad\nvalue","visibility":"list"},{"slug":"a","visibility":"list"}]});
        assert_eq!(responses_models(&data).unwrap(), ["z", "a"]);
        assert!(responses_models(&json!({"data":[{"id":"wrong"}]})).is_err());
    }

    #[test]
    fn anthropic_listing_pages_and_a_model_test_has_only_the_fixed_prompt() {
        let (endpoint, worker) = serve(vec![
            json_reply(json!({"data":[{"id":"first"}],"has_more":true,"last_id":"a +/?"})),
            json_reply(json!({"data":[{"id":"second"}],"has_more":false})),
            json_reply(json!({"content":[{"type":"text","text":"OK"}]})),
        ]);
        let key = Credential::api_key("fixture");
        let client = Client::new(Provider::Anthropic, &endpoint, &key).unwrap();
        assert_eq!(
            client.run(Operation::List).unwrap(),
            "anthropic::first\nanthropic::second\n"
        );
        assert_eq!(
            client.run(Operation::Test("second")).unwrap(),
            "anthropic::second: OK.\n"
        );
        let requests = worker.join().unwrap();
        assert_eq!(requests[0].line, "GET /api/v1/models HTTP/1.1\r\n");
        assert_eq!(
            requests[1].line,
            "GET /api/v1/models?after_id=a%20%2B%2F%3F HTTP/1.1\r\n"
        );
        assert!(requests[0].head.contains("x-api-key: fixture\r\n"));
        assert!(requests[0]
            .head
            .contains("anthropic-version: 2023-06-01\r\n"));
        assert_eq!(requests[2].line, "POST /api/v1/messages HTTP/1.1\r\n");
        assert_eq!(
            requests[2].body,
            json!({"model":"second","messages":[{"role":"user","content":PROMPT}],"max_tokens":MAX_OUTPUT,"stream":false})
        );
    }

    #[test]
    fn openai_connection_never_infers_and_batch_keeps_redacted_failures() {
        let (endpoint, worker) = serve(vec![
            json_reply(json!({"data":[]})),
            json_reply(json!({"data":[{"id":"good"},{"id":"bad"}]})),
            (
                "401 Unauthorized",
                "application/json",
                json!({"error":{"message":"bad key fixture"}}).to_string(),
            ),
            json_reply(json!({"choices":[{"message":{"content":"OK"}}]})),
        ]);
        let key = Credential::api_key("fixture");
        let client = Client::new(Provider::OpenAi, &endpoint, &key).unwrap();
        assert_eq!(
            client.run(Operation::Connection).unwrap(),
            "openai: connection OK.\n"
        );
        let batch = client.run(Operation::TestAll).unwrap();
        assert!(batch.contains("openai::bad: HTTP 401."));
        assert!(batch.contains("openai::good\n  OK."));
        assert!(!batch.contains("fixture"));
        let requests = worker.join().unwrap();
        assert_eq!(requests[0].line, "GET /api/models HTTP/1.1\r\n");
        assert_eq!(requests[1].line, requests[0].line);
        assert_eq!(requests[2].line, "POST /api/chat/completions HTTP/1.1\r\n");
        assert!(requests[2]
            .head
            .contains("Authorization: Bearer fixture\r\n"));
        assert_eq!(requests[3].body["model"], "good");
    }

    #[test]
    fn zen_nested_pricing_and_protocol_must_be_explicit() {
        let mut row = json!({"cost":{"text":{"input":{"price":0,"cache":{"read":0}},"output":{"price":0}}},"api":{"chat-completions":{"base_url":"https://opencode.ai/inference/openai/v1"}}});
        assert!(zen_format(&row) == Some(Format::Chat));
        row["cost"]["text"]["input"]["cache"]["read"] = json!(0.01);
        assert!(zen_format(&row).is_none());
        row["cost"]["text"]["input"]["cache"]["read"] = json!(0);
        row["api"]["chat-completions"]["base_url"] = json!("https://other.invalid");
        assert!(zen_format(&row).is_none());
        row["api"] = json!({"responses":{"base_url":"https://opencode.ai/inference/openai/v1"}});
        assert!(zen_format(&row) == Some(Format::Responses));
        row["cost"]["text"]["output"] = json!({});
        assert!(zen_format(&row).is_none());
    }

    #[test]
    fn zen_batch_uses_only_verified_routes_and_reports_free_usage_refusals() {
        let (endpoint, worker) = serve(vec![
            json_reply(json!({"data":[
                {"id":"a","free":true,"format":"chat"},
                {"id":"b","free":true,"format":"messages"},
                {"id":"c","free":true,"format":"responses"},
                {"id":"paid","free":false,"format":"messages"},
                {"id":"undeclared-free","format":"chat"},
                {"id":"conflict","free":true,"format":"chat"},
                {"id":"conflict","free":false,"format":"chat"}
            ]})),
            ("429 Too Many Requests", "application/json", json!({"error":{"type":"FreeUsageLimitError"}}).to_string()),
            ("200 OK", "text/event-stream",
                "data: {\"type\":\"content_block_delta\",\"delta\":{\"type\":\"text_delta\",\"text\":\"OK\"}}\n\ndata: {\"type\":\"message_stop\"}\n\n".into()),
            ("200 OK", "text/event-stream",
                "data: {\"type\":\"response.output_text.delta\",\"delta\":\"OK\"}\n\ndata: {\"type\":\"response.completed\"}\n\n".into()),
        ]);
        let key = Credential::api_key("public");
        let text = Client::new(Provider::Zen, &endpoint, &key)
            .unwrap()
            .run(Operation::TestAll)
            .unwrap();
        assert!(text.contains("opencode-free::a: HTTP 429: FreeUsageLimitError."));
        assert!(text.contains("opencode-free::b\n  OK."));
        assert!(text.contains("opencode-free::c\n  OK."));
        assert!(
            !text.contains("paid")
                && !text.contains("undeclared-free")
                && !text.contains("conflict")
        );
        let requests = worker.join().unwrap();
        let paths: Vec<_> = requests
            .iter()
            .map(|request| request.line.as_str())
            .collect();
        assert_eq!(
            paths,
            [
                "GET /api/models HTTP/1.1\r\n",
                "POST /api/chat/completions HTTP/1.1\r\n",
                "POST /api/messages HTTP/1.1\r\n",
                "POST /api/responses HTTP/1.1\r\n",
            ]
        );
        assert!(requests
            .iter()
            .all(|r| r.head.contains("Authorization: Bearer public\r\n")
                && r.head.contains(USER_AGENT)));
        assert_eq!(requests[3].body["input"], PROMPT);
        assert_eq!(requests[3].body["store"], false);
    }
}
