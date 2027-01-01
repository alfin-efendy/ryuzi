# Surface: F10 Extensions and hooks

Every item that the extraction method of the root spec ([product-parity](../../2026-12-17-product-parity/spec.md), "The reference extraction method") returns for F10, with its owning requirement of [spec.md](../spec.md). The ownership rules of this family are in spec.md, "Ownership in this family". A plugin manifest member is written as its member name, because the manifest schema has no path from the settings root.

| Item | Kind | Reference evidence | Requirement |
|---|---|---|---|
| `--bare` | option | chunk-ht86dyvc.js: ".option("--bare","Minimal mode: skip hooks (those defined in settings and by installed plugins;" | R75 |
| `--init` | option | chunk-ht86dyvc.js: "new wi("--init","Run Setup hooks with init trigger, then continue").hideHelp()).addOption(new w" | R17 |
| `--init-only` | option | chunk-ht86dyvc.js: "new wi("--init-only","Run Setup and SessionStart:startup hooks, then exit").hideHelp()).addOption(ne" | R17 |
| `--maintenance` | option | chunk-ht86dyvc.js: "new wi("--maintenance","Run Setup hooks with maintenance trigger, then continue").hideHelp()).addOptio" | R17 |
| `--plugin-dir` | option | chunk-ht86dyvc.js: ".option("--plugin-dir <path>","Load a plugin from a directory or .zip for this session" | R46 |
| `--plugin-dir-no-mcp` | option | chunk-ht86dyvc.js: "new wi("--plugin-dir-no-mcp <path>","Like --plugin-dir but doesn't read this plugin's .mcp.json (caller owns" | R46 |
| `--plugin-url` | option | chunk-ht86dyvc.js: ".option("--plugin-url <url>","Fetch a plugin .zip from a URL for this session only" | R47 |
| `plugin configure --cowork` | option | chunk-vvyf5z0n.js: "let r=()=>new wi("--cowork","Use cowork_plugins directory").hideHelp()" | R71 |
| `plugin configure --json` | option | chunk-vvyf5z0n.js: ".option("--json","Output as JSON").option("--values-stdin","Read option values from stdin as a JSON object of" | R51 |
| `plugin configure --values-stdin` | option | chunk-vvyf5z0n.js: ".option("--values-stdin","Read option values from stdin as a JSON object of single-line strings;" | R51 |
| `plugin details --cowork` | option | chunk-vvyf5z0n.js: "let r=()=>new wi("--cowork","Use cowork_plugins directory").hideHelp()" | R71 |
| `plugin disable --all / -a` | option | chunk-vvyf5z0n.js: ".option("-a, --all","Disable all enabled plugins").option("-s, --scope <scope>"," | R60 |
| `plugin disable --cowork` | option | chunk-vvyf5z0n.js: "let r=()=>new wi("--cowork","Use cowork_plugins directory").hideHelp()" | R71 |
| `plugin disable --json` | option | chunk-vvyf5z0n.js: ".option("--json","Print one machine-readable result line on stdout instead of the human message" | R60 |
| `plugin disable --scope / -s` | option | chunk-vvyf5z0n.js: ".option("-s, --scope <scope>"," | R60 |
| `plugin enable --cowork` | option | chunk-vvyf5z0n.js: "let r=()=>new wi("--cowork","Use cowork_plugins directory").hideHelp()" | R71 |
| `plugin enable --json` | option | chunk-vvyf5z0n.js: ".option("--json","Print one machine-readable result line on stdout instead of the human message" | R60 |
| `plugin enable --scope / -s` | option | chunk-vvyf5z0n.js: ".option("-s, --scope <scope>"," | R60 |
| `plugin eval --ablation` | option | chunk-vvyf5z0n.js: ".option("--ablation <mode>","Run a no-plugin baseline arm and report the score delta (none" | R65 |
| `plugin eval --allow-real-servers` | option | chunk-vvyf5z0n.js: ".option("--allow-real-servers","With --mocks record: also start the plugin's REAL MCP server processes for" | R65 |
| `plugin eval --allow-tools` | option | chunk-vvyf5z0n.js: ".option("--allow-tools <tools...>","Operator grant for gated tools (Bash, Write, Edit, WebFetch, mcp__*). Supp" | R65 |
| `plugin eval --case` | option | chunk-vvyf5z0n.js: ".option("--case <glob>","Filter cases by name glob").option("--tag <tag...>","Filter cases by tag (repeatable)" | R65 |
| `plugin eval --concurrency / -j` | option | chunk-vvyf5z0n.js: ".option("-j, --concurrency <n>","Run up to <n> agent runs at once (1-8; default" | R65 |
| `plugin eval --disallow-tools` | option | chunk-vvyf5z0n.js: ".option("--disallow-tools <tools...>","Built-in tools to keep from Claude in every case, even if" | R65 |
| `plugin eval --eval-dir` | option | chunk-vvyf5z0n.js: ".option("--eval-dir <dir>","Directory name (below the plugin) that holds the eval cases; results" | R65 |
| `plugin eval --json` | option | chunk-vvyf5z0n.js: ".option("--json [path]","Print the full run result (prompts, graders, per-run scores) as JSON" | R65 |
| `plugin eval --judge-model` | option | chunk-vvyf5z0n.js: ".option("--judge-model <model>","Override LLM-grader model (default: haiku)").option("--max-cost-usd <usd>","O" | R65 |
| `plugin eval --keep-temp` | option | chunk-vvyf5z0n.js: ".option("--keep-temp","Keep scaffold directories for debugging").option("--verbose","Log per-message trace eve" | R65 |
| `plugin eval --max-cost-usd` | option | chunk-vvyf5z0n.js: ".option("--max-cost-usd <usd>","Optional hard cost ceiling; abort and report partial results if hit" | R65 |
| `plugin eval --mocks` | option | chunk-vvyf5z0n.js: ".option("--mocks <mode>","Mock stand-ins for MCP servers, from <eval dir>/mocks/ (record" | R65 |
| `plugin eval --model` | option | chunk-vvyf5z0n.js: ".option("--model <model>","Override model for all cases").option("--judge-model <model>","Override LLM-grader" | R65 |
| `plugin eval --no-publish` | option | chunk-vvyf5z0n.js: ".option("--no-publish","Keep the HTML report local only; skip publishing it to claude.ai").action(d(async(o,t," | R65 |
| `plugin eval --no-scaffold` | option | chunk-vvyf5z0n.js: ".option("--no-scaffold","Explicitly skip scaffold_script").option("--trust-plugin","Assert that you trust this" | R65 |
| `plugin eval --output-dir` | option | chunk-vvyf5z0n.js: ".option("--output-dir <dir>","Directory for aggregate-result.json (default: ./<eval dir>/results/<timestamp>/)" | R65 |
| `plugin eval --publish-report` | option | chunk-vvyf5z0n.js: ".option("--publish-report","Also require publishing the report to claude.ai (already the default when your" | R65 |
| `plugin eval --report` | option | chunk-vvyf5z0n.js: ".option("--report <path>","Write the self-contained HTML report (scores, prompts, grader verdicts) to <path>" | R65 |
| `plugin eval --runs` | option | chunk-vvyf5z0n.js: ".option("--runs <n>","Override per-case runs (default: case.runs ?? 3)").option("-j, --concurrency <n>","Run u" | R65 |
| `plugin eval --scaffold` | option | chunk-vvyf5z0n.js: ".option("--scaffold","Run each case's scaffold_script (runs author-supplied bash as you; off by default" | R65 |
| `plugin eval --tag` | option | chunk-vvyf5z0n.js: ".option("--tag <tag...>","Filter cases by tag (repeatable)").option("--runs <n>","Override per-case runs (defa" | R65 |
| `plugin eval --threshold` | option | chunk-vvyf5z0n.js: ".option("--threshold <0..1>","Exit 1 if any case score is below this threshold (default:" | R65 |
| `plugin eval --trust-plugin` | option | chunk-vvyf5z0n.js: ".option("--trust-plugin","Assert that you trust this plugin's code and eval suite, and skip" | R65 |
| `plugin eval --verbose` | option | chunk-vvyf5z0n.js: ".option("--verbose","Log per-message trace events to the debug log (use --debug-file to read" | R65 |
| `plugin eval init --bare` | option | chunk-vvyf5z0n.js: ".option("--bare","Write a blank template (prompt.md + graders/criteria.md) instead of running the interview")." | R65 |
| `plugin eval init --eval-dir` | option | chunk-vvyf5z0n.js: ".option("--eval-dir <dir>","Directory (below the current directory) to write cases into (default: experimental" | R65 |
| `plugin eval init --interactive / -i` | option | chunk-vvyf5z0n.js: ".option("-i, --interactive","Run the authoring interview (already the default in a terminal); requires" | R65 |
| `plugin eval init --interview` | option | chunk-vvyf5z0n.js: "new wi("--interview","Alias for --interactive").hideHelp()).option("--eval-dir <dir>","Directory (below the cu" | R65 |
| `plugin init --author` | option | chunk-vvyf5z0n.js: ".option("--author <name>","Author name (default: git config user.name)").option("--author-email <email>","Auth" | R64 |
| `plugin init --author-email` | option | chunk-vvyf5z0n.js: ".option("--author-email <email>","Author email (default: git config user.email)").option("--with <components.." | R64 |
| `plugin init --description` | option | chunk-vvyf5z0n.js: ".option("--description <text>","Manifest description").option("--author <name>","Author name (default: git con" | R64 |
| `plugin init --force / -f` | option | chunk-vvyf5z0n.js: ".option("-f, --force","Overwrite an existing .claude-plugin/ at the target").action(s(async(o,t,a)=>{let[{plug" | R64 |
| `plugin init --with` | option | chunk-vvyf5z0n.js: ".option("--with <components...>"," | R64 |
| `plugin install --accept-command` | option | chunk-vvyf5z0n.js: "new wi("--accept-command <sha256>","Accept the marketplace-declared command (a command-source install, or the" | R58 |
| `plugin install --config` | option | chunk-vvyf5z0n.js: ".option("--config <key=value>","Set a userConfig option declared in the plugin's manifest, or a" | R58 |
| `plugin install --cowork` | option | chunk-vvyf5z0n.js: "let r=()=>new wi("--cowork","Use cowork_plugins directory").hideHelp()" | R71 |
| `plugin install --json` | option | chunk-vvyf5z0n.js: ".option("--json","Print one machine-readable result line on stdout instead of the human message" | R58 |
| `plugin install --marketplace` | option | chunk-vvyf5z0n.js: ".option("--marketplace <source>","Install <plugin> (its bare name) from the marketplace at this source:" | R58 |
| `plugin install --replace` | option | chunk-vvyf5z0n.js: "new wi("--replace","If this plugin is already installed from another marketplace, switch to" | R58 |
| `plugin install --scope / -s` | option | chunk-vvyf5z0n.js: ".option("-s, --scope <scope>","Installation scope: user, project, or local","user").option("--config <key=valu" | R58 |
| `plugin install --yes / -y` | option | chunk-vvyf5z0n.js: ".option("-y, --yes","Accept the displayed marketplace-declared command without the confirmation prompt" | R58 |
| `plugin list --available` | option | chunk-vvyf5z0n.js: ".option("--available","Include available plugins from marketplaces (requires --json)").option("--data-size [pl" | R62 |
| `plugin list --cowork` | option | chunk-vvyf5z0n.js: "let r=()=>new wi("--cowork","Use cowork_plugins directory").hideHelp()" | R71 |
| `plugin list --data-size` | option | chunk-vvyf5z0n.js: ".option("--data-size [plugin]","Measure each installed plugin's saved data directory, or only the named" | R62 |
| `plugin list --json` | option | chunk-vvyf5z0n.js: ".option("--json","Output as JSON").option("--available","Include available plugins from marketplaces (requires" | R62 |
| `plugin list --locked-off` | option | chunk-vvyf5z0n.js: "new wi("--locked-off","Include built-in plugins your organization's settings turn off (requires --json)").hide" | R62 |
| `plugin marketplace add --claudeai` | option | chunk-vvyf5z0n.js: ".option("--claudeai","Add the marketplace of this name that claude.ai hosts for you, by" | R70 |
| `plugin marketplace add --cowork` | option | chunk-vvyf5z0n.js: "let r=()=>new wi("--cowork","Use cowork_plugins directory").hideHelp()" | R71 |
| `plugin marketplace add --from-link` | option | chunk-vvyf5z0n.js: "new wi("--from-link",'For a program adding a marketplace from an install link: adds" | R55 |
| `plugin marketplace add --json` | option | chunk-vvyf5z0n.js: ".option("--json","Print one machine-readable result line as the last line on stdout (same" | R55 |
| `plugin marketplace add --resolve-only` | option | chunk-vvyf5z0n.js: "new wi("--resolve-only",'With --from-link (not with --sparse or --scope): adds nothing and prints" | R55 |
| `plugin marketplace add --scope` | option | chunk-vvyf5z0n.js: ".option("--scope <scope>","Where to declare the marketplace: user (default), project, or local").option("--cla" | R55 |
| `plugin marketplace add --sparse` | option | chunk-vvyf5z0n.js: ".option("--sparse <paths...>","Limit checkout to specific directories via git sparse-checkout (for monorepos)." | R56 |
| `plugin marketplace list --cowork` | option | chunk-vvyf5z0n.js: "let r=()=>new wi("--cowork","Use cowork_plugins directory").hideHelp()" | R71 |
| `plugin marketplace list --json` | option | chunk-vvyf5z0n.js: ".option("--json","Output as JSON").addOption(r()).action(s(async(o,t)=>{let[{marketplaceListHandler:a},{create" | R57 |
| `plugin marketplace remove --cowork` | option | chunk-vvyf5z0n.js: "let r=()=>new wi("--cowork","Use cowork_plugins directory").hideHelp()" | R71 |
| `plugin marketplace remove --json` | option | chunk-vvyf5z0n.js: ".option("--json","Print one machine-readable result line as the last line on stdout (same" | R57 |
| `plugin marketplace remove --scope` | option | chunk-vvyf5z0n.js: ".option("--scope <scope>","Remove the marketplace declaration from a specific settings scope: user, project," | R57 |
| `plugin marketplace update --cowork` | option | chunk-vvyf5z0n.js: "let r=()=>new wi("--cowork","Use cowork_plugins directory").hideHelp()" | R71 |
| `plugin marketplace update --json` | option | chunk-vvyf5z0n.js: ".option("--json","With a marketplace name: print one machine-readable result line as the last" | R57 |
| `plugin prune --cowork` | option | chunk-vvyf5z0n.js: "let r=()=>new wi("--cowork","Use cowork_plugins directory").hideHelp()" | R71 |
| `plugin prune --dry-run` | option | chunk-vvyf5z0n.js: ".option("--dry-run","List what would be removed without removing").option("-y, --yes","Skip the confirmation p" | R59 |
| `plugin prune --scope / -s` | option | chunk-vvyf5z0n.js: ".option("-s, --scope <scope>","Prune at scope: user, project, or local","user").option("--dry-run","List what" | R59 |
| `plugin prune --yes / -y` | option | chunk-vvyf5z0n.js: ".option("-y, --yes","Skip the confirmation prompt (required when input or output is piped" | R59 |
| `plugin restore-set-aside --cowork` | option | chunk-vvyf5z0n.js: "let r=()=>new wi("--cowork","Use cowork_plugins directory").hideHelp()" | R71 |
| `plugin restore-set-aside --discard` | option | chunk-vvyf5z0n.js: ".option("--discard","Delete what is set aside instead of restoring it").addOption(r()).action(d(async(o,t,a,e)" | R59 |
| `plugin tag --dry-run` | option | chunk-vvyf5z0n.js: ".option("--dry-run","Print what would be tagged without creating it").option("-f, --force","Skip the dirty-wor" | R64 |
| `plugin tag --force / -f` | option | chunk-vvyf5z0n.js: ".option("-f, --force","Skip the dirty-working-tree and tag-already-exists checks").option("-m, --message <msg>" | R64 |
| `plugin tag --message / -m` | option | chunk-vvyf5z0n.js: ".option("-m, --message <msg>","Tag annotation message (use %s for the version)").option("--remote <name>","Rem" | R64 |
| `plugin tag --push` | option | chunk-vvyf5z0n.js: ".option("--push","Push the tag to --remote after creating it").option("--dry-run","Print what would be tagged" | R64 |
| `plugin tag --remote` | option | chunk-vvyf5z0n.js: ".option("--remote <name>","Remote to push to with --push","origin").action(async(o,t)=>{let[{pluginTagHandler:" | R64 |
| `plugin uninstall --cowork` | option | chunk-vvyf5z0n.js: "let r=()=>new wi("--cowork","Use cowork_plugins directory").hideHelp()" | R71 |
| `plugin uninstall --json` | option | chunk-vvyf5z0n.js: ".option("--json","Print one machine-readable result line on stdout instead of the human message" | R59 |
| `plugin uninstall --keep-data` | option | chunk-vvyf5z0n.js: ".option("--keep-data","Preserve the plugin's persistent data directory (~/.claude/plugins/data/{id}/)").option" | R59 |
| `plugin uninstall --prune` | option | chunk-vvyf5z0n.js: ".option("--prune","Also remove auto-installed dependencies that are no longer needed (requires -y in" | R59 |
| `plugin uninstall --scope / -s` | option | chunk-vvyf5z0n.js: ".option("-s, --scope <scope>","Uninstall from scope: user, project, or local","user").option("--keep-data","Pr" | R59 |
| `plugin uninstall --yes / -y` | option | chunk-vvyf5z0n.js: ".option("-y, --yes","Skip the --prune confirmation prompt (required when input or output is" | R59 |
| `plugin update --accept-command` | option | chunk-vvyf5z0n.js: "new wi("--accept-command <sha256>","Accept the marketplace-declared command (a command-source install, or the" | R61 |
| `plugin update --cowork` | option | chunk-vvyf5z0n.js: "let r=()=>new wi("--cowork","Use cowork_plugins directory").hideHelp()" | R71 |
| `plugin update --json` | option | chunk-vvyf5z0n.js: ".option("--json","Print one machine-readable result line on stdout instead of the human message" | R61 |
| `plugin update --scope / -s` | option | chunk-vvyf5z0n.js: ".option("-s, --scope <scope>"," | R61 |
| `plugin update --yes / -y` | option | chunk-vvyf5z0n.js: ".option("-y, --yes","Accept the displayed marketplace-declared command without the confirmation prompt" | R61 |
| `plugin validate --cowork` | option | chunk-vvyf5z0n.js: "let r=()=>new wi("--cowork","Use cowork_plugins directory").hideHelp()" | R71 |
| `plugin validate --json` | option | chunk-vvyf5z0n.js: ".option("--json","Output the validation report as JSON (same exit codes)").addOption(r()).addOption(new wi("--" | R63 |
| `plugin validate --profile` | option | chunk-vvyf5z0n.js: "new wi("--profile <name>","Also exit 1 when the plugin directory (the catalog that" | R63 |
| `plugin validate --strict` | option | chunk-vvyf5z0n.js: ".option("--strict","Treat warnings as errors (exit 1). Use in CI to fail on" | R63 |
| `code-review` | subcommand | chunk-bpn1k3jq.js: ".command("code-review",{hidden:!0}).description("Test code review on a repo").configureHelp(z_e()).com" | R76 |
| `code-review eval` | subcommand | chunk-bpn1k3jq.js: ".command("eval").description("Test code review on this repo's past bugs: run a reviewer on each" | R76 |
| `code-review eval export` | subcommand | chunk-bpn1k3jq.js: ".command("export").description("Zip config.yaml and cases.yaml, without results, as <repo>-evals." | R76 |
| `code-review eval find` | subcommand | chunk-bpn1k3jq.js: ".command("find",{hidden:!0}).description("List reverts and fixes in the git history, each with" | R76 |
| `code-review eval init` | subcommand | chunk-bpn1k3jq.js: ".command("init").description("Set up the eval folder: config.yaml, an empty cases.yaml, and a ." | R76 |
| `code-review eval label` | subcommand | chunk-bpn1k3jq.js: ".command("label <answer> <ids...>").description("Save your answer, real or not_worth_raising, on" | R76 |
| `code-review eval run` | subcommand | chunk-bpn1k3jq.js: ".command("run").description("Review every case, score the comments, and print the results. Eac" | R76 |
| `code-review eval show` | subcommand | chunk-4nc4k4gj.js: ".command("show").description("Show the current IdP connection config").action(async()=>{let s=q" | R76 |
| `edit-hook` | subcommand | chunk-sk23fbq3.js: "o.command("edit-hook",{hidden:!0}).allowExcessArguments(!1).description("Apply one hook edit read as JSON from" | R31 |
| `edit-skill-overrides` | subcommand | chunk-gj0z18zb.js: "s.command("edit-skill-overrides",{hidden:!0}).allowExcessArguments(!1).description("Apply one skill state edit" | R44 |
| `plugin` | subcommand | chunk-vvyf5z0n.js: "command("plugin").alias("plugins").description("Manage Claude Code plugins").configureHelp(z_e());n.hook("preA" | R62 |
| `plugin configure` | subcommand | chunk-vvyf5z0n.js: "command("configure <plugin>").description(UH.configure.description).option("--json","Output as JSON").option("" | R51 |
| `plugin details` | subcommand | chunk-vvyf5z0n.js: "command("details <name>").description(UH.details.description).addOption(r()).action(d(async(o,t,a,e)=>{let[{pl" | R62 |
| `plugin disable` | subcommand | chunk-vvyf5z0n.js: "command("disable [plugin]").description(UH.disable.description).option("-a, --all","Disable all enabled plugin" | R60 |
| `plugin enable` | subcommand | chunk-vvyf5z0n.js: "command("enable <plugin>").description(UH.enable.description).option("-s, --scope <scope>"," | R60 |
| `plugin eval` | subcommand | chunk-vvyf5z0n.js: "command("eval [target]").description(UH.eval.description).option("--case <glob>","Filter cases by name glob")." | R65 |
| `plugin eval init` | subcommand | chunk-vvyf5z0n.js: "command("init [name]").description(UH.evalInit.description).option("--bare","Write a blank template (prompt.md" | R65 |
| `plugin init` | subcommand | chunk-vvyf5z0n.js: "command("init <name>").aliases(UH.init.aliases).description(UH.init.description).option("--description <text>"" | R64 |
| `plugin install` | subcommand | chunk-vvyf5z0n.js: "command("install <plugin>").aliases(UH.install.aliases).description(UH.install.description).option("-s, --scop" | R58 |
| `plugin list` | subcommand | chunk-vvyf5z0n.js: "command("list").description(UH.list.description).option("--json","Output as JSON").option("--available","Inclu" | R62 |
| `plugin marketplace` | subcommand | chunk-vvyf5z0n.js: "command("marketplace").description("Manage Claude Code marketplaces").configureHelp(z_e());c.command("add <sou" | R55 |
| `plugin marketplace add` | subcommand | chunk-vvyf5z0n.js: "command("add <source>").description(UH.marketplaceAdd.description).addOption(r()).option("--sparse <paths...>"" | R55 |
| `plugin marketplace list` | subcommand | chunk-vvyf5z0n.js: "command("list").description(UH.marketplaceList.description).option("--json","Output as JSON").addOption(r()).a" | R57 |
| `plugin marketplace remove` | subcommand | chunk-vvyf5z0n.js: "command("remove <name>").aliases(UH.marketplaceRemove.aliases).description(UH.marketplaceRemove.description).o" | R57 |
| `plugin marketplace update` | subcommand | chunk-vvyf5z0n.js: "command("update [name]").description(UH.marketplaceUpdate.description).option("--json","With a marketplace nam" | R57 |
| `plugin migrate` | subcommand | strings 2.1.358: "Run `claude plugin migrate --yes` to move:" | R62 |
| `plugin prune` | subcommand | chunk-vvyf5z0n.js: "command("prune").aliases(UH.prune.aliases).description(UH.prune.description).option("-s, --scope <scope>","Pru" | R59 |
| `plugin restore-set-aside` | subcommand | chunk-vvyf5z0n.js: "command("restore-set-aside <plugin>").description(UH.restoreSetAside.description).option("--discard","Delete w" | R59 |
| `plugin tag` | subcommand | chunk-vvyf5z0n.js: "command("tag [path]").description(UH.tag.description).option("--push","Push the tag to --remote after creating" | R64 |
| `plugin test` | subcommand | chunk-vvyf5z0n.js: "command("test [dir]",{hidden:!0}).description(UH.test.description).allowUnknownOption().allowExcessArguments(!" | R80 |
| `plugin uninstall` | subcommand | chunk-vvyf5z0n.js: "command("uninstall <plugin>").aliases(UH.uninstall.aliases).description(UH.uninstall.description).option("-s," | R59 |
| `plugin update` | subcommand | chunk-vvyf5z0n.js: "command("update <plugin>").description(UH.update.description).option("-s, --scope <scope>"," | R61 |
| `plugin validate` | subcommand | chunk-vvyf5z0n.js: "command("validate <path>").description(UH.validate.description).option("--strict","Treat warnings as errors (e" | R63 |
| `/claude-api` | slash-command | chunk-6wcy7qje.js: "name:"claude-api",menuDescription:"Build and debug apps that use the Claude API"" | R81 |
| `/claude-code-docs` | slash-command | chunk-2zmtbxr0.js: ""claude-code-docs","code-review","commit","dataviz","debug","explain-usage","f" | R81 |
| `/code-review` | slash-command | chunk-6rxf49x5.js: "name:"code-review",async review(e,o){let{level:s,max_findings:a}=e.config.review,l=await o({cwd:e.checkout.d" | R42 |
| `/commit` | slash-command | chunk-19h2agpx.js: ""commit");function XEd(e){return Vi.test(e)}function Sy(e){return e." | R42 |
| `/dataviz` | slash-command | chunk-2zmtbxr0.js: ""dataviz","debug","explain-usage","fewer-permission-prompts","keybind" | R42 |
| `/eval-builder` | slash-command | changelog 2.1.347: "Added `/eval-builder` (beta on paid Claude plans) to test `/code-review` on your past pull requests" | R42 |
| `/explain-usage` | slash-command | chunk-2zmtbxr0.js: ""explain-usage","fewer-permission-prompts","keybindings-help","loop","memor" | R81 |
| `/fewer-permission-prompts` | slash-command | chunk-q28p4etq.js: "name:"fewer-permission-prompts",readsOtherSessions:!0,requires:{workspace:!0},menuDescription:"Pre-approve saf" | R42 |
| `/hooks` | slash-command | chunk-apeq4vjx.js: "type:"local-jsx",name:"hooks",description:"View hook configurations for tool events",immediate:!0,requires:{wo" | R28 |
| `/keybindings-help` | slash-command | chunk-q28p4etq.js: "name:"keybindings-help",description:'Use when the user wants to customize keyboard shortcuts, rebind keys, add" | R42 |
| `/memory-types` | slash-command | chunk-2zmtbxr0.js: ""memory-types","plugin-authoring","pr","simplify","update-config","verify"" | R42 |
| `/output-style` | slash-command | chunk-apeq4vjx.js: "type:"local",name:"output-style",supportsNonInteractive:!0,thinClientDispatch:"post-text",description:"List ou" | R72 |
| `/plugin` | slash-command | chunk-apeq4vjx.js: "type:"local-jsx",name:"plugin",aliases:["plugins","marketplace"],description:"Manage Claude Code plugins",imme" | R66 |
| `/plugin-authoring` | slash-command | chunk-16ng3sg7.js: ""plugin-authoring",M={name:"scan_secrets",description:"Scans the files in a mo" | R42 |
| `/pr` | slash-command | chunk-19h2agpx.js: ""pr": "owner/repo#N"\) and the event's fields, including commen" | R42 |
| `/reload-plugins` | slash-command | chunk-apeq4vjx.js: "type:"local",name:"reload-plugins",description:"Activate pending plugin changes in the current session",argume" | R67 |
| `/reload-skills` | slash-command | chunk-apeq4vjx.js: "type:"local",name:"reload-skills",description:"Pick up skills added or changed on disk during this session",su" | R39 |
| `/run` | slash-command | chunk-y9wktfe3.js: "name:"run",menuDescription:"Launch this project" | R42 |
| `/run-skill-generator` | slash-command | chunk-dabcwc10.js: "name:"run-skill-generator",menuDescription:"Create a skill that knows how to run this project" | R42 |
| `/security-review` | slash-command | chunk-apeq4vjx.js: "pluginName:"security-review",pluginCommand:"security-review"" | R42 |
| `/simplify` | slash-command | chunk-2zmtbxr0.js: ""simplify","update-config","verify","workflow-authoring"];" | R42 |
| `/skill-doctor` | slash-command | chunk-apeq4vjx.js: "type:"local-jsx",name:"skill-doctor",description:"Show which loaded skills are unused and costing context",imm" | R41 |
| `/skills` | slash-command | chunk-apeq4vjx.js: "type:"local-jsx",name:"skills",description:"List available skills",immediate:!0,thinClientDispatch:"control-re" | R40 |
| `/update-config` | slash-command | chunk-q28p4etq.js: "name:"update-config",menuDescription:"Change settings: hooks, permissions, environment variables",description:" | R42 |
| `/verify` | slash-command | chunk-1p5983y6.js: ""verify"]).then(function(v){return mo.globalScope.crypto.subtle.expo" | R42 |
| `/workflow-authoring` | slash-command | chunk-2zmtbxr0.js: ""workflow-authoring"];" | R42 |
| `additionalMarketplaces` | setting-key | chunk-w5hzhzjk.js: "additionalMarketplaces:()=>fe(()=>s("additionalMarketplaces")).describe("Alias for extraKnownMarketplaces: thi" | R55 |
| `agents` | setting-key | chunk-w5hzhzjk.js: "agents:()=>Tr().partial().shape.agents,skills:()=>Dr().partial().shape.skills,outputStyles:()=>Zn().partial()." | R73 |
| `allowedHttpHookUrls` | setting-key | chunk-w5hzhzjk.js: "allowedHttpHookUrls:()=>P(n()).optional().describe('Allowlist of URL patterns that HTTP hooks may target. Supp" | R24 |
| `allowedMarketplaces` | setting-key | chunk-w5hzhzjk.js: "allowedMarketplaces:()=>fe(()=>P(qt())).describe("Alias for strictKnownMarketplaces (managed settings only): t" | R68 |
| `appendPlugins` | setting-key | chunk-w5hzhzjk.js: "appendPlugins:()=>P(n()).optional().catch(void 0).describe("Managed plugins (plugin@marketplace ids that manag" | R68 |
| `author` | setting-key | chunk-w5hzhzjk.js: "author:()=>de().shape.author,homepage:()=>de().shape.homepage,repository:()=>de().shape.repository,license:()=" | R48 |
| `binaries` | setting-key | chunk-w5hzhzjk.js: "binaries:()=>Fr().partial().shape.binaries,experimental:()=>Kr().partial().shape.experimental},new Set(["name"" | R53 |
| `blockedMarketplaces` | setting-key | chunk-w5hzhzjk.js: "blockedMarketplaces:()=>fe(()=>P(to())).describe('Enterprise blocklist of marketplace sources. When set in man" | R68 |
| `channels` | setting-key | chunk-w5hzhzjk.js: "channels:()=>jr().partial().shape.channels,mcpServers:()=>Nr().partial().shape.mcpServers,lspServers:()=>$r()." | R50 |
| `commands` | setting-key | chunk-w5hzhzjk.js: "commands:()=>Ir().partial().shape.commands,agents:()=>Tr().partial().shape.agents,skills:()=>Dr().partial().sh" | R45 |
| `defaultEnabled` | setting-key | chunk-w5hzhzjk.js: "defaultEnabled:()=>de().shape.defaultEnabled,dependencies:()=>de().shape.dependencies,optionalDependencies:()=" | R52 |
| `dependencies` | setting-key | chunk-w5hzhzjk.js: "dependencies:()=>de().shape.dependencies,optionalDependencies:()=>de().shape.optionalDependencies,metadata:()=" | R52 |
| `description` | setting-key | chunk-w5hzhzjk.js: "description:()=>de().shape.description,author:()=>de().shape.author,homepage:()=>de().shape.homepage,repositor" | R48 |
| `disableAllHooks` | setting-key | chunk-w5hzhzjk.js: "disableAllHooks:()=>M().optional().describe("Disable all hooks and statusLine execution: the hooks defined in" | R27 |
| `disableBundledSkills` | setting-key | chunk-w5hzhzjk.js: "disableBundledSkills:()=>M().optional().describe("Disable the skills and workflows that ship with Claude Code:" | R42 |
| `disableCommandPluginSources` | setting-key | chunk-w5hzhzjk.js: "disableCommandPluginSources:()=>M().optional().describe("Controls the" | R68 |
| `disableSideloadFlags` | setting-key | chunk-w5hzhzjk.js: "disableSideloadFlags:()=>M().optional().describe("When true (and set in managed settings), rejects the --plugi" | R68 |
| `disableSkillShellExecution` | setting-key | chunk-w5hzhzjk.js: "disableSkillShellExecution:()=>M().optional().describe("Disable inline shell execution in skills and custom sl" | R38 |
| `displayName` | setting-key | chunk-w5hzhzjk.js: "displayName:()=>de().shape.displayName,version:()=>de().shape.version,description:()=>de().shape.description,a" | R48 |
| `enabledPlugins` | setting-key | chunk-w5hzhzjk.js: "enabledPlugins:()=>Te(n(),Xi()).optional().describe('Enabled plugins using plugin-id@marketplace-id format. Ex" | R54 |
| `engines` | setting-key | chunk-w5hzhzjk.js: "engines:()=>de().shape.engines,network:()=>de().shape.network,hooks:()=>Pr().partial().shape.hooks,commands:()" | R52 |
| `experimental` | setting-key | chunk-w5hzhzjk.js: "experimental:()=>Kr().partial().shape.experimental},new Set(["name"])));function qHi(e){return Gr().forDocumen" | R52 |
| `extraKnownMarketplaces` | setting-key | chunk-w5hzhzjk.js: "extraKnownMarketplaces:()=>fe(()=>s("extraKnownMarketplaces")).describe("Additional marketplaces to make avail" | R55 |
| `homepage` | setting-key | chunk-w5hzhzjk.js: "homepage:()=>de().shape.homepage,repository:()=>de().shape.repository,license:()=>de().shape.license,keywords:" | R48 |
| `hooks` | setting-key | chunk-w5hzhzjk.js: "hooks:()=>fe(()=>iJ()).describe("Custom commands to run before/after tool executions"),worktree:()=>u({symlink" | R1 |
| `httpHookAllowedEnvVars` | setting-key | chunk-w5hzhzjk.js: "httpHookAllowedEnvVars:()=>P(n()).optional().describe("Allowlist of environment variable names HTTP hooks may" | R24 |
| `keywords` | setting-key | chunk-w5hzhzjk.js: "keywords:()=>de().shape.keywords,defaultEnabled:()=>de().shape.defaultEnabled,dependencies:()=>de().shape.depe" | R48 |
| `license` | setting-key | chunk-w5hzhzjk.js: "license:()=>de().shape.license,keywords:()=>de().shape.keywords,defaultEnabled:()=>de().shape.defaultEnabled,d" | R48 |
| `lspServers` | setting-key | chunk-w5hzhzjk.js: "lspServers:()=>$r().partial().shape.lspServers,monitors:()=>Qn().partial().shape.monitors,settings:()=>Wr().pa" | R50 |
| `mcpServers` | setting-key | chunk-w5hzhzjk.js: ",mcpServers:()=>Nr().partial().shape.mcpServers,lspServers:()=>$r().partial().shape.lspServers,monitors:()" | R49 |
| `metadata` | setting-key | chunk-w5hzhzjk.js: "metadata:()=>de().shape.metadata,engines:()=>de().shape.engines,network:()=>de().shape.network,hooks:()=>Pr()." | R48 |
| `monitors` | setting-key | chunk-w5hzhzjk.js: "monitors:()=>Qn().partial().shape.monitors,settings:()=>Wr().partial().shape.settings,types:()=>Br().partial()" | R50 |
| `name` | setting-key | chunk-w5hzhzjk.js: "name:()=>de().shape.name,displayName:()=>de().shape.displayName,version:()=>de().shape.version,description:()=" | R48 |
| `network` | setting-key | chunk-w5hzhzjk.js: "network:()=>de().shape.network,hooks:()=>Pr().partial().shape.hooks,commands:()=>Ir().partial().shape.commands" | R52 |
| `optionalDependencies` | setting-key | chunk-w5hzhzjk.js: "optionalDependencies:()=>de().shape.optionalDependencies,metadata:()=>de().shape.metadata,engines:()=>de().sha" | R52 |
| `outputStyle` | setting-key | chunk-w5hzhzjk.js: "outputStyle:()=>n().optional().describe("Controls the output style for assistant responses"),viewMode:()=>B(["" | R72 |
| `outputStyles` | setting-key | chunk-w5hzhzjk.js: "outputStyles:()=>Zn().partial().shape.outputStyles,themes:()=>Xn().partial().shape.themes,workflows:()=>Mr().s" | R72 |
| `pluginConfigs` | setting-key | chunk-w5hzhzjk.js: "pluginConfigs:()=>Te(n(),u({mcpServers:Te(n(),Te(n(),ct([n(),T(),M(),P(n())]))).optional().describe("User conf" | R51 |
| `pluginRedirects` | setting-key | changelog 2.1.352: "Added `pluginRedirects` managed setting" | R79 |
| `pluginSuggestionMarketplaces` | setting-key | chunk-w5hzhzjk.js: "pluginSuggestionMarketplaces:()=>P(n()).optional().describe("Marketplace names whose plugins may surface as co" | R69 |
| `pluginTrustMessage` | setting-key | chunk-w5hzhzjk.js: "pluginTrustMessage:()=>n().optional().describe('Custom message to append to the plugin trust warning shown bef" | R68 |
| `prependPlugins` | setting-key | chunk-w5hzhzjk.js: "prependPlugins:()=>P(n()).optional().catch(void 0).describe("Managed plugins (plugin@marketplace ids that mana" | R68 |
| `repository` | setting-key | chunk-w5hzhzjk.js: "repository:()=>de().shape.repository,license:()=>de().shape.license,keywords:()=>de().shape.keywords,defaultEn" | R48 |
| `settings` | setting-key | chunk-w5hzhzjk.js: "settings:()=>Wr().partial().shape.settings,types:()=>Br().partial().shape.types,userConfig:()=>Ur().partial()." | R50 |
| `skillListingBudgetFraction` | setting-key | chunk-w5hzhzjk.js: "skillListingBudgetFraction:()=>T().gt(0).lte(1).optional().describe("Fraction of the context window (in charac" | R33 |
| `skillListingMaxDescChars` | setting-key | chunk-w5hzhzjk.js: "skillListingMaxDescChars:()=>T().int().positive().optional().describe("Per-skill description character cap in" | R33 |
| `skillOverrides` | setting-key | chunk-w5hzhzjk.js: "skillOverrides:()=>Te(n(),B(["on","name-only","user-invocable-only","off"])).optional().describe('Per-skill li" | R40 |
| `skills` | setting-key | chunk-w5hzhzjk.js: "skills:()=>Dr().partial().shape.skills,outputStyles:()=>Zn().partial().shape.outputStyles,themes:()=>Xn().part" | R32 |
| `strictKnownMarketplaces` | setting-key | chunk-w5hzhzjk.js: "strictKnownMarketplaces:()=>fe(()=>P(qt())).describe('Enterprise strict list of allowed marketplace sources. W" | R68 |
| `themes` | setting-key | chunk-w5hzhzjk.js: "themes:()=>Xn().partial().shape.themes,workflows:()=>Mr().shape.workflows,channels:()=>jr().partial().shape.ch" | R50 |
| `types` | setting-key | chunk-w5hzhzjk.js: "types:()=>Br().partial().shape.types,userConfig:()=>Ur().partial().shape.userConfig,binaries:()=>Fr().partial(" | R50 |
| `userConfig` | setting-key | chunk-w5hzhzjk.js: "userConfig:()=>Ur().partial().shape.userConfig,binaries:()=>Fr().partial().shape.binaries,experimental:()=>Kr(" | R51 |
| `version` | setting-key | chunk-w5hzhzjk.js: "version:()=>de().shape.version,description:()=>de().shape.description,author:()=>de().shape.author,homepage:()" | R48 |
| `workflows` | setting-key | chunk-w5hzhzjk.js: ",workflows:()=>Mr().shape.workflows,channels:()=>jr().partial().shape.channels,mcpServers:()=>Nr().partia" | R49 |
| `CLAUDE_CODE_COWORK_PLUGIN_SKILL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_COWORK_PLUGIN_SKILL:()=>hC,CLAUDE_CODE_COWORK_SA" | R71 |
| `CLAUDE_CODE_DISABLE_BUNDLED_SKILLS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_BUNDLED_SKILLS:()=>se,CLAUDE_CODE_DISABL" | R42 |
| `CLAUDE_CODE_DISABLE_CLAUDE_API_SKILL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_CLAUDE_API_SKILL:()=>De,CLAUDE_CODE_DISA" | R81 |
| `CLAUDE_CODE_DISABLE_CLAUDE_CODE_SKILL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_CLAUDE_CODE_SKILL:()=>Oe,CLAUDE_CODE_DIS" | R81 |
| `CLAUDE_CODE_DISABLE_HOOK_FORWARDING` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_HOOK_FORWARDING:()=>jR,CLAUDE_CODE_DISAB" | R70 |
| `CLAUDE_CODE_DISABLE_OFFICIAL_MARKETPLACE_AUTOINSTALL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_OFFICIAL_MARKETPLACE_AUTOINSTALL:()=>he," | R69 |
| `CLAUDE_CODE_DISABLE_PERMISSION_PROMPT_NOTIFY_HOOKS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_PERMISSION_PROMPT_NOTIFY_HOOKS:()=>de,CL" | R14 |
| `CLAUDE_CODE_DISABLE_PLUGIN_FORWARDING` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_PLUGIN_FORWARDING:()=>JR,CLAUDE_CODE_DIS" | R70 |
| `CLAUDE_CODE_DISABLE_POLICY_SKILLS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_POLICY_SKILLS:()=>je,CLAUDE_CODE_DISABLE" | R43 |
| `CLAUDE_CODE_EMIT_STOP_HOOK_EVENTS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_EMIT_STOP_HOOK_EVENTS:()=>ji,CLAUDE_CODE_EMIT_TO" | R29 |
| `CLAUDE_CODE_EMIT_USER_PROMPT_SUBMIT_HOOK_EVENTS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_EMIT_USER_PROMPT_SUBMIT_HOOK_EVENTS:()=>ki,CLAUD" | R29 |
| `CLAUDE_CODE_ENABLE_BACKGROUND_PLUGIN_REFRESH` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ENABLE_BACKGROUND_PLUGIN_REFRESH:()=>Hs,CLAUDE_C" | R67 |
| `CLAUDE_CODE_EVAL_AWAIT_SETTINGS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_EVAL_AWAIT_SETTINGS:()=>Kx" | R65 |
| `CLAUDE_CODE_EVAL_CONFINED` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_EVAL_CONFINED:()=>fx" | R65 |
| `CLAUDE_CODE_EVAL_INTERVIEW_SESSION` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_EVAL_INTERVIEW_SESSION:()=>JD" | R65 |
| `CLAUDE_CODE_EVAL_MOCKED_TOOLS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_EVAL_MOCKED_TOOLS:()=>dx" | R65 |
| `CLAUDE_CODE_HOOK_HEARTBEAT_INTERVAL_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_HOOK_HEARTBEAT_INTERVAL_MS:()=>jx,CLAUDE_CODE_HO" | R2 |
| `CLAUDE_CODE_HOOKS_SAME_THREAD` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_HOOKS_SAME_THREAD:()=>lA,CLAUDE_CODE_HOST_ARTIFA" | R74 |
| `CLAUDE_CODE_HOST_FIRST_TURN_PLUGIN_FETCH_TIMEOUT_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_HOST_FIRST_TURN_PLUGIN_FETCH_TIMEOUT_MS:()=>yp,C" | R71 |
| `CLAUDE_CODE_HOST_SKILL_CATALOG` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_HOST_SKILL_CATALOG:()=>vp,CLAUDE_CODE_HOST_START" | R71 |
| `CLAUDE_CODE_LAUNCH_FOLDER_PLUGINS_TRUSTED` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_LAUNCH_FOLDER_PLUGINS_TRUSTED:()=>Bp,CLAUDE_CODE" | R71 |
| `CLAUDE_CODE_PERSONAL_HOOKS_OFF` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_PERSONAL_HOOKS_OFF:()=>oU,CLAUDE_CODE_PLAIN_DELT" | R71 |
| `CLAUDE_CODE_PLUGIN_ATTRIBUTION` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_PLUGIN_ATTRIBUTION:()=>_U,CLAUDE_CODE_PLUGIN_CAC" | R71 |
| `CLAUDE_CODE_PLUGIN_BINARY_ASSETS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_PLUGIN_BINARY_ASSETS:()=>AO,CLAUDE_CODE_PLUGIN_D" | R53 |
| `CLAUDE_CODE_PLUGIN_CACHE_DIR` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_PLUGIN_CACHE_DIR:()=>EU,CLAUDE_CODE_PLUGIN_GIT_T" | R58 |
| `CLAUDE_CODE_PLUGIN_DIR_WATCH` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_PLUGIN_DIR_WATCH:()=>PA,CLAUDE_CODE_PLUGIN_KEEP_" | R67 |
| `CLAUDE_CODE_PLUGIN_DIRS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_PLUGIN_DIRS:()=>MA,CLAUDE_CODE_PLUGIN_DIR_WATCH:" | R46 |
| `CLAUDE_CODE_PLUGIN_GIT_TIMEOUT_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_PLUGIN_GIT_TIMEOUT_MS:()=>VN,CLAUDE_CODE_PLUGIN_" | R56 |
| `CLAUDE_CODE_PLUGIN_KEEP_MARKETPLACE_ON_FAILURE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_PLUGIN_KEEP_MARKETPLACE_ON_FAILURE:()=>OO,CLAUDE" | R56 |
| `CLAUDE_CODE_PLUGIN_MCPB_DIR` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_PLUGIN_MCPB_DIR:()=>rU,CLAUDE_CODE_PLUGIN_RULES:" | R58 |
| `CLAUDE_CODE_PLUGIN_PREFER_HTTPS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_PLUGIN_PREFER_HTTPS:()=>TO,CLAUDE_CODE_PLUGIN_RE" | R56 |
| `CLAUDE_CODE_PLUGIN_REMOTE_MCP_REACHABLE_HOSTS_HINT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_PLUGIN_REMOTE_MCP_REACHABLE_HOSTS_HINT:()=>FD,CL" | R71 |
| `CLAUDE_CODE_PLUGIN_RULES` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_PLUGIN_RULES:()=>Cx,CLAUDE_CODE_PLUGIN_SEED_DIR:" | R71 |
| `CLAUDE_CODE_PLUGIN_SEED_DIR` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_PLUGIN_SEED_DIR:()=>eU,CLAUDE_CODE_POST_TURN_MEM" | R58 |
| `CLAUDE_CODE_PLUGIN_USE_ZIP_CACHE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_PLUGIN_USE_ZIP_CACHE:()=>LO,CLAUDE_CODE_POLISHED" | R58 |
| `CLAUDE_CODE_REQUIRED_PLUGINS_HOLD` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_REQUIRED_PLUGINS_HOLD:()=>Ji,CLAUDE_CODE_RESTRIC" | R71 |
| `CLAUDE_CODE_SESSIONEND_HOOKS_TIMEOUT_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SESSIONEND_HOOKS_TIMEOUT_MS:()=>ZN,CLAUDE_CODE_S" | R10 |
| `CLAUDE_CODE_SHOWN_PLUGINS_DIR` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SHOWN_PLUGINS_DIR:()=>Vp,CLAUDE_CODE_SIDE_CHAT:(" | R71 |
| `CLAUDE_CODE_SIMPLE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SIMPLE:()=>gx" | R75 |
| `CLAUDE_CODE_SKILL_ATTRIBUTION` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SKILL_ATTRIBUTION:()=>zU,CLAUDE_CODE_SKIP_MCP_DE" | R71 |
| `CLAUDE_CODE_SKILL_PROPOSALS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SKILL_PROPOSALS:()=>uD" | R70 |
| `CLAUDE_CODE_SKIP_PLUGIN_LOCAL_MCP_SERVERS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SKIP_PLUGIN_LOCAL_MCP_SERVERS:()=>bD,CLAUDE_CODE" | R49 |
| `CLAUDE_CODE_SKIP_PLUGIN_MCP_BUNDLES` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SKIP_PLUGIN_MCP_BUNDLES:()=>HD,CLAUDE_CODE_SKIP_" | R49 |
| `CLAUDE_CODE_SKIP_PLUGIN_MCP_SERVERS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SKIP_PLUGIN_MCP_SERVERS:()=>GD,CLAUDE_CODE_SKIP_" | R49 |
| `CLAUDE_CODE_SKIP_PLUGIN_MCP_SERVERS_EXCEPT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SKIP_PLUGIN_MCP_SERVERS_EXCEPT:()=>mD,CLAUDE_COD" | R49 |
| `CLAUDE_CODE_STOP_HOOK_BLOCK_CAP` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_STOP_HOOK_BLOCK_CAP:()=>$N,CLAUDE_CODE_SUBPROCES" | R11 |
| `CLAUDE_CODE_SYNC_PLUGIN_INSTALL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SYNC_PLUGIN_INSTALL:()=>yD,CLAUDE_CODE_SYNC_SKIL" | R70 |
| `CLAUDE_CODE_SYNC_PLUGIN_INSTALL_TIMEOUT_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SYNC_PLUGIN_INSTALL_TIMEOUT_MS:()=>qN,CLAUDE_COD" | R70 |
| `CLAUDE_CODE_SYNC_PLUGINS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SYNC_PLUGINS:()=>vD,CLAUDE_CODE_SYNC_PLUGIN_INST" | R70 |
| `CLAUDE_CODE_SYNC_PLUGINS_BUFFERED_DOWNLOAD` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SYNC_PLUGINS_BUFFERED_DOWNLOAD:()=>hx,CLAUDE_COD" | R70 |
| `CLAUDE_CODE_SYNC_PLUGINS_DOWNLOAD_CONCURRENCY` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SYNC_PLUGINS_DOWNLOAD_CONCURRENCY:()=>Xx,CLAUDE_" | R70 |
| `CLAUDE_CODE_SYNC_PLUGINS_DOWNLOAD_STALL_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SYNC_PLUGINS_DOWNLOAD_STALL_MS:()=>kx,CLAUDE_COD" | R70 |
| `CLAUDE_CODE_SYNC_PLUGINS_INSTALL_TIMEOUT_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SYNC_PLUGINS_INSTALL_TIMEOUT_MS:()=>ol,CLAUDE_CO" | R70 |
| `CLAUDE_CODE_SYNC_PLUGINS_MCP_TIMEOUT_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SYNC_PLUGINS_MCP_TIMEOUT_MS:()=>_l,CLAUDE_CODE_S" | R70 |
| `CLAUDE_CODE_SYNC_REUSE_WITHIN_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SYNC_REUSE_WITHIN_MS:()=>tl" | R70 |
| `CLAUDE_CODE_SYNC_SESSION_REFS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SYNC_SESSION_REFS:()=>nN" | R70 |
| `CLAUDE_CODE_SYNC_SKILLS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SYNC_SKILLS:()=>VD,CLAUDE_CODE_TAG_ISMETA_MESSAG" | R70 |
| `CLAUDE_CODE_SYNC_SKILLS_INSTALL_TIMEOUT_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SYNC_SKILLS_INSTALL_TIMEOUT_MS:()=>El,CLAUDE_COD" | R70 |
| `CLAUDE_CODE_SYNC_SKILLS_WAIT_TIMEOUT_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SYNC_SKILLS_WAIT_TIMEOUT_MS:()=>rl,CLAUDE_CODE_S" | R70 |
| `CLAUDE_CODE_USE_COWORK_PLUGINS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_USE_COWORK_PLUGINS:()=>kD,CLAUDE_CODE_USE_NATIVE" | R71 |
| `FORCE_AUTOUPDATE_PLUGINS` | env-var | chunk-gw03y702.js: "FORCE_AUTOUPDATE_PLUGINS:()=>pA,FORCE_CODE_TERMINAL:()=>IA,F" | R57 |
| `SLASH_COMMAND_TOOL_CHAR_BUDGET` | env-var | chunk-gw03y702.js: "SLASH_COMMAND_TOOL_CHAR_BUDGET:()=>ql" | R33 |
| `SUDO_GID` | env-var | chunk-hhgjddxt.js: "if(e.sudoPrimaryGid=h??void 0,h===r.SUDO_GID){e.sudoVerified=!0;return}" | R65 |
| `SUDO_UID` | env-var | chunk-hhgjddxt.js: "let o=r.SUDO_UID,s=r.SUDO_GID,g=r.SUDO_USER;return o!==void 0" | R65 |
| `SUDO_USER` | env-var | chunk-hhgjddxt.js: "the sudo invoker ${GS(r.SUDO_USER)} could not be confirmed on this system" | R65 |
| `ConfigChange` | hook-event | chunk-j0xdkw92.js: "ConfigChange:{summary:"When configuration files change during a session",description:" | R19 |
| `CwdChanged` | hook-event | chunk-j0xdkw92.js: "CwdChanged:{summary:"After the working directory changes",description:" | R19 |
| `DirectoryAdded` | hook-event | chunk-j0xdkw92.js: "DirectoryAdded:{summary:"After a working directory is added mid-session",description:" | R19 |
| `Elicitation` | hook-event | chunk-j0xdkw92.js: "Elicitation:{summary:"When an MCP server requests user input (elicitation)",description:" | R18 |
| `ElicitationResult` | hook-event | chunk-j0xdkw92.js: "ElicitationResult:{summary:"After a user responds to an MCP elicitation",description:" | R18 |
| `FileChanged` | hook-event | chunk-j0xdkw92.js: "FileChanged:{summary:"When a watched file changes",description:" | R19 |
| `InstructionsLoaded` | hook-event | chunk-j0xdkw92.js: "InstructionsLoaded:{summary:"When an instruction file (CLAUDE.md or rule) is loaded",description:" | R19 |
| `Interrupt` | hook-event | chunk-j0xdkw92.js: "Interrupt:{summary:"When the main conversation's turn is interrupted",description:" | R15 |
| `MessageDisplay` | hook-event | chunk-j0xdkw92.js: "MessageDisplay:{summary:"While assistant message text is displayed",description:" | R20 |
| `Notification` | hook-event | chunk-j0xdkw92.js: "Notification:{summary:"When notifications are sent",description:" | R14 |
| `PermissionDenied` | hook-event | chunk-j0xdkw92.js: "PermissionDenied:{summary:"After auto mode denies a tool call",description:" | R14 |
| `PermissionRequest` | hook-event | chunk-j0xdkw92.js: "PermissionRequest:{summary:"When a permission dialog is displayed",description:" | R14 |
| `PostCompact` | hook-event | chunk-j0xdkw92.js: "PostCompact:{summary:"After conversation compaction",description:" | R13 |
| `PostModelSwitch` | hook-event | chunk-j0xdkw92.js: "PostModelSwitch:{summary:"After the session model changes (any cause)",description:" | R16 |
| `PostToolBatch` | hook-event | chunk-j0xdkw92.js: "PostToolBatch:{summary:"After a batch of tool calls resolves",description:" | R7 |
| `PostToolUse` | hook-event | chunk-j0xdkw92.js: "PostToolUse:{summary:"After tool execution",description:" | R6 |
| `PostToolUseFailure` | hook-event | chunk-j0xdkw92.js: "PostToolUseFailure:{summary:"After tool execution fails",description:" | R6 |
| `PreCompact` | hook-event | chunk-j0xdkw92.js: "PreCompact:{summary:"Before conversation compaction",description:" | R13 |
| `PreModelSwitch` | hook-event | chunk-j0xdkw92.js: "PreModelSwitch:{summary:"Before a requested model switch (/model, model picker, set_model)",description:" | R16 |
| `PreSkillShellCommand` | hook-event | chunk-j0xdkw92.js: "PreSkillShellCommand:{summary:"Before a skill's inline shell command runs",description:" | R21 |
| `PreToolUse` | hook-event | chunk-j0xdkw92.js: "PreToolUse:{summary:"Before tool execution",description:" | R5 |
| `SessionEnd` | hook-event | chunk-j0xdkw92.js: "SessionEnd:{summary:"When a session is ending",description:" | R10 |
| `SessionStart` | hook-event | chunk-j0xdkw92.js: "SessionStart:{summary:"When a new session is started",description:" | R9 |
| `Setup` | hook-event | chunk-j0xdkw92.js: "Setup:{summary:"Repo setup hooks for init and maintenance",description:" | R17 |
| `Stop` | hook-event | chunk-j0xdkw92.js: "Stop:{summary:"Right before Claude concludes its response",description:" | R11 |
| `StopFailure` | hook-event | chunk-j0xdkw92.js: "StopFailure:{summary:"When the turn ends due to an API error",description:"Fires" | R11 |
| `SubagentStart` | hook-event | chunk-j0xdkw92.js: "SubagentStart:{summary:"When a subagent (Agent tool call) is started",description:" | R12 |
| `SubagentStop` | hook-event | chunk-j0xdkw92.js: "SubagentStop:{summary:"Right before a subagent (Agent tool call) concludes its" | R12 |
| `TaskCompleted` | hook-event | chunk-j0xdkw92.js: "TaskCompleted:{summary:"When a task is being marked as completed",description:" | R22 |
| `TaskCreated` | hook-event | chunk-j0xdkw92.js: "TaskCreated:{summary:"When a task is being created",description:" | R22 |
| `TeammateIdle` | hook-event | chunk-j0xdkw92.js: "TeammateIdle:{summary:"When a teammate is about to go idle",description:" | R22 |
| `UserPromptExpansion` | hook-event | chunk-j0xdkw92.js: "UserPromptExpansion:{summary:"When a user-typed slash command expands into a prompt",description:" | R8 |
| `UserPromptSubmit` | hook-event | chunk-j0xdkw92.js: "UserPromptSubmit:{summary:"When the user submits a prompt",description:" | R8 |
| `WorktreeCreate` | hook-event | chunk-j0xdkw92.js: "WorktreeCreate:{summary:"Create an isolated worktree for VCS-agnostic isolation",description:" | R23 |
| `WorktreeRemove` | hook-event | chunk-j0xdkw92.js: "WorktreeRemove:{summary:"Remove a previously created worktree",description:" | R23 |
| `Skill` | tool | chunk-zd8df33b.js: "name:$n,searchHint:"invoke a slash-command skill",isEnabled(){return!Pm()},backgrounding:"self",maxResultSizeC" | R33 |
| `Skill.args` | tool-input-key | chunk-zd8df33b.js: "args:n().optional().describe("Optional arguments for the skill")})),Rn=f(()=>{let e=u({success:M().describe("W" | R33 |
| `Skill.skill` | tool-input-key | chunk-zd8df33b.js: "skill:n().describe("The name of a skill from the available-skills list. Do not guess" | R33 |
| `${CLAUDE_EFFORT}` | other | chunk-apeq4vjx.js: "g.replaceAll("${CLAUDE_EFFORT}",()=>_)" | R34 |
| `${CLAUDE_SESSION_ID}` | other | chunk-apeq4vjx.js: "g=g.replace(/\$\{CLAUDE_SESSION_ID\}/g,()=>h)" | R34 |
| `${CLAUDE_SKILL_DIR}` | other | chunk-apeq4vjx.js: "g=g.replace(/\$\{CLAUDE_SKILL_DIR\}/g,()=>v)" | R34 |
| `/ship` | other | chunk-0g8ftcwj.js: "$r(){return!pe()_A()}var Cto=new Set(["ship",y3,Xb,"ship:steward"]);function Z6l(e){if(!Cto.h" | R82 |
| `/ship:steward` | other | chunk-0g8ftcwj.js: "e()_A()}var Cto=new Set(["ship",y3,Xb,"ship:steward"]);function Z6l(e){if(!Cto.has(e)r.CLAUDE_CODE_" | R82 |
| `allowCrossMarketplaceDependenciesOn` | other | chunk-w5hzhzjk.js: "Marketplace names whose plugins may be auto-installed as dependencies." | R78 |
| `Base directory for this skill:` | other | chunk-apeq4vjx.js: "Base directory for this skill: ${Je}" | R33 |
| `force-for-plugin` | other | chunk-apeq4vjx.js: "if(_["force-for-plugin"]!==void 0)t(" | R72 |
| `forceRemoveDeletedPlugins` | other | chunk-w5hzhzjk.js: "plugins removed from this marketplace will be automatically uninstalled and flagged for users" | R78 |
| `hooks.json` | other | chunk-apeq4vjx.js: "R$t(o,"hooks","hooks.json"),...s])}import{relative as ZOo,resolve as kTi}from"path";function zfd(e,o){let s=e." | R49 |
| `installed_plugins.json` | other | chunk-3a1n8ybq.js: "["installed_plugins.json","known_marketplaces.json"].map((o)=>Y(q(sc(),o)).then((s)=>s.isSymbolicLink()" | R54 |
| `keep-coding-instructions` | other | chunk-apeq4vjx.js: "le=rze(_["keep-coding-instructions"]);if(_["force-for-plugin"]!==void 0)t(" | R72 |
| `known_marketplaces.json` | other | chunk-3a1n8ybq.js: "["installed_plugins.json","known_marketplaces.json"].map((o)=>Y(q(sc(),o)).then((s)=>s.isSymbolicLink()" | R55 |
| `marketplace.json` | other | chunk-apeq4vjx.js: "manifestPath:hXe(Dt,".claude-plugin","marketplace.json"),finalPath:e,oldCopy:{asidePath:Pt,whenStuck:async(mn)" | R55 |
| `modules` | other | chunk-w5hzhzjk.js: "hooks.json must have `hooks` (the hook matchers) or `modules` (hooks modules), or both" | R80 |
| `plugin.json` | other | chunk-19h2agpx.js: "if(s==="plugin.json")h=ee(ns(_));else{let v=Ld(_,void 0,{untrusted:!0});h=v.notParsed?void 0:v.frontmatter}}ca" | R48 |
| `plugins/.trash` | other | changelog 2.1.348: "they now go to `~/.claude/plugins/.trash` for a while" | R57 |
| `renames` | other | chunk-w5hzhzjk.js: "The loader follows this on plugin-not-found and migrates user settings to the new name." | R78 |
| `SKILL.md` | other | chunk-0xhmrdt8.js: "let F=C(P,"SKILL.md"),M;try{let _=e.lstatSync(F);if(_.isFile()&&_.nlink>1){p.push({path:C(m,"SKILL.md"),reason" | R32 |

## Completeness

Searched, on 2026-12-18 in the `modules/` folder of the reference build 2.1.337, with the commands of the root spec; every count equals the root spec's count of the same day:

- `option`: 124 `.option(` registrations and 121 `new wi(`/`new ekt(` lines over the five option files. F10 takes the root options `--plugin-dir`, `--plugin-dir-no-mcp` and `--plugin-url` (spec D3), and the 97 options of the `plugin` subcommands, read in order in `chunk-vvyf5z0n.js` and written `plugin <path> <flag>`; the hidden `--cowork` that fifteen of them add through one shared definition is listed once per subcommand (spec D11). `--disable-slash-commands` is F03's, `--include-hook-events` is F01's, `--bare` is F01's under the run's rule, and `agents --plugin-dir` (in `chunk-sk23fbq3.js`) is F12's.
- `subcommand`: 77 `.command(` lines. F10 takes `plugin` and its 21 subcommand paths, and the hidden `edit-hook` and `edit-skill-overrides` (spec D4). The hidden `worktree-hook` is left to F12 (worktrees) and `remote-control-only-plugins` to F14 (remote control).
- `slash-command`: 101 names. F10 takes `/hooks`, `/output-style`, `/plugin`, `/reload-plugins`, `/reload-skills`, `/skill-doctor` and `/skills` (spec D5). `/agents` is F12's and `/cloud-plugins` F14's (spec D12). The descriptor files that `rg -l 'type:"(local|local-jsx|prompt)"' .` lists were not read for descriptors whose `name` follows other fields.
- `keybinding-action`: 178 strings. None is F10's: the `plugin:` actions of the panel are F02's.
- `setting-key`: 237 members. F10 takes 23 keys of the settings file and 28 members of the plugin manifest schema (spec D1, D2). `allowedChannelPlugins` and `disableDirectMcpSkills` are F11's, and `syncClaudeAiPlugins` and `syncClaudeAiSkills` F14's (spec D12). `mcpServers` (F11) and `workflows` (F12) are manifest members left to their families; `allowManagedHooksOnly` and `strictPluginOnlyCustomization` are F09's; `channelsEnabled` is F11's; `agent` (the main thread's agent type) and `subagentStatusLine` are F12's and F02's.
- `env-var`: 1427 registry names and 390 `process.env` names, 1547 distinct. The names holding `HOOK`, `PLUGIN`, `SKILL` or `MARKETPLACE` were read one by one (spec D7): F10 takes 53 of them. Left to others: `CLAUDE_CODE_RESUME_SESSIONSTART_HOOKS_WAIT_MS` (F06), `CLAUDE_CODE_SKILL_PROPOSALS` (F14, with `propose_skills`), `CLAUDE_CODE_COORDINATOR_SKILL_GUIDANCE` (F12), `DISABLE_BRIEF_MODE_STOP_HOOK` (F08), the three `CLAUDE_CODE_CCR_*` sync names (F14) and the three `CLAUDE_CODE_DESKTOP_*` plugin and skill names (F13) (spec D12), and the `SELF_HOSTED_RUNNER_*` hook variables (F14). No name holds `OUTPUT_STYLE`. Ticket 41 of f02-terminal-interaction (2026-12-20) moved `SUDO_UID`, `SUDO_GID` and `SUDO_USER` from the root exclusion table here, under R65: when `plugin eval` runs as root under sudo, `chunk-hhgjddxt.js` confirms the invoking user from the three names and accepts the files of the plugin tree (its manifest among them) and the output folder as that user's; an invoker it cannot confirm makes the path "not owned by root, and the sudo invoker ... could not be confirmed on this system". `SUDO_UID` is also read by the git ownership check of `chunk-ggvkfr9m.js`, which accepts the same invoker; that use is the same variable and has no row of its own.
- `hook-event`: 35 names, all F10's. Each is cited from its summary in `chunk-j0xdkw92.js`.
- `tool`: 52 files and 93 definitions. F10 takes `Skill` (the root rule). The skill and plugin catalog tools of the vendor's web account and `propose_skills` are F14's (spec D6).
- `tool-input-key`: the input schema of the Skill tool in `chunk-zd8df33b.js` (`skill`, `args`). The fixtures' recorded tool definitions were not cross-checked for this family.
- `message-subtype`: 83 type and subtype pairs and 5 result variants. None is F10's; `system/hook_started`, `system/hook_progress`, `system/hook_response`, `system/stop_hook_summary` and `system/plugin_install` are F01's.
- `control-subtype`: 111 and 177. None is F10's; `reload_plugins`, `reload_skills`, `reload_output_styles`, `get_skills_dialog`, `get_hooks_listing`, `hook_callback`, `set_hook_idle` and the device hook requests belong to F11, whose rows cite the F10 behaviour they reach.
- `other`: the plugin, marketplace and install record file names, `hooks.json`, `SKILL.md`, the skill load header and the output style keys, read in the chunks named in their rows.

Read for 2.1.358, on 2027-01-01 (product-parity/D50): the 107 changelog entries after 2.1.337 that concern F10, and the strings of the two executables for the names of this list. Every name of this list is still there. New are `plugin migrate`, which no changelog entry names, `pluginRedirects` and `/eval-builder`. The other rows added on that day stand in the modules of 2.1.337 and had no row: four bundled commands of the recorded menu, the variables of a skill's body, the members of a marketplace's own file and the `modules` of a hooks file.

Checked on 2027-01-01 for ADR 0109: the bundled skills are registered by one function (`Xu` in chunk-aqaj5vq8.js), and every call of it in the modules of 2.1.337 was read for its name, its starters and its switch. `/commit` and `/pr` stand behind a flag of the vendor that is off, and so does `/ship` (R82). `memory-types` is registered by no module: it stands only in the list of skills that an organization can keep (chunk-2zmtbxr0.js). Ticket 81 records whether 2.1.358 offers it.

Not reached:

- Env-var names that hold none of the four words were not read for F10. A name whose effect is a hook, a skill or a plugin but whose name does not show it is not listed here.
- The front matter keys of skills, commands, agent files and output styles are owned by R35 to R37, R45, R72 and R73; the extraction method has no kind for them, so they are not listed one by one.
- The input members of the 35 hook events and the members of each event's `hookSpecificOutput` were not listed one by one; R77, R3 and the event rows own them.
- The interface of a hooks module, whose type file has about 26,000 lines in 2.1.358, was not listed; R80 owns it.
- The descriptors whose `name` follows other fields were not read.
- The final review of 2026-12-18 compared every name the searches print, and every boundary item, with the fifteen surface lists (product-parity D47). It added 39 rows here (4 `option`, 8 `subcommand`, 14 `slash-command`, 2 `setting-key`, 9 `env-var`, 2 `other`) under R17, R33, R42, R49, R65, R70, R75, R76. Names that are no product item are listed in [not-product-items.md](../../2026-12-17-product-parity/research/not-product-items.md) of the root spec.
