//! User presets: one small JSON file per sound, in a folder of their own. Only the editor
//! reads and writes them, never the audio thread.
use crate::{
    folders::{self, env_path},
    sound::Value,
    GendyParams,
};
use gendy_dsp::{factory_preset, Settings, FACTORY_NAMES};
use nih_plug::prelude::*;
use serde_json::{json, Map, Value as Json};
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::LazyLock,
};

const EXTENSION: &str = "gendy";
const FORMAT: &str = "gendy-preset";

/// The factory sounds that use the MOD page, after the ones in `FACTORY_NAMES`: what differs
/// from the default sound, as in a preset file. Sessions remember a sound by its number, so
/// new ones go to the end.
static MOD_SOUNDS: LazyLock<Vec<(String, Json)>> = LazyLock::new(|| {
    let list: Vec<Json> = serde_json::from_str(include_str!("mod_sounds.json")).unwrap_or_default();
    list.into_iter()
        .filter_map(|sound| Some((sound["name"].as_str()?.to_owned(), sound["params"].clone())))
        .collect()
});
/// The factory sounds by kind, as the menu shows them: its three columns, and the numbers of the
/// sounds (see above).
pub const KINDS: [&[(&str, &[usize])]; 3] = [
    &[
        ("Keys and plucks", &[1, 11, 13, 14, 15, 16, 18, 19]),
        ("Slow changes", &[24, 28, 34, 35]),
    ],
    &[
        ("Leads", &[0, 4, 5, 6, 10, 30, 31, 32]),
        ("Pads", &[3, 8, 20, 21, 22]),
    ],
    &[
        ("Rhythm", &[12, 17, 23, 25, 26, 27]),
        ("Noise", &[2, 7, 9, 29, 33, 36]),
    ],
];
/// A still sine: nothing drifts, moves or colours it until you turn something up.
fn init() -> Settings {
    Settings {
        amplitude: 0.,
        time: 0.,
        tone: 18_000.,
        ..Settings::default()
    }
}
pub fn factory_count() -> usize {
    FACTORY_NAMES.len() + MOD_SOUNDS.len()
}
fn factory_name(index: usize) -> &'static str {
    match index.checked_sub(FACTORY_NAMES.len()) {
        Some(index) => MOD_SOUNDS.get(index).map_or("", |(name, _)| name),
        None => FACTORY_NAMES[index],
    }
}
fn factory_sound(params: &GendyParams, index: usize) -> Vec<Value> {
    let own = index
        .checked_sub(FACTORY_NAMES.len())
        .and_then(|index| MOD_SOUNDS.get(index)?.1.as_object());
    match own {
        Some(own) => with_saved(params, own),
        None => params.sound(&factory_preset(index)),
    }
}

/// Which preset was chosen last. Saved with the session as text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Chosen {
    Init,
    Factory(usize),
    User(String),
}
impl Chosen {
    pub fn parse(text: &str) -> Self {
        match text.split_once(':') {
            None if text == "init" => Self::Init,
            Some(("user", name)) => Self::User(name.to_owned()),
            Some(("factory", number)) => {
                let index = number.parse().unwrap_or(0);
                Self::Factory(if index < factory_count() { index } else { 0 })
            }
            _ => Self::Factory(0),
        }
    }
    pub fn text(&self) -> String {
        match self {
            Self::Init => "init".into(),
            Self::Factory(index) => format!("factory:{index}"),
            Self::User(name) => format!("user:{name}"),
        }
    }
    pub fn name(&self) -> String {
        match self {
            Self::Init => "Init".into(),
            Self::Factory(index) => factory_name(*index).into(),
            Self::User(name) => name.clone(),
        }
    }
    /// The preset `by` places further in the menu: Init, the factory sounds by kind, your own.
    pub fn step(&self, by: isize, names: &[String]) -> Self {
        let kinds = KINDS.iter().flat_map(|column| column.iter());
        let all: Vec<Self> = std::iter::once(Self::Init)
            .chain(kinds.flat_map(|(_, sounds)| sounds.iter().copied().map(Self::Factory)))
            .chain(names.iter().cloned().map(Self::User))
            .collect();
        match all.iter().position(|c| c == self) {
            Some(at) => {
                let len = all.len() as isize;
                all[(at as isize + by).rem_euclid(len) as usize].clone()
            }
            None => Self::Factory(0),
        }
    }
}

