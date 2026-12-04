# AgentCompGUI

> **A learning project.** I built AgentCompGUI to learn how to take a desktop app close to production quality: tests, packaging and versioned releases. The subject was a question I was curious about: how do **Claude Code** and **Antigravity** differ when given the same tasks, in token use, cache reuse and context growth? It is not maintained as a product.

AgentCompGUI is a Linux desktop app (Rust + egui). It reads each agent's local logs on your computer, never sending anything over the network, and shows tokens, cache reuse and context growth per prompt side by side. It also has a short onboarding guide for developers who know one agent and are trying the other, with a Claude Code ↔ Antigravity translation table and four starter exercises (`onboarding-v1`).

## What I learned building it

- **Reading undocumented data.** Antigravity keeps its usage numbers in a protobuf blob inside a SQLite database. I worked out which fields hold input, cache, output and context tokens ([docs/log-formats.md](docs/log-formats.md)). Claude Code writes JSONL session logs, which were easier.
- **Keeping the core testable.** All parsing and analysis lives in `src/core` with no UI code, covered by 143 tests. The egui layer in `src/ui` only draws.
- **Matching prompts across two agents.** Each user prompt is matched to a step of a prompt set by normalized text or a 60-character prefix, and short follow-up nudges are folded into the step they follow.
- **Shipping.** A release script builds a `.deb` and a portable `.tar.gz` with an installer. Releases are tagged and published on gitworkshop.dev and GitHub.
- **Working with AI agents.** I built it with help from Claude Code and Antigravity, which was the point of the experiment. Reviewing their changes taught me as much as the code itself.

## Accepted models

- **Antigravity:** `Gemini 4 Neon` / `Gemini 4 Hydrogen` / `Gemini 4 Carbon` (plus any extra Google IDs configured in **Settings**)
- **Claude Code:** `Claude Opus 5.5` / `Claude Sonnet 5.5` / `Claude Haiku 5.5`

Runs on other models are flagged in the **Runs / Sessions** tab (not thrown away).

## Supported installs

| Agent | Install | Supported |
| --- | --- | --- |
| Antigravity | Desktop IDE (`~/.gemini/antigravity`) | Yes |
| Antigravity | CLI (`~/.gemini/antigravity-cli`) | Best effort, not verified |
| Claude Code | VS Code extension | Yes |
| Claude Code | CLI (`~/.claude/projects`) | Yes |
| Antigravity | Web app | No |
| Claude | claude.ai in the browser | No |

The web apps keep no logs on your computer, so they cannot be measured.

Recommended pairing: Antigravity IDE against the Claude Code VS Code extension.
Both are editor-based, so the comparison is fairer.

## Install from Release

