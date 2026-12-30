//! Interactive plan files and ExitPlanMode (ADR 0041, plan-ctrlg-and-names-120x40.json,
//! plan-dialog-no-auto-120x40.json, plan-dialog-no-auto-outcomes-120x40.json).
use super::{Actions, Change, Effects, Grant, Judgement, ToolSpec};
use crate::domain::action::{ToolResult, ToolUse};
use crate::domain::journal::{PlanDecision, PlanFileId, PlanReview};
use crate::domain::permission::Mode;
use crate::domain::session::Message;
use ring::rand::{SecureRandom, SystemRandom};
use std::io;
use std::path::{Path, PathBuf};

/// ExitPlanMode (chunk-76wwrkmp.js, MSe): deferred in the interactive shell,
/// reads the Session's plan file from disk when the approval dialog opens.
pub const SPEC: ToolSpec = ToolSpec {
    name: "ExitPlanMode",
    description: "Present the finished plan for user approval and leave plan mode to start \
                  coding. Write the plan to the Session's plan file first; the approval dialog \
                  reads it from disk.",
    schema: r#"{"$schema":"https://json-schema.org/draft/2020-12/schema","type":"object","properties":{"allowedPrompts":{"type":"array","items":{"type":"object","properties":{"tool":{"type":"string","enum":["Bash"],"description":"The tool this prompt applies to"},"prompt":{"type":"string","description":"Semantic description of the action, e.g. \"run tests\", \"install dependencies\""}},"required":["tool","prompt"],"additionalProperties":false},"description":"Deprecated: no longer used."}},"additionalProperties":true}"#,
};

/// Refusal when ExitPlanMode is called outside plan mode (chunk-76wwrkmp.js, validateInput).
pub(super) const NOT_IN_PLAN_MODE: &str = "You are not in plan mode. To enter plan mode, call \
    the EnterPlanMode tool first. If your plan was already approved, continue with implementation.";

/// EnterPlanMode: the Model asks to enter plan mode. Deferred and offered as ExitPlanMode is. A
/// definition carries one text, which the comparator's prompt fills; its one-line description,
/// "Requests permission to enter plan mode for complex tasks requiring exploration and design",
/// has no place in a request.
pub const ENTER: ToolSpec = ToolSpec {
    name: "EnterPlanMode",
    description: ENTER_PROMPT,
    schema: r#"{"$schema":"https://json-schema.org/draft/2020-12/schema","type":"object","properties":{},"additionalProperties":false}"#,
};

/// What the Model is told about EnterPlanMode (the comparator's prompt, exact).
const ENTER_PROMPT: &str = r#"Use this tool proactively when you're about to start a non-trivial implementation task. Getting user sign-off on your approach before writing code prevents wasted effort and ensures alignment. This tool transitions you into plan mode where you can explore the codebase and design an implementation approach for user approval.

## When to Use This Tool

**Prefer using EnterPlanMode** for implementation tasks unless they're simple. Use it when ANY of these conditions apply:

1. **New Feature Implementation**: Adding meaningful new functionality
   - Example: "Add a logout button" - where should it go? What should happen on click?
   - Example: "Add form validation" - what rules? What error messages?

2. **Multiple Valid Approaches**: The task can be solved in several different ways
   - Example: "Add caching to the API" - could use Redis, in-memory, file-based, etc.
   - Example: "Improve performance" - many optimization strategies possible

3. **Code Modifications**: Changes that affect existing behavior or structure
   - Example: "Update the login flow" - what exactly should change?
   - Example: "Refactor this component" - what's the target architecture?

4. **Architectural Decisions**: The task requires choosing between patterns or technologies
   - Example: "Add real-time updates" - WebSockets vs SSE vs polling
   - Example: "Implement state management" - Redux vs Context vs custom solution

5. **Multi-File Changes**: The task will likely touch more than 2-3 files
   - Example: "Refactor the authentication system"
   - Example: "Add a new API endpoint with tests"

6. **Unclear Requirements**: You need to explore before understanding the full scope
   - Example: "Make the app faster" - need to profile and identify bottlenecks
   - Example: "Fix the bug in checkout" - need to investigate root cause

7. **User Preferences Matter**: The implementation could reasonably go multiple ways
   - If you would use AskUserQuestion to clarify the approach, use EnterPlanMode instead
   - Plan mode lets you explore first, then present options with context

## When NOT to Use This Tool

Only skip EnterPlanMode for simple tasks:
- Single-line or few-line fixes (typos, obvious bugs, small tweaks)
- Adding a single function with clear requirements
- Tasks where the user has given very specific, detailed instructions
- Pure research/exploration tasks

## What Happens in Plan Mode

In plan mode, you'll:
1. Thoroughly explore the codebase using Glob, Grep, and Read
2. Understand existing patterns and architecture
3. Design an implementation approach
4. Present your plan to the user for approval
5. Use AskUserQuestion if you need to clarify approaches
6. Exit plan mode with ExitPlanMode when ready to implement

## Examples

### GOOD - Use EnterPlanMode:
User: "Add user authentication to the app"
- Requires architectural decisions (session vs JWT, where to store tokens, middleware structure)

User: "Optimize the database queries"
- Multiple approaches possible, need to profile first, significant impact

User: "Implement dark mode"
- Architectural decision on theme system, affects many components

User: "Add a delete button to the user profile"
- Seems simple but involves: where to place it, confirmation dialog, API call, error handling, state updates

User: "Update the error handling in the API"
- Affects multiple files, user should approve the approach

### BAD - Don't use EnterPlanMode:
User: "Fix the typo in the README"
- Straightforward, no planning needed

User: "Add a console.log to debug this function"
- Simple, obvious implementation

User: "What files handle routing?"
- Research task, not implementation planning

## Important Notes

- This tool REQUIRES user approval - they must consent to entering plan mode
- If unsure whether to use it, err on the side of planning - it's better to get alignment upfront than to redo work
- Users appreciate being consulted before significant changes are made to their codebase"#;

/// EnterPlanMode's result once the Session is in plan mode (the comparator's, exact).
pub const ENTERED: &str = "Entered plan mode. You should now focus on exploring the codebase and \
designing an implementation approach.\n\nIn plan mode, you should:\n1. Thoroughly explore the \
codebase to understand existing patterns\n2. Identify similar features and architectural \
approaches\n3. Consider multiple approaches and their trade-offs\n4. Use AskUserQuestion if you \
need to clarify the approach\n5. Design a concrete implementation strategy\n6. When ready, use \
ExitPlanMode to present your plan for approval\n\nRemember: DO NOT write or edit any files yet. \
This is a read-only exploration and planning phase.";

pub(super) fn entered(id: &str, grant: Grant) -> (ToolResult, super::Report) {
    (
        ToolResult::ran(id, ENTERED, None),
        super::Report::Ran {
            grant,
            shell: None,
            change: None,
        },
    )
}

pub(super) fn unanswered(id: &str) -> (ToolResult, super::Report) {
    let text = super::unanswered_text(ENTER.name, &crate::domain::permission::Ask::Rule);
    (ToolResult::not_run(id, text), super::Report::Denied)
}

/// EnterPlanMode's refusal of a sub-agent's call.
pub(super) const ONLY_MAIN: &str = "Only the main session can enter plan mode.";

/// What the plan approval dialog presents: the Session's plan file as read from disk,
/// or none when the file is missing or blank (`Exit plan mode?`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Approval {
    pub mode_revision: u64,
    pub plan: Option<String>,
    pub path: Option<PathBuf>,
    pub fallback: String,
}

impl Approval {
    // Hash the snapshot sent to the Model before the Recorder masks its
    // durable copy. Manual approval and a missing file never have a digest.
    pub(super) fn approved(self, mode: crate::domain::permission::Mode) -> PlanReview {
        let shown_plan_digest = self
            .plan
            .as_ref()
            .filter(|_| matches!(mode, Mode::AcceptEdits | Mode::BypassPermissions))
            .map(|text| {
                let digest = ring::digest::digest(&ring::digest::SHA256, text.as_bytes());
                digest
                    .as_ref()
                    .iter()
                    .map(|byte| format!("{byte:02x}"))
                    .collect()
            });
        self.review(PlanDecision::Approved { shown_plan_digest })
    }

    pub(super) fn review(self, decision: PlanDecision) -> PlanReview {
        PlanReview {
            plan: self.plan,
            path: self.path.map(|p| p.display().to_string()),
            decision,
        }
    }
}

