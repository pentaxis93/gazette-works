//! Whether an address opens: the check the works makes once a day of every
//! outside address the day's pages would link, before the marks are sealed.
//! Only a page that says it does not exist, or a host the resolver says does
//! not exist, costs a link.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How long one request or lookup may take.
pub const REQUEST: Duration = Duration::from_secs(10);
/// How long the whole check may take.
pub const RUN: Duration = Duration::from_secs(5 * 60);
/// How many redirects a request follows.
pub const REDIRECTS: usize = 10;

/// What the check found of one address.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Outcome {
    /// The address answered with a success.
    Open,
    /// The page does not exist, or its host does not: its links are dropped.
    Dead,
    /// Anything else: the link is kept and the address listed.
    Unsettled,
}

/// One address's outcome with what was seen.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Answer {
    pub outcome: Outcome,
    pub detail: String,
}

/// The check's saved result, `days/<date>/copy-desk/opening.json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "check", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Opening {
    /// Each address asked, with its answer.
    Asked { answers: BTreeMap<String, Answer> },
    /// A day run from a capture asks nothing; its sources are served locally.
    FromCapture,
    /// The check did not run, or failed as a whole, and every link is kept.
    NotRun { reason: String },
}

impl Opening {
    /// The addresses found dead.
    pub fn dead(&self) -> BTreeSet<String> {
        self.with(Outcome::Dead)
            .into_iter()
            .map(|(address, _)| address.to_string())
            .collect()
    }

    /// The addresses the check could not settle, each with what was seen.
    pub fn unsettled(&self) -> Vec<(&str, &str)> {
        self.with(Outcome::Unsettled)
    }

    fn with(&self, outcome: Outcome) -> Vec<(&str, &str)> {
        match self {
            Opening::Asked { answers } => answers
                .iter()
                .filter(|(_, answer)| answer.outcome == outcome)
                .map(|(address, answer)| (address.as_str(), answer.detail.as_str()))
                .collect(),
            _ => Vec::new(),
        }
    }

    /// Why the check did not run, for the day's result and the report.
    pub fn not_run(&self) -> Option<&str> {
        match self {
            Opening::NotRun { reason } => Some(reason),
            _ => None,
        }
    }
}

/// What a resolver answered for a host.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Resolution {
    Found,
    /// The resolver's own answer that there is no such name.
    NoSuchName,
    /// A temporary failure, a failure of any other kind, or no answer in
    /// time.
    Failed(String),
}

/// A resolver of host names, asked when a request cannot connect.
pub trait Resolve {
    fn resolve(&self, host: &str, within: Duration) -> Resolution;
}

/// The system's resolver, read for its own answer of no such name.
pub struct SystemResolver;

impl Resolve for SystemResolver {
    fn resolve(&self, host: &str, within: Duration) -> Resolution {
        let (sender, receiver) = std::sync::mpsc::channel();
        let host = host.to_string();
        // A lookup cannot be cancelled; one that answers late is left to
        // finish on its own.
        std::thread::spawn(move || {
            let _ = sender.send(system::lookup(&host));
        });
        receiver
            .recv_timeout(within)
            .unwrap_or_else(|_| Resolution::Failed("the resolver gave no answer in time".into()))
    }
}

#[allow(unsafe_code)]
mod system {
    use super::Resolution;
    use std::ffi::{CStr, CString};

    /// The resolver's answer for `host`, from `getaddrinfo`'s own code.
    pub(super) fn lookup(host: &str) -> Resolution {
        let Ok(name) = CString::new(host) else {
            return Resolution::Failed("the host name holds a NUL".into());
        };
        // SAFETY: an all-zero addrinfo is the documented empty set of hints.
        let mut hints: libc::addrinfo = unsafe { std::mem::zeroed() };
        hints.ai_socktype = libc::SOCK_STREAM;
        let mut found = std::ptr::null_mut();
        // SAFETY: the name is a valid C string, the hints are initialised and
        // `found` receives a list this function frees below.
        let code =
            unsafe { libc::getaddrinfo(name.as_ptr(), std::ptr::null(), &hints, &mut found) };
        if code == 0 {
            // SAFETY: `found` is the list getaddrinfo allocated on success.
            unsafe { libc::freeaddrinfo(found) };
            return Resolution::Found;
        }
        if code == libc::EAI_NONAME {
            return Resolution::NoSuchName;
        }
        // SAFETY: gai_strerror returns a static string for any code.
        let text = unsafe { CStr::from_ptr(libc::gai_strerror(code)) };
        Resolution::Failed(format!("the resolver answered: {}", text.to_string_lossy()))
    }
}

