//! A delivery with no confinement: what `publish::deliver` needs and nothing
//! a role needs. A newsroom's store with sealed editions, a record clone with
//! its `rad` remote, a signing agent on a short path under the system's
//! temporary directory, the fake `rad` on a `PATH` of its own and the fake
//! site the release is read back from. It looks for no `bwrap` and launches
//! no harness, so its tests run wherever `git`, `ssh-keygen` and
//! `ssh-agent` do.

use super::{Agent, DID, FixtureCraft, edition::material_for, succeeded};
use gazette::config::Config;
use gazette::copy_desk::{self, Filed, Printed, SealedMarks, Settled};
use gazette::error::Result;
use gazette::newsroom::Newsroom;
use gazette::paper::Paper;
use gazette::publish::{self, DeliveryResult, Intent, Publisher, candidate};
use gazette::record::{ActiveDay, Done, Sealed};
use gazette::store::{Ref, Store};
use gazette_fakes::seed::{NODE_ID, Seed};
use gazette_fakes::site::Site;
use gazette_fakes::target::Target;
use gazette_fakes::tls::Authority;
use std::ffi::OsString;
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

pub struct Press {
    pub newsroom: Newsroom,
    pub publisher: Publisher,
    pub config: Config,
    pub target: Target,
    pub seed: Seed,
    pub site: Site,
    pub authority: Authority,
    pub agent: Agent,
    pub craft: FixtureCraft,
    pub bin: PathBuf,
    pub state: PathBuf,
    /// Last, so that everything above is gone before its directory.
    pub dir: tempfile::TempDir,
}

impl Press {
    pub fn new() -> Self {
        let dir = tempfile::tempdir().expect("a temporary directory");
        let root = dir.path().to_path_buf();
        let bin = root.join("bin");
        fs::create_dir(&bin).expect("the private bin");
        std::os::unix::fs::symlink(super::fakes(), bin.join("rad")).expect("the fake rad");
        for name in ["git", "ssh-keygen", "ssh-add"] {
            let program =
                gazette::bindings::find_on_path(name, std::env::var_os("PATH").as_deref())
                    .unwrap_or_else(|| panic!("{name} is installed"));
            std::os::unix::fs::symlink(program, bin.join(name)).expect("a program on PATH");
        }
        let state = root.join("state");
        fs::create_dir(&state).expect("the fake state");
        let rad_home = root.join("radicle");
        gazette_fakes::rad::write_profile(&rad_home, DID, "Gazette");
        let agent = Agent::start(&root);
        gazette_fakes::rad::write_ssh_key(&rad_home, &agent.public_key);
        gazette_fakes::rad::set_node_running(&rad_home, true);
        let authority = Authority::create(&root);
        let seed = Seed::start(root.join("seed"));
        let site = Site::start();
        let target = Target::start(root.join("target"), &authority);
        let record = root.join("record");
        succeeded(
            &Command::new("git")
                .args(["init", "-b", "main"])
                .arg(&record)
                .output()
                .expect("Git initializes the record"),
        );
        succeeded(
            &Command::new("git")
                .arg("-C")
                .arg(&record)
                .args(["remote", "add", "rad"])
                .arg(&target.record)
                .output()
                .expect("Git registers the node"),
        );
        let craft = FixtureCraft::new(&root.join("default-craft"), &[]);
        let path = root.join("gazette.toml");
        fs::write(
            &path,
            format!(
                "[seed]\nbase_url = \"{}\"\nsite_url = \"{}\"\nnode_id = \"{NODE_ID}\"\n\n[identity]\nrad_home = \"{}\"\npublic_key = \"{DID}\"\nalias = \"Gazette\"\n\n[newsroom]\npath = \"{}\"\n\n[publication]\npublic_base_url = \"{}\"\ntrial = false\n\n[record]\npath = \"{}\"\nagent = \"{}\"\n\n[craft]\npath = \"{}\"\n",
                seed.url(),
                site.url(),
                rad_home.display(),
                root.join("newsroom").display(),
                target.url(),
                record.display(),
                agent.socket.display(),
                craft.path.display(),
            ),
        )
        .expect("the configuration is written");
        let config = gazette::config::load(&path).expect("the configuration parses");
        let newsroom = Newsroom::open_or_found(&config).expect("the newsroom is founded");
        let env: Vec<(OsString, OsString)> = vec![
            ("PATH".into(), bin.clone().into_os_string()),
            (gazette_fakes::STATE.into(), state.clone().into_os_string()),
            (
                gazette_fakes::TARGET.into(),
                target.root.clone().into_os_string(),
            ),
            (
                gazette_fakes::RECORD.into(),
                target.record.clone().into_os_string(),
            ),
        ];
        let pem = fs::read(&authority.certificate).expect("the test certificate");
        let publisher = Publisher {
            paper: Paper::open_with(&config, env).expect("the paper opens"),
            client: reqwest::blocking::Client::builder()
                .add_root_certificate(
                    reqwest::Certificate::from_pem(&pem).expect("a PEM certificate"),
                )
                .build()
                .expect("an HTTPS client"),
            settle: Duration::from_secs(1),
        };
        Self {
            newsroom,
            publisher,
            config,
            target,
            seed,
            site,
            authority,
            agent,
            craft,
            bin,
            state,
            dir,
        }
    }

    pub fn store(&self) -> Store {
        self.newsroom.store().clone()
    }

