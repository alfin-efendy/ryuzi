//! Interactive plan files (ADR 0041, plan-ctrlg-and-names-120x40.json).
use super::{Actions, Change, Effects, Grant};
use ring::rand::{SecureRandom, SystemRandom};
use std::io;
use std::path::{Path, PathBuf};

pub enum PlanEntry {
    Missing,
    File { id: (u64, u64), empty: bool },
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Plan {
    pub active: bool,
    pub cycled: bool,
    path: Option<PathBuf>,
    exists: bool,
    owned: Option<(u64, u64)>,
}

impl Plan {
    pub fn clear(&mut self) {
        self.path = None;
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

    pub fn instructions(&self) -> Option<String> {
        let path = self.file()?.display();
        let action = if self.exists {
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

    /// Name the file on the first planning request. Only a write creates the folder.
    pub fn prepare_plan(&self, profile: &Path, prompt: &str) -> Option<String> {
        let plan = self.judged().plan.clone();
        if !plan.active {
            return None;
        }
        let path = plan.path;
        let path = path.or_else(|| {
            let folder = self.places().resolve(&profile.join("plans"));
            choose(&folder, prompt, |p| self.effects.exists(p))
        });
        let exists = path.as_deref().is_some_and(|p| self.effects.exists(p));
        let mut judged = self.judged();
        judged.plan.path = path;
        judged.plan.exists = exists;
        judged.plan.instructions()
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
        if !self.plan_file(plan, path, true) {
            if grant == Grant::PlanFile {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
            return self.effects.write(path, &change.after);
        }
        if creating || change.before.is_none() {
            self.effects.create_new(path, &change.after)?;
        } else {
            self.effects.write(path, &change.after)?;
        }
        // A successful first change also claims the measured empty-file fallback.
        self.judged().plan.owned = match self.effects.plan_entry(path) {
            Some(PlanEntry::File { id, .. }) => Some(id),
            _ => None,
        };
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

#[cfg(test)]
impl<E: Effects> Actions<E> {
    /// Use real candidate names, occupying each as it is tried in the saturated case.
    pub(crate) fn plan_for_replay(&self, profile: &Path, taken: bool) -> PathBuf {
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
