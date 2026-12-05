use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GitTab {
    Changes,
    Graph,
    Branches,
    Stash,
}

impl GitTab {
    pub const ALL: [GitTab; 4] = [
        GitTab::Changes,
        GitTab::Graph,
        GitTab::Branches,
        GitTab::Stash,
    ];

    pub fn icon(self) -> &'static str {
        match self {
            GitTab::Changes => "◫",
            GitTab::Graph => "◉",
            GitTab::Branches => "⌥",
            GitTab::Stash => "▤",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            GitTab::Changes => "Changes",
            GitTab::Graph => "Graph",
            GitTab::Branches => "Branches",
            GitTab::Stash => "Stash",
        }
    }

    pub fn next(self) -> Self {
        match self {
            GitTab::Changes => GitTab::Graph,
            GitTab::Graph => GitTab::Branches,
            GitTab::Branches => GitTab::Stash,
            GitTab::Stash => GitTab::Changes,
        }
    }

    pub fn prev(self) -> Self {
        match self {
            GitTab::Changes => GitTab::Stash,
            GitTab::Graph => GitTab::Changes,
            GitTab::Branches => GitTab::Graph,
            GitTab::Stash => GitTab::Branches,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileStatusKind {
    Added,
    Modified,
    Deleted,
    Renamed,
    Untracked,
}

impl FileStatusKind {
    pub fn glyph(self) -> &'static str {
        match self {
            FileStatusKind::Added | FileStatusKind::Untracked => "+",
            FileStatusKind::Modified => "△",
            FileStatusKind::Deleted => "✕",
            FileStatusKind::Renamed => "➜",
        }
    }
}

#[derive(Debug, Clone)]
pub struct GitFileEntry {
    pub path: String,
    pub orig_path: Option<String>,
    pub staged: bool,
    pub kind: FileStatusKind,
}

#[derive(Debug, Clone)]
pub struct GitCommitEntry {
    pub graph: String,
    pub hash: String,
    pub short_hash: String,
    pub author: String,
    pub rel_time: String,
    pub refs: Vec<String>,
    pub subject: String,
    pub is_head: bool,
}

#[derive(Debug, Clone)]
pub struct GitBranchEntry {
    pub name: String,
    pub current: bool,
    pub upstream: String,
    pub rel_time: String,
}

#[derive(Debug, Clone)]
pub struct GitStashEntry {
    pub index: String,
    pub message: String,
    pub rel_time: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffLineKind {
    Header,
    Hunk,
    Add,
    Del,
    Context,
}

#[derive(Debug, Clone)]
pub struct DiffLine {
    pub kind: DiffLineKind,
    pub old_ln: Option<u32>,
    pub new_ln: Option<u32>,
    pub text: String,
}

#[derive(Debug, Clone, Default)]
pub struct DiffView {
    pub title: String,
    pub subtitle: String,
    pub additions: usize,
    pub deletions: usize,
    pub lines: Vec<DiffLine>,
}

pub struct GitState {
    pub repo_root: Option<PathBuf>,
    pub repo_name: String,
    pub branch: String,
    pub head_unborn: bool,
    pub ahead: usize,
    pub behind: usize,
    pub tab: GitTab,

    pub files: Vec<GitFileEntry>,
    pub selected_file: usize,

    pub commits: Vec<GitCommitEntry>,
    pub selected_commit: usize,

    pub branches: Vec<GitBranchEntry>,
    pub selected_branch: usize,

    pub stashes: Vec<GitStashEntry>,
    pub selected_stash: usize,

    pub diff: DiffView,
    pub diff_scroll: usize,
    pub diff_viewport_height: usize,

    pub commit_editing: bool,
    pub commit_msg: String,

    pub pending_discard: Option<String>,
    pub status_notice: Option<(String, bool)>, // (message, is_error)
}

impl GitState {
    pub fn new(cwd: &Path) -> Self {
        let mut s = Self {
            repo_root: None,
            repo_name: cwd
                .file_name()
                .map(|n| crate::notifications::sanitize_ipc_text(&n.to_string_lossy()))
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "repo".to_string()),
            branch: "detached".to_string(),
            head_unborn: false,
            ahead: 0,
            behind: 0,
            tab: GitTab::Changes,
            files: Vec::new(),
            selected_file: 0,
            commits: Vec::new(),
            selected_commit: 0,
            branches: Vec::new(),
            selected_branch: 0,
            stashes: Vec::new(),
            selected_stash: 0,
            diff: DiffView::default(),
            diff_scroll: 0,
            diff_viewport_height: 10,
            commit_editing: false,
            commit_msg: String::new(),
            pending_discard: None,
            status_notice: None,
        };
        s.refresh(cwd);
        // If working tree is clean on first open, default to Graph tab so the user sees rich history immediately
        if s.files.is_empty() && !s.commits.is_empty() {
            s.tab = GitTab::Graph;
            s.load_active_diff();
        }
        s
    }

    pub fn refresh(&mut self, cwd: &Path) {
        self.pending_discard = None;
        let root_out = run_git(cwd, &["rev-parse", "--show-toplevel"]);
        let Some(root_str) = root_out else {
            self.repo_root = None;
            self.branch = "no repo".to_string();
            self.ahead = 0;
            self.behind = 0;
            self.files.clear();
            self.commits.clear();
            self.branches.clear();
            self.stashes.clear();
            self.diff = DiffView {
                title: "Not a Git repository".to_string(),
                subtitle: "Run `git init` in Terminal to initialize version control".to_string(),
                ..Default::default()
            };
            return;
        };

        let root = PathBuf::from(root_str.trim_end_matches(&['\n', '\r'][..]));
        self.repo_name = root
            .file_name()
            .map(|n| crate::notifications::sanitize_ipc_text(&n.to_string_lossy()))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "repo".to_string());
        self.repo_root = Some(root.clone());

        self.load_branch_and_ahead_behind(&root);
        self.load_status(&root);
        self.load_commits(&root);
        self.load_branches(&root);
        self.load_stashes(&root);

        if !self.files.is_empty() {
            self.selected_file = self.selected_file.min(self.files.len() - 1);
        } else {
            self.selected_file = 0;
        }
        if !self.commits.is_empty() {
            self.selected_commit = self.selected_commit.min(self.commits.len() - 1);
        } else {
            self.selected_commit = 0;
        }
        if !self.branches.is_empty() {
            self.selected_branch = self.selected_branch.min(self.branches.len() - 1);
        } else {
            self.selected_branch = 0;
        }
        if !self.stashes.is_empty() {
            self.selected_stash = self.selected_stash.min(self.stashes.len() - 1);
        } else {
            self.selected_stash = 0;
        }

        self.load_active_diff();
    }

    fn load_branch_and_ahead_behind(&mut self, root: &Path) {
        self.head_unborn = run_git(root, &["rev-parse", "--verify", "--quiet", "HEAD"]).is_none();
        self.branch = run_git(root, &["symbolic-ref", "--quiet", "--short", "HEAD"])
            .map(|s| crate::notifications::sanitize_ipc_text(&s))
            .filter(|s| !s.is_empty())
            .or_else(|| {
                run_git(root, &["rev-parse", "--short", "HEAD"])
                    .map(|s| format!("detached@{}", s.trim()))
                    .filter(|s| s.len() > 9)
            })
            .unwrap_or_else(|| "unborn".to_string());

        self.ahead = 0;
        self.behind = 0;
        if let Some(ab) = run_git(
            root,
            &["rev-list", "--left-right", "--count", "HEAD...@{upstream}"],
        ) {
            let mut parts = ab.split_whitespace();
            if let (Some(a), Some(b)) = (parts.next(), parts.next()) {
                self.ahead = a.parse().unwrap_or(0);
                self.behind = b.parse().unwrap_or(0);
            }
        }
    }

    fn load_status(&mut self, root: &Path) {
        self.files.clear();
        let Some(out) = run_git(root, &["status", "--porcelain=v1", "-z", "-uall"]) else {
            return;
        };
        self.files = parse_status_z(&out);
    }

    fn load_commits(&mut self, root: &Path) {
        self.commits.clear();
        let Some(out) = run_git(
            root,
            &[
                "log",
                "--graph",
                "--max-count=80",
                "--date=relative",
                "--pretty=format:%x00%H%x00%h%x00%an%x00%ad%x00%D%x00%s",
            ],
        ) else {
            return;
        };

        for line in out.lines() {
            if let Some((graph_raw, rest)) = line.split_once('\0') {
                let parts: Vec<&str> = rest.split('\0').collect();
                if parts.len() >= 6 {
                    let refs_raw = parts[4].trim();
                    let is_head = refs_raw.split(',').map(str::trim).any(|r| r == "HEAD" || r.starts_with("HEAD -> "));
                    let refs: Vec<String> = refs_raw
                        .split(',')
                        .map(|r| r.trim())
                        .filter(|r| !r.is_empty())
                        .map(|r| {
                            r.strip_prefix("HEAD -> ")
                                .or_else(|| r.strip_prefix("tag: "))
                                .unwrap_or(r)
                                .to_string()
                        })
                        .collect();

                    let graph = prettify_graph(graph_raw, is_head);
                    self.commits.push(GitCommitEntry {
                        graph,
                        hash: parts[0].to_string(),
                        short_hash: parts[1].to_string(),
                        author: crate::notifications::sanitize_ipc_text(parts[2]),
                        rel_time: crate::notifications::sanitize_ipc_text(parts[3]),
                        refs: refs.into_iter().map(|r| crate::notifications::sanitize_ipc_text(&r)).collect(),
                        subject: crate::notifications::sanitize_ipc_text(parts[5]),
                        is_head,
                    });
                }
            }
        }
    }

    fn load_branches(&mut self, root: &Path) {
        self.branches.clear();
        let Some(out) = run_git(
            root,
            &[
                "for-each-ref",
                "--sort=-committerdate",
                "--format=%(HEAD)%00%(refname:strip=2)%00%(upstream:short)%00%(committerdate:relative)%00%(subject)",
                "refs/heads/",
            ],
        ) else {
            return;
        };

        for line in out.lines() {
            let parts: Vec<&str> = line.split('\0').collect();
            if parts.len() >= 5 {
                self.branches.push(GitBranchEntry {
                    current: parts[0].trim() == "*",
                    name: parts[1].to_string(),
                    upstream: crate::notifications::sanitize_ipc_text(parts[2]),
                    rel_time: crate::notifications::sanitize_ipc_text(parts[3]),
                });
            }
        }
    }

    fn load_stashes(&mut self, root: &Path) {
        self.stashes.clear();
        let Some(out) = run_git(
            root,
            &["stash", "list", "--date=relative", "--pretty=format:%gd%x00%ad%x00%gs"],
        ) else {
            return;
        };

        for line in out.lines() {
            let parts: Vec<&str> = line.split('\0').collect();
            if parts.len() >= 3 && is_valid_stash_ref(parts[0]) {
                self.stashes.push(GitStashEntry {
                    index: parts[0].to_string(),
                    rel_time: crate::notifications::sanitize_ipc_text(parts[1]),
                    message: crate::notifications::sanitize_ipc_text(parts[2]),
                });
            }
        }
    }

    pub fn load_active_diff(&mut self) {
        self.diff_scroll = 0;
        let Some(root) = self.repo_root.clone() else {
            return;
        };

        match self.tab {
            GitTab::Changes => {
                if let Some(entry) = self.files.get(self.selected_file).cloned() {
                    let raw = if entry.kind == FileStatusKind::Untracked {
                        build_untracked_diff(&root, &entry.path)
                    } else if entry.staged {
                        let mut args = vec![
                            "diff",
                            "--cached",
                            "--no-color",
                            "--no-ext-diff",
                            "--no-textconv",
                            "--",
                            entry.path.as_str(),
                        ];
                        if let Some(ref orig) = entry.orig_path {
                            args.push(orig.as_str());
                        }
                        run_git(&root, &args).unwrap_or_default()
                    } else {
                        run_git(
                            &root,
                            &[
                                "diff",
                                "--no-color",
                                "--no-ext-diff",
                                "--no-textconv",
                                "--",
                                &entry.path,
                            ],
                        )
                        .unwrap_or_default()
                    };
                    let state_label = if entry.staged { "Staged" } else { "Unstaged" };
                    self.diff = parse_unified_diff(
                        &entry.path,
                        &format!("{state_label} · {} working tree", entry.kind.glyph()),
                        &raw,
                    );
                } else {
                    self.diff = DiffView {
                        title: "Working tree clean".to_string(),
                        subtitle: format!("Branch {} has no uncommitted changes", self.branch),
                        additions: 0,
                        deletions: 0,
                        lines: vec![
                            DiffLine {
                                kind: DiffLineKind::Context,
                                old_ln: None,
                                new_ln: None,
                                text: "No modified or untracked files.".to_string(),
                            },
                            DiffLine {
                                kind: DiffLineKind::Context,
                                old_ln: None,
                                new_ln: None,
                                text: "Switch to ◉ Graph (press 2) to inspect commit history & patches.".to_string(),
                            },
                        ],
                    };
                }
            }
            GitTab::Graph => {
                if let Some(c) = self.commits.get(self.selected_commit).cloned() {
                    let raw = run_git(
                        &root,
                        &[
                            "show",
                            "--no-color",
                            "--no-ext-diff",
                            "--no-textconv",
                            "--stat",
                            "--patch",
                            &c.hash,
                        ],
                    )
                    .unwrap_or_default();
                    let subtitle = format!("{} · {} · {}", c.short_hash, c.author, c.rel_time);
                    self.diff = parse_unified_diff(&c.subject, &subtitle, &raw);
                } else {
                    self.diff = DiffView {
                        title: "No commits yet".to_string(),
                        subtitle: "Stage files and create your first commit".to_string(),
                        ..Default::default()
                    };
                }
            }
            GitTab::Branches => {
                if let Some(b) = self.branches.get(self.selected_branch).cloned() {
                    let raw = run_git(
                        &root,
                        &[
                            "log",
                            "--max-count=20",
                            "--stat",
                            "--no-color",
                            "--pretty=format:commit %h  %ad  %an%n    %s%n",
                            "--date=relative",
                            &format!("refs/heads/{}", b.name),
                            "--",
                        ],
                    )
                    .unwrap_or_default();
                    let sub = if b.upstream.is_empty() {
                        format!("Local branch · updated {}", b.rel_time)
                    } else {
                        format!("Tracks {} · updated {}", b.upstream, b.rel_time)
                    };
                    self.diff = parse_plain_preview(&format!("⌥ {}", b.name), &sub, &raw);
                } else {
                    self.diff = DiffView {
                        title: "No branches".to_string(),
                        ..Default::default()
                    };
                }
            }
            GitTab::Stash => {
                if let Some(st) = self.stashes.get(self.selected_stash).cloned() {
                    let raw = if is_valid_stash_ref(&st.index) {
                        run_git(
                            &root,
                            &[
                                "stash",
                                "show",
                                "-p",
                                "--no-color",
                                "--no-ext-diff",
                                "--no-textconv",
                                &st.index,
                            ],
                        )
                        .unwrap_or_default()
                    } else {
                        String::new()
                    };
                    self.diff = parse_unified_diff(&st.message, &format!("{} · {}", st.index, st.rel_time), &raw);
                } else {
                    self.diff = DiffView {
                        title: "No stashes saved".to_string(),
                        subtitle: "Press s in Changes to stash uncommitted work".to_string(),
                        ..Default::default()
                    };
                }
            }
        }
    }

    pub fn set_tab(&mut self, tab: GitTab) {
        self.pending_discard = None;
        self.tab = tab;
        self.commit_editing = false;
        self.load_active_diff();
    }

    pub fn move_selection(&mut self, delta: isize) {
        self.pending_discard = None;
        match self.tab {
            GitTab::Changes => {
                if !self.files.is_empty() {
                    self.selected_file = clamp_index(self.selected_file, delta, self.files.len());
                    self.load_active_diff();
                }
            }
            GitTab::Graph => {
                if !self.commits.is_empty() {
                    self.selected_commit =
                        clamp_index(self.selected_commit, delta, self.commits.len());
                    self.load_active_diff();
                }
            }
            GitTab::Branches => {
                if !self.branches.is_empty() {
                    self.selected_branch =
                        clamp_index(self.selected_branch, delta, self.branches.len());
                    self.load_active_diff();
                }
            }
            GitTab::Stash => {
                if !self.stashes.is_empty() {
                    self.selected_stash =
                        clamp_index(self.selected_stash, delta, self.stashes.len());
                    self.load_active_diff();
                }
            }
        }
    }

    pub fn scroll_diff(&mut self, delta: isize) {
        let vh = self.diff_viewport_height.max(1);
        let max_scroll = self.diff.lines.len().saturating_sub(vh);
        if delta < 0 {
            self.diff_scroll = self.diff_scroll.saturating_sub((-delta) as usize);
        } else {
            self.diff_scroll = (self.diff_scroll + delta as usize).min(max_scroll);
        }
    }

    pub fn toggle_stage_selected(&mut self) -> Option<String> {
        let root = self.repo_root.clone()?;
        let entry = self.files.get(self.selected_file)?.clone();
        let res = if entry.staged {
            if self.head_unborn {
                let mut args = vec!["rm", "--cached", "-f", "-r", "--", entry.path.as_str()];
                if let Some(ref orig) = entry.orig_path {
                    args.push(orig.as_str());
                }
                run_git_status(&root, &args)
            } else {
                let mut args = vec!["reset", "HEAD", "--", entry.path.as_str()];
                if let Some(ref orig) = entry.orig_path {
                    args.push(orig.as_str());
                }
                run_git_status(&root, &args)
            }
        } else {
            run_git_status(&root, &["add", "--", &entry.path])
        };
        match res {
            Ok(()) => {
                let msg = if entry.staged {
                    format!("Unstaged {}", entry.path)
                } else {
                    format!("Staged {}", entry.path)
                };
                self.status_notice = Some((msg.clone(), false));
                self.refresh(&root);
                Some(msg)
            }
            Err(e) => {
                self.status_notice = Some((e.clone(), true));
                Some(e)
            }
        }
    }

    pub fn stage_all(&mut self) -> Option<String> {
        let root = self.repo_root.clone()?;
        match run_git_status(&root, &["add", "-A"]) {
            Ok(()) => {
                let msg = "Staged all changes".to_string();
                self.status_notice = Some((msg.clone(), false));
                self.refresh(&root);
                Some(msg)
            }
            Err(e) => {
                self.status_notice = Some((e.clone(), true));
                Some(e)
            }
        }
    }

    pub fn discard_selected(&mut self) -> Option<String> {
        let root = self.repo_root.clone()?;
        let entry = self.files.get(self.selected_file)?.clone();
        if entry.staged {
            let msg = "Unstage file first before discarding".to_string();
            self.status_notice = Some((msg.clone(), true));
            return Some(msg);
        }
        if self.pending_discard.as_deref() != Some(entry.path.as_str()) {
            self.pending_discard = Some(entry.path.clone());
            let prompt = format!("Press x again to discard {}", crate::notifications::sanitize_ipc_text(&entry.path));
            self.status_notice = Some((prompt.clone(), true));
            return Some(prompt);
        }
        self.pending_discard = None;
        let res = if entry.kind == FileStatusKind::Untracked {
            run_git_status(&root, &["clean", "-fd", "--", &entry.path])
        } else {
            run_git_status(&root, &["checkout", "--", &entry.path])
        };
        match res {
            Ok(()) => {
                let msg = format!("Discarded {}", entry.path);
                self.status_notice = Some((msg.clone(), false));
                self.refresh(&root);
                Some(msg)
            }
            Err(e) => {
                self.status_notice = Some((e.clone(), true));
                Some(e)
            }
        }
    }

    pub fn commit_staged(&mut self) -> Option<String> {
        let root = self.repo_root.clone()?;
        let msg = self.commit_msg.trim().to_string();
        if msg.is_empty() {
            let err = "Enter a commit message first".to_string();
            self.status_notice = Some((err.clone(), true));
            return Some(err);
        }
        let has_staged = self.files.iter().any(|f| f.staged);
        if !has_staged {
            let err = "Stage at least one file before committing".to_string();
            self.status_notice = Some((err.clone(), true));
            return Some(err);
        }
        match run_git_status(&root, &["commit", "-m", &msg]) {
            Ok(()) => {
                self.commit_msg.clear();
                self.commit_editing = false;
                let ok = format!("Committed: {msg}");
                self.status_notice = Some((ok.clone(), false));
                self.refresh(&root);
                Some(ok)
            }
            Err(e) => {
                self.status_notice = Some((e.clone(), true));
                Some(e)
            }
        }
    }

    pub fn checkout_selected_branch(&mut self) -> Option<String> {
        let root = self.repo_root.clone()?;
        let branch = self.branches.get(self.selected_branch)?.clone();
        if branch.current {
            return None;
        }
        match if branch.name.starts_with('-') { Err("Refusing to checkout branch starting with '-'".to_string()) } else { run_git_status(&root, &["switch", "--", &branch.name]) } {
            Ok(()) => {
                let ok = format!("Switched to branch {}", branch.name);
                self.status_notice = Some((ok.clone(), false));
                self.refresh(&root);
                Some(ok)
            }
            Err(e) => {
                self.status_notice = Some((e.clone(), true));
                Some(e)
            }
        }
    }

    pub fn stash_push(&mut self) -> Option<String> {
        let root = self.repo_root.clone()?;
        match run_git_status(&root, &["stash", "push", "-u"]) {
            Ok(()) => {
                let ok = "Saved working changes to stash".to_string();
                self.status_notice = Some((ok.clone(), false));
                self.refresh(&root);
                Some(ok)
            }
            Err(e) => {
                self.status_notice = Some((e.clone(), true));
                Some(e)
            }
        }
    }

    pub fn stash_pop_selected(&mut self) -> Option<String> {
        let root = self.repo_root.clone()?;
        let st = self.stashes.get(self.selected_stash)?.clone();
        if !is_valid_stash_ref(&st.index) {
            let err = "Invalid stash reference".to_string();
            self.status_notice = Some((err.clone(), true));
            return Some(err);
        }
        match run_git_status(&root, &["stash", "pop", &st.index]) {
            Ok(()) => {
                let ok = format!("Applied & popped {}", st.index);
                self.status_notice = Some((ok.clone(), false));
                self.refresh(&root);
                Some(ok)
            }
            Err(e) => {
                self.refresh(&root);
                self.status_notice = Some((e.clone(), true));
                Some(e)
            }
        }
    }

    pub fn git_push(&mut self) -> Option<String> {
        let root = self.repo_root.clone()?;
        match run_git_status(&root, &["push"]) {
            Ok(()) => {
                let ok = format!("Pushed {} to remote", self.branch);
                self.status_notice = Some((ok.clone(), false));
                self.refresh(&root);
                Some(ok)
            }
            Err(e) => {
                self.status_notice = Some((e.clone(), true));
                Some(e)
            }
        }
    }

    pub fn git_pull(&mut self) -> Option<String> {
        let root = self.repo_root.clone()?;
        match run_git_status(&root, &["pull", "--ff-only"]) {
            Ok(()) => {
                let ok = format!("Pulled latest into {}", self.branch);
                self.status_notice = Some((ok.clone(), false));
                self.refresh(&root);
                Some(ok)
            }
            Err(e) => {
                self.status_notice = Some((e.clone(), true));
                Some(e)
            }
        }
    }

    pub fn staged_count(&self) -> usize {
        self.files.iter().filter(|f| f.staged).count()
    }

    pub fn unstaged_count(&self) -> usize {
        self.files.iter().filter(|f| !f.staged).count()
    }
}

