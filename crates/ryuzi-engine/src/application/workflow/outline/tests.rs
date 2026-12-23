use super::*;

fn group(kind: Kind, prompts: &[&str]) -> Group {
    Group {
        kind,
        prompts: prompts.iter().map(|p| (*p).to_owned()).collect(),
    }
}

fn looping(condition: &str) -> Kind {
    Kind::Loop(Some(condition.to_owned()))
}

/// fixtures/background/workflow-shell-120x40.json, r-inferred: calls of one kind in a row are one
/// group; a parallel() holds its thunks' calls; a loop keeps its condition; a prompt that is no
/// string literal is its source text.
#[test]
fn calls_are_grouped_by_how_they_are_made() {
    let body =
        "const items = [1, 2];\nawait agent('one');\nawait agent('two');\nawait agent('three');\n\
                await parallel(items.map(n => () => agent(`side ${n}`)));\n\
                while (items.length > 0 && items.length < 100) {\n  await agent(\"drain\");\n  \
                items.pop();\n}\nconst p = 'from a variable';\nawait agent(p, { label: 'var' });\n";
    assert_eq!(
        groups(body),
        [
            group(Kind::Step, &["one", "two", "three"]),
            group(Kind::Parallel, &["side ${…}"]),
            group(
                looping("items.length > 0 && items.length < 100"),
                &["drain"]
            ),
            group(Kind::Step, &["p"]),
        ]
    );
}

/// r-rich: a comment's call is none, a template's substitutions are written `${…}`, white space
/// runs are one space, and a `for` loop's condition is its first part.
#[test]
fn comments_templates_and_for_loops_are_read_as_recorded() {
    let body = "// agent('in a comment')\n/* agent('in another') */\nconst s = \"agent('in a string')\";\n\
                await agent(`first line\nsecond \"quoted\" line`);\n\
                for (let i = 0; i < 2; i++) {\n  await agent('again ' + i);\n}\nawait agent('after');";
    assert_eq!(
        groups(body),
        [
            group(Kind::Step, &["first line second \"quoted\" line"]),
            group(looping("let i = 0"), &["again"]),
            group(Kind::Step, &["after"]),
        ]
    );
}

/// chunk-9sxvdk0x.js `an`: a loop without a block holds the one statement after its condition,
/// which may stand on the next line.
#[test]
fn a_loop_without_a_block_holds_one_statement() {
    let body = "for (const x of xs) await agent('each');\nawait agent('once');\n\
                while (more())\n  await agent('next');\nawait agent('last');";
    assert_eq!(
        groups(body),
        [
            group(looping("const x of xs"), &["each"]),
            group(Kind::Step, &["once"]),
            group(looping("more()"), &["next"]),
            group(Kind::Step, &["last"]),
        ]
    );
}

/// Only a call of `agent` is one: not a longer name, and a member call is. A condition is cut at
/// 40 characters, a prompt past 100 at its 99th, and an expression ends at its top-level comma.
#[test]
fn names_cuts_and_expressions() {
    let condition = "a".repeat(50);
    let prompt = "p".repeat(120);
    let body = format!(
        "agentType('no'); myagent('no'); tools.agent ('member');\nwhile ({condition}) {{ agent('{prompt}') }}\n\
         agent(make(a, b) + ',', {{}});"
    );
    assert_eq!(
        groups(&body),
        [
            group(Kind::Step, &["member"]),
            group(looping(&condition[..40]), &[&format!("{}…", &prompt[..99])]),
            group(Kind::Step, &["make(a, b) + ','"]),
        ]
    );
}

#[test]
fn a_body_without_calls_has_no_group() {
    assert_eq!(groups("const a = [1, 2, 3];\nreturn a.length;\n"), []);
}