    /// The day of the edition at `selection` as the press finds it before
    /// the copy desk has sealed anything.
    pub fn day(&self, selection: &Ref) -> ActiveDay {
        let (edition, _) = candidate::load_edition(&self.newsroom.store().clone(), selection)
            .expect("the sealed edition loads");
        ActiveDay::new(edition.date, None, None)
    }

    /// Seals `marks` beside the edition at `selection`, records the copy
    /// desk's step with their hash in `day`, names attempt 1 of the copy
    /// desk, run on Claude Code, as the filing of each article, and saves
    /// the opening check's result of a day run from a capture.
    pub fn seal(&self, day: &mut ActiveDay, selection: &Ref, marks: &SealedMarks) {
        let store = self.store();
        let edition = Sealed {
            reference: selection.clone(),
            sha256: gazette::json::sha256_hex(&store.read(selection).expect("the edition")),
        };
        let sealed = copy_desk::seal(&store, &edition, marks).expect("the marks are sealed");
        let settled = Settled {
            filed: marks
                .articles
                .iter()
                .map(|(key, marks)| {
                    (
                        key.clone(),
                        Filed {
                            attempt: 1,
                            marks: marks.clone(),
                            dropped: vec![],
                        },
                    )
                })
                .collect(),
            undone: vec![],
            note: None,
        };
        store
            .replace_json(&copy_desk::settled_ref(day.date).unwrap(), &settled)
            .expect("the settling is written");
        store
            .replace_json(
                &copy_desk::opening_ref(day.date).unwrap(),
                &gazette::opening::Opening::FromCapture,
            )
            .expect("the opening check's result is written");
        store
            .replace_json(
                &Ref::new(format!(
                    "days/{}/tasks/copy-desk/attempt-1/launch.json",
                    day.date
                ))
                .unwrap(),
                &serde_json::json!({"argv": [], "cwd": "/", "facts": {"harness": "claude", "model": "claude-haiku-5-5"}}),
            )
            .expect("the launch is written");
        day.done.insert(
            "copy-desk".into(),
            Done::CopyDesk {
                marks: Some(sealed),
                undone: None,
            },
        );
    }

    /// Removes the sealed marks `day` records.
    pub fn lose_the_sealed_marks(&self, day: &ActiveDay) {
        let Some((Some(sealed), _)) = day.copy_desk() else {
            panic!("the day holds no sealed marks");
        };
        fs::remove_file(self.newsroom.store().path(&sealed.reference))
            .expect("the sealed marks are removed");
    }

    /// What the press settles it will print on `day`, as its step does.
    pub fn settle(&self, day: &ActiveDay, selection: &Ref) -> Printed {
        let store = self.store();
        let (edition, _) = candidate::load_edition(&store, selection).expect("the edition");
        copy_desk::printed(&store, day, &edition)
    }

    /// Delivers the edition at `selection` with the export material of a
    /// candidate that holds no interviews and `printed` as what the press
    /// settled.
    pub fn deliver(&mut self, selection: &Ref, printed: &Printed) -> Result<DeliveryResult> {
        let store = self.store();
        let (edition, _) = candidate::load_edition(&store, selection)?;
        let material = gazette::paper::export::Material {
            printed: printed.clone(),
            ..material_for(&store, &edition)
        };
        publish::deliver(
            &mut self.newsroom,
            &self.config,
            &self.publisher,
            selection,
            edition.date,
            &material,
        )
    }

    /// The intent of the newsroom's recorded delivery.
    pub fn intent(&self) -> Intent {
        let delivery = self
            .newsroom
            .record()
            .publication
            .clone()
            .expect("a delivery");
        self.newsroom.store().read_json(&delivery.intent).unwrap()
    }

    pub fn save_intent(&self, intent: &Intent) {
        let delivery = self
            .newsroom
            .record()
            .publication
            .clone()
            .expect("a delivery");
        self.newsroom
            .store()
            .replace_json(&delivery.intent, intent)
            .unwrap();
    }

    /// The release stored for the recorded delivery, by path.
    pub fn stored_release(&self) -> PathBuf {
        self.newsroom
            .store()
            .path(&Ref::new(format!("publications/{}/release", self.intent().action)).unwrap())
    }

    /// Delivers the edition at `selection` until its pushes, which the node
    /// refuses, and then rewinds the intent to the edition commit, as if the
    /// run had stopped there with its release stored.
    pub fn stop_after_the_edition_commit(&mut self, selection: &Ref, printed: &Printed) {
        self.target.refuse_push(true);
        let result = self.deliver(selection, printed).expect("the delivery runs");
        assert!(
            matches!(&result, DeliveryResult::Pending(reason) if reason.contains("refused the push")),
            "{result:?}"
        );
        self.target.refuse_push(false);
        let mut intent = self.intent();
        assert!(intent.steps.main.is_some());
        intent.steps.pages = None;
        self.save_intent(&intent);
    }

    /// The status and body the site serves at `path`.
    pub fn public(&self, path: &str) -> (u16, Vec<u8>) {
        let response = self
            .publisher
            .client
            .get(format!("{}/{path}", self.target.url()))
            .send()
            .expect("the site answers");
        let status = response.status().as_u16();
        (status, response.bytes().expect("a body").to_vec())
    }

    /// The page the site serves at `path`, as text.
    pub fn page(&self, path: &str) -> String {
        let (status, body) = self.public(path);
        assert_eq!(status, 200, "{path}");
        String::from_utf8(body).expect("a UTF-8 page")
    }
}