fn clamp_index(cur: usize, delta: isize, len: usize) -> usize {
    if len == 0 {
        return 0;
    }
    let next = (cur as isize + delta).clamp(0, (len - 1) as isize);
    next as usize
}

fn parse_status_char(c: char) -> FileStatusKind {
    match c {
        'A' => FileStatusKind::Added,
        'D' => FileStatusKind::Deleted,
        'R' | 'C' => FileStatusKind::Renamed,
        _ => FileStatusKind::Modified,
    }
}

fn prettify_graph(raw: &str, is_head: bool) -> String {
    let mut out = String::new();
    for ch in raw.chars() {
        match ch {
            '*' => out.push(if is_head { '◉' } else { '●' }),
            '|' => out.push('│'),
            '/' => out.push('╱'),
            '\\' => out.push('╲'),
            '_' => out.push('─'),
            _ => out.push(ch),
        }
    }
    out
}

fn build_untracked_diff(root: &Path, rel: &str) -> String {
    use std::io::Read;
    let clean_rel = crate::notifications::sanitize_ipc_text(rel);
    let rel_path = Path::new(rel);
    if rel.is_empty()
        || !rel_path
            .components()
            .all(|c| matches!(c, std::path::Component::Normal(_)))
    {
        return format!("diff --git a/{clean_rel} b/{clean_rel}\n(unsafe path)\n");
    }
    let full = root.join(rel_path);
    if let (Ok(canon_root), Some(parent)) = (std::fs::canonicalize(root), full.parent()) {
        match std::fs::canonicalize(parent) {
            Ok(canon_parent) if canon_parent.starts_with(&canon_root) => {}
            _ => return format!("diff --git a/{clean_rel} b/{clean_rel}\n(path escapes repository)\n"),
        }
    }
    let Ok(meta) = std::fs::symlink_metadata(&full) else {
        return format!("diff --git a/{clean_rel} b/{clean_rel}\n(unreadable file)\n");
    };
    if meta.file_type().is_symlink() {
        let target = std::fs::read_link(&full)
            .map(|p| crate::notifications::sanitize_ipc_text(&p.to_string_lossy()))
            .unwrap_or_else(|_| "(unresolved symlink)".to_string());
        return format!("@@ -0,0 +1,1 @@\n+symlink -> {target}\n");
    }
    if !meta.file_type().is_file() {
        return format!("diff --git a/{clean_rel} b/{clean_rel}\n(special file or directory)\n");
    }
    use std::os::unix::fs::OpenOptionsExt;
    let Ok(file) = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(crate::config::OPEN_NOFOLLOW_NONBLOCK)
        .open(&full)
    else {
        return format!("diff --git a/{clean_rel} b/{clean_rel}\n(unreadable file)\n");
    };
    if !file.metadata().map(|m| m.file_type().is_file()).unwrap_or(false) {
        return format!("diff --git a/{clean_rel} b/{clean_rel}\n(special file or directory)\n");
    }
    const MAX_BYTES: u64 = 256 * 1024;
    let mut buf = Vec::new();
    let _ = file.take(MAX_BYTES + 1).read_to_end(&mut buf);
    let byte_truncated = buf.len() as u64 > MAX_BYTES;
    if byte_truncated {
        buf.truncate(MAX_BYTES as usize);
    }
    if buf.contains(&0) {
        return format!("diff --git a/{clean_rel} b/{clean_rel}\n(binary file)\n");
    }
    let content = String::from_utf8_lossy(&buf);
    let line_count = content.lines().count();
    let mut out = format!("@@ -0,0 +1,{line_count} @@\n");
    for line in content.lines().take(400) {
        out.push('+');
        out.push_str(line);
        out.push('\n');
    }
    if line_count > 400 || byte_truncated {
        out.push_str("\\ … untracked preview truncated …\n");
    }
    out
}