pub(super) fn approved_result(id: &str, approval: &Approval) -> ToolResult {
    let text = match (&approval.plan, &approval.path) {
        (Some(plan), Some(path)) => format!(
            "User has approved your plan. You can now start coding. Start with updating your todo \
             list if applicable\n\n\
             Your plan has been saved to: {}\n\
             You can refer back to it if needed during implementation.\n\n\
             ## Approved Plan:\n{plan}",
            path.display()
        ),
        (Some(plan), None) => format!(
            "User has approved your plan. You can now start coding. Start with updating your todo \
             list if applicable\n\n\
             ## Approved Plan:\n{plan}"
        ),
        (None, _) => "User has approved exiting plan mode. You can now proceed.".into(),
    };
    ToolResult::ran(id, text, None)
}

pub fn is_reminder(message: &Message) -> bool {
    matches!(message, Message::System(text) if text.starts_with("Plan mode is active.")
        || text.starts_with("Plan mode is active again.")
        || text.starts_with("Plan mode is still active ("))
}

pub fn is_exit(message: &Message) -> bool {
    matches!(message, Message::System(text) if text.starts_with("## Exited Plan Mode\n"))
}

#[derive(Default)]
pub(super) struct Reminders<'a> {
    pub count: usize,
    latest: Option<&'a str>,
    prompts_since_last: usize,
    exited: bool,
}

/// chunk-apeq4vjx.js, zXo. Only prompts after the latest reminder count.
pub(super) fn reminders(history: &[Message]) -> Reminders<'_> {
    let mut seen = Reminders::default();
    for message in history.iter().rev() {
        match message {
            Message::User(_) | Message::ExpandedPrompt { .. } if seen.count == 0 => {
                seen.prompts_since_last += 1;
            }
            _ if is_exit(message) => {
                seen.exited = true;
                break;
            }
            Message::System(text) if is_reminder(message) => {
                seen.latest.get_or_insert(text);
                seen.count += 1;
            }
            _ => {}
        }
    }
    seen
}

pub(super) fn exited_plan_mode(path: Option<&Path>) -> String {
    match path {
        Some(path) => format!(
            "## Exited Plan Mode\n\nYou have exited plan mode. You can now make edits, run tools, \
             and take actions. The plan file is located at {} if you need to reference it.",
            path.display()
        ),
        None => "## Exited Plan Mode\n\nYou have exited plan mode. You can now make edits, run \
                 tools, and take actions."
            .into(),
    }
}

pub enum PlanEntry {
    Missing,
    File { id: PlanFileId, empty: bool },
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Plan {
    pub active: bool,
    pub cycled: bool,
    pub(super) exit_pending: bool,
    path: Option<PathBuf>,
    excluded: Option<PathBuf>,
    exists: bool,
    pub(super) owned: Option<PlanFileId>,
}

impl Plan {
    pub fn clear(&mut self) {
        self.exit_pending = false;
        self.path = None;
        self.excluded = None;
        self.exists = false;
        self.owned = None;
    }

    pub fn file(&self) -> Option<&Path> {
        self.path.as_deref().filter(|_| self.active)
    }

    #[cfg(test)]
    pub fn owns(&self, path: &Path) -> bool {
        self.owned.is_some() && self.file() == Some(path)
    }
}

impl Judgement {
    // Print mode keeps its plan policy without the shell's plan-file grant.
    pub(super) fn plan_instructions(&self, history: &[Message]) -> Option<String> {
        if self.shell_mode() != Mode::Plan {
            return None;
        }
        let path = self.plan.path.as_ref()?.display().to_string();
        let seen = reminders(history);
        // A reopen before the first Write can give the Session a new path.
        // Only the current path can suppress the full instructions.
        if seen.latest.is_some_and(|text| text.contains(&path)) {
            if seen.prompts_since_last < 5 {
                return None;
            }
            // Reference only (chunk-apeq4vjx.js, eVi and tVi), not measured:
            // every fifth repeat is full again (blocks 6, 11, ... since entry).
            if !seen.count.is_multiple_of(5) {
                return Some(format!(
                    "Plan mode is still active (the instructions are earlier in the conversation). \
                     The plan file {path} is the only file you may change. Wait for approval before \
                     implementing the plan."
                ));
            }
        }
        if self.plan.exists && seen.exited && seen.count == 0 {
            return Some(format!(
                "Plan mode is active again. An earlier plan of this Session is at {path}. \
                 Read it before planning. If the current request is a different task, replace \
                 the plan. If it continues the same task, revise the plan with Edit and remove \
                 what no longer applies. This is the only file you may change. Include the \
                 relevant files, steps and verification. Wait for approval before implementing \
                 the plan."
            ));
        }
        let action = if self.plan.exists {
            format!("Read the existing plan at {path} and revise it with Edit.")
        } else {
            format!("Create the plan at {path} with Write.")
        };
        Some(format!(
            "Plan mode is active. Investigate with read-only tools and prepare a plan for review. \
             {action} This is the only file you may change. Include the relevant files, steps \
             and verification. Wait for approval before implementing the plan."
        ))
    }
}

impl<E: Effects> Actions<E> {
    pub fn set_plan_profile(&mut self, profile: Option<PathBuf>) {
        self.plan_profile = profile;
    }

    /// A recorded plan Write identifies the Session file. Never take a grant
    /// from a Model's ExitPlanMode input or a path in reminder prose.
    pub(super) fn restore_plan(&self, profile: &Path, records: &[crate::domain::journal::Record]) {
        use crate::domain::action::{Content, Outcome};
        use crate::domain::journal::Record;

        let mut prior = records.iter().rev();
        let Some(Record::PlanWrite(Message::UserBlocks(results), owner)) =
            prior.find(|r| matches!(r, Record::PlanWrite(..)))
        else {
            return;
        };
        let [Content::ToolResult(result)] = results.as_slice() else {
            return;
        };
        if !matches!(result.outcome, Outcome::Ran(None | Some(false))) {
            return;
        }
        let Some(calls) = prior.find_map(|r| match r {
            Record::Message(Message::AssistantBlocks(calls)) => Some(calls),
            _ => None,
        }) else {
            return;
        };
        let Some(path) = calls.iter().find_map(|block| match block {
            Content::ToolUse(call) if call.id == result.tool_use_id && call.name == "Write" => {
                call.file_path().map(Path::new)
            }
            _ => None,
        }) else {
            return;
        };
        let folder = self.places().resolve(&profile.join("plans"));
        let path = self.places().resolve(path);
        if path.parent() != Some(folder.as_path()) || path.extension().is_none_or(|ext| ext != "md")
        {
            return;
        }
        let mut judged = self.judged();
        if let Some(id) = owner {
            judged.plan.path = Some(path);
            judged.plan.owned = Some(*id);
        } else {
            // A fork must not choose the old name, even if the file was
            // removed or the last random candidate happens to collide.
            judged.plan.excluded = Some(path);
        }
    }

    fn read_plan(&mut self, plan: &Plan, path: &Path) -> Option<String> {
        let bytes = self.effects.read_plan(path, plan.owned?)?;
        if bytes.len() > crate::domain::notebook::READ_LIMIT {
            return None;
        }
        let text = String::from_utf8(bytes).ok()?;
        (!text.trim().is_empty()).then_some(text)
    }

    /// chunk-apeq4vjx.js, UK → PXs → ZIt. Read once at dispatch, after
    /// earlier writes in the same reply.
    pub(super) fn plan_approval(&mut self, call: &ToolUse, judged: &Judgement) -> Approval {
        let (plan, path) = match judged.plan.file().map(Path::to_path_buf) {
            Some(path) => match self.read_plan(&judged.plan, &path) {
                Some(text) => (Some(text), Some(path)),
                None => (None, None),
            },
            None => (None, None),
        };
        let fallback = call
            .text("plan")
            .filter(|text| !text.trim().is_empty())
            .unwrap_or("No plan found")
            .to_owned();
        Approval {
            mode_revision: judged.mode_revision,
            plan,
            path,
            fallback,
        }
    }

    // Use the grant's file check even for an exit, when the live grant has ended.
    fn has_plan_file(&self, mut plan: Plan) -> bool {
        plan.active = true;
        plan.file()
            .is_some_and(|path| self.plan_file(&plan, path, false))
    }

    pub(super) fn plan_exit_path(&self) -> Option<PathBuf> {
        let plan = self.judged().plan.clone();
        let path = plan.path.clone()?;
        self.has_plan_file(plan).then_some(path)
    }