/// The check's bounds: each request's or lookup's time, and the whole run's.
#[derive(Clone, Copy, Debug)]
pub struct Bounds {
    pub request: Duration,
    pub run: Duration,
}

impl Bounds {
    /// The production bounds for a check with `left` of its step's time:
    /// ten seconds a request and five minutes for the run, or what is left.
    pub fn within(left: Duration) -> Bounds {
        Bounds {
            request: REQUEST,
            run: RUN.min(left),
        }
    }
}

/// Asks each address once, in sorted order, whether it opens: the light
/// request first, then an ordinary one where that brings anything but a
/// success. `own` is the publication's own address, whose host must be found
/// before any other host counts as not existing.
pub fn check(
    addresses: &BTreeSet<String>,
    own: &str,
    bounds: Bounds,
    resolver: &dyn Resolve,
) -> Opening {
    if bounds.run.is_zero() {
        return Opening::NotRun {
            reason: "no time was left of the copy desk's step for the opening check".into(),
        };
    }
    let started = Instant::now();
    let deadline = started + bounds.run;
    // The address each request was last redirected to, since a failed
    // request's error names only the address it began at.
    let redirected: Arc<Mutex<Option<reqwest::Url>>> = Arc::default();
    let followed = Arc::clone(&redirected);
    let policy = reqwest::redirect::Policy::custom(move |attempt| {
        if attempt.previous().len() > REDIRECTS {
            return attempt.error("more than ten redirects");
        }
        if let Ok(mut last) = followed.lock() {
            *last = Some(attempt.url().clone());
        }
        attempt.follow()
    });
    let client = match reqwest::blocking::Client::builder()
        .redirect(policy)
        .user_agent(format!("Gazette ({own})"))
        .timeout(None)
        .build()
    {
        Ok(client) => client,
        Err(error) => {
            return Opening::NotRun {
                reason: format!("the opening check's client could not be built: {error}"),
            };
        }
    };
    let own_host = reqwest::Url::parse(own)
        .ok()
        .and_then(|url| url.host_str().map(String::from));
    let mut own_found = false;
    let mut answers = BTreeMap::new();
    for address in addresses {
        let left = || deadline.saturating_duration_since(Instant::now());
        let within = || bounds.request.min(left());
        if left().is_zero() {
            answers.insert(
                address.clone(),
                unsettled("not reached before the check's time ran out"),
            );
            continue;
        }
        let Ok(url) = reqwest::Url::parse(address) else {
            answers.insert(address.clone(), unsettled("the address is not a URL"));
            continue;
        };
        let head = client.head(url.clone()).timeout(within()).send();
        if let Ok(response) = &head
            && response.status().is_success()
        {
            answers.insert(address.clone(), open(response.status().as_u16()));
            continue;
        }
        if within().is_zero() {
            answers.insert(
                address.clone(),
                unsettled("the check's time ran out before the ordinary request"),
            );
            continue;
        }
        if let Ok(mut last) = redirected.lock() {
            *last = None;
        }
        let answer = match client.get(url.clone()).timeout(within()).send() {
            Ok(response) => {
                let status = response.status().as_u16();
                drop(response);
                match status {
                    404 | 410 => Answer {
                        outcome: Outcome::Dead,
                        detail: format!("the page answered {status}"),
                    },
                    status if (200..300).contains(&status) => open(status),
                    status => unsettled(&format!("the page answered {status}")),
                }
            }
            Err(error) if error.is_connect() => {
                // After a redirect, the host that could not be reached is
                // the one the request was last sent to.
                let failed = redirected
                    .lock()
                    .ok()
                    .and_then(|last| last.clone())
                    .unwrap_or_else(|| url.clone());
                let Some(host) = failed.host_str() else {
                    answers.insert(address.clone(), unsettled("the address names no host"));
                    continue;
                };
                if !own_found {
                    let found = own_host
                        .as_deref()
                        .map(|own| resolver.resolve(own, within()));
                    match found {
                        Some(Resolution::Found) => own_found = true,
                        other => {
                            let why = match other {
                                Some(Resolution::NoSuchName) => "there is no such name".into(),
                                Some(Resolution::Failed(why)) => why,
                                _ => "the publication's address names no host".into(),
                            };
                            return Opening::NotRun {
                                reason: format!(
                                    "the opening check could not find Gazette's own host: {why}"
                                ),
                            };
                        }
                    }
                }
                match resolver.resolve(host, within()) {
                    Resolution::NoSuchName => Answer {
                        outcome: Outcome::Dead,
                        detail: format!("the host {host} does not exist"),
                    },
                    Resolution::Found => {
                        unsettled(&format!("the host could not be reached: {error}"))
                    }
                    Resolution::Failed(why) => unsettled(&why),
                }
            }
            Err(error) if error.is_timeout() => unsettled("no answer in time"),
            Err(error) => unsettled(&error.to_string()),
        };
        answers.insert(address.clone(), answer);
    }
    Opening::Asked { answers }
}