/// The sound of a preset file, for these parameters. Parameters the file doesn't have get
/// their default, and unknown ones are ignored, so files from other versions load.
pub fn from_json(params: &GendyParams, json: &Json) -> Result<Vec<Value>, String> {
    if json["format"] != FORMAT {
        return Err("This is not a GENDY preset.".into());
    }
    let saved = json["params"]
        .as_object()
        .ok_or("This preset has no settings.")?;
    Ok(with_saved(params, saved))
}
/// The default sound, but for what was saved.
fn with_saved(params: &GendyParams, saved: &Map<String, Json>) -> Vec<Value> {
    let ids = params.param_map();
    let mut values = params.sound(&Settings::default());
    for value in &mut values {
        let id = ids.iter().find(|(_, ptr, _)| *ptr == value.param);
        if let Some(plain) = id.and_then(|(id, _, _)| saved.get(id)) {
            if let Some(normalized) = value.parse(plain) {
                value.normalized = normalized;
            }
        }
    }
    values
}
pub fn to_json(params: &GendyParams, values: &[Value]) -> Json {
    let ids = params.param_map();
    let mut saved = Map::new();
    for value in values {
        if let Some((id, _, _)) = ids.iter().find(|(_, ptr, _)| *ptr == value.param) {
            saved.insert(id.clone(), value.plain());
        }
    }
    json!({
        "format": FORMAT,
        "gendy": env!("CARGO_PKG_VERSION"),
        "params": saved,
    })
}