    /// Name the file on the first planning request. Only a write creates the folder.
    pub fn prepare_plan(&self, profile: &Path, prompt: &str) {
        if self.mode() != Mode::Plan {
            return;
        }
        let mut plan = self.judged().plan.clone();
        plan.path = plan.path.or_else(|| {
            let folder = self.places().resolve(&profile.join("plans"));
            let excluded = plan.excluded.as_deref();
            choose(&folder, prompt, |p| {
                Some(p) == excluded || self.effects.exists(p)
            })
            .filter(|p| Some(p.as_path()) != excluded)
        });
        let path = plan.path.clone();
        let exists = self.has_plan_file(plan);
        let mut judged = self.judged();
        judged.plan.path = path;
        judged.plan.exists = exists;
    }

    // chunk-jr8btpsj.js ll, rgt and iNe. Only the main Session's own file, never
    // another file under plans or a link to a different target.
    pub(super) fn plan_file(&self, plan: &Plan, path: &Path, creating: bool) -> bool {
        if plan.file() != Some(path) {
            return false;
        }
        match self.effects.plan_entry(path) {
            Some(PlanEntry::Missing) => creating,
            Some(PlanEntry::File { id, empty }) => empty || plan.owned == Some(id),
            None => false,
        }
    }

    /// Keep the original creation decision even if change_for updates its preview.
    pub(super) fn creating_plan(&self, plan: &Plan, id: &str, path: &Path) -> bool {
        self.proposed.as_ref().is_some_and(|(call, change)| {
            call == id && change.before.is_none() && plan.file() == Some(path)
        })
    }

    pub(super) fn write_change(
        &mut self,
        plan: &Plan,
        change: &Change,
        grant: Grant,
        creating: bool,
    ) -> io::Result<()> {
        let path = &change.path;
        if plan.file() != Some(path) {
            return self.effects.write(path, &change.after);
        }
        let replace = match self.effects.plan_entry(path) {
            Some(PlanEntry::Missing) => None,
            Some(PlanEntry::File { id, empty }) if empty || plan.owned == Some(id) => {
                (!creating && change.before.is_some()).then_some(id)
            }
            _ if grant == Grant::PlanFile => return Err(io::ErrorKind::PermissionDenied.into()),
            _ => return self.effects.write(path, &change.after),
        };
        let id = self.effects.write_plan(path, &change.after, replace)?;
        self.judged().plan.owned = Some(id);
        Ok(())
    }
}

fn slug(prompt: &str) -> String {
    if prompt.trim_start().starts_with('/') {
        return String::new();
    }
    let words = prompt
        .split_whitespace()
        .take(4)
        .collect::<Vec<_>>()
        .join(" ");
    let mut slug = String::new();
    for c in words.to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            slug.push(c);
        } else if !slug.ends_with('-') {
            slug.push('-');
        }
        if slug.len() == 40 {
            break;
        }
    }
    slug.trim_matches('-').into()
}

fn choose(folder: &Path, prompt: &str, mut taken: impl FnMut(&Path) -> bool) -> Option<PathBuf> {
    let prefix = slug(prompt);
    let random = SystemRandom::new();
    let word = |list: &'static str| {
        let mut bytes = [0; 4];
        random.fill(&mut bytes).ok()?;
        let mut words = list.split_ascii_whitespace();
        words.nth(u32::from_ne_bytes(bytes) as usize % words.clone().count())
    };
    for attempt in 1..=10 {
        let adj = word(ADJECTIVES)?;
        let noun = word(NOUNS)?;
        let name = if prefix.is_empty() {
            format!("{adj}-{}-{noun}.md", word(VERBS)?)
        } else {
            format!("{prefix}-{adj}-{noun}.md")
        };
        let path = folder.join(name);
        if !taken(&path) || attempt == 10 {
            return Some(path);
        }
    }
    None
}

#[test]
fn plan_file_names() {
    assert_eq!(
        slug("Plan: the marker!! (v2) -- now?"),
        "plan-the-marker-v2"
    );
    assert_eq!(
        slug("Planifiez le répertoire « marqueur »"),
        "planifiez-le-r-pertoire"
    );
    assert_eq!(
        slug("Internationalization considerations notwithstanding, reorganize everything now."),
        "internationalization-considerations-notw"
    );
    for prompt in ["計画を立てる", "/c08plan"] {
        let path = choose(Path::new("plans"), prompt, |_| false).unwrap();
        let stem = path.file_stem().unwrap().to_str().unwrap();
        assert_eq!(stem.split('-').count(), 3);
    }
    let mut tried = Vec::new();
    let last = choose(Path::new("plans"), "Plan the marker.", |path| {
        tried.push(path.to_owned());
        true
    });
    assert_eq!(tried.len(), 10);
    assert_eq!(last, tried.pop());
}

#[cfg(any(test, feature = "testing"))]
impl<E: Effects> Actions<E> {
    /// Use real candidate names, occupying each as it is tried in the saturated case.
    pub fn plan_for_replay(&self, profile: &Path, taken: bool) -> PathBuf {
        let folder = profile.join("plans");
        let mut attempts = 0;
        let file = choose(&folder, "Plan the marker.", |p| {
            attempts += 1;
            if taken {
                std::fs::create_dir_all(&folder).unwrap();
                std::fs::write(p, []).unwrap();
            }
            self.effects.exists(p)
        })
        .unwrap();
        assert_eq!(attempts, if taken { 10 } else { 1 });
        self.judged().plan.path = Some(file.clone());
        file
    }
}

// Ryuzi's own words, in the proportions of the measured lists (ADR 0041).
const ADJECTIVES: &str = "
airy alpine amber ample ancient aquatic autumn autumnal avid awake azure balanced bare beige
bitter black bland blank blooming blue brave breezy brief bright brightened brightening brisk
brown busy calm candid careful cedar cheerful circular clean clear clever cloudy coastal cold
copper coral cozy crisp curious cute daring dark dawn deep dense distant dry eager early
earthy east easy emerald empty fair faithful fancy fast fine firm flat floral flowing fluid
foggy folded forest fragrant fresh friendly frosty full fuzzy gentle glad glossy glowing gold
golden good graceful grassy gray green happy hazy heavy hidden hollow honest hot humble icy
indigo inland jade jolly keen kind large late lazy light lilac lively lofty long loose loud
lucky lunar mellow mellowed merry mild misty moonlit mossy mountain muted narrow neat new
noble north oceanic odd old olive orange orchard pale patient peaceful pearl pink pleasant
polished polite proud purple quick quiet rainy ready red restful rich ripe rocky rosy round
royal rugged rustic sage sandy secret serene shaded shallow sharp shiny short silent silver
simple sleek sleepy slim small smooth snowy soaring soft solid south spring square starry
steady steep still stone strong sunlit sunny swift tall tame tawny tender thin tidy tiny
tranquil true vast verdant violet warm west wet white wide windy winter wise witty wooden
woolly young";

const NOUNS: &str = "
alder almond amber anchor ant anvil apple apron arch armadillo arrow ash aspen aster atlas
axis badger bag bamboo bank barn barrel basin bat bay beach beacon bead bean bear beaver beet
beetle bell bench berry bicycle birch bird blanket bloom blossom bluebell bluebird board boat
bobcat book boot bottle boulder bow bowl box braid brass breeze brick bridge bristle brook
broom bubble bucket bud buffalo bun butterfly button cabin cactus cake camel camp candle canoe
canopy canyon cape caravan card carpet carrot cart castle cat cedar cedarwood cello chair
chalk cheese cherry chest chime chipmunk chisel cinnamon circle city clay cliff cloud
cloudbank clover coast cocoa coconut coin colony compass cone copper coral corner cottage
cotton crane creek creekbed crest cricket crow crown crystal curtain cypress daffodil daisy
dale dawn deer delta diamond dock dog dolphin door dove dragon dragonfly dream drift driftwood
drop drum duck dune dusk earth easel echo eel egg egret elm elmwood engine evening falcon
falconer farm feather featherbed fence field fig fin fir fire firefly fish flag flame flint
flour flower flute fog forest fork fountain fox foxglove frame frog frost fruit gardenia gate
gem giant ginger giraffe glacier glade globe goat goldfinch goose grain grape grass grove
hammock harbor hare harp hat hawk hazel heart hedge heron hickory hill hive honey honeybee
horse ice iceberg iris island ivy jacket jar jasmine jewel juniper kettle key kite kitten
koala lake lamp land lane lantern lark lavender leaf light lily lime line linen lion llama
lobster log lotus magnolia mango maple marble marsh mat melon mill mint mirror mist mitten
moon morning moth mountain mouse mushroom needle nest nettle night oasis ocean octopus olive
onion orange orbit orchid owl paddle page paint palm panda panther paper parrot path peach
peachwood peak peanut pear pen pencil penguin pepper petal piano pillow pine plant plate plum
plume pond pool poppy porch pot prairie puffin pumpkin quartz quilt rabbit raccoon rail rain
rainbow raspberry raven ray reed reef ridge ring ripple river road robin rock roof rope rose
sail sailboat salmon sand sea seed sheep shell shellfish ship shore sidewalk sky snow song
sparrow spice spoon spring spruce square star starfish stem stone storm strawberry stream
summit sunflower sunrise sunset swallow swan tea thistle thorn tide tiger tile tower trail
train tree trout tulip turtle umbrella valley vine violet walnut waterfall whale wheat wheel
whistle wildflower willow wind windmill wing wolf wood wren yard yarn zebra zephyr";