Download the latest `.deb` or `.tar.gz` from **Releases** on GitHub, or from the Releases tab on [gitworkshop.dev](https://gitworkshop.dev/):

> **Note (Firefox / Blossom downloads):** Because `gitworkshop.dev` serves release files by their SHA-256 hash, your browser may save the file as `<sha256>.bin`. If that happens, rename it back to the `.deb` or `.tar.gz` filename shown on the release page (or use `curl -L -o <filename> <url>`).

### Debian / Ubuntu / Mint (`.deb`)

```bash
sudo apt install ./agentcompgui_0.0.5_amd64.deb
```

### Other Linux distros (`.tar.gz`, no `sudo` needed)

```bash
tar -xzf agentcompgui-0.0.5-linux-x86_64.tar.gz
cd agentcompgui-0.0.5-linux-x86_64
./install.sh
```

This installs `agentcompgui` to `~/.local/bin/` and adds a desktop launcher entry.

## Build and run

You need a Rust toolchain on Linux.

```
cargo build --release
./target/release/agentcompgui
```

The result is one binary: `target/release/agentcompgui`.

## How to test

Open the **How-To** tab in the app. It has the full steps:
which models to pick, how to start clean folders and conversations,
which prompts to paste, and how to import the runs.
The short version: run the same prompts in both agents, then import both
sessions in the **Runs / Sessions** tab.

## Tutorial: Comparing two separate sessions (and what happens with unrelated sessions)

### 1. Standard comparison (two separate sessions using a built-in prompt set)

In normal use, Antigravity and Claude Code always run in **two separate sessions** (each in its own folder and chat). To compare them:

1. Open the **Runs / Sessions** tab.
2. Select one **Antigravity** session on the left and one **Claude Code** session on the right.
3. Choose the **Prompt set** you ran (for example `slotbook-v1` or `onboarding-v1`) and click **＋ Create comparison**.

![Runs and Sessions tab showing two selected sessions](docs/images/01-runs-sessions.svg)

When both sessions used prompts from the selected prompt set, AgentCompGUI matches each prompt (by exact normalized text or 60-character prefix), attributes any follow-up nudges to the current step, and populates the **Analytics** tab (summary tiles, per-prompt table, 2D charts, and 3D bar chart).

### 2. What if the two sessions are completely unrelated?

You *can* still select any two unrelated sessions and click **＋ Create comparison**, **but auto-parsed token analytics will be empty** unless their prompts match a prompt set in `prompts.toml`:

- AgentCompGUI still reads each session's model ID and effort level.
- Because none of the user prompts match the selected prompt set, all token usage is dropped with the warning:
  `⚠ N prompt(s) did not match the prompt set; their usage is NOT included in any step total`
- In **Analytics**, the summary tiles show `not reported` for input/output/context and `Prompts: 0`, and the per-prompt table, 2D charts, and 3D chart are empty.

![Analytics tab showing unmatched prompt warning and empty charts](docs/images/02-unmatched-warning.svg)

### 3. Workarounds to get Analytics for unrelated or custom sessions

- **Option A — Compare session totals via Paste (no rebuild needed):**
  1. In **Runs / Sessions**, select your comparison (or click **New empty comparison (paste only)**).
  2. Under each agent, tick **Paste numbers instead** and **session totals only**.
  3. Enter **Input**, **Output**, and **Context used** for `Whole session`, then click **Use pasted numbers**. (Both Input and Output are needed to compute a total.)
  4. Optionally tick **I ran this on Medium** and **I ran this on &lt;required model&gt;** to clear the verification warnings.
  5. Open **Analytics** to see the `session total` row, tiles, and side-by-side bar chart.

  ![Session totals paste form and resulting Analytics chart](docs/images/03-session-totals-paste.svg)

- **Option B — Add a custom prompt set (for auto log parsing):**
  If the two separate sessions ran the *same* custom prompts (just not `slotbook-v1` or `onboarding-v1`), add a new `[[sets]]` block to [`prompts.toml`](prompts.toml) and rebuild (`cargo build --release`), since `prompts.toml` is compiled into the binary.

#### Where testers get `Input`, `Output`, and `Context used`

- **From inside the agent UI / commands:**
  - **Claude Code (CLI or VS Code):** Run `/context` for **Context used** (and window size), and `/cost` (or `/usage`) for **Input** and **Output** tokens. *(On Teams accounts where `/cost` only shows money or "included in plan", use `inspect` below.)*
  - **Antigravity (IDE or CLI):** Check the conversation/agent usage panel if shown (or `/status` in the `agy` CLI). If the UI does not show raw token counts, use `inspect` below.
- **From the local logs via `inspect` (no edits to logs):**
  - **Claude Code:** `cargo run --release --bin inspect -- /path/to/session.jsonl` prints per-prompt `input`, `cache_create`, `cache_read`, `output`, and `max_ctx`.
  - **Antigravity:** `cargo run --release --bin inspect -- /path/to/conversation.db` prints each `gen_metadata` row (`1.4.2(in)`, `1.4.5(cache)`, `1.4.3(out)`, `1.9.10.1(ctx)`).

## Where data is saved

Everything is saved under `~/.local/share/agentcompgui/`:

- `comparisons/*.json`: one file per comparison
- `settings.json`: your settings

Click **Settings** (top right, next to the tabs) to edit your tester name,
the Claude context window, the Google context window fallback and the extra
Google model ids you accepted. Remove an id there if you accepted it by mistake.

The app only reads the agents' logs. It never changes them.

## Sharing

- **Export JSON** and **Export CSV** (Runs tab) write your comparisons to a file you choose.
- **Import** reads a JSON file from another tester. Imported comparisons are marked "imported".
- The **All testers** view in the Analytics tab shows the mean over all comparisons, yours and imported.
  Each comparison counts once. The header shows "Comparisons: N (testers: T)", where T counts distinct
  tester names (all blank names together count as one "anonymous" tester).
- Importing the same file again replaces the earlier imported copy; it is not counted twice.

## Known limits

- The Antigravity log format was reverse-engineered. It is not documented by Google.
  It can change with any Antigravity update.
- The Antigravity CLI is best effort. It has not been checked with real prompts. The app shows a warning for it.
- Linux only.
- Claude numbers come from the session log. They leave out background calls
  that Claude Code does not log per message, so they can be lower than what Claude Code itself reports.
- The Claude context window defaults to 1,000,000 tokens. On the first run (no `settings.json` yet)
  the app uses the value from Claude Code's local model catalog (`~/.claude/cache/model-catalog`) if it finds one.
  After you save settings, the saved value in `settings.json` is used. You can edit it in **Settings**.
- The wording of the paste screens (what `/context`, `/cost` and the Antigravity panels show)
  is unverified. The paste form is a fallback and a cross-check.
- Every number has a badge: `auto` (read from logs) or `pasted` (typed by you).
  Anything not verified is shown with a ⚠.
- Pasted numbers carry no model or effort from a log. A pasted run keeps two ⚠ until you tick
  **"I ran this on Medium"** and **"I ran this on <target model>"** (Gemini 4 Neon or Claude Opus 5.5) in the Runs tab.
- A pasted row needs both an input-side number and output to have a total. A row with only one of them
  shows "not reported (partial)" in grey and is left out of the totals.
- If the effort changed during a session (for example Medium, then High), every non-Medium value is flagged.
- Claude Code's own session total comes from the last `cost-state` entry in the log. It may predate the
  last prompts and has not been checked against `/cost`.
- The Claude prompt count in the session list is an estimate (shown as "~N prompts").

## For developers

Environment variables:

- `AGENTCOMPGUI_TAB`: start on a tab. One of `runs`, `analytics`, `howto`. Default is Prompts.
- `AGENTCOMPGUI_ZOOM`: UI zoom factor, from 0.3 to 3.0.

Dev tool `inspect` (prints to the terminal only, never writes):

```
cargo run --release --bin inspect -- --list-sessions
```

This times both session scans on your real logs. It prints counts and milliseconds only.
Other uses: `inspect <conversation.db>` (Antigravity) and `inspect <session.jsonl>` (Claude).

Checks:

```
cargo test
cargo clippy --all-targets -- -D warnings
```

The log formats are written down in `docs/log-formats.md`.

## License

MIT. See [LICENSE](LICENSE).