fn parse_unified_diff(title: &str, subtitle: &str, raw: &str) -> DiffView {
    let mut lines = Vec::new();
    let mut additions = 0usize;
    let mut deletions = 0usize;
    let mut old_ln: u32 = 0;
    let mut new_ln: u32 = 0;
    let mut in_hunk = false;
    let mut prefix_len: usize = 1;

    let mut truncated = false;
    for (line_idx, raw_line) in raw.lines().enumerate() {
        if line_idx >= 900 {
            truncated = true;
            break;
        }
        let clean_raw = crate::notifications::sanitize_terminal_line(raw_line);
        let raw_line = clean_raw.as_str();
        if in_hunk && raw_line.starts_with('\\') {
            lines.push(DiffLine {
                kind: DiffLineKind::Header,
                old_ln: None,
                new_ln: None,
                text: raw_line.to_string(),
            });
            continue;
        }
        let at_count = raw_line.bytes().take_while(|&b| b == b'@').count();
        if let Some((o, n)) = (at_count >= 2 && raw_line.as_bytes().get(at_count) == Some(&b' '))
            .then(|| parse_hunk_header(raw_line))
            .flatten()
        {
            in_hunk = true;
            prefix_len = at_count - 1;
            old_ln = o;
            new_ln = n;
            lines.push(DiffLine {
                kind: DiffLineKind::Hunk,
                old_ln: None,
                new_ln: None,
                text: raw_line.to_string(),
            });
        } else if raw_line.starts_with("diff --git ")
            || raw_line.starts_with("diff --cc ")
            || raw_line.starts_with("diff --combined ")
            || (!in_hunk
                && (raw_line.starts_with("index ")
                    || raw_line.starts_with("--- ")
                    || raw_line.starts_with("+++ ")
                    || raw_line.starts_with("commit ")
                    || raw_line.starts_with("Author:")
                    || raw_line.starts_with("Date:")))
        {
            in_hunk = false;
            prefix_len = 1;
            lines.push(DiffLine {
                kind: DiffLineKind::Header,
                old_ln: None,
                new_ln: None,
                text: raw_line.to_string(),
            });
        } else if in_hunk {
            let valid_prefix = raw_line.len() >= prefix_len
                && raw_line.as_bytes()[..prefix_len]
                    .iter()
                    .all(|&b| matches!(b, b'+' | b'-' | b' '));
            if valid_prefix {
                let prefix = &raw_line[..prefix_len];
                let body = &raw_line[prefix_len..];
                if prefix.contains('+') {
                    additions += 1;
                    lines.push(DiffLine {
                        kind: DiffLineKind::Add,
                        old_ln: None,
                        new_ln: Some(new_ln),
                        text: body.to_string(),
                    });
                    new_ln = new_ln.saturating_add(1);
                } else if prefix.contains('-') {
                    deletions += 1;
                    lines.push(DiffLine {
                        kind: DiffLineKind::Del,
                        old_ln: Some(old_ln),
                        new_ln: None,
                        text: body.to_string(),
                    });
                    old_ln = old_ln.saturating_add(1);
                } else {
                    lines.push(DiffLine {
                        kind: DiffLineKind::Context,
                        old_ln: Some(old_ln),
                        new_ln: Some(new_ln),
                        text: body.to_string(),
                    });
                    old_ln = old_ln.saturating_add(1);
                    new_ln = new_ln.saturating_add(1);
                }
            } else {
                lines.push(DiffLine {
                    kind: DiffLineKind::Context,
                    old_ln: Some(old_ln),
                    new_ln: Some(new_ln),
                    text: raw_line.to_string(),
                });
                old_ln = old_ln.saturating_add(1);
                new_ln = new_ln.saturating_add(1);
            }
        } else {
            lines.push(DiffLine {
                kind: DiffLineKind::Context,
                old_ln: None,
                new_ln: None,
                text: raw_line.to_string(),
            });
        }
    }

    if truncated {
        lines.push(DiffLine {
            kind: DiffLineKind::Header,
            old_ln: None,
            new_ln: None,
            text: "… diff truncated at 900 lines …".to_string(),
        });
    }
    DiffView {
        title: crate::notifications::sanitize_ipc_text(title),
        subtitle: crate::notifications::sanitize_ipc_text(subtitle),
        additions,
        deletions,
        lines,
    }
}