const VERBS: &str = "
amble ascend bake balance beam bloom bounce build camp carve chase circle climb coast collect
cook cross dance dive draw drift explore float flow fly follow gather glide glow grow hike hum
jump knit laugh leap listen march move paddle paint plant play read rest rise roll sail shine
sing sketch sleep slide smile spin swim travel turn walk wander watch weave whistle write";

#[cfg(test)]
mod exit_plan_tests {
    use super::*;
    use crate::application::client::ClientCapabilities;
    use crate::application::hooks::{ToolHooks, Verdict};
    use crate::application::tools::{
        judged, run_turn, Answer, Cancel, Check, Inquiry, Report, TurnRequest,
    };
    use crate::domain::action::{Content, Outcome};
    use crate::domain::permission::{Places, Policy};
    use crate::domain::session::Entrypoint;
    use crate::domain::turn::{Reply, Timeline, Usage};
    use serde_json::{json, Map, Value};
    use std::collections::HashMap;
    use std::time::Instant;

    #[derive(Default)]
    struct Disk(HashMap<PathBuf, Vec<u8>>);

    impl Effects for Disk {
        fn has_shell(&self) -> bool {
            false
        }
        fn bash(
            &mut self,
            _: &super::super::ShellCommand<'_>,
            _: &Cancel,
        ) -> Result<super::super::ShellRun, String> {
            Err("no shell".into())
        }
        fn read(&mut self, path: &Path) -> io::Result<Vec<u8>> {
            self.0
                .get(path)
                .cloned()
                .ok_or_else(|| io::ErrorKind::NotFound.into())
        }
        fn open_read(&mut self, path: &Path) -> io::Result<(u64, Box<dyn io::Read>)> {
            let bytes = self.read(path)?;
            Ok((bytes.len() as u64, Box::new(io::Cursor::new(bytes))))
        }
        fn write(&mut self, path: &Path, content: &[u8]) -> io::Result<()> {
            self.0.insert(path.to_path_buf(), content.to_vec());
            Ok(())
        }
        fn write_plan(
            &mut self,
            path: &Path,
            _: &[u8],
            _: Option<PlanFileId>,
        ) -> io::Result<PlanFileId> {
            // Another file occupies the name when the writer returns.
            self.write(path, b"replacement")?;
            Ok((0, [1; 16]))
        }
        fn plan_entry(&self, path: &Path) -> Option<PlanEntry> {
            Some(match self.0.get(path) {
                Some(bytes) => PlanEntry::File {
                    id: (0, [if bytes == b"replacement" { 2 } else { 1 }; 16]),
                    empty: bytes.is_empty(),
                },
                None => PlanEntry::Missing,
            })
        }
        fn exists(&self, path: &Path) -> bool {
            self.0.contains_key(path)
        }
        fn is_dir(&self, _: &Path) -> bool {
            false
        }
        fn resolved(&self, _: &Path) -> Option<PathBuf> {
            None
        }
        fn find_files(
            &mut self,
            _: &super::super::search::FileQuery,
        ) -> Result<super::super::search::SearchResult<super::super::search::Found>, String>
        {
            Ok(super::super::search::SearchResult::complete(Vec::new()))
        }
        fn search(
            &mut self,
            _: &super::super::search::LineQuery,
        ) -> Result<super::super::search::SearchResult<super::super::search::FileHits>, String>
        {
            Ok(super::super::search::SearchResult::complete(Vec::new()))
        }
    }

    fn call(id: &str, name: &str, input: Value) -> ToolUse {
        ToolUse {
            id: id.into(),
            name: name.into(),
            input: input.as_object().cloned().unwrap_or_else(Map::new),
        }
    }

    fn places() -> Places {
        Places {
            working: vec![PathBuf::from(fixture_path!("ws"))],
            home: Some(PathBuf::from(fixture_path!())),
        }
    }

    fn make_reply(content: Vec<Content>, stop: &str) -> Reply {
        let now = Instant::now();
        Reply {
            model: "m".into(),
            text: String::new(),
            stop_reason: Some(stop.into()),
            refused: false,
            usage: Usage::default(),
            timeline: Timeline {
                sent: now,
                first_event: now,
                first_text: None,
                finished: now,
            },
            requests: 1,
            after: None,
            cut_call: false,
            content,
        }
    }

    #[test]
    fn plan_reminder_ignores_unused_prefixes() {
        for text in ["Plan mode still active (", "## Re-entering Plan Mode\n"] {
            assert!(!is_reminder(&Message::System(text.into())));
        }
    }

    #[test]
    fn plan_reminder_full_every_fifth_repeat_until_exit() {
        let mut actions = Actions::new(Policy::default(), places(), Disk::default())
            .for_client(ClientCapabilities::all(), Entrypoint::Shell);
        actions.set_shell_mode(Mode::Plan);
        actions.prepare_plan(Path::new(fixture_path!("profile")), "Plan.");
        let judged = actions.judged();
        let mut history = Vec::new();
        let full = judged.plan_instructions(&history).unwrap();
        for block in 1..=12 {
            let text = judged.plan_instructions(&history).unwrap();
            if matches!(block, 1 | 6 | 11) {
                assert_eq!(text, full);
            } else {
                assert!(text.starts_with("Plan mode is still active"));
            }
            history.push(Message::System(text));
            assert!(judged.plan_instructions(&history).is_none());
            history.extend(vec![Message::User("Continue.".into()); 5]);
        }
        history.push(Message::System(exited_plan_mode(None)));
        assert_eq!(judged.plan_instructions(&history), Some(full));
    }

    #[test]
    fn plan_reminders_count_submitted_prompts_between_attachments() {
        let mut actions = Actions::new(Policy::default(), places(), Disk::default())
            .for_client(ClientCapabilities::all(), Entrypoint::Shell);
        actions.set_shell_mode(Mode::Plan);
        actions.set_plan_profile(Some(PathBuf::from(fixture_path!("profile"))));
        let mut history = Vec::new();
        for turn in 0..=6 {
            history.push(Message::User(format!("Prompt {turn}")));
            let mut sent = Vec::new();
            let outcome = run_turn(
                &mut actions,
                &history,
                &mut |request| {
                    let TurnRequest::Conversation(messages, ..) = request else {
                        panic!()
                    };
                    sent.push(messages.iter().filter(|m| is_reminder(m)).count());
                    if turn == 5 && sent.len() == 1 {
                        let read = call("r", "Read", json!({"file_path": "missing"}));
                        return Ok(make_reply(vec![Content::ToolUse(read)], "tool_use"));
                    }
                    Ok(make_reply(vec![Content::Text("Done.".into())], "end_turn"))
                },
                &mut |_, _| Answer::Yes,
                &mut |_| {},
                &Cancel::default(),
                &mut |_, _| Ok(()),
            )
            .unwrap();
            // The prompt scan sees prior history. The post-tool scan also
            // sees the fifth prompt since the first reminder.
            match turn {
                5 => assert_eq!(sent, [1, 2]),
                6 => assert_eq!(sent, [2]),
                _ => assert_eq!(sent, [1]),
            }
            history.extend(outcome.messages);
        }
    }

    #[test]
    fn exit_plan_replaced_during_write() {
        let mut actions = Actions::new(Policy::default(), places(), Disk::default())
            .for_client(ClientCapabilities::all(), Entrypoint::Shell);
        actions.set_shell_mode(Mode::Plan);
        let path = actions.plan_for_replay(Path::new(fixture_path!("profile")), false);
        let write = call("w", "Write", json!({"file_path":path,"content":"ours"}));
        assert_eq!(actions.check(&write), Check::Run(Grant::PlanFile));
        let (_, report) = actions.run(&write, Grant::PlanFile, &Cancel::default());
        assert!(matches!(report, Report::Ran { .. }));
        let plan = actions.judged().plan.clone();
        assert_eq!(actions.read_plan(&plan, &path), None);
        assert!(!actions.plan_file(&plan, &path, false));
    }

