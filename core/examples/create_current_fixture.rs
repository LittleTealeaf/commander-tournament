use core::fmt;
use std::{
    collections::BTreeMap,
    env, fs,
    path::{Path, PathBuf},
    process::{Command, ExitCode},
};

use anyhow::{Context, anyhow, bail};
use backwards_compat::BackwardsCompat;
use commander_tournament_core::{
    game::{POD_SIZE, entry::GameEntry},
    player::{PlayerId, bracket::Bracket, color::ColorIdentity, info::PlayerInfo},
    tournament::Tournament,
};
use itertools::Itertools;
use ron::ser::PrettyConfig;
use strum::VariantArray;

const REPRESENTATIVE_IDENTITIES: [ColorIdentity; 6] = [
    ColorIdentity::WHITE,
    ColorIdentity::BLUE,
    ColorIdentity::BLACK,
    ColorIdentity::RED,
    ColorIdentity::GREEN,
    ColorIdentity::AZORIUS,
];
const VARIANT_PLAYER_COUNT: usize = if Bracket::VARIANTS.len() > REPRESENTATIVE_IDENTITIES.len() {
    Bracket::VARIANTS.len()
} else {
    REPRESENTATIVE_IDENTITIES.len()
};
const PLAYER_COUNT: usize = 2 + VARIANT_PLAYER_COUNT;
const GAME_COUNT: usize = POD_SIZE;

const MAKE_FIX_CMD: &str = "make fixture";
const CARGO_FIX_CMD: &str = "cargo run -p commander_tournament_core --example create_current_fixture";

type FixtureSet = BTreeMap<String, String>;