fn parse_plain_preview(title: &str, subtitle: &str, raw: &str) -> DiffView {
    let mut lines = Vec::new();
    let mut truncated = false;
    for (idx, l) in raw.lines().enumerate() {
        if idx >= 400 {
            truncated = true;
            break;
        }
        let clean = crate::notifications::sanitize_terminal_line(l);
        let kind = if clean.starts_with("commit ") {
            DiffLineKind::Hunk
        } else {
            DiffLineKind::Context
        };
        lines.push(DiffLine {
            kind,
            old_ln: None,
            new_ln: None,
            text: clean,
        });
    }
    if truncated {
        lines.push(DiffLine {
            kind: DiffLineKind::Hunk,
            old_ln: None,
            new_ln: None,
            text: "… preview truncated at 400 lines …".to_string(),
        });
    }
    DiffView {
        title: crate::notifications::sanitize_ipc_text(title),
        subtitle: crate::notifications::sanitize_ipc_text(subtitle),
        additions: 0,
        deletions: 0,
        lines,
    }
}

fn is_valid_stash_ref(s: &str) -> bool {
    s.strip_prefix("stash@{")
        .and_then(|r| r.strip_suffix('}'))
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

fn parse_hunk_header(line: &str) -> Option<(u32, u32)> {
    // @@ -12,6 +12,9 @@  or combined  @@@ -12,6 -14,5 +12,9 @@@
    let at_count = line.bytes().take_while(|&b| b == b'@').count();
    if at_count < 2 {
        return None;
    }
    let rest = line.get(at_count..)?.strip_prefix(' ')?;
    let close_delim = format!(" {}", "@".repeat(at_count));
    let end = rest.find(&close_delim)?;
    let range = &rest[..end];
    let mut old_start: Option<u32> = None;
    let mut new_start: Option<u32> = None;
    for part in range.split_whitespace() {
        if let Some(o) = part.strip_prefix('-') {
            if old_start.is_none() {
                old_start = o.split(',').next()?.parse().ok();
            }
        } else if let Some(n) = part.strip_prefix('+') {
            new_start = n.split(',').next()?.parse().ok();
        }
    }
    Some((old_start?, new_start?))
}

fn parse_status_z(out: &str) -> Vec<GitFileEntry> {
    let Some(last_nul) = out.rfind('\0') else {
        return Vec::new();
    };
    let complete = &out[..last_nul];
    let mut staged_list = Vec::new();
    let mut unstaged_list = Vec::new();
    let mut entries = complete.split('\0');

    while let Some(rec) = entries.next() {
        if rec.len() < 4 {
            continue;
        }
        let bytes = rec.as_bytes();
        let x = bytes[0] as char;
        let y = bytes[1] as char;
        let path = rec[3..].to_string();
        let orig_path = if matches!(x, 'R' | 'C') || matches!(y, 'R' | 'C') {
            match entries.next() {
                Some(orig) if !orig.is_empty() => Some(orig.to_string()),
                _ => continue,
            }
        } else {
            None
        };

        if x == '?' && y == '?' {
            unstaged_list.push(GitFileEntry {
                path,
                orig_path: None,
                staged: false,
                kind: FileStatusKind::Untracked,
            });
            continue;
        }

        if matches!((x, y), ('U', _) | (_, 'U') | ('A', 'A') | ('D', 'D')) {
            unstaged_list.push(GitFileEntry {
                path,
                orig_path: None,
                staged: false,
                kind: FileStatusKind::Modified,
            });
            continue;
        }

        if x != ' ' && x != '?' {
            staged_list.push(GitFileEntry {
                path: path.clone(),
                orig_path: orig_path.clone(),
                staged: true,
                kind: parse_status_char(x),
            });
        }
        if y != ' ' && y != '?' {
            unstaged_list.push(GitFileEntry {
                path,
                orig_path,
                staged: false,
                kind: parse_status_char(y),
            });
        }
    }

    staged_list.extend(unstaged_list);
    staged_list
}

fn run_git(cwd: &Path, args: &[&str]) -> Option<String> {
    use std::io::Read;
    use std::process::Stdio;
    let mut child = Command::new("git")
        .args([
            "-c",
            "core.fsmonitor=false",
            "-c",
            "log.showSignature=false",
            "-c",
            "gpg.program=false",
            "-c",
            "core.pager=cat",
            "-c",
            "diff.external=",
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "protocol.ext.allow=never",
        ])
        .args(args)
        .current_dir(cwd)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_LITERAL_PATHSPECS", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    const MAX_GIT_BYTES: usize = 512 * 1024;
    let mut buf = Vec::new();
    if let Some(stdout) = child.stdout.take() {
        let _ = stdout.take(MAX_GIT_BYTES as u64).read_to_end(&mut buf);
    }
    if buf.len() >= MAX_GIT_BYTES {
        let _ = child.kill();
    }
    let status = child.wait().ok()?;
    if status.success() || buf.len() >= MAX_GIT_BYTES {
        Some(String::from_utf8_lossy(&buf).to_string())
    } else {
        None
    }
}

fn run_git_status(cwd: &Path, args: &[&str]) -> Result<(), String> {
    use std::io::Read;
    use std::process::Stdio;
    let mut child = Command::new("git")
        .args([
            "-c",
            "core.fsmonitor=false",
            "-c",
            "protocol.ext.allow=never",
            "-c",
            "core.pager=cat",
            "-c",
            "core.editor=false",
        ])
        .args(args)
        .current_dir(cwd)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_LITERAL_PATHSPECS", "1")
        .env("SSH_ASKPASS_REQUIRE", "never")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    let mut err_buf = Vec::new();
    if let Some(mut stderr) = child.stderr.take() {
        const MAX_ERR_BYTES: usize = 64 * 1024;
        let mut chunk = [0u8; 4096];
        while let Ok(n) = stderr.read(&mut chunk) {
            if n == 0 {
                break;
            }
            if err_buf.len() < MAX_ERR_BYTES {
                let take = n.min(MAX_ERR_BYTES - err_buf.len());
                err_buf.extend_from_slice(&chunk[..take]);
            }
        }
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    if status.success() {
        Ok(())
    } else {
        let raw_err = String::from_utf8_lossy(&err_buf);
        let picked = raw_err
            .lines()
            .map(str::trim)
            .find(|l| l.starts_with("fatal:") || l.starts_with("error:"))
            .or_else(|| raw_err.lines().map(str::trim).find(|l| !l.is_empty()))
            .unwrap_or("");
        let clean = crate::notifications::sanitize_ipc_text(picked);
        if clean.is_empty() {
            Err("git command failed".to_string())
        } else {
            Err(clean.chars().take(256).collect())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hunk_header_and_unified_diff() {
        let raw = "@@ -10,3 +10,4 @@\n ctx\n-old\n+new1\n+new2\n";
        let dv = parse_unified_diff("src/app.rs", "Unstaged", raw);
        assert_eq!(dv.additions, 2);
        assert_eq!(dv.deletions, 1);
        assert_eq!(dv.lines.len(), 5);
        assert_eq!(dv.lines[2].old_ln, Some(11));
        assert_eq!(dv.lines[3].new_ln, Some(11));
        assert_eq!(dv.lines[4].new_ln, Some(12));
    }

    #[test]
    fn plain_preview_sanitizes_ansi_and_marks_truncation() {
        let mut raw = String::from("commit \x1b[31mINJECTED\x1b[0m\tline\n");
        for i in 0..410 {
            raw.push_str(&format!("line {i}\n"));
        }
        let dv = parse_plain_preview("\x1b[31mbranch\x1b[0m", "sub", &raw);
        assert_eq!(dv.title, "branch");
        assert!(!dv.lines[0].text.contains('\x1b'));
        assert!(dv.lines[0].text.contains("    line"));
        assert_eq!(dv.lines.len(), 401);
        assert!(dv.lines.last().unwrap().text.contains("truncated"));
    }

    #[test]
    fn parses_combined_merge_diff_and_validates_stash_refs() {
        let raw = "diff --combined file.rs
@@@ -5,2 -7,2 +9,3 @@@
  ctx
++added
--removed
";
        let dv = parse_unified_diff("file.rs", "Conflict", raw);
        assert_eq!(dv.additions, 1);
        assert_eq!(dv.deletions, 1);
        assert_eq!(dv.lines[2].kind, DiffLineKind::Context);
        assert_eq!(dv.lines[2].text, "ctx");
        assert_eq!(dv.lines[3].kind, DiffLineKind::Add);
        assert_eq!(dv.lines[3].text, "added");
        assert_eq!(dv.lines[3].new_ln, Some(10));
        assert_eq!(dv.lines[4].kind, DiffLineKind::Del);
        assert_eq!(dv.lines[4].text, "removed");
        assert!(is_valid_stash_ref("stash@{0}"));
        assert!(is_valid_stash_ref("stash@{42}"));
        assert!(!is_valid_stash_ref("--flag"));
        assert!(!is_valid_stash_ref("stash@{}"));
        assert!(!is_valid_stash_ref("stash@{0} --extra"));
    }

    #[test]
    fn parse_status_z_drops_truncated_tail_and_preserves_rename_orig() {
        let raw = "R  new.rs\0old.rs\0?? dir/sub/file.txt\0?? truncated_dir";
        let files = parse_status_z(raw);
        assert_eq!(files.len(), 2);
        assert_eq!(files[0].path, "new.rs");
        assert_eq!(files[0].orig_path.as_deref(), Some("old.rs"));
        assert!(files[0].staged);
        assert_eq!(files[1].path, "dir/sub/file.txt");
        assert!(!files[1].staged);
    }
}