    fn plan_records(path: &Path, owner: Option<PlanFileId>) -> [crate::domain::journal::Record; 2] {
        use crate::domain::journal::Record;
        let write = call("w", "Write", json!({"file_path":path,"content":"draft"}));
        [
            Record::Message(Message::AssistantBlocks(vec![Content::ToolUse(write)])),
            Record::PlanWrite(
                Message::UserBlocks(vec![Content::ToolResult(ToolResult::ran("w", "ok", None))]),
                owner,
            ),
        ]
    }

    #[test]
    fn exit_plan_relative_write() {
        let profile = Path::new(fixture_path!("profile"));
        let path = profile.join("plans/draft.md");
        let mut disk = Disk::default();
        disk.write(&path, b"draft").unwrap();
        let mut actions = Actions::new(Policy::default(), places(), disk)
            .for_client(ClientCapabilities::all(), Entrypoint::Shell);
        actions.set_shell_mode(Mode::Plan);
        actions.set_plan_profile(Some(profile.into()));
        let relative = Path::new("../profile/plans/draft.md");
        assert_eq!(actions.places().resolve(relative), path);
        actions.restore_tools(&plan_records(relative, Some((0, [1; 16]))));
        actions.prepare_plan(profile, "Resume");
        assert!(actions.judged().plan.owns(&path));
        let read = call("r", "Read", json!({"file_path":path}));
        assert_eq!(actions.check(&read), Check::Run(Grant::PlanFile));
    }

    #[test]
    fn exit_plan_missing_identity() {
        let profile = Path::new(fixture_path!("profile"));
        let path = profile.join("plans/draft.md");
        let mut disk = Disk::default();
        disk.write(&path, b"replacement").unwrap();
        let mut actions = Actions::new(Policy::default(), places(), disk)
            .for_client(ClientCapabilities::all(), Entrypoint::Shell);
        actions.set_shell_mode(Mode::Plan);
        actions.set_plan_profile(Some(profile.into()));
        actions.restore_tools(&plan_records(&path, None));
        actions.prepare_plan(profile, "Resume");
        let plan = actions.judged().plan.clone();
        assert_ne!(plan.file().unwrap(), path);
        assert_eq!(plan.owned, None);
    }

    #[test]
    fn exit_plan_fork() {
        use crate::adapters::output::journal::{Entrypoint, Projects};
        use crate::adapters::output::{profile::tests::Scratch, tools::Local};
        use crate::application::session::{Recorder, Store};
        let scratch = Scratch::new("fork-plan");
        let store = Projects {
            data: scratch.0.clone(),
            workspace: scratch.0.join("ws"),
            entrypoint: Entrypoint::Shell,
            recipient: None,
        };
        let path = scratch.0.join("plans/parent.md");
        let mut local = Local::new(|_| None, false);
        let owner = local.write_plan(&path, b"draft", None).unwrap();
        let mut parent = Recorder::new(store.create("parent"));
        parent.message(&Message::User("Plan".into())).unwrap();
        for record in plan_records(&path, Some(owner)) {
            parent.append(record).unwrap();
        }
        drop(parent);
        let saved = store.find("parent").unwrap();
        let mut child = store.fork(&saved, "child", true).unwrap();
        child
            .recorder
            .message(&Message::User("Next".into()))
            .unwrap();
        let live = child.reopened;
        drop(child.recorder);
        let reopened = store.read(&store.find("child").unwrap());
        for session in [live, reopened] {
            let mut actions =
                Actions::new(Policy::default(), places(), Local::new(|_| None, false))
                    .for_client(ClientCapabilities::all(), Entrypoint::Shell);
            actions.set_shell_mode(Mode::Plan);
            actions.set_plan_profile(Some(scratch.0.clone()));
            actions.restore_tools(&session.records);
            actions.prepare_plan(&scratch.0, "Next");
            let plan = actions.judged().plan.clone();
            assert_ne!(plan.file().unwrap(), path);
            assert!(!actions.plan_file(&plan, &path, false));
            let write = call("w2", "Write", json!({"file_path":path,"content":"changed"}));
            assert_ne!(actions.check(&write), Check::Run(Grant::PlanFile));
        }
    }

    #[test]
    fn exit_plan_reopen_after_escape() {
        use crate::adapters::output::journal::{Entrypoint, Writer};
        use crate::adapters::output::{profile::tests::Scratch, tools::Local};
        use crate::application::session::Recorder;
        use crate::application::tools::RecordDetail;
        use crate::domain::journal::{reopen, Record};
        let scratch = Scratch::new("plan-resume");
        let start = || {
            let mut policy = Policy::default();
            policy.mode = Mode::Plan;
            let mut actions = Actions::new(policy, places(), Local::new(|_| None, false))
                .for_client(ClientCapabilities::all(), Entrypoint::Shell);
            actions.set_shell_mode(actions.mode());
            actions.set_plan_profile(Some(scratch.0.clone()));
            actions
        };
        let mut first = start();
        first.prepare_plan(&scratch.0, "Plan.");
        let path = first.judged().plan.file().unwrap().to_owned();
        let exit = || Content::ToolUse(call("e", "ExitPlanMode", json!({})));
        let write = call("w", "Write", json!({"file_path":path,"content":"draft"}));
        let journal = scratch.0.join("saved.jsonl");
        let writer = Writer::create(journal.clone(), &scratch.0, Entrypoint::Shell);
        let mut recorder = Recorder::new(Box::new(writer));
        let prompt = Message::User("Plan.".into());
        recorder.message(&prompt).unwrap();
        run_turn(
            &mut first,
            &[prompt],
            &mut |_| {
                Ok(make_reply(
                    vec![Content::ToolUse(write.clone()), exit()],
                    "tool_use",
                ))
            },
            &mut |_, _| Answer::No,
            &mut |_| {},
            &Cancel::default(),
            &mut |message, detail| match detail {
                Some(RecordDetail::PlanWrite(_, owner)) => {
                    recorder.append(Record::PlanWrite(message.clone(), owner))
                }
                Some(RecordDetail::Review(review)) => recorder.reviewed(message, review),
                _ => recorder.message(message),
            },
        )
        .unwrap();
        drop(recorder);
        drop(first);
        let (_, records) = Writer::open(journal, &scratch.0, Entrypoint::Shell).unwrap();
        let saved = reopen(records);
        let mut history = saved.history;
        std::fs::write(&path, "on disk").unwrap();
        history.push(Message::User("Ready?".into()));
        let mut resumed = start();
        resumed.restore_tools(&saved.records);
        let mut seen = None;
        run_turn(
            &mut resumed,
            &history,
            &mut |request| {
                let TurnRequest::Conversation(messages, ..) = request else {
                    panic!()
                };
                assert_eq!(messages.iter().filter(|m| is_reminder(m)).count(), 1);
                // MEASURED-plan-mode.md, pm-file and pm-reopen: replay the original.
                assert_eq!(messages[1], history[1]);
                assert!(matches!(&messages[1], Message::System(text)
                    if text.contains(&format!("Create the plan at {} with Write.", path.display()))));
                Ok(make_reply(vec![exit()], "tool_use"))
            },
            &mut |_, inquiry| {
                let Inquiry::Plan(approval) = inquiry else {
                    panic!()
                };
                seen = approval.plan.clone();
                Answer::No
            },
            &mut |_| {},
            &Cancel::default(),
            &mut |_, _| Ok(()),
        )
        .unwrap();
        assert_eq!(seen.as_deref(), Some("on disk"));
        let read = call("r", "Read", json!({"file_path":path}));
        assert_eq!(resumed.check(&read), Check::Run(Grant::PlanFile));
        std::fs::rename(&path, path.with_extension("old")).unwrap();
        std::fs::write(&path, "replacement").unwrap();
        let mut other = start();
        other.restore_tools(&saved.records);
        other.prepare_plan(&scratch.0, "Ready?");
        let plan = other.judged().plan.clone();
        assert_eq!(plan.file(), Some(path.as_path()));
        assert!(other.read_plan(&plan, &path).is_none());
        assert!(!other.plan_file(&plan, &path, false));
        assert!(other.plan_exit_path().is_none());
        assert!(other
            .judged()
            .plan_instructions(&[])
            .unwrap()
            .contains("Create the plan at"));
    }

