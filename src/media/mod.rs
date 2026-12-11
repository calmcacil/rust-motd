mod client;
mod json;
mod plex;
mod policy;

use crate::domain::{MediaOutcome, MediaResult, ServiceKind};
use crate::io::debug;
use reqwest::Url;
use std::{sync::Mutex, thread};

pub use policy::{plaintext_remote, plan, valid_url};

const WORKERS: usize = 8;

pub struct MediaJob {
    kind: ServiceKind,
    name: String,
    url: Url,
    credential: String,
}

pub fn collect(jobs: Vec<MediaJob>, verbose: bool) -> Vec<MediaOutcome> {
    if jobs.is_empty() {
        return Vec::new();
    }
    let mut outcomes: Vec<_> = jobs
        .iter()
        .map(|job| MediaOutcome {
            name: job.name.clone(),
            result: MediaResult::Unavailable,
        })
        .collect();
    let Ok(client) = client::build() else {
        debug(verbose, "Failed to initialize media client");
        return outcomes;
    };

    // Assign each job its own ordered result slot before dispatch. Hold the
    // queue lock only while claiming a pair, never during a request.
    let queue = Mutex::new(jobs.iter().zip(&mut outcomes));
    let worker = || loop {
        let Some((job, outcome)) = queue.lock().unwrap().next() else {
            break;
        };
        match client::fetch(&client, job) {
            Ok(result) => outcome.result = result,
            Err(reason) => debug(verbose, format_args!("{}: {reason}", job.name)),
        }
    };
    thread::scope(|scope| {
        for _ in 1..WORKERS.min(jobs.len()) {
            if thread::Builder::new().spawn_scoped(scope, worker).is_err() {
                debug(verbose, "Could not start additional media worker");
                break;
            }
        }
        worker();
    });
    outcomes
}
