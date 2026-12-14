use crate::git_diff::ChangeSummary;
use crate::parser::{parse_files, parse_transition};
use crate::validate::{ValidateContext, layout_graph, validate, validate_co_change};
use std::collections::BTreeSet;

pub struct SelfTestCase {
    pub name: &'static str,
    pub ok: bool,
    pub details: String,
}

fn scope_doc(scope: &str, owns: &[&str], body: &str) -> String {
    let owns_lines = owns
        .iter()
        .map(|o| format!("  - {o}"))
        .collect::<Vec<_>>()
        .join("\n");
    format!("---\nscope: {scope}\nowns_code:\n{owns_lines}\n---\n\n{body}")
}

fn state_block(
    id: &str,
    status: &str,
    screens: &[&str],
    laws: &[&str],
    transitions: &[&str],
) -> String {
    let sc = screens
        .iter()
        .map(|s| format!("`{s}`"))
        .collect::<Vec<_>>()
        .join(", ");
    let mut lines = vec![
        format!("## State: `{id}`"),
        format!("- **Title:** {id}"),
        format!("- **Status:** `{status}`"),
        format!("- **Screens:** {sc}"),
    ];
    if !laws.is_empty() {
        let lw = laws
            .iter()
            .map(|l| format!("`{l}`"))
            .collect::<Vec<_>>()
            .join(", ");
        lines.push(format!("- **Laws:** {lw}"));
    }
    lines.push("- **User sees:** Something.".to_string());
    lines.push("- **Rules:**".to_string());
    lines.push("  - A rule.".to_string());
    lines.push("- **Transitions:**".to_string());
    for t in transitions {
        lines.push(format!("  - {t}"));
    }
    lines.push(String::new());
    lines.join("\n")
}

fn law_block(id: &str) -> String {
    format!("## Law: `{id}`\n- **Title:** {id}\n- **Rules:**\n  - A rule.\n")
}

fn base_files() -> Vec<(String, String)> {
    let root = format!(
        "# Business\n\n{}\n{}",
        law_block("app.law"),
        state_block(
            "app.launch",
            "active",
            &["system"],
            &[],
            &["`system` -> `home.main`"]
        )
    );
    let home = scope_doc(
        "home",
        &["src/home.rs"],
        &state_block(
            "home.main",
            "active",
            &["w1"],
            &["core.basic"],
            &["`tap an item` -> `detail.sheet`"],
        ),
    );
    let detail = scope_doc(
        "detail",
        &["src/detail.rs"],
        &format!(
            "{}\n{}",
            state_block(
                "detail.sheet",
                "active",
                &["w2", "w3"],
                &[],
                &[
                    "`tap Save` `[a title]` -> `home.main` : saves",
                    "`tap Close` -> `home.main`",
                    "`show Flow` `[debug / later]` -> `detail.flow`",
                ],
            ),
            state_block("detail.flow", "later", &["w4"], &[], &[])
        ),
    );
    let core = scope_doc("core", &["src/core.rs"], &law_block("core.basic"));
    vec![
        ("BUSINESS.md".to_string(), root),
        ("business/home/main.md".to_string(), home),
        ("business/detail/sheet.md".to_string(), detail),
        ("business/core/basic.md".to_string(), core),
    ]
}

fn run_fixture(files: &[(String, String)], extra_frames: &[&str]) -> Vec<crate::model::Problem> {
    let model = parse_files(files, "business");
    let mut frames: BTreeSet<String> = [
        "label-home",
        "divider-home",
        "w1",
        "w2",
        "w3",
        "w4",
        "home-notes",
    ]
    .into_iter()
    .map(String::from)
    .collect();
    for f in extra_frames {
        frames.insert((*f).to_string());
    }
    let sys_frames: BTreeSet<String> = ["kit-1"].into_iter().map(String::from).collect();
    let exists = |p: &str| p.starts_with("src/");
    let ctx = ValidateContext {
        root_file: "BUSINESS.md",
        business_dir: "business",
        entry_state: "app.launch",
        screen_frames: Some(&frames),
        system_frames: Some(&sys_frames),
        path_exists: &exists,
    };
    validate(&model, &ctx)
}

fn replace_in(files: &mut [(String, String)], path: &str, from: &str, to: &str) {
    for (p, text) in files.iter_mut() {
        if p == path {
            assert!(text.contains(from), "fixture missing {from}");
            *text = text.replace(from, to);
            return;
        }
    }
    panic!("fixture path {path} not found");
}