    #[test]
    fn exit_plan_print_inventory_and_unknown_call() {
        let mut actions = Actions::new(Policy::default(), places(), Disk::default());
        // The test disk has no shell, so Bash is absent.
        assert_eq!(
            actions.offered().iter().map(|t| t.name).collect::<Vec<_>>(),
            [
                "Edit",
                "Glob",
                "Grep",
                "ListAgents",
                "Read",
                "ScheduleWakeup",
                "ToolSearch",
                "Write"
            ]
        );
        // Pin the print definitions independently of the interactive inventory.
        let expected = [
            ToolSpec {
                name: "Bash",
                description: "Runs a shell command in the workspace with Git Bash and returns what it \
                              printed. Describe what the command does in a few words. Do not read, \
                              search or edit files through it with cat, head, tail, sed, awk, find, \
                              grep or echo: Read, Edit, Write, Glob and Grep do that.",
                schema: r#"{"type":"object","properties":{"command":{"type":"string","description":"The command to run"},"description":{"type":"string","description":"What the command does, in a few words"},"timeout":{"type":"number","description":"How long the command may run, in milliseconds; at most 600000. In print mode, with run_in_background, how long it may run in the background: 600000 when left out, at most 7200000; at that limit it is stopped and its notification says so"},"run_in_background":{"type":"boolean","description":"Run the command in the background: the result comes at once, and a notification when it ends"}},"required":["command"],"additionalProperties":false}"#,
            },
            ToolSpec {
                name: "Edit",
                description: "Replaces an exact string in a file that was read in this session: one \
                              occurrence, or every occurrence with replace_all.",
                schema: r#"{"type":"object","properties":{"file_path":{"type":"string","description":"The absolute path of the file"},"old_string":{"type":"string","description":"The text to replace"},"new_string":{"type":"string","description":"The text to put in its place"},"replace_all":{"type":"boolean","default":false,"description":"Replace every occurrence of old_string"}},"required":["file_path","old_string","new_string"],"additionalProperties":false}"#,
            },
            ToolSpec {
                name: "Glob",
                description: "Lists the files whose paths match a glob pattern, such as **/*.rs, least \
                              recently modified first, at most 100 of them. Searches the working \
                              directory unless a folder is given.",
                schema: r#"{"type":"object","properties":{"pattern":{"type":"string","description":"The glob pattern the paths must match"},"path":{"type":"string","description":"The folder to search; the working directory when left out"}},"required":["pattern"],"additionalProperties":false}"#,
            },
            ToolSpec {
                name: "Grep",
                description: "Searches the contents of files for a regular expression, as ripgrep \
                              does, and lists the files that match (the default), the matching lines \
                              with their numbers, or the number of matches in each file.",
                schema: r#"{"type":"object","properties":{"pattern":{"type":"string","description":"The regular expression to search for"},"path":{"type":"string","description":"The file or folder to search; the working directory when left out"},"glob":{"type":"string","description":"Only files whose paths match this glob, such as *.rs or *.{ts,tsx}"},"output_mode":{"type":"string","enum":["content","files_with_matches","count"],"description":"files_with_matches lists the files, content the matching lines, count the matches in each file"},"-B":{"type":"number","description":"Lines of context before each match, in content mode"},"-A":{"type":"number","description":"Lines of context after each match, in content mode"},"-C":{"type":"number","description":"Lines of context before and after each match, in content mode"},"context":{"type":"number","description":"The same as -C"},"-n":{"type":"boolean","description":"Show line numbers in content mode; on unless false"},"-i":{"type":"boolean","description":"Ignore case"},"-o":{"type":"boolean","description":"Show only the matched parts of lines, in content mode"},"type":{"type":"string","description":"Only files of this type, such as rust, py or js"},"head_limit":{"type":"number","description":"Return at most this many entries; 250 when left out, all with 0"},"offset":{"type":"number","description":"Skip this many entries first"},"multiline":{"type":"boolean","description":"Let matches span lines, with . matching line ends"}},"required":["pattern"],"additionalProperties":false}"#,
            },
            // fixtures/background/list-agents-command-120x40.json offers ListAgents directly.
            super::super::messaging::LIST,
            // fixtures/context/read-tool-results-more-print.json retries big.txt with allow_large.
            ToolSpec {
                name: "Read",
                description: "Reads a file and returns its lines, each numbered from 1, or a picture as \
                              an image. Give offset and limit to read part of a long file.",
                schema: r#"{"type":"object","properties":{"file_path":{"type":"string","description":"The absolute path of the file"},"offset":{"type":"integer","minimum":0,"description":"The first line to read, counted from 1"},"limit":{"type":"integer","exclusiveMinimum":0,"description":"How many lines to read"},"allow_large":{"type":"boolean","description":"Raise the size limit when you need the entire text file"}},"required":["file_path"],"additionalProperties":false}"#,
            },
            // fixtures/background/wakeup-print.json offers ScheduleWakeup eagerly.
            super::super::wakeup::SPEC,
            ToolSpec {
                name: "ToolSearch",
                description: "Load deferred tools before calling them. Use select:<name>,<name> for exact \
                              names or search by keywords such as +web fetch. A plus marks a required \
                              word. Each line inside <functions> gives a matching tool's name, description \
                              and parameters.",
                schema: r#"{"$schema":"https://json-schema.org/draft/2020-12/schema","type":"object","properties":{"query":{"description":"Query to find deferred tools. Use \"select:<tool_name>\" for direct selection, or keywords to search.","type":"string"},"max_results":{"description":"Maximum number of results to return (default: 5)","default":5,"type":"number"}},"required":["query"],"additionalProperties":false}"#,
            },
            ToolSpec {
                name: "Write",
                description: "Writes a file with the given content, creating it if it does not exist.",
                schema: r#"{"type":"object","properties":{"file_path":{"type":"string","description":"The absolute path of the file"},"content":{"type":"string","description":"The file's whole content"}},"required":["file_path","content"],"additionalProperties":false}"#,
            },
        ];
        assert_eq!(actions.judged().offered(true), expected);
        assert_eq!(actions.judged().announcement().unwrap(), "The following deferred tools are now available via ToolSearch. Their schemas are NOT loaded — calling them directly will fail with InputValidationError. Use ToolSearch with query \"select:<name>[,<name>...]\" to load tool schemas before calling them:\nCronCreate\nCronDelete\nCronList\nEnterWorktree\nExitWorktree\nNotebookEdit\nSendMessage\nTaskStop\nWebFetch\nWebSearch");
        let Check::Refuse(result, Report::Refused) =
            actions.check(&call("e", "ExitPlanMode", json!({})))
        else {
            panic!("print must refuse ExitPlanMode");
        };
        assert_eq!(
            result.content,
            "<tool_use_error>Error: No such tool available: ExitPlanMode</tool_use_error>"
        );
    }

    #[cfg(windows)]
    fn disk_exit(case: &str) {
        use crate::adapters::output::{profile::tests::Scratch, tools::Local};
        use std::fs;

        let scratch = Scratch::new(case);
        let mut actions = Actions::new(Policy::default(), places(), Local::new(|_| None, false))
            .for_client(ClientCapabilities::all(), Entrypoint::Shell);
        actions.set_shell_mode(Mode::Plan);
        let path = actions.plan_for_replay(&scratch.0, false);
        let write = call("w", "Write", json!({"file_path":path,"content":"snapshot"}));
        let mut blocks = Vec::new();
        if case == "same" {
            blocks.push(Content::ToolUse(write));
        } else {
            if case != "foreign" {
                assert_eq!(actions.check(&write), Check::Run(Grant::PlanFile));
                actions.run(&write, Grant::PlanFile, &Cancel::default());
            }
            match case {
                "foreign" => {
                    fs::create_dir_all(path.parent().unwrap()).unwrap();
                    fs::write(&path, "private").unwrap();
                }
                "symlink" | "hardlink" => {
                    let other = scratch.0.join("other");
                    fs::rename(&path, &other).unwrap();
                    fs::write(&other, "private").unwrap();
                    let link = if case == "symlink" {
                        std::os::windows::fs::symlink_file(&other, &path)
                    } else {
                        fs::hard_link(&other, &path)
                    };
                    if let Err(error) = link {
                        eprintln!("Skipping exit_plan_{case}: {error}");
                        return;
                    }
                }
                "large" => {
                    let mut data = vec![b'x'; crate::domain::notebook::READ_LIMIT + 1];
                    data[..7].copy_from_slice(b"private");
                    fs::write(&path, data).unwrap();
                }
                "invalid" => fs::write(&path, b"private\xff").unwrap(),
                _ => unreachable!(),
            }
        }
        blocks.push(Content::ToolUse(call("e", "ExitPlanMode", json!({}))));
        let mut reply = Some(make_reply(blocks, "tool_use"));
        let mut shown = None;
        let mut checked = false;
        run_turn(
            &mut actions,
            &[Message::User("Plan.".into())],
            &mut |req| {
                if let Some(reply) = reply.take() {
                    return Ok(reply);
                }
                let TurnRequest::Conversation(messages, ..) = req else {
                    unreachable!()
                };
                let Message::AssistantBlocks(calls) = &messages[1] else {
                    panic!()
                };
                let Content::ToolUse(exit) = calls.last().unwrap() else {
                    panic!()
                };
                let Message::UserBlocks(results) = &messages[2] else {
                    panic!()
                };
                let Content::ToolResult(result) = results.last().unwrap() else {
                    panic!()
                };
                assert!(!format!("{messages:?}").contains("private"));
                if case == "same" {
                    assert_eq!(exit.text("plan"), Some("snapshot"));
                    assert_eq!(exit.text("planFilePath"), path.to_str());
                    assert!(result.content.ends_with("## Approved Plan:\nsnapshot"));
                } else {
                    assert!(exit.input.is_empty());
                    assert!(result.content.starts_with("User has approved exiting"));
                }
                checked = true;
                Ok(make_reply(vec![], "end_turn"))
            },
            &mut |_, inquiry| {
                let Inquiry::Plan(approval) = inquiry else {
                    panic!()
                };
                shown = approval.plan.clone();
                if case == "same" {
                    fs::write(&path, "later").unwrap();
                }
                Answer::PlanApproved {
                    mode: Mode::AcceptEdits,
                    feedback: None,
                }
            },
            &mut |_| {},
            &Cancel::default(),
            &mut |_, _| Ok(()),
        )
        .unwrap();
        assert!(checked);
        assert_eq!(shown.as_deref(), (case == "same").then_some("snapshot"));
    }

