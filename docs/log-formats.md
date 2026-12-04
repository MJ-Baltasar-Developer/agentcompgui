# Validated log formats (Task 4)

Status of this document: **it overrides spec section 5** wherever they differ. Everything here was checked on one machine on 2026-12-02 with the dev tool `cargo run --bin inspect -- <path>`. Observations are aggregate only ("held on N of N rows"); no prompt text, titles or ids are recorded here.

Legend: **CONFIRMED** = checked on real data and held on every row/line checked. **UNVERIFIED** = could not be checked; the app must show a warning, not a number presented as fact.

Sample size, honestly: Antigravity IDE = **1 conversation** (73 generations, 3 user prompts). Antigravity CLI = **1 conversation, empty** (0 steps, 0 generations). Claude Code = **1 project directory, 50 session files, 27 subagent files, about 39.9k lines**. Task 5/6 must keep their sanity checks: a format validated on one IDE conversation can still drift.

## 1. Antigravity IDE (`~/.gemini/antigravity/conversations/<id>.db`)

Layout CONFIRMED. Tables: `steps`, `gen_metadata`, `executor_metadata`, `parent_references`, `trajectory_metadata_blob`, `trajectory_meta`, `battle_mode_infos`. In the sample only `steps`, `gen_metadata`, `trajectory_meta`, `trajectory_metadata_blob` and `executor_metadata` had rows. No `-wal`/`-shm` file existed when the copy was made, so reading a copy **with a live WAL is UNVERIFIED** (Task 5 test `reads_from_copy_with_wal` must build its own fixture).

### 1.1 `steps`
`step_type` histogram of the sample: 14 (user input) x3, 15 (model generation) x73, 101 x7 (meaning not determined, not needed), 132 (tool) x96. Sum = 179 = `conversation_summaries.step_count`.

| Finding | Status |
|---|---|
| `step_type 14` = one row per user prompt | CONFIRMED (3 of 3 matched the 3 prompts shown in the transcript and in the search index) |
| Prompt text = `step_payload` field path **`19.2`** (UTF-8 string). It is byte-identical to the text in `conversation_summaries.db` -> `conversations_fts.user_body` (3 of 3). `19.3` is the same text plus 2 extra characters (a wrapped variant); do not use it. | CONFIRMED |
| Use the step 14 payload for prompt text; `user_body` is a valid cross-check only (it is chunked and keeps per-prompt byte offsets, more work for no gain). | decision |
| The step 14 payload is a protobuf whose top-level field 19 is about 1.5-3 KB of nested context (tool lists etc.); only `19.2` matters. | CONFIRMED |

### 1.2 `gen_metadata` (one protobuf per generation)
73 rows, 73 decoded by `protobuf::walk`. Paths (all under the top-level message `1`):