/// A folder of preset files. The file name is the preset's name, so presets are shared by
/// copying files. Folders GENDY used before are still read, but never written.
pub struct Bank {
    folder: PathBuf,
    old: Vec<PathBuf>,
}
impl Bank {
    #[cfg(test)]
    pub fn new(folder: PathBuf) -> Self {
        Self {
            folder,
            old: Vec::new(),
        }
    }
    /// Apart from the plugin, so an update never touches it.
    pub fn of_the_user() -> Self {
        let mut places = Self::user_places().into_iter();
        Self {
            folder: places.next().unwrap_or_default(),
            old: places.collect(),
        }
    }
    /// The folder to save in, then the ones that are only read. None without a home folder.
    fn user_places() -> Vec<PathBuf> {
        let home = env_path("HOME");
        if cfg!(target_os = "windows") {
            let data = env_path("APPDATA")
                .or_else(|| env_path("USERPROFILE").map(|p| p.join("AppData").join("Roaming")));
            // Windows sets no HOME: GENDY 1.1.0 and older saved into the temp folder there.
            let before = home.unwrap_or_else(std::env::temp_dir);
            data.map(|d| d.join("SpaceKidLabs").join("GENDY").join("Presets"))
                .into_iter()
                .chain([before.join(".local/share/GENDY/Presets")])
                .collect()
        } else if cfg!(target_os = "macos") {
            home.map_or(Vec::new(), |h| {
                folders::mac(&h, "Library/Application Support/GENDY/Presets")
            })
        } else {
            // Like the other SpaceKidLabs tools; GENDY 1.1.6 and older used ~/.local/share/GENDY.
            folders::linux("SpaceKidLabs/GENDY/Presets")
                .into_iter()
                .chain(home.map(|h| h.join(".local/share/GENDY/Presets")))
                .collect()
        }
    }
    pub fn folder(&self) -> &Path {
        &self.folder
    }
    /// Where a preset is saved.
    fn path(&self, name: &str) -> PathBuf {
        self.folder.join(format!("{name}.{EXTENSION}"))
    }
    /// Where a preset is read from: the folder first, then the old ones.
    fn places(&self, name: &str) -> impl Iterator<Item = PathBuf> + '_ {
        let file = format!("{name}.{EXTENSION}");
        std::iter::once(&self.folder)
            .chain(&self.old)
            .map(move |folder| folder.join(&file))
    }
    fn find(&self, name: &str) -> Option<PathBuf> {
        self.places(name).find(|path| path.is_file())
    }
    /// A name that works as a file name everywhere.
    pub fn check_name(name: &str) -> Result<String, String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("Type a name.".into());
        }
        if name.chars().count() > 60 {
            return Err("The name is too long.".into());
        }
        if name.starts_with('.')
            || name
                .chars()
                .any(|c| c.is_control() || r#"/\:*?"<>|"#.contains(c))
        {
            return Err(r#"A name can't start with a dot or contain / \ : * ? " < > |"#.into());
        }
        // Only there: a preset saved under such a name on a Mac or Linux still shows on it.
        if cfg!(windows) && folders::windows_reserved(name) {
            return Err(format!("Windows can't use “{name}” as a name."));
        }
        Ok(name.to_owned())
    }
    /// Names, sorted. Empty when nothing has been saved yet.
    pub fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = std::iter::once(&self.folder)
            .chain(&self.old)
            .filter_map(|folder| fs::read_dir(folder).ok())
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|e| e == EXTENSION) && path.is_file())
            .filter_map(|path| Some(path.file_stem()?.to_str()?.to_owned()))
            .filter(|name| Self::check_name(name).as_deref() == Ok(name))
            .collect();
        names.sort_by_key(|name| (name.to_lowercase(), name.clone()));
        names.dedup();
        names
    }
    pub fn exists(&self, name: &str) -> bool {
        self.places(name).any(|path| path.exists())
    }
    /// Written next to its place and moved there, so a failure leaves the old file.
    pub fn save(&self, name: &str, preset: &Json, replace: bool) -> Result<(), String> {
        let name = Self::check_name(name)?;
        if !replace && self.exists(&name) {
            return Err("There is already a preset with this name.".into());
        }
        if self.folder.as_os_str().is_empty() {
            return Err("Couldn't save: there is no home folder.".into());
        }
        let write = || -> io::Result<()> {
            fs::create_dir_all(&self.folder)?;
            let draft = self
                .folder
                .join(format!(".{name}.{}.tmp", std::process::id()));
            fs::write(&draft, serde_json::to_vec_pretty(preset)?)?;
            fs::rename(&draft, self.path(&name)).inspect_err(|_| {
                let _ = fs::remove_file(&draft);
            })
        };
        write().map_err(|e| format!("Couldn't save: {e}"))
    }
    pub fn load(&self, name: &str) -> Result<Json, String> {
        let name = Self::check_name(name)?;
        let path = self.find(&name).unwrap_or_else(|| self.path(&name));
        let read = || -> io::Result<Json> {
            if fs::metadata(&path)?.len() > 1 << 20 {
                return Err(io::Error::other("the file is too large"));
            }
            Ok(serde_json::from_slice(&fs::read(&path)?)?)
        };
        read().map_err(|e| format!("Couldn't load: {e}"))
    }
    pub fn rename(&self, from: &str, to: &str) -> Result<String, String> {
        let from = Self::check_name(from)?;
        let to = Self::check_name(to)?;
        // Only the case may differ: on most Macs that is the same file.
        if to.to_lowercase() != from.to_lowercase() && self.exists(&to) {
            return Err("There is already a preset with this name.".into());
        }
        let source = self.find(&from).unwrap_or_else(|| self.path(&from));
        let target = self.path(&to);
        // A preset from an old folder moves into the folder; maybe onto another disk.
        let moved = || -> io::Result<()> {
            fs::create_dir_all(&self.folder)?;
            fs::rename(&source, &target).or_else(|_| {
                if target.exists() {
                    return Err(io::Error::other("there is already a file with this name"));
                }
                fs::copy(&source, &target)?;
                fs::remove_file(&source)
            })
        };
        moved().map_err(|e| format!("Couldn't rename: {e}"))?;
        Ok(to)
    }
    /// From every folder, so no older copy shows up under the same name afterwards.
    pub fn delete(&self, name: &str) -> Result<(), String> {
        let name = Self::check_name(name)?;
        let mut deleted = false;
        for path in self.places(&name).filter(|path| path.is_file()) {
            fs::remove_file(&path).map_err(|e| format!("Couldn't delete: {e}"))?;
            deleted = true;
        }
        if deleted {
            Ok(())
        } else {
            Err("Couldn't delete: the file is gone.".into())
        }
    }
    /// The values of a preset for these parameters.
    pub fn values(&self, chosen: &Chosen, params: &GendyParams) -> Result<Vec<Value>, String> {
        match chosen {
            Chosen::Init => Ok(params.sound(&init())),
            Chosen::Factory(index) => Ok(factory_sound(params, *index)),
            Chosen::User(name) => from_json(params, &self.load(name)?),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sound;
    use gendy_dsp::SOURCES;

    /// A new folder in the system's temporary one, removed afterwards.
    struct Temp(PathBuf);
    impl Temp {
        fn new(name: &str) -> (Self, Bank) {
            let path =
                std::env::temp_dir().join(format!("gendy-test-{}-{name}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            (Self(path.clone()), Bank::new(path.join("Presets")))
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    /// Far from every default.
    fn wild(p: &GendyParams) -> Vec<Value> {
        let mut values = p.sound(&factory_preset(7));
        for (i, v) in values.iter_mut().enumerate() {
            if matches!(v.param, ParamPtr::FloatParam(_)) {
                let n = (i as f32 * 0.618034).fract();
                // Snap to what the parameter holds (stepped FX knobs round to their step).
                v.normalized = unsafe { v.param.preview_normalized(v.param.preview_plain(n)) };
            } else if matches!(v.param, ParamPtr::BoolParam(_)) {
                v.normalized = (i % 2) as f32;
            }
        }
        values
    }
    fn same(a: &[Value], b: &[Value]) -> bool {
        a.len() == b.len()
            && a.iter()
                .zip(b)
                .all(|(a, b)| a.param == b.param && (a.normalized - b.normalized).abs() < 1e-6)
    }

    #[test]
    fn presets_save_load_rename_and_delete() {
        let (_temp, bank) = Temp::new("life");
        let p = GendyParams::default();
        assert!(bank.names().is_empty());
        let values = wild(&p);
        bank.save("  Ünder Glass ", &to_json(&p, &values), false)
            .unwrap();
        bank.save("another", &to_json(&p, &p.sound(&factory_preset(2))), false)
            .unwrap();
        assert_eq!(bank.names(), ["another", "Ünder Glass"]);
        let loaded = bank
            .values(&Chosen::User("Ünder Glass".into()), &p)
            .unwrap();
        assert!(same(&values, &loaded));
        // Nothing is replaced unless asked.
        assert!(bank.save("another", &json!({}), false).is_err());
        bank.save("another", &to_json(&p, &values), true).unwrap();
        assert!(same(
            &values,
            &bank.values(&Chosen::User("another".into()), &p).unwrap()
        ));
        assert!(bank.rename("another", "Ünder Glass").is_err());
        assert_eq!(bank.rename("another", "Another").unwrap(), "Another");
        assert_eq!(bank.rename("Another", "third").unwrap(), "third");
        assert!(bank.load("another").is_err());
        bank.delete("third").unwrap();
        assert!(bank.delete("third").is_err());
        assert_eq!(bank.names(), ["Ünder Glass"]);
        // No drafts stay behind.
        assert_eq!(fs::read_dir(bank.folder()).unwrap().count(), 1);
    }
    #[test]
    fn presets_in_the_old_folder_still_work_and_new_ones_go_to_the_new() {
        let (temp, _) = Temp::new("old");
        let old = Bank::new(temp.0.join("GENDY/Presets"));
        let bank = Bank {
            folder: temp.0.join("SpaceKidLabs/GENDY/Presets"),
            old: vec![old.folder().to_owned()],
        };
        let p = GendyParams::default();
        let values = wild(&p);
        old.save("before", &to_json(&p, &values), false).unwrap();
        old.save("both", &to_json(&p, &values), false).unwrap();
        assert!(bank.exists("before"));
        assert!(bank.save("before", &json!({}), false).is_err());
        bank.save("both", &to_json(&p, &values), true).unwrap();
        bank.save("after", &to_json(&p, &values), false).unwrap();
        assert_eq!(bank.names(), ["after", "before", "both"]);
        assert!(same(
            &values,
            &bank.values(&Chosen::User("before".into()), &p).unwrap()
        ));
        assert!(!old.exists("after"));
        // Renaming moves an old preset into the new folder.
        assert_eq!(bank.rename("before", "moved").unwrap(), "moved");
        assert!(!old.exists("before") && bank.path("moved").is_file());
        // Deleting leaves no older copy behind.
        bank.delete("both").unwrap();
        assert!(!old.exists("both") && !bank.exists("both"));
        assert_eq!(bank.names(), ["after", "moved"]);
        // Nothing saved anywhere yet.
        let (_empty, nothing) = Temp::new("none");
        let nothing = Bank {
            old: vec![nothing.folder().join("missing")],
            ..nothing
        };
        assert!(nothing.names().is_empty() && nothing.load("x").is_err());
    }
    #[test]
    fn a_shared_file_works_under_its_file_name() {
        let (_a, mine) = Temp::new("mine");
        let (_b, theirs) = Temp::new("theirs");
        let p = GendyParams::default();
        let values = wild(&p);
        mine.save("gift", &to_json(&p, &values), false).unwrap();
        fs::create_dir_all(theirs.folder()).unwrap();
        fs::copy(
            mine.folder().join("gift.gendy"),
            theirs.folder().join("from a friend.gendy"),
        )
        .unwrap();
        let other = GendyParams::default();
        let loaded = theirs
            .values(&Chosen::User("from a friend".into()), &other)
            .unwrap();
        assert!(values
            .iter()
            .zip(&loaded)
            .all(|(a, b)| (a.normalized - b.normalized).abs() < 1e-6));
    }
    #[test]
    fn files_from_other_versions_load_with_defaults_and_limits() {
        let p = GendyParams::default();
        let file = json!({
            "format": FORMAT,
            "gendy": "9.0.0",
            "params": {
                "amplitude": 0.9,
                "points": 400,
                "time": "what",
                "distribution": "henon",
                "barriers": "unheard of",
                "freeze": true,
                "from the future": 3,
                "gain": -36.0,
            },
        });
        let loaded = from_json(&p, &file).unwrap();
        let mut expected = Settings {
            amplitude: 0.9,
            points: 24,
            freeze: true,
            distribution: gendy_dsp::Distribution::Henon,
            ..Settings::default()
        };
        assert!(same(&loaded, &p.sound(&expected)));
        expected.freeze = false;
        assert!(!same(&loaded, &p.sound(&expected)));
        // The output level isn't part of a sound, whatever a file says.
        assert!(loaded.iter().all(|v| v.param != p.gain.as_ptr()));
        assert!(from_json(&p, &json!({"params": {}})).is_err());
        assert!(from_json(&p, &json!({"format": FORMAT})).is_err());
        assert!(from_json(&p, &json!([1, 2])).is_err());
    }
    #[test]
    fn broken_files_and_bad_names_are_refused() {
        let (_temp, bank) = Temp::new("bad");
        fs::create_dir_all(bank.folder()).unwrap();
        fs::write(bank.folder().join("broken.gendy"), b"{\"format\":").unwrap();
        fs::write(bank.folder().join("notes.txt"), b"hello").unwrap();
        fs::write(bank.folder().join("huge.gendy"), vec![b' '; 2 << 20]).unwrap();
        fs::create_dir(bank.folder().join("folder.gendy")).unwrap();
        assert_eq!(bank.names(), ["broken", "huge"]);
        assert!(bank.load("broken").is_err() && bank.load("huge").is_err());
        for name in ["", "  ", ".hidden", "../up", "a/b", "a:b", "x\ny"] {
            assert!(bank.save(name, &json!({}), true).is_err(), "{name:?}");
            assert!(bank.delete(name).is_err() && bank.load(name).is_err());
            assert!(bank.rename("broken", name).is_err());
        }
        assert!(bank.save(&"x".repeat(61), &json!({}), true).is_err());
    }
    #[test]
    fn the_chosen_preset_is_remembered_and_next_goes_on_from_it() {
        let names: Vec<String> = ["a", "b"].map(String::from).into();
        for chosen in [
            Chosen::Init,
            Chosen::Factory(4),
            Chosen::User("my: own".into()),
        ] {
            assert_eq!(Chosen::parse(&chosen.text()), chosen);
        }
        for text in ["", "factory:999", "factory:x", "nonsense"] {
            assert_eq!(Chosen::parse(text), Chosen::Factory(0));
        }
        let next = |c: Chosen| c.step(1, &names);
        // As in the menu: Glass garden is the first of the first kind, Swarm the last.
        assert_eq!(next(Chosen::Init), Chosen::Factory(1));
        assert_eq!(next(Chosen::Factory(1)), Chosen::Factory(11));
        assert_eq!(next(Chosen::Factory(35)), Chosen::Factory(0));
        assert_eq!(next(Chosen::Factory(36)), Chosen::User("a".into()));
        assert_eq!(next(Chosen::User("b".into())), Chosen::Init);
        assert_eq!(Chosen::Init.step(-1, &names), Chosen::User("b".into()));
        assert_eq!(next(Chosen::User("gone".into())), Chosen::Factory(0));
        // Saved with the session.
        let a = GendyParams::default();
        *a.preset.lock().unwrap() = Chosen::User("b".into()).text();
        let b = GendyParams::default();
        b.deserialize_fields(&a.serialize_fields());
        assert_eq!(
            Chosen::parse(&b.preset.lock().unwrap()),
            Chosen::User("b".into())
        );
    }
    #[test]
    fn presets_from_before_the_mod_page_have_no_routes() {
        let p = GendyParams::default();
        let mut old = to_json(&p, &wild(&p));
        let saved = old["params"].as_object_mut().unwrap();
        let all = saved.len();
        saved.retain(|id, _| {
            !["r-", "lfo", "env-", "walk"]
                .iter()
                .any(|new| id.starts_with(new))
        });
        assert_eq!(all - saved.len(), 105 + 16);
        let routes: Vec<ParamPtr> = (0..SOURCES)
            .flat_map(|source| p.modulation.amounts(source).map(|a| a.as_ptr()))
            .collect();
        let values = from_json(&p, &old).unwrap();
        let mut found = 0;
        for v in values.iter().filter(|v| routes.contains(&v.param)) {
            assert_eq!(unsafe { v.param.preview_plain(v.normalized) }, 0.);
            found += 1;
        }
        assert_eq!(found, 105);
    }
    #[test]
    fn every_mod_sound_is_complete_and_within_its_knobs() {
        let p = GendyParams::default();
        let ids = p.param_map();
        assert_eq!(MOD_SOUNDS.len(), 26);
        let names: std::collections::HashSet<_> = (0..factory_count()).map(factory_name).collect();
        assert_eq!(names.len(), factory_count());
        for (i, (name, params)) in MOD_SOUNDS.iter().enumerate() {
            let values = factory_sound(&p, FACTORY_NAMES.len() + i);
            let own = params.as_object().unwrap();
            assert!(own.keys().any(|id| id.starts_with("r-")), "{name}");
            for (id, wanted) in own {
                let (_, ptr, _) = ids.iter().find(|(i, _, _)| i == id).unwrap();
                let value = values.iter().find(|v| v.param == *ptr).unwrap();
                let holds = value.plain();
                let same = match (wanted.as_f64(), holds.as_f64()) {
                    (Some(a), Some(b)) => (a - b).abs() <= 1e-3 * a.abs().max(1.),
                    _ => *wanted == holds,
                };
                assert!(same, "{name}: {id} {wanted} {holds}");
            }
            assert!(!sound::matches(&values), "{name}");
        }
    }
    #[test]
    fn every_factory_sound_has_one_kind() {
        let mut listed: Vec<usize> = KINDS
            .iter()
            .flat_map(|column| column.iter())
            .flat_map(|(_, sounds)| sounds.iter().copied())
            .collect();
        listed.sort();
        assert_eq!(listed, (0..factory_count()).collect::<Vec<_>>());
        for (index, name) in [(0, "First light"), (15, "Soft Mallet"), (36, "Swarm")] {
            assert_eq!(factory_name(index), name);
        }
    }
    #[test]
    fn init_has_no_routes_no_effects_and_no_drift() {
        let p = GendyParams::default();
        let (_temp, bank) = Temp::new("init");
        let values = bank.values(&Chosen::Init, &p).unwrap();
        let plain = |ptr: ParamPtr| {
            let value = values.iter().find(|v| v.param == ptr).unwrap();
            unsafe { ptr.preview_plain(value.normalized) }
        };
        for q in [&p.amplitude, &p.time, &p.interact.amount] {
            assert_eq!(plain(q.as_ptr()), 0.);
        }
        assert_eq!(plain(p.sustain.as_ptr()), 1.);
        assert!(p.fx.iter().all(|f| plain(f.on.as_ptr()) == 0.));
        for source in 0..SOURCES {
            let amounts = p.modulation.amounts(source);
            assert!(amounts.iter().all(|a| plain(a.as_ptr()) == 0.));
        }
    }
    #[test]
    fn changed_means_different_from_the_chosen_preset() {
        let p = GendyParams::default();
        let (_temp, bank) = Temp::new("changed");
        bank.save("mine", &to_json(&p, &sound::current(&p)), false)
            .unwrap();
        let mine = bank.values(&Chosen::User("mine".into()), &p).unwrap();
        assert!(sound::matches(&mine));
        let mut other = mine;
        other[0].normalized += 0.01;
        assert!(!sound::matches(&other));
    }

    #[test]
    fn without_a_home_folder_nothing_is_saved_elsewhere() {
        let nowhere = Bank::new(PathBuf::new());
        assert!(nowhere.names().is_empty());
        assert!(nowhere
            .save("x", &json!({}), false)
            .unwrap_err()
            .contains("no home folder"));
    }
}