fn open(status: u16) -> Answer {
    Answer {
        outcome: Outcome::Open,
        detail: format!("the page answered {status}"),
    }
}

fn unsettled(detail: &str) -> Answer {
    Answer {
        outcome: Outcome::Unsettled,
        detail: detail.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gazette_fakes::http::{Handler, Request, Response, Server};
    use std::sync::{Arc, Mutex};

    const OWN: &str = "https://gazette.example/";

    /// A resolver that gives each host a set answer, after `delay`, and
    /// finds every other host.
    struct Fixed {
        answers: BTreeMap<&'static str, Resolution>,
        delay: Duration,
    }

    impl Resolve for Fixed {
        fn resolve(&self, host: &str, within: Duration) -> Resolution {
            if self.delay > within {
                std::thread::sleep(within);
                return Resolution::Failed("the resolver gave no answer in time".into());
            }
            std::thread::sleep(self.delay);
            self.answers.get(host).cloned().unwrap_or(Resolution::Found)
        }
    }

    fn finds_everything() -> Fixed {
        Fixed {
            answers: BTreeMap::new(),
            delay: Duration::ZERO,
        }
    }

    /// Each request a server saw, as its method and path.
    type Seen = Arc<Mutex<Vec<(String, String)>>>;

    /// A server that answers each path as `answer` says, recording every
    /// request's method and path.
    fn server(answer: impl Fn(&Request) -> Response + Send + Sync + 'static) -> (Server, Seen) {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let log = Arc::clone(&seen);
        let handler: Handler = Arc::new(move |request: &Request| {
            log.lock()
                .unwrap()
                .push((request.method.clone(), request.path.clone()));
            answer(request)
        });
        (Server::start(None, handler), seen)
    }

    fn at(server: &Server, path: &str) -> String {
        format!("http://127.0.0.1:{}{path}", server.port())
    }

    fn bounds(request: u64, run: u64) -> Bounds {
        Bounds {
            request: Duration::from_millis(request),
            run: Duration::from_millis(run),
        }
    }

    fn ask(addresses: &[String], bounds: Bounds, resolver: &dyn Resolve) -> Opening {
        check(&addresses.iter().cloned().collect(), OWN, bounds, resolver)
    }

    fn outcome(opening: &Opening, address: &str) -> Outcome {
        match opening {
            Opening::Asked { answers } => answers[address].outcome,
            other => panic!("the check did not ask: {other:?}"),
        }
    }

    #[test]
    fn an_address_that_answers_a_light_request_is_asked_nothing_more() {
        let (server, seen) = server(|_| Response::ok("page"));
        let address = at(&server, "/page");
        let opening = ask(
            std::slice::from_ref(&address),
            bounds(2000, 10000),
            &finds_everything(),
        );
        assert_eq!(outcome(&opening, &address), Outcome::Open);
        assert_eq!(
            *seen.lock().unwrap(),
            [("HEAD".to_string(), "/page".to_string())]
        );
    }

    #[test]
    fn a_server_that_refuses_the_light_request_never_loses_a_link_for_it() {
        let (server, seen) = server(|request| {
            if request.method == "HEAD" {
                Response::status(405)
            } else {
                Response::ok("page")
            }
        });
        let address = at(&server, "/page");
        let opening = ask(
            std::slice::from_ref(&address),
            bounds(2000, 10000),
            &finds_everything(),
        );
        assert_eq!(outcome(&opening, &address), Outcome::Open);
        let methods: Vec<String> = seen
            .lock()
            .unwrap()
            .iter()
            .map(|(m, _)| m.clone())
            .collect();
        assert_eq!(methods, ["HEAD", "GET"]);
    }

    #[test]
    fn a_404_and_a_410_to_the_ordinary_request_are_dead() {
        let (server, _) = server(|request| match request.path.as_str() {
            "/gone" => Response::status(410),
            _ => Response::status(404),
        });
        let missing = at(&server, "/missing");
        let gone = at(&server, "/gone");
        let opening = ask(
            &[missing.clone(), gone.clone()],
            bounds(2000, 10000),
            &finds_everything(),
        );
        assert_eq!(outcome(&opening, &missing), Outcome::Dead);
        assert_eq!(outcome(&opening, &gone), Outcome::Dead);
        assert_eq!(opening.dead(), BTreeSet::from([missing, gone]));
    }

    #[test]
    fn a_refusal_a_server_error_and_no_answer_in_time_keep_the_link_and_are_listed() {
        let (server, _) = server(|request| match request.path.as_str() {
            "/refused" => Response::status(403),
            "/broken" => Response::status(500),
            _ => {
                std::thread::sleep(Duration::from_secs(5));
                Response::ok("late")
            }
        });
        let addresses = [
            at(&server, "/refused"),
            at(&server, "/broken"),
            at(&server, "/slow"),
        ];
        let opening = ask(&addresses, bounds(1000, 20000), &finds_everything());
        for address in &addresses {
            assert_eq!(outcome(&opening, address), Outcome::Unsettled, "{address}");
        }
        assert!(opening.dead().is_empty());
        assert_eq!(opening.unsettled().len(), 3);
    }

    #[test]
    fn redirects_are_followed_to_their_answer() {
        let (server, _) = server(|request| match request.path.as_str() {
            "/moved" => Response::redirect("/again"),
            "/again" => Response::redirect("/gone"),
            "/old" => Response::redirect("/page"),
            "/page" => Response::ok("page"),
            _ => Response::status(404),
        });
        let moved = at(&server, "/moved");
        let old = at(&server, "/old");
        let opening = ask(
            &[moved.clone(), old.clone()],
            bounds(2000, 10000),
            &finds_everything(),
        );
        assert_eq!(outcome(&opening, &moved), Outcome::Dead);
        assert_eq!(outcome(&opening, &old), Outcome::Open);
    }

    #[test]
    fn a_host_the_resolver_says_does_not_exist_is_dead_when_gazettes_own_host_is_found() {
        let resolver = Fixed {
            answers: BTreeMap::from([("nowhere.invalid", Resolution::NoSuchName)]),
            delay: Duration::ZERO,
        };
        let address = "http://nowhere.invalid/page".to_string();
        let opening = ask(
            std::slice::from_ref(&address),
            bounds(3000, 10000),
            &resolver,
        );
        assert_eq!(outcome(&opening, &address), Outcome::Dead);
    }

    #[test]
    fn a_redirect_to_a_host_that_does_not_exist_is_dead() {
        let (server, _) = server(|request| match request.path.as_str() {
            "/moved" => Response::redirect("http://nowhere.invalid/page"),
            _ => Response::status(404),
        });
        let resolver = Fixed {
            answers: BTreeMap::from([("nowhere.invalid", Resolution::NoSuchName)]),
            delay: Duration::ZERO,
        };
        let moved = at(&server, "/moved");
        let opening = ask(std::slice::from_ref(&moved), bounds(3000, 10000), &resolver);
        assert_eq!(outcome(&opening, &moved), Outcome::Dead);
    }

    #[test]
    fn a_temporary_resolver_failure_keeps_the_link_though_gazettes_own_host_is_found() {
        let resolver = Fixed {
            answers: BTreeMap::from([(
                "nowhere.invalid",
                Resolution::Failed("a temporary failure".into()),
            )]),
            delay: Duration::ZERO,
        };
        let address = "http://nowhere.invalid/page".to_string();
        let opening = ask(
            std::slice::from_ref(&address),
            bounds(3000, 10000),
            &resolver,
        );
        assert_eq!(outcome(&opening, &address), Outcome::Unsettled);
    }

    #[test]
    fn a_lookup_that_does_not_answer_in_time_keeps_the_link() {
        let resolver = Fixed {
            answers: BTreeMap::from([("nowhere.invalid", Resolution::NoSuchName)]),
            delay: Duration::from_secs(5),
        };
        let address = "http://nowhere.invalid/page".to_string();
        let opening = ask(
            std::slice::from_ref(&address),
            bounds(1000, 10000),
            &resolver,
        );
        assert!(
            matches!(&opening, Opening::NotRun { .. })
                || outcome(&opening, &address) == Outcome::Unsettled,
            "{opening:?}"
        );
        assert!(opening.dead().is_empty());
    }

    #[test]
    fn when_gazettes_own_host_cannot_be_found_the_check_fails_whole_and_drops_nothing() {
        let resolver = Fixed {
            answers: BTreeMap::from([
                ("gazette.example", Resolution::NoSuchName),
                ("nowhere.invalid", Resolution::NoSuchName),
            ]),
            delay: Duration::ZERO,
        };
        let opening = ask(
            &["http://nowhere.invalid/page".to_string()],
            bounds(3000, 10000),
            &resolver,
        );
        assert!(
            opening
                .not_run()
                .is_some_and(|reason| reason.contains("Gazette's own host")),
            "{opening:?}"
        );
        assert!(opening.dead().is_empty());
    }

    #[test]
    fn addresses_not_reached_in_the_runs_time_keep_their_links() {
        let (server, _) = server(|request| {
            if request.path == "/slow" {
                std::thread::sleep(Duration::from_secs(3));
            }
            Response::status(404)
        });
        let slow = at(&server, "/slow");
        let later = at(&server, "/x-later");
        let opening = ask(
            &[slow.clone(), later.clone()],
            bounds(5000, 1000),
            &finds_everything(),
        );
        assert_eq!(outcome(&opening, &slow), Outcome::Unsettled);
        assert_eq!(outcome(&opening, &later), Outcome::Unsettled);
        assert!(opening.dead().is_empty());
    }

    #[test]
    fn a_request_begun_near_the_runs_end_takes_only_what_is_left() {
        let (server, _) = server(|_| {
            std::thread::sleep(Duration::from_secs(10));
            Response::ok("late")
        });
        let started = Instant::now();
        let address = at(&server, "/slow");
        let opening = ask(
            std::slice::from_ref(&address),
            bounds(10000, 1500),
            &finds_everything(),
        );
        assert!(
            started.elapsed() < Duration::from_secs(4),
            "{:?}",
            started.elapsed()
        );
        assert_eq!(outcome(&opening, &address), Outcome::Unsettled);
    }

    #[test]
    fn a_check_begun_near_the_steps_end_takes_only_what_is_left_of_the_thirty_minutes() {
        assert_eq!(Bounds::within(Duration::from_secs(3600)).run, RUN);
        assert_eq!(
            Bounds::within(Duration::from_secs(90)).run,
            Duration::from_secs(90)
        );
        assert_eq!(Bounds::within(Duration::from_secs(90)).request, REQUEST);
    }

    #[test]
    fn a_check_past_the_steps_time_asks_nothing_keeps_every_link_and_says_so() {
        let (server, seen) = server(|_| Response::status(404));
        let address = at(&server, "/missing");
        let opening = check(
            &BTreeSet::from([address.clone()]),
            OWN,
            Bounds::within(Duration::ZERO),
            &finds_everything(),
        );
        assert!(seen.lock().unwrap().is_empty());
        assert!(opening.dead().is_empty());
        assert!(
            opening
                .not_run()
                .is_some_and(|reason| reason.contains("no time was left")),
            "{opening:?}"
        );
    }

    #[test]
    fn each_distinct_address_is_asked_once() {
        let (server, seen) = server(|_| Response::ok("page"));
        let address = at(&server, "/page");
        let opening = ask(
            &[address.clone(), address.clone()],
            bounds(2000, 10000),
            &finds_everything(),
        );
        assert_eq!(outcome(&opening, &address), Outcome::Open);
        assert_eq!(seen.lock().unwrap().len(), 1);
    }

    #[test]
    fn the_systems_resolver_finds_localhost() {
        assert_eq!(
            SystemResolver.resolve("localhost", Duration::from_secs(10)),
            Resolution::Found
        );
    }
}