| Path | Meaning | Evidence |
|---|---|---|
| `1.4.2` | **fresh (uncached) input tokens** | equals transcript `input_tokens` on 73 of 73 generations |
| `1.4.5` | **cached input tokens** | equals transcript `cache_read_tokens` on every row where present. **Field is ABSENT (not 0) on 3 of 73 rows** (first generation and two cache-miss generations). Readers must treat a missing `1.4.5` as 0. This is the only field that was ever absent. |
| `1.4.3` | output tokens (thinking + visible) | equals transcript `output_tokens` on 73 of 73 |
| `1.4.9` | thinking tokens | present 73 of 73 |
| `1.4.10` | visible answer tokens | present 73 of 73 |
| `1.4.3 == 1.4.9 + 1.4.10` | | held on **73 of 73** |
| `1.9.10.1` | context used, as reported by the app | present 73 of 73. It is **not** derivable from the input fields: `ctx - (1.4.2 + 1.4.5)` ranged from -1640 to +5640 (negative on 3 of 73 rows). Treat as its own number, use the largest per prompt. |
| `1.9.10.4` | context window | constant **512000** on 73 of 73, for both the Carbon and the Neon generation |
| `1.19` | model id (`gemini-4-carbon` x72, `gemini-4-neon` x1) | present 73 of 73 |
| `1.21` | **display name including effort**, e.g. `Gemini 4 Neon (Medium)` | present 73 of 73; always agreed with `1.19` (carbon <-> "Carbon (Medium)", neon <-> "Neon (Medium)") |
| `1.4.1` | **model enum number**, `1000 + N` where the `1.20` entry `model_enum` is `MODEL_PLACEHOLDER_M<N>` (1437 <-> M437 = Carbon, 1466 <-> M466 = Neon) | agreed on 73 of 73. Not needed for numbers; useful only as a fallback id. |
| `1.20` | repeated key/value entries, decoded with `get_map(fields, "1.20")` | present 73 of 73 |
| `1.20` key `last_step_index` | step index this generation answers | present 73 of 73, strictly increasing |
| other `1.20` keys | `trajectory_id`, `cascade_id`, `root_cascade_id`, `request_id`, `model_enum`, `used_claude`, `used_claude_conservative`, `used_non_gemini_model`, `trajectory_source` (map **order varies per row**; always look keys up by name) | CONFIRMED |

Differences from spec 5.2: (a) `1.4.5` can be absent; (b) `1.9.10.1` is not "input + cached + overhead"; (c) `1.21` is new and carries the effort; (d) `1.4.1` is a model enum, not a token count.

**Generation -> prompt mapping.** `last_step_index + 1` is the generation's own `step_type 15` row on 73 of 73 generations. Assign a generation to the latest `step_type 14` row with `idx <= last_step_index` (sample: user steps at idx 0, 171, 177; `last_step_index` values 0..168 map to prompt 1, 171-175 to prompt 2, 177 to prompt 3; the mapping is consistent with the 73 generations). Generations before the first step 14 must not occur; if one does, count it as a warning.

**The model can change inside one conversation.** The sample has 72 Carbon generations and then 1 Neon generation (the user switched model for the last prompt). The model check must therefore be done **per prompt / per generation**, not once per conversation. A run is "Neon Medium" only if every generation's `1.19` contains `neon` and `1.21` contains `Medium`.

