mod common;

use common::sh;
use gd_git::*;

#[test]
fn branches_local_then_remote_skip_symbolic_head() {
    let tmp = common::tempdir();
    let dir = tmp.path().join("repo");
    let repo = Repository::init(&dir).unwrap();
    sh(&dir, &["config", "user.email", "t@x.io"]);
    sh(&dir, &["config", "user.name", "T"]);
    sh(&dir, &["checkout", "-q", "-b", "main"]);
    std::fs::write(dir.join("a"), "a\n").unwrap();
    sh(&dir, &["add", "."]);
    sh(&dir, &["commit", "-qm", "one"]);
    sh(&dir, &["branch", "old"]);
    std::fs::write(dir.join("a"), "b\n").unwrap();
    sh(&dir, &["commit", "-qam", "two"]);
    sh(
        &dir,
        &["remote", "add", "origin", "https://example.com/o/r.git"],
    );
    sh(&dir, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    sh(
        &dir,
        &[
            "symbolic-ref",
            "refs/remotes/origin/HEAD",
            "refs/remotes/origin/main",
        ],
    );
    sh(&dir, &["config", "branch.main.remote", "origin"]);
    sh(&dir, &["config", "branch.main.merge", "refs/heads/main"]);

    let got: Vec<_> = repo
        .branches()
        .unwrap()
        .into_iter()
        .map(|b| (b.name, b.kind, b.is_head, b.upstream))
        .collect();
    assert_eq!(
        got,
        [
            (
                "main".to_string(),
                BranchKind::Local,
                true,
                Some("origin/main".to_string())
            ),
            ("old".to_string(), BranchKind::Local, false, None),
            ("origin/main".to_string(), BranchKind::Remote, false, None),
        ]
    );
}

#[test]
fn branches_ahead_behind_upstream() {
    let tmp = common::tempdir();
    let dir = tmp.path().join("repo");
    let repo = Repository::init(&dir).unwrap();
    sh(&dir, &["config", "user.email", "t@x.io"]);
    sh(&dir, &["config", "user.name", "T"]);
    sh(&dir, &["checkout", "-q", "-b", "main"]);
    sh(&dir, &["commit", "-q", "--allow-empty", "-m", "one"]);
    sh(&dir, &["branch", "old"]);
    sh(&dir, &["commit", "-q", "--allow-empty", "-m", "two"]);
    sh(
        &dir,
        &["remote", "add", "origin", "https://example.com/o/r.git"],
    );
    sh(&dir, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    sh(&dir, &["update-ref", "refs/remotes/origin/gone", "HEAD"]);
    for (branch, merge) in [("main", "main"), ("old", "main"), ("gone", "gone")] {
        sh(
            &dir,
            &["config", &format!("branch.{branch}.remote"), "origin"],
        );
        sh(
            &dir,
            &[
                "config",
                &format!("branch.{branch}.merge"),
                &format!("refs/heads/{merge}"),
            ],
        );
    }
    sh(&dir, &["branch", "gone"]);
    sh(&dir, &["update-ref", "-d", "refs/remotes/origin/gone"]);
    sh(&dir, &["commit", "-q", "--allow-empty", "-m", "three"]);

    let ab = |name: &str| {
        repo.branches()
            .unwrap()
            .into_iter()
            .find(|b| b.name == name)
            .unwrap()
            .ahead_behind
    };
    assert_eq!(
        ab("main"),
        Some(AheadBehind {
            ahead: 1,
            behind: 0
        })
    );
    assert_eq!(
        ab("old"),
        Some(AheadBehind {
            ahead: 0,
            behind: 1
        })
    );
    assert_eq!(ab("gone"), None);
    assert_eq!(ab("origin/main"), None);
}

#[test]
fn pull_branch_fast_forwards_without_checkout() {
    let tmp = common::tempdir();
    let remote = tmp.path().join("remote.git");
    sh(
        tmp.path(),
        &["init", "-q", "--bare", remote.to_str().unwrap()],
    );
    let dir = tmp.path().join("repo");
    let repo = Repository::init(&dir).unwrap();
    sh(&dir, &["config", "user.email", "t@x.io"]);
    sh(&dir, &["config", "user.name", "T"]);
    sh(&dir, &["checkout", "-q", "-b", "main"]);
    sh(&dir, &["commit", "-q", "--allow-empty", "-m", "one"]);
    sh(&dir, &["branch", "feature"]);
    sh(&dir, &["remote", "add", "origin", remote.to_str().unwrap()]);
    sh(&dir, &["push", "-q", "-u", "origin", "feature"]);

    let other = tmp.path().join("other");
    sh(
        tmp.path(),
        &[
            "clone",
            "-q",
            remote.to_str().unwrap(),
            other.to_str().unwrap(),
        ],
    );
    sh(&other, &["config", "user.email", "t@x.io"]);
    sh(&other, &["config", "user.name", "T"]);
    sh(
        &other,
        &["checkout", "-q", "-b", "feature", "origin/feature"],
    );
    sh(&other, &["commit", "-q", "--allow-empty", "-m", "remote"]);
    sh(&other, &["push", "-q", "origin", "feature"]);

    let tip = sh(&dir, &["rev-parse", "feature"]);
    let head = sh(&dir, &["rev-parse", "HEAD"]);
    repo.pull_branch("feature", "origin/feature").unwrap();

    assert_ne!(sh(&dir, &["rev-parse", "feature"]), tip);
    assert_eq!(
        sh(&dir, &["rev-parse", "feature"]),
        sh(&other, &["rev-parse", "feature"])
    );
    assert_eq!(sh(&dir, &["rev-parse", "HEAD"]), head);
    assert_eq!(
        repo.branches()
            .unwrap()
            .into_iter()
            .find(|b| b.name == "feature")
            .unwrap()
            .ahead_behind,
        Some(AheadBehind::default())
    );
}

#[test]
fn remotes_tags_unpushed_and_base_branch() {
    let tmp = common::tempdir();
    let dir = tmp.path().join("repo");
    let repo = Repository::init(&dir).unwrap();
    sh(&dir, &["config", "user.email", "t@x.io"]);
    sh(&dir, &["config", "user.name", "T"]);
    sh(&dir, &["checkout", "-q", "-b", "main"]);
    assert!(repo.remotes().unwrap().is_empty());
    assert!(repo.unpushed_commits().unwrap().is_empty());
    let commit = |msg: &str| {
        std::fs::write(dir.join("f"), msg).unwrap();
        sh(&dir, &["add", "."]);
        sh(&dir, &["commit", "-qm", msg]);
        sh(&dir, &["rev-parse", "HEAD"])
    };
    let first = commit("one");
    sh(
        &dir,
        &["remote", "add", "origin", "https://github.com/o/r.git"],
    );
    sh(
        &dir,
        &["remote", "add", "other", "https://example.com/x.git"],
    );
    assert_eq!(
        repo.remotes().unwrap()[0],
        (
            "origin".to_string(),
            "https://github.com/o/r.git".to_string()
        )
    );
    assert_eq!(
        repo.tracking_remote_url().as_deref(),
        Some("https://github.com/o/r.git")
    );
    assert_eq!(
        repo.github_web_url().as_deref(),
        Some("https://github.com/o/r")
    );
    // No remote-tracking branch yet: everything is unpushed.
    assert_eq!(repo.unpushed_commits().unwrap().len(), 1);

    sh(&dir, &["update-ref", "refs/remotes/origin/main", &first]);
    sh(
        &dir,
        &[
            "symbolic-ref",
            "refs/remotes/origin/HEAD",
            "refs/remotes/origin/main",
        ],
    );
    assert!(repo.unpushed_commits().unwrap().is_empty());
    assert_eq!(repo.default_base_branch().as_deref(), Some("origin/main"));
    sh(&dir, &["branch", "--set-upstream-to=origin/main"]);
    let second = commit("two");
    let unpushed = repo.unpushed_commits().unwrap();
    assert!(unpushed.len() == 1 && unpushed.contains(&second));

    sh(&dir, &["tag", "light", &first]);
    sh(&dir, &["tag", "-a", "-m", "m", "annotated", &second]);
    let tags = repo.tags_by_commit().unwrap();
    assert_eq!(tags[&first], ["light"]);
    assert_eq!(tags[&second], ["annotated"]);
}