    #[cfg(windows)]
    #[test]
    fn exit_plan_symlink() {
        disk_exit("symlink");
    }

    #[cfg(windows)]
    #[test]
    fn exit_plan_hardlink() {
        disk_exit("hardlink");
    }

    #[cfg(windows)]
    #[test]
    fn exit_plan_foreign() {
        disk_exit("foreign");
    }

    #[cfg(windows)]
    #[test]
    fn exit_plan_large() {
        disk_exit("large");
    }

    #[cfg(windows)]
    #[test]
    fn exit_plan_invalid() {
        disk_exit("invalid");
    }

    #[cfg(windows)]
    #[test]
    fn exit_plan_same_reply() {
        disk_exit("same");
    }

    #[test]
    fn exit_plan_mode_reads_disk_and_applies_mode_to_later_calls_in_same_reply() {
        let mut disk = Disk::default();
        let plan_path = PathBuf::from(fixture_path!(
            "profile",
            "plans",
            "plan-the-marker-airy-alder.md"
        ));
        disk.0
            .insert(plan_path.clone(), b"## Plan\n\n1. From disk.\n".to_vec());
        let mut actions = Actions::new(Policy::default(), places(), disk)
            .for_client(ClientCapabilities::all(), Entrypoint::Shell);
        // Outside plan mode, ExitPlanMode is refused.
        let outside = actions.check(&call("e0", "ExitPlanMode", json!({})));
        assert!(
            matches!(outside, Check::Refuse(ref r, Report::Refused) if r.content.contains("not in plan mode"))
        );
        // Deferred in interactive mode, absent from eager tools.
        assert!(!actions.offered().iter().any(|t| t.name == "ExitPlanMode"));
        assert!(actions
            .judged()
            .announcement()
            .unwrap()
            .contains("ExitPlanMode"));

        // Enter plan mode and attach the Session plan file.
        actions.set_shell_mode(Mode::Plan);
        actions.judged().plan.path = Some(plan_path.clone());
        actions.judged().plan.owned = Some((0, [1; 16]));
        let shared = actions.judgement();
        let target = PathBuf::from(fixture_path!("ws", "after.txt"));
        let mut replies = vec![
            make_reply(
                vec![
                    Content::ToolUse(call(
                        "e1",
                        "ExitPlanMode",
                        json!({"plan": "## Plan\n\n1. Stale input.\n"}),
                    )),
                    Content::ToolUse(call(
                        "w1",
                        "Write",
                        json!({"file_path": target.display().to_string(), "content": "ok\n"}),
                    )),
                ],
                "tool_use",
            ),
            make_reply(vec![Content::Text("Done.".into())], "end_turn"),
        ]
        .into_iter();
        let mut seen_plan = None;
        let turn = run_turn(
            &mut actions,
            &[Message::User("Plan.".into())],
            &mut |req| match req {
                TurnRequest::Conversation(..) => Ok(replies.next().unwrap()),
                _ => unreachable!(),
            },
            &mut |_, inquiry| match inquiry {
                Inquiry::Plan(approval) => {
                    seen_plan = approval.plan.clone();
                    // Apply mode change through the same cycle_to path as Shift+Tab.
                    judged(&shared).cycle_to(Mode::AcceptEdits);
                    Answer::PlanApproved {
                        mode: Mode::AcceptEdits,
                        feedback: None,
                    }
                }
                Inquiry::Permission(_) | Inquiry::Collect(_) => {
                    panic!("Write after acceptEdits approval must run unasked")
                }
            },
            &mut |_| {},
            &Cancel::default(),
            &mut |_, _| Ok(()),
        )
        .unwrap();
        assert_eq!(seen_plan.as_deref(), Some("## Plan\n\n1. From disk.\n"));
        assert_eq!(actions.mode(), Mode::AcceptEdits);
        assert_eq!(
            actions.effects.0.get(&target).map(Vec::as_slice),
            Some(&b"ok\n"[..])
        );
        // Echoed ExitPlanMode carries disk plan and planFilePath.
        let Message::AssistantBlocks(blocks) = &turn.messages[0] else {
            panic!("expected assistant blocks");
        };
        let Content::ToolUse(echoed) = &blocks[0] else {
            panic!("expected tool use");
        };
        assert_eq!(echoed.text("plan"), Some("## Plan\n\n1. From disk.\n"));
        assert_eq!(
            echoed.text("planFilePath"),
            Some(plan_path.to_str().unwrap())
        );
        // Approval result and Exited Plan Mode system message follow.
        let Message::UserBlocks(results) = &turn.messages[1] else {
            panic!("expected user blocks");
        };
        let Content::ToolResult(res) = &results[0] else {
            panic!("expected tool result");
        };
        assert_eq!(res.outcome, Outcome::Ran(None));
        assert!(res
            .content
            .contains("## Approved Plan:\n## Plan\n\n1. From disk.\n"));
        assert_eq!(
            turn.messages[2],
            Message::System(exited_plan_mode(Some(&plan_path)))
        );
    }

    fn sha256(text: &str) -> String {
        let digest = ring::digest::digest(&ring::digest::SHA256, text.as_bytes());
        digest.as_ref().iter().map(|b| format!("{b:02x}")).collect()
    }

    /// The comparator's prompt and result texts, by length and SHA-256 of their bytes.
    #[test]
    fn enter_plan_spec() {
        assert_eq!(ENTER.name, "EnterPlanMode");
        assert_eq!(
            ENTER.schema,
            r#"{"$schema":"https://json-schema.org/draft/2020-12/schema","type":"object","properties":{},"additionalProperties":false}"#
        );
        let prompt = ENTER.description;
        assert_eq!(prompt.len(), 3967);
        assert_eq!(
            sha256(prompt),
            "98baa4d42949990a3bdcaee2861860f633a8444a07da264164f9973d20d871c8"
        );
        assert_eq!(ENTERED.len(), 581);
        assert_eq!(
            sha256(ENTERED),
            "be3a8000b03107224b32f3bdc5d9541a6835aff4d32ab575152d900a0694bc41"
        );
        assert!(super::super::TOOLS.contains(&ENTER));
    }