#[derive(Debug, Clone, PartialEq, Eq)]
struct CliOptions {
    check: bool,
    base: Option<String>,
    help: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum GitBaseState {
    Available {
        base_ref: String,
        base_commit: String,
        base_fixtures: FixtureSet,
    },
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum SyncPlan {
    MatchesBase {
        matching_file: String,
        remove_pr_files: Vec<String>,
    },
    UpToDatePrFile {
        file: String,
        remove_pr_files: Vec<String>,
    },
    WritePrFile {
        target_file: String,
        remove_pr_files: Vec<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum CheckViolation {
    MissingCurrentFixture,
    DeletedBaseFixture(String),
    ModifiedBaseFixture(String),
    TooManyPrFixtures(Vec<String>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct CheckReport {
    violations: Vec<CheckViolation>,
    matching_file: Option<String>,
}

impl CheckReport {
    const fn is_ok(&self) -> bool {
        self.violations.is_empty()
    }
}

impl fmt::Display for CheckReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_ok() {
            if let Some(file) = &self.matching_file {
                write!(f, "Compatibility fixtures are up to date (matched `{file}`).")
            } else {
                write!(f, "Compatibility fixtures are up to date.")
            }
        } else {
            writeln!(f, "Compatibility fixture check failed:")?;
            for violation in &self.violations {
                match violation {
                    CheckViolation::MissingCurrentFixture => {
                        writeln!(
                            f,
                            "  - No saved fixture matches the current deterministic serialized format (v{}).",
                            Tournament::CURRENT_VERSION
                        )?;
                    }
                    CheckViolation::DeletedBaseFixture(file) => {
                        writeln!(
                            f,
                            "  - Existing base fixture `{file}` was deleted; historical fixtures must be preserved."
                        )?;
                    }
                    CheckViolation::ModifiedBaseFixture(file) => {
                        writeln!(
                            f,
                            "  - Existing base fixture `{file}` was modified; historical fixtures must remain immutable."
                        )?;
                    }
                    CheckViolation::TooManyPrFixtures(files) => {
                        writeln!(
                            f,
                            "  - More than one new fixture was added in this PR ({}); at most one new fixture is allowed per PR.",
                            files.join(", ")
                        )?;
                    }
                }
            }
            writeln!(f)?;
            writeln!(f, "To fix this locally, run:")?;
            writeln!(f, "  {MAKE_FIX_CMD}")?;
            writeln!(f, "or:")?;
            write!(f, "  {CARGO_FIX_CMD}")
        }
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(err) => {
            eprintln!("Error: {err:#}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> anyhow::Result<ExitCode> {
    let options = match parse_args(env::args().skip(1)) {
        Ok(opts) => opts,
        Err(msg) => {
            eprintln!("Error: {msg}\n");
            print_usage();
            return Ok(ExitCode::FAILURE);
        }
    };

    if options.help {
        print_usage();
        return Ok(ExitCode::SUCCESS);
    }

    let saves_dir = saves_dir();
    let generated_ron = generate_fixture_ron()?;
    let current_fixtures = read_fixtures_dir(&saves_dir)?;
    let base_state = load_base_fixtures(&saves_dir, options.base.as_deref())?;
    let base_fixtures = match &base_state {
        GitBaseState::Available { base_fixtures, .. } => Some(base_fixtures),
        GitBaseState::Unavailable => None,
    };

    if options.check {
        let report = verify_fixtures(&generated_ron, &current_fixtures, base_fixtures);
        if report.is_ok() {
            println!("{report}");
            return Ok(ExitCode::SUCCESS);
        }
        eprintln!("{report}");
        return Ok(ExitCode::FAILURE);
    }

    if let GitBaseState::Available {
        base_ref,
        base_fixtures,
        ..
    } = &base_state
    {
        for (name, base_content) in base_fixtures {
            match current_fixtures.get(name) {
                None => eprintln!(
                    "Warning: base fixture `{name}` from `{base_ref}` is missing locally; restore it from git."
                ),
                Some(curr) if curr != base_content => eprintln!(
                    "Warning: base fixture `{name}` from `{base_ref}` has local modifications; historical fixtures should not be edited."
                ),
                Some(_) => {}
            }
        }
    }

    let plan = plan_fixture_sync(
        Tournament::CURRENT_VERSION,
        &generated_ron,
        &current_fixtures,
        base_fixtures,
    );
    apply_sync_plan(&saves_dir, &plan, &generated_ron)?;

    match &plan {
        SyncPlan::MatchesBase {
            matching_file,
            remove_pr_files,
        } => {
            println!("Fixture already matches existing `{matching_file}`; no new file created.");
            print_removed_files(remove_pr_files);
        }
        SyncPlan::UpToDatePrFile {
            file,
            remove_pr_files,
        } => {
            println!("PR fixture `{file}` is already up to date.");
            print_removed_files(remove_pr_files);
        }
        SyncPlan::WritePrFile {
            target_file,
            remove_pr_files,
        } => {
            let action = if current_fixtures.contains_key(target_file) {
                "Updated"
            } else {
                "Created"
            };
            println!("{action} compatibility fixture `{target_file}`.");
            print_removed_files(remove_pr_files);
        }
    }

    Ok(ExitCode::SUCCESS)
}

fn print_removed_files(removed: &[String]) {
    for file in removed {
        println!("Removed obsolete PR fixture `{file}`.");
    }
}

fn print_usage() {
    eprintln!(
        "Usage: {CARGO_FIX_CMD} [-- [OPTIONS]]\n\
         \n\
         Options:\n\
         \x20 --check         Verify fixtures without modifying files\n\
         \x20 --base <REF>    Git ref to treat as production base (default: origin/main, then main)\n\
         \x20 -h, --help      Show this help message"
    );
}

fn parse_args<I>(args: I) -> Result<CliOptions, String>
where
    I: IntoIterator<Item = String>,
{
    let mut check = false;
    let mut base = None;
    let mut help = false;
    let mut iter = args.into_iter();

    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--check" => check = true,
            "--base" => {
                let value = iter
                    .next()
                    .ok_or_else(|| String::from("Missing value for `--base`"))?;
                if value.is_empty() {
                    return Err(String::from("Value for `--base` must not be empty"));
                }
                base = Some(value);
            }
            "-h" | "--help" => help = true,
            other => return Err(format!("Unknown argument: `{other}`")),
        }
    }

    Ok(CliOptions { check, base, help })
}

fn saves_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("saves")
}

/// Builds a deterministic [`Tournament`] without relying on Elo or matchmaking algorithms.
fn build_fixture_tournament() -> anyhow::Result<Tournament> {
    let mut tourn = Tournament::new();
    let player_ids = register_players(&mut tourn)?;
    record_deterministic_games(&mut tourn, &player_ids)?;
    Ok(tourn)
}

fn register_players(tourn: &mut Tournament) -> anyhow::Result<Vec<PlayerId>> {
    const MOXFIELD_OPTIONS: [Option<&str>; 3] = [
        Some("https://moxfield.com/decks/EoWfmyQpRkqeHHs_t52xIw"),
        Some("https://moxfield.com/decks/-6AhFOKbMkKDzXQAULhzGA/playtest"),
        None,
    ];
    const DESCRIPTION_OPTIONS: [&str; 2] = ["", "Sample description"];

    let mut player_ids = Vec::with_capacity(PLAYER_COUNT);

    // Bookend 0: minimal player with every skippable/optional field omitted.
    player_ids.push(tourn.register_player(PlayerInfo::new(String::from("0-Minimal")))?);

    // Bookend 1: maximal player with every optional/skippable field populated.
    let mut maximal = PlayerInfo::new(String::from("1-Maximal"))
        .with_description(String::from("All fields populated"))
        .with_color_identity(ColorIdentity::WUBRG)
        .with_is_precon(true)
        .with_is_archived(true)
        .with_is_focus(true)
        .with_bracket(Bracket::VARIANTS.first().copied())
        .with_tags(["tag_a", "tag_b"]);
    if let Some(url) = MOXFIELD_OPTIONS[0] {
        maximal = maximal.with_moxfield_id(url.to_owned());
    }
    player_ids.push(tourn.register_player(maximal)?);

    // Independent per-field coverage across all enum variants and optional/boolean states.
    let mut identities = REPRESENTATIVE_IDENTITIES.iter().copied().cycle();
    let mut descriptions = DESCRIPTION_OPTIONS.iter().copied().cycle();
    let mut moxfields = MOXFIELD_OPTIONS.iter().copied().cycle();

    let mut tags = (0..3).map(|i| (i % 2 == 0).then(|| format!("t{i}"))).cycle();

    for idx in 0..VARIANT_PLAYER_COUNT {
        let id = idx + 2;
        let identity = identities
            .next()
            .ok_or_else(|| anyhow!("Representative identities must not be empty"))?;
        let description = descriptions
            .next()
            .ok_or_else(|| anyhow!("Description options must not be empty"))?;
        let bracket = Bracket::VARIANTS.get(idx).copied();
        let precon = idx.is_multiple_of(2);
        let archived = !idx.is_multiple_of(2);
        let focus = idx.is_multiple_of(3);
        let moxfield = moxfields
            .next()
            .ok_or_else(|| anyhow!("Moxfield options must not be empty"))?;
        let tag = tags
            .next()
            .ok_or_else(|| anyhow!("Tags options must not be empty"))?;

        let mut info = PlayerInfo::new(format!("{id}-{identity}"))
            .with_description(description.to_owned())
            .with_color_identity(identity)
            .with_is_precon(precon)
            .with_is_archived(archived)
            .with_is_focus(focus)
            .with_bracket(bracket)
            .with_tags(tag);

        if let Some(url) = moxfield {
            info = info.with_moxfield_id(url.to_owned());
        }

        player_ids.push(tourn.register_player(info)?);
    }

    Ok(player_ids)
}

fn record_deterministic_games(tourn: &mut Tournament, player_ids: &[PlayerId]) -> anyhow::Result<()> {
    if player_ids.len() < POD_SIZE {
        bail!("Not enough players to form a {POD_SIZE}-player pod");
    }

    for game_idx in 0..GAME_COUNT {
        let players: [PlayerId; POD_SIZE] = player_ids
            .iter()
            .copied()
            .cycle()
            .skip(game_idx * 2)
            .take(POD_SIZE)
            .next_array()
            .ok_or_else(|| anyhow!("Not enough players to form a {POD_SIZE}-player pod"))?;
        let winner = players
            .get(game_idx % POD_SIZE)
            .copied()
            .ok_or_else(|| anyhow!("Could not select deterministic winner"))?;

        let entry = GameEntry::new(players, winner)?;
        tourn.record_entry(entry)?;
    }

    Ok(())
}

fn generate_fixture_ron() -> anyhow::Result<String> {
    let tourn = build_fixture_tournament()?;
    let config = PrettyConfig::new()
        .new_line(String::from("\n"))
        .indentor("")
        .separator("");
    let ron_data = ron::ser::to_string_pretty(&tourn, config)?;
    Ok(normalize_line_endings(&ron_data))
}

fn normalize_line_endings(input: &str) -> String {
    input.replace("\r\n", "\n")
}

fn parse_compat_version(filename: &str) -> Option<u64> {
    let stem = filename.strip_prefix("compat-v")?.strip_suffix(".ron")?;
    if let Some((version_str, variant_str)) = stem.split_once('-') {
        let version = version_str.parse::<u64>().ok()?;
        let variant = variant_str.parse::<u32>().ok()?;
        (variant >= 1).then_some(version)
    } else {
        stem.parse::<u64>().ok()
    }
}

fn next_fixture_filename(version: u64, existing: &FixtureSet) -> String {
    let base_name = format!("compat-v{version}.ron");
    if !existing.contains_key(&base_name) {
        return base_name;
    }

    for variant in 1_u32.. {
        let candidate = format!("compat-v{version}-{variant}.ron");
        if !existing.contains_key(&candidate) {
            return candidate;
        }
    }

    unreachable!("u32 range cannot be exhausted by fixture filenames")
}

fn plan_fixture_sync(
    current_version: u64,
    generated_ron: &str,
    current_fixtures: &FixtureSet,
    base_fixtures: Option<&FixtureSet>,
) -> SyncPlan {
    if let Some(base) = base_fixtures {
        let pr_added: Vec<String> = current_fixtures
            .keys()
            .filter(|name| !base.contains_key(*name))
            .cloned()
            .collect();

        if let Some((matching_file, _)) = base.iter().find(|(_, content)| content.as_str() == generated_ron) {
            return SyncPlan::MatchesBase {
                matching_file: matching_file.clone(),
                remove_pr_files: pr_added,
            };
        }

        let target_file = pr_added
            .iter()
            .find(|name| parse_compat_version(name) == Some(current_version))
            .cloned()
            .unwrap_or_else(|| next_fixture_filename(current_version, base));

        let remove_pr_files: Vec<String> = pr_added.into_iter().filter(|name| name != &target_file).collect();

        if current_fixtures
            .get(&target_file)
            .is_some_and(|content| content == generated_ron)
        {
            return SyncPlan::UpToDatePrFile {
                file: target_file,
                remove_pr_files,
            };
        }

        return SyncPlan::WritePrFile {
            target_file,
            remove_pr_files,
        };
    }

    if let Some((matching_file, _)) = current_fixtures
        .iter()
        .find(|(_, content)| content.as_str() == generated_ron)
    {
        return SyncPlan::MatchesBase {
            matching_file: matching_file.clone(),
            remove_pr_files: Vec::new(),
        };
    }

    SyncPlan::WritePrFile {
        target_file: next_fixture_filename(current_version, current_fixtures),
        remove_pr_files: Vec::new(),
    }
}

fn verify_fixtures(
    generated_ron: &str,
    current_fixtures: &FixtureSet,
    base_fixtures: Option<&FixtureSet>,
) -> CheckReport {
    let mut violations = Vec::new();
    let matching_file = current_fixtures
        .iter()
        .find(|(_, content)| content.as_str() == generated_ron)
        .map(|(name, _)| name.clone());

    if matching_file.is_none() {
        violations.push(CheckViolation::MissingCurrentFixture);
    }

    if let Some(base) = base_fixtures {
        for (name, base_content) in base {
            match current_fixtures.get(name) {
                None => violations.push(CheckViolation::DeletedBaseFixture(name.clone())),
                Some(curr_content) if curr_content != base_content => {
                    violations.push(CheckViolation::ModifiedBaseFixture(name.clone()));
                }
                Some(_) => {}
            }
        }

        let pr_added: Vec<String> = current_fixtures
            .keys()
            .filter(|name| !base.contains_key(*name))
            .cloned()
            .collect();

        if pr_added.len() > 1 {
            violations.push(CheckViolation::TooManyPrFixtures(pr_added));
        }
    }

    CheckReport {
        violations,
        matching_file,
    }
}

fn read_fixtures_dir(saves_dir: &Path) -> anyhow::Result<FixtureSet> {
    let mut fixtures = BTreeMap::new();
    if !saves_dir.exists() {
        return Ok(fixtures);
    }

    for entry in fs::read_dir(saves_dir)
        .with_context(|| format!("Failed to read fixtures directory `{}`", saves_dir.display()))?
    {
        let entry = entry?;
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("ron") {
            continue;
        }
        let Some(file_name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        let raw = fs::read_to_string(&path)
            .with_context(|| format!("Failed to read fixture `{}`", path.display()))?;
        fixtures.insert(file_name.to_owned(), normalize_line_endings(&raw));
    }

    Ok(fixtures)
}

fn apply_sync_plan(saves_dir: &Path, plan: &SyncPlan, generated_ron: &str) -> anyhow::Result<()> {
    let (target_file, remove_pr_files) = match plan {
        SyncPlan::MatchesBase { remove_pr_files, .. } | SyncPlan::UpToDatePrFile { remove_pr_files, .. } => {
            (None, remove_pr_files.as_slice())
        }
        SyncPlan::WritePrFile {
            target_file,
            remove_pr_files,
        } => (Some(target_file.as_str()), remove_pr_files.as_slice()),
    };

    for file in remove_pr_files {
        let path = saves_dir.join(file);
        if path.exists() {
            fs::remove_file(&path)
                .with_context(|| format!("Failed to remove obsolete PR fixture `{}`", path.display()))?;
        }
    }

    if let Some(file) = target_file {
        fs::create_dir_all(saves_dir).with_context(|| {
            format!(
                "Failed to ensure fixtures directory `{}` exists",
                saves_dir.display()
            )
        })?;
        let path = saves_dir.join(file);
        fs::write(&path, generated_ron)
            .with_context(|| format!("Failed to write fixture `{}`", path.display()))?;
    }

    Ok(())
}

fn run_git(dir: &Path, args: &[&str]) -> anyhow::Result<Option<String>> {
    let output = match Command::new("git").args(args).current_dir(dir).output() {
        Ok(out) => out,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(err) => return Err(err).context("Failed to execute `git`"),
    };

    if !output.status.success() {
        return Ok(None);
    }

    let stdout = String::from_utf8(output.stdout).context("Git produced non-UTF-8 output")?;
    Ok(Some(stdout))
}

fn resolve_base_commit(repo_root: &Path, candidate: &str) -> anyhow::Result<Option<String>> {
    if let Some(merge_base) = run_git(repo_root, &["merge-base", candidate, "HEAD"])? {
        let commit = merge_base.trim();
        if !commit.is_empty() {
            return Ok(Some(commit.to_owned()));
        }
    }

    if let Some(rev) = run_git(
        repo_root,
        &["rev-parse", "--verify", &format!("{candidate}^{{commit}}")],
    )? {
        let commit = rev.trim();
        if !commit.is_empty() {
            return Ok(Some(commit.to_owned()));
        }
    }

    Ok(None)
}

fn load_base_fixtures(saves_dir: &Path, explicit_base: Option<&str>) -> anyhow::Result<GitBaseState> {
    let Some(repo_root_raw) = run_git(saves_dir, &["rev-parse", "--show-toplevel"])? else {
        if let Some(base_ref) = explicit_base {
            bail!("Could not locate git repository to resolve `--base {base_ref}`");
        }
        return Ok(GitBaseState::Unavailable);
    };

    let repo_root =
        fs::canonicalize(repo_root_raw.trim()).context("Failed to canonicalize git repository root")?;
    let canon_saves = fs::canonicalize(saves_dir)
        .with_context(|| format!("Failed to canonicalize `{}`", saves_dir.display()))?;
    let rel_saves = canon_saves
        .strip_prefix(&repo_root)
        .context("Fixtures directory is outside the git repository")?;
    let rel_saves_git = rel_saves
        .components()
        .map(|comp| comp.as_os_str().to_string_lossy())
        .join("/");

    let (base_ref, base_commit) = if let Some(requested) = explicit_base {
        let Some(commit) = resolve_base_commit(&repo_root, requested)? else {
            bail!("Could not resolve git base ref `{requested}`");
        };
        (requested.to_owned(), commit)
    } else {
        let mut resolved = None;
        for candidate in ["origin/main", "main"] {
            if let Some(commit) = resolve_base_commit(&repo_root, candidate)? {
                resolved = Some((candidate.to_owned(), commit));
                break;
            }
        }
        let Some(pair) = resolved else {
            return Ok(GitBaseState::Unavailable);
        };
        pair
    };

    let tree_prefix = format!("{rel_saves_git}/");
    let listed = run_git(
        &repo_root,
        &["ls-tree", "--name-only", &base_commit, "--", &tree_prefix],
    )?
    .unwrap_or_default();

    let mut base_fixtures = BTreeMap::new();
    for entry_path in listed.lines().map(str::trim).filter(|line| !line.is_empty()) {
        if !Path::new(entry_path)
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("ron"))
        {
            continue;
        }
        let Some(file_name) = Path::new(entry_path).file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let spec = format!("{base_commit}:{entry_path}");
        let content = run_git(&repo_root, &["show", &spec])?
            .ok_or_else(|| anyhow!("Failed to read `{spec}` from git"))?;
        base_fixtures.insert(file_name.to_owned(), normalize_line_endings(&content));
    }

    Ok(GitBaseState::Available {
        base_ref,
        base_commit,
        base_fixtures,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture_map(entries: &[(&str, &str)]) -> FixtureSet {
        entries
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect()
    }

    #[test]
    fn fixture_generation_is_deterministic_and_deserializable() {
        let first = generate_fixture_ron().expect("first fixture generation should succeed");
        let second = generate_fixture_ron().expect("second fixture generation should succeed");
        assert_eq!(first, second, "generated RON must be byte-for-byte deterministic");
        assert!(!first.contains("\r\n"), "generated RON must use LF line endings");

        let tourn: Tournament = ron::from_str(&first).expect("generated RON must deserialize cleanly");
        assert_eq!(tourn.players().len(), PLAYER_COUNT, "player count should match");
        assert_eq!(tourn.games().len(), GAME_COUNT, "game count should match");

        let infos: Vec<&PlayerInfo> = tourn.players().values().collect();
        assert!(infos.iter().any(|p| p.description().is_empty()));
        assert!(infos.iter().any(|p| !p.description().is_empty()));
        assert!(infos.iter().any(|p| p.color_identity().is_colorless()));
        assert!(infos.iter().any(|p| !p.color_identity().is_colorless()));
        assert!(infos.iter().any(|p| p.moxfield_id().is_none()));
        assert!(infos.iter().any(|p| p.moxfield_id().is_some()));
        assert!(infos.iter().any(|p| !p.is_precon()));
        assert!(infos.iter().any(|p| p.is_precon()));
        assert!(infos.iter().any(|p| !p.is_archived()));
        assert!(infos.iter().any(|p| p.is_archived()));
        assert!(infos.iter().any(|p| !p.is_focus()));
        assert!(infos.iter().any(|p| p.is_focus()));
        assert!(infos.iter().any(|p| p.bracket().is_none()));
        for &variant in Bracket::VARIANTS {
            assert!(
                infos.iter().any(|p| p.bracket() == Some(variant)),
                "fixture should cover bracket {variant:?}"
            );
        }
    }

    #[test]
    fn parse_compat_version_handles_valid_and_invalid_names() {
        assert_eq!(
            parse_compat_version("compat-v9.ron"),
            Some(9),
            "base name should parse"
        );
        assert_eq!(
            parse_compat_version("compat-v9-1.ron"),
            Some(9),
            "variant name should parse"
        );
        assert_eq!(
            parse_compat_version("compat-v12-34.ron"),
            Some(12),
            "multi-digit should parse"
        );
        assert_eq!(
            parse_compat_version("compat-v9-0.ron"),
            None,
            "zero variant should be rejected"
        );
        assert_eq!(
            parse_compat_version("compat-v9-abc.ron"),
            None,
            "non-numeric variant rejected"
        );
        assert_eq!(parse_compat_version("other.ron"), None, "unrelated name rejected");
        assert_eq!(
            parse_compat_version("compat-v9.txt"),
            None,
            "wrong extension rejected"
        );
    }

    #[test]
    fn next_fixture_filename_picks_first_available_sequential_name() {
        let empty = fixture_map(&[]);
        assert_eq!(
            next_fixture_filename(9, &empty),
            "compat-v9.ron",
            "should use base name when absent"
        );

        let with_base = fixture_map(&[("compat-v9.ron", "a")]);
        assert_eq!(
            next_fixture_filename(9, &with_base),
            "compat-v9-1.ron",
            "should pick -1 after base"
        );

        let with_variants = fixture_map(&[
            ("compat-v9.ron", "a"),
            ("compat-v9-1.ron", "b"),
            ("compat-v9-2.ron", "c"),
            ("compat-v8.ron", "old"),
        ]);
        assert_eq!(
            next_fixture_filename(9, &with_variants),
            "compat-v9-3.ron",
            "should increment past existing variants"
        );

        let with_gap = fixture_map(&[("compat-v9.ron", "a"), ("compat-v9-2.ron", "c")]);
        assert_eq!(
            next_fixture_filename(9, &with_gap),
            "compat-v9-1.ron",
            "should fill first unused positive variant"
        );
    }

    #[test]
    fn plan_sync_matches_base_and_cleans_obsolete_pr_file() {
        let base = fixture_map(&[("compat-v9.ron", "v9"), ("compat-v9-1.ron", "v9-1")]);
        let current = fixture_map(&[
            ("compat-v9.ron", "v9"),
            ("compat-v9-1.ron", "v9-1"),
            ("compat-v9-2.ron", "stale"),
        ]);

        let plan = plan_fixture_sync(9, "v9-1", &current, Some(&base));
        assert_eq!(
            plan,
            SyncPlan::MatchesBase {
                matching_file: String::from("compat-v9-1.ron"),
                remove_pr_files: vec![String::from("compat-v9-2.ron")],
            },
            "matching base should remove stale PR fixture"
        );
    }

    #[test]
    fn plan_sync_reuses_single_pr_file_for_same_version() {
        let base = fixture_map(&[("compat-v9.ron", "v9"), ("compat-v9-1.ron", "v9-1")]);
        let current = fixture_map(&[
            ("compat-v9.ron", "v9"),
            ("compat-v9-1.ron", "v9-1"),
            ("compat-v9-2.ron", "old-pr"),
        ]);

        let plan = plan_fixture_sync(9, "new-pr", &current, Some(&base));
        assert_eq!(
            plan,
            SyncPlan::WritePrFile {
                target_file: String::from("compat-v9-2.ron"),
                remove_pr_files: Vec::new(),
            },
            "should overwrite existing PR fixture in-place"
        );

        let up_to_date = plan_fixture_sync(9, "old-pr", &current, Some(&base));
        assert_eq!(
            up_to_date,
            SyncPlan::UpToDatePrFile {
                file: String::from("compat-v9-2.ron"),
                remove_pr_files: Vec::new(),
            },
            "identical PR fixture should be reported up to date"
        );
    }

    #[test]
    fn plan_sync_replaces_old_version_pr_file_and_collapses_extras() {
        let base = fixture_map(&[("compat-v9.ron", "v9")]);
        let current = fixture_map(&[
            ("compat-v9.ron", "v9"),
            ("compat-v9-1.ron", "old-v9"),
            ("compat-v9-2.ron", "extra-v9"),
        ]);

        let plan = plan_fixture_sync(10, "new-v10", &current, Some(&base));
        assert_eq!(
            plan,
            SyncPlan::WritePrFile {
                target_file: String::from("compat-v10.ron"),
                remove_pr_files: vec![String::from("compat-v9-1.ron"), String::from("compat-v9-2.ron"),],
            },
            "version bump should create v10 file and remove prior PR files"
        );
    }

    #[test]
    fn plan_sync_without_base_falls_back_to_current_fixtures() {
        let current = fixture_map(&[("compat-v9.ron", "v9")]);

        assert_eq!(
            plan_fixture_sync(9, "v9", &current, None),
            SyncPlan::MatchesBase {
                matching_file: String::from("compat-v9.ron"),
                remove_pr_files: Vec::new(),
            },
            "should detect match without git base"
        );

        assert_eq!(
            plan_fixture_sync(9, "v9-new", &current, None),
            SyncPlan::WritePrFile {
                target_file: String::from("compat-v9-1.ron"),
                remove_pr_files: Vec::new(),
            },
            "should pick next sequential name without git base"
        );
    }

    #[test]
    fn verify_fixtures_reports_all_violations_and_remediation_commands() {
        let base = fixture_map(&[("compat-v9.ron", "v9"), ("compat-v9-1.ron", "v9-1")]);
        let current = fixture_map(&[
            ("compat-v9.ron", "tampered"),
            ("compat-v9-2.ron", "a"),
            ("compat-v9-3.ron", "b"),
        ]);

        let report = verify_fixtures("expected-new", &current, Some(&base));
        assert!(!report.is_ok(), "report should fail when violations exist");
        assert!(
            report.violations.contains(&CheckViolation::MissingCurrentFixture),
            "should report missing current fixture"
        );
        assert!(
            report
                .violations
                .contains(&CheckViolation::DeletedBaseFixture(String::from(
                    "compat-v9-1.ron"
                ))),
            "should report deleted base fixture"
        );
        assert!(
            report
                .violations
                .contains(&CheckViolation::ModifiedBaseFixture(String::from(
                    "compat-v9.ron"
                ))),
            "should report modified base fixture"
        );
        assert!(
            report
                .violations
                .contains(&CheckViolation::TooManyPrFixtures(vec![
                    String::from("compat-v9-2.ron"),
                    String::from("compat-v9-3.ron"),
                ])),
            "should report >1 PR fixture"
        );

        let formatted = report.to_string();
        assert!(
            formatted.contains(MAKE_FIX_CMD) && formatted.contains(CARGO_FIX_CMD),
            "failure report should include exact local remediation commands"
        );
    }

    #[test]
    fn verify_fixtures_passes_with_single_matching_pr_file() {
        let base = fixture_map(&[("compat-v9.ron", "v9")]);
        let current = fixture_map(&[("compat-v9.ron", "v9"), ("compat-v9-1.ron", "v9-new")]);

        let report = verify_fixtures("v9-new", &current, Some(&base));
        assert!(report.is_ok(), "single new matching PR fixture should pass");
        assert_eq!(
            report.matching_file.as_deref(),
            Some("compat-v9-1.ron"),
            "should identify the matching fixture"
        );
    }

    #[test]
    fn parse_args_handles_flags_and_errors() {
        assert_eq!(
            parse_args(Vec::<String>::new()),
            Ok(CliOptions {
                check: false,
                base: None,
                help: false,
            }),
            "empty args should default"
        );
        assert_eq!(
            parse_args(["--check", "--base", "origin/main"].into_iter().map(String::from)),
            Ok(CliOptions {
                check: true,
                base: Some(String::from("origin/main")),
                help: false,
            }),
            "check and base flags should parse"
        );
        assert!(
            parse_args([String::from("--base")]).is_err(),
            "missing --base value should error"
        );
        assert!(
            parse_args([String::from("--unknown")]).is_err(),
            "unknown flag should error"
        );
    }
}
