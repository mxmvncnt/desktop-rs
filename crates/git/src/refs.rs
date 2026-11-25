//! Branches: listing via `git for-each-ref`, checkout, create, rename, delete.

use crate::{AheadBehind, GitError, Repository, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BranchKind {
    Local,
    Remote,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Branch {
    /// Short name: `main` or `origin/main`.
    pub name: String,
    pub kind: BranchKind,
    pub is_head: bool,
    pub upstream: Option<String>,
    /// Commits ahead of / behind `upstream` as of the last fetch; `None`
    /// without an upstream or when it is gone.
    pub ahead_behind: Option<AheadBehind>,
    /// Committer date of the tip, unix seconds (for "recent" sorting).
    pub tip_time: i64,
}

/// `%(upstream:track,nobracket)`: "", "gone", "ahead 1", "behind 2" or "ahead 1, behind 2".
fn parse_track(track: &str) -> Option<AheadBehind> {
    let mut ab = AheadBehind::default();
    for part in track.split(", ").filter(|p| !p.is_empty()) {
        match part.split_once(' ')? {
            ("ahead", n) => ab.ahead = n.parse().ok()?,
            ("behind", n) => ab.behind = n.parse().ok()?,
            _ => return None,
        }
    }
    Some(ab)
}

impl Repository {
    /// Local branches first (most recently committed first), then remotes.
    pub fn branches(&self) -> Result<Vec<Branch>> {
        let out = self
            .git()
            .args([
                "for-each-ref",
                "--sort=-committerdate",
                "--format=%(refname)%00%(refname:short)%00%(HEAD)%00%(upstream:short)%00%(upstream:track,nobracket)%00%(committerdate:unix)",
                "refs/heads",
                "refs/remotes",
            ])
            .run()?;
        let mut branches = Vec::new();
        for line in out.lines() {
            let [refname, name, head, upstream, track, time] =
                line.split('\0').collect::<Vec<_>>()[..]
            else {
                return Err(GitError::Parse(line.into()));
            };
            let kind = if refname.starts_with("refs/heads/") {
                BranchKind::Local
            } else {
                BranchKind::Remote
            };
            // Skip symbolic `origin/HEAD`.
            if kind == BranchKind::Remote && refname.ends_with("/HEAD") {
                continue;
            }
            branches.push(Branch {
                name: name.into(),
                kind,
                is_head: head == "*",
                upstream: (!upstream.is_empty()).then(|| upstream.into()),
                ahead_behind: (!upstream.is_empty()).then(|| parse_track(track)).flatten(),
                tip_time: time.parse().unwrap_or(0),
            });
        }
        branches.sort_by_key(|b| b.kind == BranchKind::Remote);
        Ok(branches)
    }

    /// Fast-forward a local branch to its upstream without checking it out.
    /// The refspec update is rejected by git if the branch has local commits.
    pub fn pull_branch(&self, branch: &str, upstream: &str) -> Result<()> {
        let (remote, refname) = upstream
            .split_once('/')
            .ok_or_else(|| GitError::Invalid(format!("upstream '{upstream}' has no remote")))?;
        self.git()
            .args(["fetch", remote, &format!("{refname}:{branch}")])
            .network()
            .exec()
    }

    /// Create `name` at `base` (any branch or commit-ish; default HEAD) and switch to it.
    pub fn create_branch(&self, name: &str, base: Option<&str>) -> Result<()> {
        self.git()
            .args(["checkout", "-q", "-b", name])
            .args(base)
            .arg("--no-track")
            .exec()
    }

    pub fn rename_branch(&self, old: &str, new: &str) -> Result<()> {
        self.git().args(["branch", "-m", old, new]).exec()
    }

    /// Delete `branch` on `remote` (`git push <remote> --delete <branch>`).
    pub fn delete_remote_branch(&self, remote: &str, branch: &str) -> Result<()> {
        self.git()
            .args(["push", remote, "--delete", branch])
            .network()
            .exec()
    }

    /// Switch to an existing local branch, or create a tracking branch for a
    /// remote one (`origin/foo` → `foo`).
    pub fn checkout(&self, branch: &Branch) -> Result<()> {
        match branch.kind {
            BranchKind::Local => self.git().args(["checkout", "-q", &branch.name]).exec(),
            BranchKind::Remote => {
                let local = branch
                    .name
                    .split_once('/')
                    .map_or(&*branch.name, |(_, rest)| rest);
                self.git()
                    .args(["checkout", "-q", "-b", local, "--track", &branch.name])
                    .exec()
            }
        }
    }

    pub fn delete_branch(&self, name: &str, force: bool) -> Result<()> {
        let flag = if force { "-D" } else { "-d" };
        self.git().args(["branch", flag, name]).exec()
    }
}