pub fn run_self_tests() -> Vec<SelfTestCase> {
    let mut out = Vec::new();
    // 1. A valid law must retain the link and its base path for the viewer.
    let mut baseline = base_files();
    let file = "business/core/basic.md";
    let rule = "See [entry](../../BUSINESS.md#business).";
    replace_in(&mut baseline, file, "A rule.", rule);
    let problems = run_fixture(&baseline, &[]);
    let parsed = parse_files(&baseline, "business");
    let preserved = parsed
        .laws
        .iter()
        .any(|law| law.file == file && law.rules.iter().any(|r| r.text == rule));
    out.push(SelfTestCase {
        name: "valid fixture preserves law link and declaring contract",
        ok: problems.is_empty() && preserved,
        details: format!("link preserved: {preserved}, problems: {problems:?}"),
    });

    let mut expect = |name: &'static str,
                      problems: Vec<crate::model::Problem>,
                      rule: Option<u8>,
                      needle: &str| {
        let ok = match rule {
            None => problems.is_empty(),
            Some(r) => problems
                .iter()
                .any(|p| p.rule == r && (needle.is_empty() || p.message.contains(needle))),
        };
        let details = if ok {
            String::new()
        } else {
            problems
                .iter()
                .map(|p| format!("{}:{} [{}] {}", p.file, p.line, p.rule, p.message))
                .collect::<Vec<_>>()
                .join("; ")
        };
        out.push(SelfTestCase { name, ok, details });
    };

    // 2. Orphan state
    {
        let mut f = base_files();
        f.push((
            "business/home/orphan.md".to_string(),
            scope_doc(
                "home",
                &["src/home.rs"],
                &state_block(
                    "home.orphan",
                    "active",
                    &["w1"],
                    &[],
                    &["`tap` -> `home.main`"],
                ),
            ),
        ));
        expect(
            "orphan state fails rule 5",
            run_fixture(&f, &[]),
            Some(5),
            "home.orphan",
        );
    }

    // 3. Dead-end trap
    {
        let mut f = base_files();
        f.push((
            "business/home/trap.md".to_string(),
            scope_doc(
                "home",
                &["src/home.rs"],
                &state_block(
                    "home.trap",
                    "active",
                    &["w1"],
                    &[],
                    &["`wait` -> `home.trap`"],
                ),
            ),
        ));
        replace_in(
            &mut f,
            "business/home/main.md",
            "`tap an item` -> `detail.sheet`",
            "`tap an item` -> `detail.sheet`\n  - `hold` -> `home.trap`",
        );
        expect(
            "dead-end trap fails rule 6",
            run_fixture(&f, &[]),
            Some(6),
            "home.trap",
        );
    }

    // 4. Broken target edge
    {
        let mut f = base_files();
        replace_in(
            &mut f,
            "business/home/main.md",
            "`tap an item` -> `detail.sheet`",
            "`tap an item` -> `detail.sheet`\n  - `swipe` -> `detail.nowhere`",
        );
        expect(
            "broken target fails rule 4",
            run_fixture(&f, &[]),
            Some(4),
            "detail.nowhere",
        );
    }

    // 5. Ambiguous trigger + guard
    {
        let mut f = base_files();
        replace_in(
            &mut f,
            "business/detail/sheet.md",
            "`tap Close` -> `home.main`",
            "`tap Close` -> `home.main`\n  - `Tap  close` -> `detail.flow`",
        );
        expect(
            "ambiguous trigger fails rule 7",
            run_fixture(&f, &[]),
            Some(7),
            "leads to both",
        );
    }

    // 6. Missing screen frame
    {
        let mut f = base_files();
        replace_in(
            &mut f,
            "business/detail/sheet.md",
            "`w2`, `w3`",
            "`w2`, `w3`, `w9`",
        );
        expect(
            "missing screen frame fails rule 8",
            run_fixture(&f, &[]),
            Some(8),
            "w9",
        );
    }

    // 7. Unclaimed screen frame
    expect(
        "unclaimed screen frame fails rule 8",
        run_fixture(&base_files(), &["w5"]),
        Some(8),
        "w5 is not claimed",
    );

    // 8. Wrong scope prefix
    {
        let mut f = base_files();
        f.push((
            "business/home/stray.md".to_string(),
            scope_doc("home", &["src/home.rs"], &law_block("detail.stray")),
        ));
        expect(
            "wrong scope prefix fails rule 3",
            run_fixture(&f, &[]),
            Some(3),
            "detail.stray",
        );
    }

    // 9. Front matter mismatches directory
    {
        let mut f = base_files();
        f.push((
            "business/home/other.md".to_string(),
            scope_doc("detail", &["src/home.rs"], &law_block("home.other")),
        ));
        expect(
            "mismatched front matter fails rule 3",
            run_fixture(&f, &[]),
            Some(3),
            "does not match",
        );
    }

    // 10. app.* outside root file
    {
        let mut f = base_files();
        f.push((
            "business/home/app.md".to_string(),
            scope_doc("home", &["src/home.rs"], &law_block("app.stray")),
        ));
        expect(
            "app.* outside BUSINESS.md fails rule 3",
            run_fixture(&f, &[]),
            Some(3),
            "only BUSINESS.md",
        );
    }

    // 11. Duplicate ID
    {
        let mut f = base_files();
        f.push((
            "business/core/again.md".to_string(),
            scope_doc("core", &["src/core.rs"], &law_block("core.basic")),
        ));
        expect(
            "duplicate ID fails rule 2",
            run_fixture(&f, &[]),
            Some(2),
            "core.basic",
        );
    }

    // 12. Missing root state
    {
        let mut f = base_files();
        replace_in(
            &mut f,
            "BUSINESS.md",
            "## State: `app.launch`",
            "## State: `app.start`",
        );
        expect(
            "missing root state fails rule 1",
            run_fixture(&f, &[]),
            Some(1),
            "app.launch",
        );
    }

    // 13. Root state without outgoing transition
    {
        let mut f = base_files();
        replace_in(&mut f, "BUSINESS.md", "  - `system` -> `home.main`\n", "");
        expect(
            "root without transitions fails rule 1",
            run_fixture(&f, &[]),
            Some(1),
            "outgoing",
        );
    }

    // 14. Missing law
    {
        let mut f = base_files();
        replace_in(
            &mut f,
            "business/home/main.md",
            "`core.basic`",
            "`core.gone`",
        );
        expect(
            "missing law fails rule 9",
            run_fixture(&f, &[]),
            Some(9),
            "core.gone",
        );
    }

    // 15. Owned path does not exist
    {
        let mut f = base_files();
        f[3] = (
            "business/core/basic.md".to_string(),
            scope_doc("core", &["gone/core.rs"], &law_block("core.basic")),
        );
        expect(
            "missing owns_code fails rule 9",
            run_fixture(&f, &[]),
            Some(9),
            "gone/core.rs",
        );
    }

    // 16. Missing User sees
    {
        let mut f = base_files();
        replace_in(
            &mut f,
            "business/detail/sheet.md",
            "- **User sees:** Something.\n",
            "",
        );
        expect(
            "missing User sees fails rule 9",
            run_fixture(&f, &[]),
            Some(9),
            "User sees",
        );
    }

    // 17. Unknown status
    {
        let mut f = base_files();
        replace_in(&mut f, "business/detail/sheet.md", "`later`", "`someday`");
        expect(
            "unknown status fails rule 9",
            run_fixture(&f, &[]),
            Some(9),
            "someday",
        );
    }

    // 18. Block outside scope folder
    {
        let mut f = base_files();
        f.push(("business/loose.md".to_string(), law_block("core.loose")));
        expect(
            "loose block fails rule 3",
            run_fixture(&f, &[]),
            Some(3),
            "business/<scope>",
        );
    }

    // 19. Unreadable transition
    {
        let mut f = base_files();
        replace_in(
            &mut f,
            "business/home/main.md",
            "`tap an item` -> `detail.sheet`",
            "`tap an item` -> `detail.sheet`\n  - tap -> home.main",
        );
        expect(
            "unreadable transition fails rule 4",
            run_fixture(&f, &[]),
            Some(4),
            "unreadable",
        );
    }

    // 20. BFS layer layout
    {
        let pos = layout_graph(
            &[
                ("r".to_string(), "a".to_string()),
                ("x".to_string(), "b".to_string()),
                ("y".to_string(), "b".to_string()),
                ("z".to_string(), "c".to_string()),
            ],
            &[
                ("r".to_string(), "x".to_string()),
                ("x".to_string(), "y".to_string()),
                ("y".to_string(), "x".to_string()),
                ("r".to_string(), "z".to_string()),
            ],
            &["r".to_string()],
        );
        out.push(SelfTestCase {
            name: "layout layers by hop depth",
            ok: pos["r"].layer == 0
                && pos["x"].layer == 1
                && pos["z"].layer == 1
                && pos["y"].layer == 2,
            details: String::new(),
        });
    }

    // 21. Transition parser
    {
        let tr = parse_transition("`tap Save` `[changed]` -> `home.main` : commits", 10);
        let ok = tr.is_some_and(|t| {
            t.trigger == "tap Save"
                && t.guard == "changed"
                && t.target == "home.main"
                && t.effect == "commits"
        });
        out.push(SelfTestCase {
            name: "transition parses trigger, guard, target, and effect",
            ok,
            details: String::new(),
        });
    }

    // 22. Rule 10 co-change check (--diff)
    {
        let model = parse_files(&base_files(), "business");
        let mut change = ChangeSummary::default();
        change.changed_paths.insert("src/detail.rs".to_string());
        let probs = validate_co_change(&model, &change);
        let failed_as_expected = probs
            .iter()
            .any(|p| p.rule == 10 && p.message.contains("business/detail"));
        change
            .changed_paths
            .insert("business/detail/sheet.md".to_string());
        let probs_after_update = validate_co_change(&model, &change);
        out.push(SelfTestCase {
            name: "owned-code co-change gate fails without contract update and passes with it",
            ok: failed_as_expected && probs_after_update.is_empty(),
            details: String::new(),
        });
    }

    out
}
