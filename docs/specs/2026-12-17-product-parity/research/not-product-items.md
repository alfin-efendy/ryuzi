# Names that are no product item

The final review of the docs-restructure-parity-audit plan (2026-12-18) compared every name that the searches of the spec's section "The reference extraction method" print, and every item that a family's boundary notes name, with the fifteen surface lists. Every product item is listed once, in the surface list of the family that owns it. The names below are no product item. Each is listed once, here, with its reason, and in no surface list (D47).

The table holds 145 names: 1 slash command, 2 setting-key lines and 142 env-var names. By reason: 49 operating-system and shell variables, 50 variables of other programs, 31 variables of bundled libraries, 6 variables of the reference's tests, and 9 false hits.

| Name | Kind | Reason |
|---|---|---|
| `/vim` | slash-command | named by a boundary note of F09; the reference build registers no `/vim` command (`name:"vim"` is not found), and Vim editing is the `editorMode` setting of f02/R50 |
| `buildGate` | setting-key | a false hit of the setting-key search: a member of the feature table `co` in the same file (`autoMode:{buildGate:()=>!0,shape:()=>...}`), not a settings key |
| `shape` | setting-key | a false hit of the setting-key search: a member of the feature table `co` in the same file, which holds the schema of a feature's keys, not a settings key |
| `__CFB` | env-var | a false hit of the process.env search: the start of `process.env.__CFBundleIdentifier`, cut at the first lower-case letter |
| `ALLUSERSPROFILE` | env-var | a variable of the operating system or the shell, which the reference reads as any program does |
| `ANDROID_HOME` | env-var | a variable of another program (git, the GitHub CLI, SSH, Node.js, a package tool or a certificate bundle), which the reference reads or passes on to that program |
| `ANDROID_SDK_ROOT` | env-var | a variable of another program (git, the GitHub CLI, SSH, Node.js, a package tool or a certificate bundle), which the reference reads or passes on to that program |
| `ANSI` | env-var | a variable of the operating system or the shell, which the reference reads as any program does |
| `APPDATA` | env-var | a variable of the operating system or the shell, which the reference reads as any program does |
| `AWS_LAMBDA_BENCHMARK_MODE` | env-var | a variable of the reference's own tests or benchmarks |
| `AZURE_FUNCTIONS_ENVIRONMENT` | env-var | a variable that a library bundled in the reference reads (the Bun runtime, the TypeScript watcher, the cloud and CI detection of a telemetry or colour library, a browser driver) |
| `BROWSER` | env-var | a variable of the operating system or the shell, which the reference reads as any program does |
| `BUILDKITE` | env-var | a variable that a library bundled in the reference reads (the Bun runtime, the TypeScript watcher, the cloud and CI detection of a telemetry or colour library, a browser driver) |
| `BUN_CHROME_PATH` | env-var | a variable that a library bundled in the reference reads (the Bun runtime, the TypeScript watcher, the cloud and CI detection of a telemetry or colour library, a browser driver) |
| `BUN_CRASH_REPORT_URL` | env-var | a variable that a library bundled in the reference reads (the Bun runtime, the TypeScript watcher, the cloud and CI detection of a telemetry or colour library, a browser driver) |
| `BUN_ENV` | env-var | a variable that a library bundled in the reference reads (the Bun runtime, the TypeScript watcher, the cloud and CI detection of a telemetry or colour library, a browser driver) |
| `BUN_OPTIONS` | env-var | a variable that a library bundled in the reference reads (the Bun runtime, the TypeScript watcher, the cloud and CI detection of a telemetry or colour library, a browser driver) |
| `C` | env-var | a false hit of the process.env search: the start of `process.env.ComSpec`, cut at the first lower-case letter |
| `CACERT_UPDATES` | env-var | a variable of another program (git, the GitHub CLI, SSH, Node.js, a package tool or a certificate bundle), which the reference reads or passes on to that program |
| `CARGO_HTTP_CAINFO` | env-var | a variable of another program (git, the GitHub CLI, SSH, Node.js, a package tool or a certificate bundle), which the reference reads or passes on to that program |
| `CDPATH` | env-var | a variable of the operating system or the shell, which the reference reads as any program does |
| `CIRCLECI` | env-var | a variable that a library bundled in the reference reads (the Bun runtime, the TypeScript watcher, the cloud and CI detection of a telemetry or colour library, a browser driver) |
| `CLAUDE_CODE_BENCH_LIVE_COUNTS` | env-var | a variable of the reference's own tests or benchmarks |
| `CLAUDE_CODE_OVERRIDE_DATE` | env-var | a variable of the reference's own tests or benchmarks |
| `CLOUD_RUN_JOB` | env-var | a variable that a library bundled in the reference reads (the Bun runtime, the TypeScript watcher, the cloud and CI detection of a telemetry or colour library, a browser driver) |
| `COMPUTERNAME` | env-var | a variable of the operating system or the shell, which the reference reads as any program does |
| `COMSPEC` | env-var | a variable of the operating system or the shell, which the reference reads as any program does |
| `CONTAINER_SANDBOX_MOUNT_POINT` | env-var | a variable of the operating system or the shell, which the reference reads as any program does |
| `COREPACK_ENABLE_AUTO_PIN` | env-var | a variable of another program (git, the GitHub CLI, SSH, Node.js, a package tool or a certificate bundle), which the reference reads or passes on to that program |
| `CURL_CA_BUNDLE` | env-var | a variable of another program (git, the GitHub CLI, SSH, Node.js, a package tool or a certificate bundle), which the reference reads or passes on to that program |
| `DEBUG_AUTH` | env-var | a variable that a library bundled in the reference reads (the Bun runtime, the TypeScript watcher, the cloud and CI detection of a telemetry or colour library, a browser driver) |
| `DENO_CERT` | env-var | a variable of another program (git, the GitHub CLI, SSH, Node.js, a package tool or a certificate bundle), which the reference reads or passes on to that program |
| `DPKG_ADMINDIR` | env-var | a variable of another program (git, the GitHub CLI, SSH, Node.js, a package tool or a certificate bundle), which the reference reads or passes on to that program |
| `DPKG_MAINTSCRIPT_PACKAGE` | env-var | a variable of another program (git, the GitHub CLI, SSH, Node.js, a package tool or a certificate bundle), which the reference reads or passes on to that program |
| `DPKG_ROOT` | env-var | a variable of another program (git, the GitHub CLI, SSH, Node.js, a package tool or a certificate bundle), which the reference reads or passes on to that program |
| `DS_CHROMIUM_PATH` | env-var | a variable that a library bundled in the reference reads (the Bun runtime, the TypeScript watcher, the cloud and CI detection of a telemetry or colour library, a browser driver) |
| `FUNCTION_NAME` | env-var | a variable that a library bundled in the reference reads (the Bun runtime, the TypeScript watcher, the cloud and CI detection of a telemetry or colour library, a browser driver) |
| `FUNCTION_TARGET` | env-var | a variable that a library bundled in the reference reads (the Bun runtime, the TypeScript watcher, the cloud and CI detection of a telemetry or colour library, a browser driver) |
| `GAE_MODULE_NAME` | env-var | a variable that a library bundled in the reference reads (the Bun runtime, the TypeScript watcher, the cloud and CI detection of a telemetry or colour library, a browser driver) |
| `GAE_SERVICE` | env-var | a variable that a library bundled in the reference reads (the Bun runtime, the TypeScript watcher, the cloud and CI detection of a telemetry or colour library, a browser driver) |
| `GCE_METADATA_HOST` | env-var | a variable that a library bundled in the reference reads (the Bun runtime, the TypeScript watcher, the cloud and CI detection of a telemetry or colour library, a browser driver) |
| `GCE_METADATA_IP` | env-var | a variable that a library bundled in the reference reads (the Bun runtime, the TypeScript watcher, the cloud and CI detection of a telemetry or colour library, a browser driver) |
| `GCM_INTERACTIVE` | env-var | a variable of another program (git, the GitHub CLI, SSH, Node.js, a package tool or a certificate bundle), which the reference reads or passes on to that program |
| `GH_CONFIG_DIR` | env-var | a variable of another program (git, the GitHub CLI, SSH, Node.js, a package tool or a certificate bundle), which the reference reads or passes on to that program |
| `GH_ENTERPRISE_TOKEN` | env-var | a variable of another program (git, the GitHub CLI, SSH, Node.js, a package tool or a certificate bundle), which the reference reads or passes on to that program |
| `GH_HOST` | env-var | a variable of another program (git, the GitHub CLI, SSH, Node.js, a package tool or a certificate bundle), which the reference reads or passes on to that program |
| `GH_REPO` | env-var | a variable of another program (git, the GitHub CLI, SSH, Node.js, a package tool or a certificate bundle), which the reference reads or passes on to that program |
| `GH_TOKEN` | env-var | a variable of another program (git, the GitHub CLI, SSH, Node.js, a package tool or a certificate bundle), which the reference reads or passes on to that program |
| `GIT_ASKPASS` | env-var | a variable of another program (git, the GitHub CLI, SSH, Node.js, a package tool or a certificate bundle), which the reference reads or passes on to that program |
| `GIT_CEILING_DIRECTORIES` | env-var | a variable of another program (git, the GitHub CLI, SSH, Node.js, a package tool or a certificate bundle), which the reference reads or passes on to that program |
| `GIT_CONFIG_COUNT` | env-var | a variable of another program (git, the GitHub CLI, SSH, Node.js, a package tool or a certificate bundle), which the reference reads or passes on to that program |
| `GIT_CONFIG_GLOBAL` | env-var | a variable of another program (git, the GitHub CLI, SSH, Node.js, a package tool or a certificate bundle), which the reference reads or passes on to that program |
| `GIT_CONFIG_NOSYSTEM` | env-var | a variable of another program (git, the GitHub CLI, SSH, Node.js, a package tool or a certificate bundle), which the reference reads or passes on to that program |
| `GIT_CONFIG_SYSTEM` | env-var | a variable of another program (git, the GitHub CLI, SSH, Node.js, a package tool or a certificate bundle), which the reference reads or passes on to that program |
| `GIT_DIR` | env-var | a variable of another program (git, the GitHub CLI, SSH, Node.js, a package tool or a certificate bundle), which the reference reads or passes on to that program |
| `GIT_DISCOVERY_ACROSS_FILESYSTEM` | env-var | a variable of another program (git, the GitHub CLI, SSH, Node.js, a package tool or a certificate bundle), which the reference reads or passes on to that program |
| `GIT_HTTP_PROXY_AUTHMETHOD` | env-var | a variable of another program (git, the GitHub CLI, SSH, Node.js, a package tool or a certificate bundle), which the reference reads or passes on to that program |
| `GIT_SSH_COMMAND` | env-var | a variable of another program (git, the GitHub CLI, SSH, Node.js, a package tool or a certificate bundle), which the reference reads or passes on to that program |
| `GIT_SSL_CAINFO` | env-var | a variable of another program (git, the GitHub CLI, SSH, Node.js, a package tool or a certificate bundle), which the reference reads or passes on to that program |
| `GIT_SSL_CAPATH` | env-var | a variable of another program (git, the GitHub CLI, SSH, Node.js, a package tool or a certificate bundle), which the reference reads or passes on to that program |
| `GIT_TERMINAL_PROMPT` | env-var | a variable of another program (git, the GitHub CLI, SSH, Node.js, a package tool or a certificate bundle), which the reference reads or passes on to that program |
| `GITHUB_ENTERPRISE_TOKEN` | env-var | a variable of another program (git, the GitHub CLI, SSH, Node.js, a package tool or a certificate bundle), which the reference reads or passes on to that program |
| `GITHUB_TOKEN` | env-var | a variable of another program (git, the GitHub CLI, SSH, Node.js, a package tool or a certificate bundle), which the reference reads or passes on to that program |
| `GITLAB_CI` | env-var | a variable that a library bundled in the reference reads (the Bun runtime, the TypeScript watcher, the cloud and CI detection of a telemetry or colour library, a browser driver) |
| `GOMAXPROCS` | env-var | a variable of another program (git, the GitHub CLI, SSH, Node.js, a package tool or a certificate bundle), which the reference reads or passes on to that program |
| `GRPC_DEFAULT_SSL_ROOTS_FILE_PATH` | env-var | a variable of another program (git, the GitHub CLI, SSH, Node.js, a package tool or a certificate bundle), which the reference reads or passes on to that program |
| `HEX_CACERTS_PATH` | env-var | a variable of another program (git, the GitHub CLI, SSH, Node.js, a package tool or a certificate bundle), which the reference reads or passes on to that program |
| `HISTFILE` | env-var | a variable of the operating system or the shell, which the reference reads as any program does |
| `HOME` | env-var | a variable of the operating system or the shell, which the reference reads as any program does |
| `HOMEDRIVE` | env-var | a variable of the operating system or the shell, which the reference reads as any program does |
| `HOMEPATH` | env-var | a variable of the operating system or the shell, which the reference reads as any program does |
| `HOMESHARE` | env-var | a variable of the operating system or the shell, which the reference reads as any program does |
| `HTTPLIB2_CA_CERTS` | env-var | a variable of another program (git, the GitHub CLI, SSH, Node.js, a package tool or a certificate bundle), which the reference reads or passes on to that program |
| `HUB_CONFIG` | env-var | a variable of another program (git, the GitHub CLI, SSH, Node.js, a package tool or a certificate bundle), which the reference reads or passes on to that program |
| `JAVA_HOME` | env-var | a variable of another program (git, the GitHub CLI, SSH, Node.js, a package tool or a certificate bundle), which the reference reads or passes on to that program |
| `JAVA_TOOL_OPTIONS` | env-var | a variable of another program (git, the GitHub CLI, SSH, Node.js, a package tool or a certificate bundle), which the reference reads or passes on to that program |
| `JOURNAL_STREAM` | env-var | a variable of the operating system or the shell, which the reference reads as any program does |
| `K_CONFIGURATION` | env-var | a variable that a library bundled in the reference reads (the Bun runtime, the TypeScript watcher, the cloud and CI detection of a telemetry or colour library, a browser driver) |
| `K_SERVICE` | env-var | a variable that a library bundled in the reference reads (the Bun runtime, the TypeScript watcher, the cloud and CI detection of a telemetry or colour library, a browser driver) |
| `KUBERNETES_SERVICE_HOST` | env-var | a variable that a library bundled in the reference reads (the Bun runtime, the TypeScript watcher, the cloud and CI detection of a telemetry or colour library, a browser driver) |
| `LANG` | env-var | a variable of the operating system or the shell, which the reference reads as any program does |
| `LC_ALL` | env-var | a variable of the operating system or the shell, which the reference reads as any program does |
| `LC_TIME` | env-var | a variable of the operating system or the shell, which the reference reads as any program does |
| `LOCALAPPDATA` | env-var | a variable of the operating system or the shell, which the reference reads as any program does |
| `METADATA_SERVER_DETECTION` | env-var | a variable that a library bundled in the reference reads (the Bun runtime, the TypeScript watcher, the cloud and CI detection of a telemetry or colour library, a browser driver) |
| `MSYSTEM` | env-var | a variable of the operating system or the shell, which the reference reads as any program does |
| `N` | env-var | a false hit of the process.env search: the start of `process.env.NoDefaultCurrentDirectoryInExePath`, cut at the first lower-case letter |
| `NIX_SSL_CERT_FILE` | env-var | a variable of another program (git, the GitHub CLI, SSH, Node.js, a package tool or a certificate bundle), which the reference reads or passes on to that program |
| `NODE_DEBUG` | env-var | a variable that a library bundled in the reference reads (the Bun runtime, the TypeScript watcher, the cloud and CI detection of a telemetry or colour library, a browser driver) |
| `NODE_ENV` | env-var | a variable of another program (git, the GitHub CLI, SSH, Node.js, a package tool or a certificate bundle), which the reference reads or passes on to that program |
| `NODE_INSPECTOR_IPC` | env-var | a variable that a library bundled in the reference reads (the Bun runtime, the TypeScript watcher, the cloud and CI detection of a telemetry or colour library, a browser driver) |
| `NODE_OPTIONS` | env-var | a variable of another program (git, the GitHub CLI, SSH, Node.js, a package tool or a certificate bundle), which the reference reads or passes on to that program |
| `NODE_PATH` | env-var | a variable of another program (git, the GitHub CLI, SSH, Node.js, a package tool or a certificate bundle), which the reference reads or passes on to that program |
| `NPM_CONFIG_GLOBALCONFIG` | env-var | a variable of another program (git, the GitHub CLI, SSH, Node.js, a package tool or a certificate bundle), which the reference reads or passes on to that program |
| `P` | env-var | a false hit of the process.env search: the start of `process.env.ProgramFiles`, cut at the first lower-case letter |
| `P4PORT` | env-var | a variable of another program (git, the GitHub CLI, SSH, Node.js, a package tool or a certificate bundle), which the reference reads or passes on to that program |
| `PATH` | env-var | a variable of the operating system or the shell, which the reference reads as any program does |
| `PATHEXT` | env-var | a variable of the operating system or the shell, which the reference reads as any program does |
| `PID` | env-var | a variable of the operating system or the shell, which the reference reads as any program does |
| `PIP_CERT` | env-var | a variable of another program (git, the GitHub CLI, SSH, Node.js, a package tool or a certificate bundle), which the reference reads or passes on to that program |
| `PLAYWRIGHT_BROWSERS_PATH` | env-var | a variable that a library bundled in the reference reads (the Bun runtime, the TypeScript watcher, the cloud and CI detection of a telemetry or colour library, a browser driver) |
| `PREFIX` | env-var | a variable of the operating system or the shell, which the reference reads as any program does |
| `PROCESSOR_IDENTIFIER` | env-var | a variable of the operating system or the shell, which the reference reads as any program does |
| `PROGRAMDATA` | env-var | a variable of the operating system or the shell, which the reference reads as any program does |
| `PROGRAMFILES` | env-var | a variable of the operating system or the shell, which the reference reads as any program does |
| `PWD` | env-var | a variable of the operating system or the shell, which the reference reads as any program does |
| `REQUESTS_CA_BUNDLE` | env-var | a variable of another program (git, the GitHub CLI, SSH, Node.js, a package tool or a certificate bundle), which the reference reads or passes on to that program |
| `S` | env-var | a false hit of the process.env search: the start of `process.env.SystemRoot`, cut at the first lower-case letter |
| `SESSIONNAME` | env-var | a variable of the operating system or the shell, which the reference reads as any program does |
| `SHELL` | env-var | a variable of the operating system or the shell, which the reference reads as any program does |
| `SRT_DEBUG` | env-var | a variable that a library bundled in the reference reads (the Bun runtime, the TypeScript watcher, the cloud and CI detection of a telemetry or colour library, a browser driver) |
| `SSH_AUTH_SOCK` | env-var | a variable of another program (git, the GitHub CLI, SSH, Node.js, a package tool or a certificate bundle), which the reference reads or passes on to that program |
| `SSH_CLIENT` | env-var | a variable of the operating system or the shell, which the reference reads as any program does |
| `SSH_CONNECTION` | env-var | a variable of the operating system or the shell, which the reference reads as any program does |
| `SSH_TTY` | env-var | a variable of the operating system or the shell, which the reference reads as any program does |
| `SUDO_GID` | env-var | a variable of the operating system or the shell, which the reference reads as any program does |
| `SUDO_UID` | env-var | a variable of the operating system or the shell, which the reference reads as any program does |
| `SUDO_USER` | env-var | a variable of the operating system or the shell, which the reference reads as any program does |
| `SWE_BENCH_INSTANCE_ID` | env-var | a variable of the reference's own tests or benchmarks |
| `SWE_BENCH_RUN_ID` | env-var | a variable of the reference's own tests or benchmarks |
| `SWE_BENCH_TASK_ID` | env-var | a variable of the reference's own tests or benchmarks |
| `SYSTEMROOT` | env-var | a variable of the operating system or the shell, which the reference reads as any program does |
| `TERMUX_VERSION` | env-var | a variable of the operating system or the shell, which the reference reads as any program does |
| `TRACEPARENT` | env-var | a variable of another program (git, the GitHub CLI, SSH, Node.js, a package tool or a certificate bundle), which the reference reads or passes on to that program |
| `TRACESTATE` | env-var | a variable of another program (git, the GitHub CLI, SSH, Node.js, a package tool or a certificate bundle), which the reference reads or passes on to that program |
| `TSC_NONPOLLING_WATCHER` | env-var | a variable that a library bundled in the reference reads (the Bun runtime, the TypeScript watcher, the cloud and CI detection of a telemetry or colour library, a browser driver) |
| `TSC_WATCHDIRECTORY` | env-var | a variable that a library bundled in the reference reads (the Bun runtime, the TypeScript watcher, the cloud and CI detection of a telemetry or colour library, a browser driver) |
| `TSC_WATCHFILE` | env-var | a variable that a library bundled in the reference reads (the Bun runtime, the TypeScript watcher, the cloud and CI detection of a telemetry or colour library, a browser driver) |
| `TZ` | env-var | a variable of the operating system or the shell, which the reference reads as any program does |
| `USER` | env-var | a variable of the operating system or the shell, which the reference reads as any program does |
| `USERNAME` | env-var | a variable of the operating system or the shell, which the reference reads as any program does |
| `USERPROFILE` | env-var | a variable of the operating system or the shell, which the reference reads as any program does |
| `UV_THREADPOOL_SIZE` | env-var | a variable of another program (git, the GitHub CLI, SSH, Node.js, a package tool or a certificate bundle), which the reference reads or passes on to that program |
| `V` | env-var | a false hit of the process.env search: the start of `process.env.VisualStudioVersion`, cut at the first lower-case letter |
| `VSCODE_INSPECTOR_OPTIONS` | env-var | a variable that a library bundled in the reference reads (the Bun runtime, the TypeScript watcher, the cloud and CI detection of a telemetry or colour library, a browser driver) |
| `WEBSITE_SITE_NAME` | env-var | a variable that a library bundled in the reference reads (the Bun runtime, the TypeScript watcher, the cloud and CI detection of a telemetry or colour library, a browser driver) |
| `WEBSITE_SKU` | env-var | a variable that a library bundled in the reference reads (the Bun runtime, the TypeScript watcher, the cloud and CI detection of a telemetry or colour library, a browser driver) |
| `WSL_DISTRO_NAME` | env-var | a variable of the operating system or the shell, which the reference reads as any program does |
| `WSL_INTEROP` | env-var | a variable of the operating system or the shell, which the reference reads as any program does |
| `XDG_CACHE_HOME` | env-var | a variable of the operating system or the shell, which the reference reads as any program does |
| `XDG_CONFIG_HOME` | env-var | a variable of the operating system or the shell, which the reference reads as any program does |
| `XDG_DATA_HOME` | env-var | a variable of the operating system or the shell, which the reference reads as any program does |
| `XDG_RUNTIME_DIR` | env-var | a variable of the operating system or the shell, which the reference reads as any program does |
| `XDG_STATE_HOME` | env-var | a variable of the operating system or the shell, which the reference reads as any program does |
| `ZDOTDIR` | env-var | a variable of the operating system or the shell, which the reference reads as any program does |