### 1.3 Effort level (Antigravity)
**Found.** Effort is part of the model variant, in three places:
1. `gen_metadata` `1.21`, display name `Gemini 4 <Name> (<Effort>)` (read this one);
2. the transcript file `~/.gemini/antigravity/brain/<conversation-id>/.system_generated/logs/transcript.jsonl`, field `model`, e.g. `gemini-4-neon-medium` (73 of 73 generation lines);
3. `antigravity_state.pbtxt` `last_selected_agent_model: MODEL_PLACEHOLDER_M466` is only the enum (no effort in it). It is the *currently selected* model, not a per-run record; useful only as a hint.
Other variants exist ("Gemini 4 Carbon (High)" is in the installed binary's model list), so the app should compare the parsed effort word, not assume Medium.

### 1.4 Second source: `brain/<id>/.system_generated/logs/transcript.jsonl` (cross-check, optional)
One JSON object per step: `step_index`, `source`, `type` (`USER_INPUT`, `PLANNER_RESPONSE`, `GENERIC`, `SYSTEM_MESSAGE`), `status`, `created_at`, plus on generation lines `model`, `input_tokens`, `cache_read_tokens`, `output_tokens`, `thinking`, `tool_calls`. For the sample, `(input_tokens, cache_read_tokens, output_tokens)` matched `(1.4.2, 1.4.5 or 0, 1.4.3)` of the generation whose own step is `step_index` on **73 of 73**. It also has `created_at` timestamps (useful, the SQLite `steps` columns were not checked for timestamps). It has no context size. Task 5 should read SQLite as the primary source (spec) and may use this file only as a cross-check; it is not required.

### 1.5 Other Antigravity facts
- `trajectory_meta.source`: IDE = **22** (`CORTEX_TRAJECTORY_SOURCE_VSCODE` in `1.20`), CLI = **17** (CLI conversation; summary `source` = `CORTEX_TRAJECTORY_SOURCE_CLI`). CONFIRMED on one of each.
- `conversation_summaries` (in `~/.gemini/antigravity/conversation_summaries.db`): `conversation_id`, `title`, `preview`, `step_count`, `last_modified_time`, `parent_conversation_id`, `nesting_depth`, `status`, `source`, `last_user_input_step_index` ... CONFIRMED. `parent_conversation_id` was empty and `nesting_depth` 0 for both rows, so **child/subagent conversations are UNVERIFIED** (no example exists). Task 5 should implement the parent link per spec but flag it as untested.
- IDE `step_count` and `last_user_input_step_index` match the steps table (179 and 177).
- Per-generation `last_step_index` and the step index in `transcript.jsonl` agree on the same convention.
- The 1.4.1/model enum values are placeholders (`MODEL_PLACEHOLDER_Mnnn`); do not hard-code the numbers.

## 2. Antigravity CLI (`~/.gemini/antigravity-cli/conversations/<id>.db`)
**UNVERIFIED.** The only CLI conversation on this machine has the same schema but **0 rows** in `steps` and `gen_metadata` (it was opened and closed without a prompt). There are no brain/transcript files for it either. `~/.gemini/antigravity-cli/history.jsonl` has one line with keys `display`, `timestamp`, `workspace`, `type` (not read further, not needed). Task 5 must treat the CLI as "same layout assumed", run all sanity checks, and show the "CLI format not verified" warning. A tester should send one prompt through the CLI and re-run `inspect` before relying on it. CLI version on this machine: 1.5.21 (`~/.gemini/bin/agy.version.json`).

## 3. Claude Code (`~/.claude/projects/<project-dir>/<session-id>.jsonl`)

Project directory names are the working directory with `/` replaced by `-`. A session file is `<session-id>.jsonl`; the same directory may contain `<session-id>/subagents/agent-<agentId>.jsonl` plus `agent-<agentId>.json` (metadata). 27 subagent `.jsonl` + 27 `.json` files found.

### 3.1 Line types and keys
`type` values seen: `assistant`, `user`, `attachment`, `system`, plus many bookkeeping types that must be **ignored** (`api-request`, `api-request-blob`, `api-request-shape`, `ai-title`, `last-prompt`, `queue-operation`, `file-history-snapshot`, `file-history-delta`, `session-owner`, `atis-latch`, `frame-link`, `tools-used`, `cost-state`, `mode`, ...). 0 unparsable lines in 39,909 (but a live session can end in a truncated line, handle it).

Assistant line (CONFIRMED on 10,496 of 10,496): `message.model`, `message.id`, `message.usage`, `timestamp`, `uuid`, `isSidechain`, `sessionId`, `version`, `requestId`, and top-level **`effort`** and **`perTurnEffort`**.

`message.usage` keys on every assistant line: `input_tokens`, `cache_creation_input_tokens`, `cache_read_input_tokens`, `output_tokens`. On 10,489 of 10,496 also `output_tokens_details.thinking_tokens`; the 7 lines without it are internal lines (5 have model `<synthetic>`). Missing `thinking_tokens` => treat as "not reported", not as a hard failure.
- **`output_tokens` includes thinking**: `thinking_tokens <= output_tokens` on 10,502 of 10,502 lines at a later re-check while the live session kept growing (the number is not a separate total; do not add it to output).

### 3.2 Duplicates (CONFIRMED)
5,676 assistant lines repeated an earlier `message.id` in the same file (one line per content block). **All 5,676 had byte-identical `usage`**; 0 differed. Deduplicate by `message.id` keeping the first. No `message.id` appeared in more than one file (0 of 5,202), so per-file dedup is sufficient, but a global set across a session's main + subagent files is also safe.

### 3.3 Sidechains and subagents (CONFIRMED; **differs from spec**)
- In the main session files **`isSidechain` was `false` on all 10,496 assistant lines**. Subagent traffic is **never inline**; it lives only in `<session-id>/subagents/agent-*.jsonl`, where `isSidechain` is `true` on all 761 assistant and 537 user lines.
- Subagent lines carry `agentId` and `sessionId` (the parent session). Subagent **user lines carry a `promptId` that matches a `promptId` of a user line in the parent session file (41 of 41, 0 unmatched)**. Use this to attribute a subagent's tokens to the parent prompt; the spec's fallback (by timestamp) is only needed when `promptId` is absent. Every assistant line in the sampled files had a `timestamp`.
- Subagents use their own models (sample: `claude-opus-5-5`, `claude-sonnet-5-5`, `claude-haiku-5-5`). Their context size is their own; do not feed it into the main prompt's context-used maximum (show subagent tokens as the separate segment).
- `agent-<id>.json` metadata keys: `agentType`, `model`, `description`, `spawnDepth`, `finished`, `requestShape`, ... (not needed for numbers).

### 3.4 What is a real prompt (CONFIRMED)
`user` lines fall into these groups (file totals: 5,713 user lines):
| Group | Count | Prompt? |
|---|---|---|
| `message.content` is an array containing a `tool_result` block | 4,542 | no |
| `isMeta: true` | 195 | no |
| text starts with `<task-notification>` | 78 | no |
| text starts with `[Request interrupted` | 20 | no |
| text starts with `<command-name>` (slash command echo) | 16 | no |
| text starts with `<local-command-stdout>` | 11 | no |
| `<local-command-caveat>` / `<system-reminder>` | meta lines | no |
| plain text (string or `text` block), not meta | 855 | **yes** |
| image-only content (no `text` block), not meta | 44 | **yes** (prompt with no text) |

Reliable marker: **`turnOrigin == "human"` with `isMeta` not true** is present on exactly the 899 real prompts (855 text + 44 image-only) and on nothing else. It matched the text heuristic exactly on the data here, but it is newer-looking metadata, so implement both: use `turnOrigin` if the key exists anywhere in the file, otherwise the text heuristic (not meta, no `tool_result`, text not starting with `<command-name>`, `<command-message>`, `<local-command-`, `<system-reminder>`, `<task-notification>`, `[Request interrupted`, `Caveat:`). Image-only prompts have no text to match against the library; they become "extra" prompts. `promptSource: "sdk"` appeared on 852 of the 855 text prompts; do not depend on it.
Real prompts and the `tool_result` lines that follow share the same `promptId`, so grouping by `promptId` is an alternative to counting prompt starts.
Interrupted prompts (`[Request interrupted ...]`) are not prompts, their replies belong to the preceding prompt.

### 3.5 Effort and model (Claude)
**Found.** Assistant lines carry `effort` (and `perTurnEffort`) with values `low|medium|high|xhigh|max` per the model catalog (`~/.claude/cache/model-catalog/*.json`, effort option ids for Opus 5.5). In the sample: `medium/medium` on 8,961 lines of `claude-opus-5-5`, `high/high` on 213 lines of the same model (so effort changes between turns, **check per prompt**, take the value on the assistant lines of that prompt), and a few lines with `perTurnEffort: null` or no `effort` (`<synthetic>`). `~/.claude/settings.json` has `effortLevel: medium` (the default setting, not a per-run record). Also `requestedModel` exists on assistant lines. The expected model check stays `message.model` contains `opus-5-5`; the sample has 9,174 Opus 5.5 lines but also `claude-fable-5-*`, `claude-sonnet-5-5` and `<synthetic>`, so a session can mix models.

### 3.6 Context window (Claude Opus 5.5)
`~/.claude/cache/model-catalog/*.json` -> `catalog.config.models[id == "claude-opus-5-5"].runtime.max_input_tokens` = **1000000** (the only claude-opus-5-5 entry; the same value for most other models). `~/.claude/settings.json` has `model: "opus[1m]"`, consistent with a 1M window. Source is a cache file written by Claude Code, not a per-session value. App default: **1000000, editable, shown as "from Claude Code's model catalog"**. If the file is missing, the app keeps its built-in default of 1000000 (the spec's 200000 fallback was dropped) (and the highest context seen in the sample is 669,533, which would break a 200000 window).

### 3.7 `cost-state` lines (new, optional cross-check)
66 lines of `type: "cost-state"` hold running session totals: `totalCostUSD`, `totalAPIDuration`, `totalDuration`, `startTime`, `modelUsage.<model>.{inputTokens, outputTokens, thinkingTokens, cacheReadInputTokens, cacheCreationInputTokens, costUSD}`. They are written a few times per session (2-3 lines); `totalCostUSD` never decreased between lines of a session. **The numbers do not equal the JSONL sums**: across 13 sessions, `modelUsage` for the main model was higher than the deduplicated JSONL sum, in input tokens by large factors (e.g. 3,754 vs 212), in cache_read by 0-30%, in output by 0-8%, and it lists an extra small model (`claude-haiku-5-5`) with no JSONL lines (hidden internal calls). Thinking tokens matched exactly in most sessions. Conclusion: **JSONL-derived totals under-count what Claude Code itself reports.** The app must say so next to the Claude "auto" numbers ("excludes background calls Claude Code does not log per message") and must not claim they equal `/cost`. Whether `cost-state` is exactly what `/cost` prints is UNVERIFIED.

### 3.8 Per-reply context
Context used per reply = `input_tokens + cache_creation_input_tokens + cache_read_input_tokens` (spec). Largest value seen in the sample 669,533. CONFIRMED as arithmetic on the logged fields; whether it equals `/context` output is UNVERIFIED.

## 4. Paste-fallback instructions (interactive UIs: UNVERIFIED, tester to confirm)
The builder cannot drive these screens. Wording for the in-app instructions, to be confirmed by the first real tester and then edited here:

**Claude Code** (CLI or VS Code panel): after each prompt, type `/context` and note the total tokens in use and the window size; type `/cost` (and `/usage` if it exists in your version) and note any token counts shown for the session. **Teams-account behaviour is unverified**: if `/cost` shows only money or "included in plan", use only `/context` and the session totals, and say so in the note. Paste exactly what the screen shows (running totals), do not do arithmetic.

**Antigravity** (IDE): look for a usage or context indicator in the conversation view/agent panel; the exact menu is unverified. If a panel shows input, output and context after a prompt, paste those. If nothing shows tokens, use "session totals only" and rely on the auto numbers, which are read from the local database. **CLI**: the installed `agy` binary contains the strings `/status`, "Remaining AI Credits" and "Set the reasoning effort" / "Effort set to %s" (so a `/status` screen and an effort selector exist), but what `/status` prints was not checked.

Because on-disk numbers exist for both agents, the paste form is a fallback and a cross-check, and every pasted number keeps the `pasted` badge.

## 5. Differences from the spec, summarised
1. Antigravity `1.4.5` can be absent (treat as 0). 2. `1.9.10.1` context is independent of input fields. 3. Effort IS available for Antigravity (`1.21`, transcript `model`) and for Claude (`effort`/`perTurnEffort` per assistant line); "effort: not checked" is only the fallback when absent. 4. Model can change within one Antigravity conversation: check per generation. 5. Claude subagent traffic is only in `subagents/agent-*.jsonl`, never inline; link by `promptId`. 6. Claude real-prompt detection: use `turnOrigin == "human"` plus the text heuristic. 7. Claude context window is 1,000,000 in the local catalog. 8. JSONL sums under-count `cost-state` totals. 9. Antigravity CLI is entirely unverified (empty sample). 10. Antigravity child conversations and WAL-mid-write reads are unverified.
