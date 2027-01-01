<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/brand/wordmark-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="assets/brand/wordmark-light.svg">
  <img src="assets/brand/wordmark-light.svg" alt="Ryuzi" width="480">
</picture>

Ryuzi is a coding agent for your terminal. It reads and changes files, runs commands and answers questions in the folder you start it in, with a Model from the Provider you choose. It is one executable, written in Rust.

> [!IMPORTANT]
> This is version 0.1.0 of a rewrite, and no release of it exists yet. The [releases](https://github.com/alfin-efendy/ryuzi/releases) up to v0.9.1 and the npm package `ryuzi` are the earlier product, a different program. To try this one, build it from source.

## What it does

- An interactive shell, and a print mode (`-p`) for scripts that answers as text, JSON or a JSON stream.
- Sessions that you can continue or resume by name and, on Windows, run in the background.
- Permission rules and modes that decide which Actions need your approval.
- Sub-agents, workflows and a Git worktree for each Session that wants one.
- MCP servers, plugins, skills and hooks.
- Project instructions from `AGENTS.md`.

`ryuzi --help` lists every command and option.

## Build and install

You need Git, Make, CMake and Rust through [rustup](https://rustup.rs), which picks the version named in `rust-toolchain.toml`. Each system needs a little more:

| System | Also needed |
|---|---|
| macOS | The Xcode command line tools |
| Linux | clang and libclang, Ninja or Make, Go, Perl, libssl-dev, pkg-config and binutils |
| Windows | Visual Studio with the C++ tools, LLVM and PowerShell 7 |

```bash
git clone https://github.com/alfin-efendy/ryuzi.git
cd ryuzi
make install
```

This puts `ryuzi` in Cargo's bin folder, which must be on your `PATH`. `make uninstall` removes it.

## First Session

Start `ryuzi` in your project. `/connect` signs in to a Provider and `/model` chooses a Model.

For a script, take the key from the environment and name the Provider with the Model:

```bash
export ANTHROPIC_API_KEY=<your key>
ryuzi --model anthropic::claude-sonnet-5-6 -p "Explain what this project does"
```

`ryuzi doctor` checks the installation.

## Providers

| Provider | How you get access |
|---|---|
| Anthropic | API key (`ANTHROPIC_API_KEY`) or Claude subscription |
| OpenAI | API key (`OPENAI_API_KEY`) or ChatGPT subscription |
| Antigravity | Google account with an Antigravity subscription |
| OpenCode Free | No account |
| OpenCode Go | OpenCode account or API key |

Ryuzi sends your prompts and project instructions, and the files and command output that the Model asks for, to the Provider you choose. A web search asks you first, and sends its query to [Exa](https://exa.ai).

It saves a sign-in encrypted for your user, with DPAPI on Windows and the Keychain on macOS. On Linux it cannot save one yet. What works there is an Anthropic or OpenAI key from the environment, and OpenCode Free.

> [!WARNING]
> **Subscriptions.** Signing in with a subscription uses the sign-in of the Provider's own app. The Provider's terms may not allow that in another program: your account could be restricted, or the use billed on top of your plan. For Anthropic and OpenAI an API key avoids this, and the Provider bills what you use.
>
> **OpenCode Free.** This service answers only OpenCode's own app, so Ryuzi presents itself as that app. OpenCode's terms may not allow it, and it can stop working at any time.

## Contributing and security

[CONTRIBUTING.md](CONTRIBUTING.md) explains how to build, test and find your way in the code. [GLOSSARY.md](GLOSSARY.md) defines the terms, and [docs/adr/](docs/adr/) records the decisions.

Report a vulnerability [privately](https://github.com/alfin-efendy/ryuzi/security/advisories/new), not in a public issue.

## License

[MIT](LICENSE). Code from other projects keeps its own license. [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) holds the notices for code that Ryuzi's sources contain or adapt.

Ryuzi is an independent project. Anthropic, OpenAI, Google and OpenCode neither make nor endorse it.