    #[test]
    fn enter_plan_deferred_and_found_as_exit_plan_is() {
        let actions = Actions::new(Policy::default(), places(), Disk::default())
            .for_client(ClientCapabilities::all(), Entrypoint::Shell);
        let judged = actions.judged();
        let offered = judged.offered(false);
        assert!(!offered
            .iter()
            .any(|t| t.name == ENTER.name || t.name == SPEC.name));
        assert!(judged.announcement().unwrap().ends_with(
            ":\nCronCreate\nCronDelete\nCronList\nEnterPlanMode\nEnterWorktree\nExitPlanMode\nExitWorktree\nNotebookEdit\nSendMessage\nTaskStop\nWebFetch\nWebSearch"
        ));
        let search = |query: &str| {
            let call = call("s", "ToolSearch", json!({ "query": query }));
            judged.search(&call, false, "").unwrap()
        };
        let selected = search("select:EnterPlanMode");
        assert_eq!(selected.names, [ENTER.name]);
        let definition = json!({"description":ENTER.description,"name":"EnterPlanMode",
            "parameters":serde_json::from_str::<Value>(ENTER.schema).unwrap()});
        assert_eq!(
            selected.text,
            format!("<functions>\n<function>{definition}</function>\n</functions>")
        );
        // Found through its search hint's words.
        assert_eq!(search("switch design").names, [ENTER.name]);
        drop(judged);
        // Print offers neither plan tool and refuses a call as unknown.
        let mut print = Actions::new(Policy::default(), places(), Disk::default());
        assert!(!print
            .judged()
            .listed(false)
            .iter()
            .any(|t| t.name == ENTER.name || t.name == SPEC.name));
        assert!(!print.judged().announcement().unwrap().contains("PlanMode"));
        for query in ["select:EnterPlanMode", "switch design"] {
            let search = call("s", "ToolSearch", json!({ "query": query }));
            let found = print.judged().search(&search, false, "").unwrap();
            assert!(!found.names.contains(&ENTER.name));
            assert!(!found.text.contains(ENTER.name));
        }
        let Check::Refuse(result, Report::Refused) =
            print.check(&call("p", "EnterPlanMode", json!({})))
        else {
            panic!("print must refuse EnterPlanMode");
        };
        assert_eq!(
            result.content,
            "<tool_use_error>Error: No such tool available: EnterPlanMode</tool_use_error>"
        );
    }

    #[test]
    fn enter_plan_refused_to_a_sub_agent() {
        for mode in [Mode::Default, Mode::Plan] {
            let mut actions = entering();
            actions.set_shell_mode(mode);
            actions.judged().agents = super::super::agent::Scope::Child(vec![ENTER.name]);
            let (result, asked, _) = enter_turn(&mut actions, Answer::No);
            assert_eq!(asked, 0);
            assert_eq!(result.outcome, Outcome::NotRun);
            assert_eq!(
                result.content,
                "<tool_use_error>Only the main session can enter plan mode.</tool_use_error>"
            );
            assert_eq!(actions.mode(), mode);
        }
    }

    /// A rule allowing EnterPlanMode settles nothing, and every mode but plan asks.
    #[test]
    fn enter_plan_always_asks_outside_plan_mode() {
        use crate::domain::permission::{Launch, Rule};
        let launch = Launch {
            allow: vec![Rule::parse("EnterPlanMode").unwrap()],
            ..Launch::default()
        };
        for mode in [
            Mode::Default,
            Mode::AcceptEdits,
            Mode::DontAsk,
            Mode::BypassPermissions,
        ] {
            let mut policy = Policy::new(&launch, &[], true);
            policy.mode = mode;
            let mut actions = Actions::new(policy, places(), Disk::default())
                .for_client(ClientCapabilities::all(), Entrypoint::Shell);
            let check = actions.check(&call("p", "EnterPlanMode", json!({})));
            let Check::Ask(question) = check else {
                panic!("{mode:?} must ask, not {check:?}");
            };
            assert_eq!(question.offer, super::super::Offer::Nothing, "{mode:?}");
        }
    }

    /// Runs a Turn whose Model calls EnterPlanMode, answering its question with `answer`; the
    /// call's result and how many questions were asked.
    fn enter_turn(actions: &mut Actions<Disk>, answer: Answer) -> (ToolResult, usize, usize) {
        enter_with_hook(actions, answer, |_| None)
    }

    fn enter_with_hook(
        actions: &mut Actions<Disk>,
        answer: Answer,
        before: impl FnOnce(&Cancel) -> Option<Verdict>,
    ) -> (ToolResult, usize, usize) {
        let cancel = Cancel::default();
        let mut before = Some(before);
        let mut replies = vec![
            make_reply(
                vec![Content::ToolUse(call("p", "EnterPlanMode", json!({})))],
                "tool_use",
            ),
            make_reply(vec![Content::Text("Planning.".into())], "end_turn"),
        ]
        .into_iter();
        let (mut asked, mut reminded) = (0, 0);
        let turn = super::super::run_with_hooks(
            actions,
            &[Message::User("Add a feature.".into())],
            &mut |request| {
                let TurnRequest::Conversation(messages, ..) = request else {
                    panic!()
                };
                reminded = messages.iter().filter(|m| is_reminder(m)).count();
                Ok(replies.next().unwrap())
            },
            &mut |call, inquiry| {
                let Inquiry::Permission(question) = inquiry else {
                    panic!("EnterPlanMode asks a permission question");
                };
                assert_eq!(call.name, "EnterPlanMode");
                assert_eq!(question.offer, super::super::Offer::Nothing);
                asked += 1;
                answer.clone()
            },
            &mut |_, _| {},
            &cancel,
            &mut |_, _| Ok(()),
            &mut |_, _, _| {
                before.take().unwrap()(&cancel).map(|verdict| ToolHooks {
                    before: Some(verdict),
                    ..Default::default()
                })
            },
            &mut 0,
        )
        .unwrap();
        let result = turn
            .messages
            .iter()
            .find_map(|message| match message {
                Message::UserBlocks(blocks) => match blocks.first() {
                    Some(Content::ToolResult(result)) => Some(result.clone()),
                    _ => None,
                },
                _ => None,
            })
            .expect("the call's result");
        (result, asked, reminded)
    }

    fn entering() -> Actions<Disk> {
        let mut actions = Actions::new(Policy::default(), places(), Disk::default())
            .for_client(ClientCapabilities::all(), Entrypoint::Shell);
        actions.set_plan_profile(Some(PathBuf::from(fixture_path!("profile"))));
        actions
    }

    #[test]
    fn enter_plan_hooks() {
        for verdict in [
            Verdict::Allow(None),
            Verdict::Allow(Some(json!({"changed":true}))),
            Verdict::Ask("ask".into()),
        ] {
            let mut actions = entering();
            let (result, asked, _) = enter_with_hook(&mut actions, Answer::No, |_| Some(verdict));
            assert_eq!(asked, 1);
            assert_eq!(result.content, super::super::REJECTED);
            assert_eq!(actions.mode(), Mode::Default);
        }
        let mut actions = entering();
        let block = Verdict::Block("stop".into());
        let (result, asked, _) = enter_with_hook(&mut actions, Answer::No, |_| Some(block));
        assert_eq!(asked, 0);
        assert_eq!(result.outcome, Outcome::NotRun);
        assert_eq!(result.content, "PreToolUse:EnterPlanMode hook error: stop");
        assert_eq!(actions.mode(), Mode::Default);
    }

    #[test]
    fn enter_plan_escape_during_pre_tool_use() {
        let mut actions = entering();
        let (result, asked, _) = enter_with_hook(&mut actions, Answer::No, |cancel| {
            assert!(cancel.escape(false, false));
            Some(Verdict::Allow(None))
        });
        assert_eq!(asked, 0);
        assert_eq!(result.content, super::super::REJECTED);
        assert_eq!(actions.mode(), Mode::Default);
    }

    #[test]
    fn enter_plan_declined() {
        for answer in [
            Answer::No,
            Answer::Unanswerable,
            Answer::Yes,
            Answer::YesWith("ok".into()),
            Answer::Granted(Grant::Mode, None),
        ] {
            let mut actions = entering();
            let (result, asked, reminded) = enter_turn(&mut actions, answer.clone());
            assert_eq!(asked, 1);
            assert_eq!(result.outcome, Outcome::NotRun);
            let expected = match answer {
                Answer::No => super::super::REJECTED.to_owned(),
                _ => {
                    use crate::domain::permission::Ask;
                    super::super::unanswered_text(ENTER.name, &Ask::Rule)
                }
            };
            assert_eq!(result.content, expected);
            assert_eq!(actions.mode(), Mode::Default);
            assert_eq!(reminded, 0);
        }
    }

    #[test]
    fn enter_plan_before_launch_mode_is_cycled() {
        let mut actions = entering();
        actions.set_mode(Mode::Plan);
        assert!(!actions.judged().plan.active);
        let (result, asked, _) = enter_turn(&mut actions, Answer::No);
        assert_eq!(asked, 0);
        assert_eq!(result.content, ENTERED);
        assert_eq!(actions.mode(), Mode::Plan);
    }

    #[test]
    fn enter_plan_in_plan_mode_asks_nothing() {
        let mut actions = entering();
        actions.set_shell_mode(Mode::Plan);
        let revision = actions.judged().mode_revision;
        let (result, asked, _) = enter_turn(&mut actions, Answer::No);
        assert_eq!(asked, 0);
        assert_eq!(result.outcome, Outcome::Ran(None));
        assert_eq!(result.content, ENTERED);
        assert_eq!(actions.mode(), Mode::Plan);
        assert_eq!(actions.judged().mode_revision, revision);
    }
}
