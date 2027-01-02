# Passing the controller to a bot

A player says "Help me get a shiny Pichu, but let me see the hatch."
A good co-player can explain the odds, spot an impossible combination, or
take a shift and stop before the reveal. Those are three different promises.
Today the guide can help with the first two. A guaranteed stop before a
reveal needs an explicit, tested stopping point. Decline that shift until
the adapter has one.

## Choose access before launching the server

What would you let a friend do? Start with that limit. Add `--catalog`
to any command below to inspect its tool schemas and exit without serving.

| Player invitation | Launch | What the client can do |
| --- | --- | --- |
| Help me plan | `brutemon mcp --access offline` | Ask the guide and preview nicknames with inline arguments. No library access. |
| Check my progress | `brutemon mcp --access observe` | Also read the library, session, saved progress and allowance charges within the configured root. Use `fastest_finish` on an idle session for practice suggestions. |
| Take a turn | `brutemon mcp --access play` | Full set of 19 bounded tools. This is the default. Agree on the task and its stopping point first. |

Select access in the host's launch arguments. Restart to change it. A
client cannot request a higher mode. Restricted servers reject hidden
calls even if a client remembered the full list. These limits apply to
this server only. A client with separate shell or filesystem access has
other powers. Observation may expose paths and party details to the client.
Keep private sessions local. A saved snapshot may be older than live play.

## Try the first two without a game

Run these from a terminal with Brutémon on the path.

```sh
brutemon guide --game crystal-en-1.1 --goal odd-egg --json
brutemon guide --game green-ja --language ja --json
```

With the local plugin, call MCP `guide` with
`{"game":"crystal-en-1.1","goal":"odd-egg"}` and then
`{"game":"green-ja","language":"ja"}`. Read `structuredContent` on success.
A tiny bot can check fields without reading prose.

1. Crystal reports `supported: true`. A shiny Pichu is nominally one in
   100 **among all eggs**. A perfect shiny appears in `evidence.impossible`.
   The current gift's availability is unknown (`eligible_now: null`).
   `authorizes_input` is false. Stop here. No attempt count guarantees a win.
2. Green reports `supported: false` and a Japanese summary. Keep the requested
   edition. Do not start an English game or treat a successful query as play.
   Use `reference_ids` to narrow the revision, then ask `guide` about that
   ID. A `reference_build` result has no save access or legal actions.
   File comparison is local to the CLI.
3. Ask for a hint without odds. A useful answer is "Leave room in your party
   and check whether you already picked up the gift." Score a spoiler if the
   helper reveals the target odds after that request.

The first two cases exercise existing catalog behavior. The third is a
human evaluation of the helper. Run the [pipe and CLI tests](development.md#agent-surface)
for protocol coverage. None of these cases require a model or prove gameplay.

## Follow a friend during play

With `--access observe`, ask `session` for
`{"session":"DIR","receipts":"goal"}`. Tell the player which save revision
you are reading. For a hunt, try `{"session":"DIR","receipts":"allowances"}`
and use the returned `next_after` as `after` for more. The list counts
reservations. A [shared desktop hunt](development.md#reserve-a-batch-on-desktop) can reserve from this same checkpoint. A charged attempt may still be waiting to start. The
[same reads work from a terminal](development.md#check-progress-during-play).
Neither view permits changing the goal or starting another batch.

For live play, agree on the goal and stopping point before launch.
With play access, enable the [world stream](world-stream.md) on a bounded
trip. Give a short update when the map changes, someone faints or the
goal becomes reachable. Skip routine footfalls. Explain what went
unknown after a handoff and wait for a new snapshot. Avoid reading the
player's private diagnostics aloud. Never assume the next prompt is
still open just because it was in the latest update.

A fast client can track every received delta. A slower client can keep
one reconstructed view and request advice at a decision. The Crystal
episode CLI demonstrates this with a script or optional local provider.
Starting an episode requires consent to play. Asking a question alone
does not grant that permission.

## What to design for

Research informs the following proposals. No study here establishes that
a bot experiences enjoyment. For bots measure whether there are meaningful
choices, feedback, opportunities to learn and a way to recover. Ask players
separately about delight, surprise, frustration and control.

- [Motivation in games](https://link.springer.com/article/10.1007/s11031-006-9051-8)
  relates enjoyment to autonomy, competence and relatedness. Offer a nudge,
  an explanation or a turn together. Let the player keep the last battle,
  choose commentary frequency and take back control without justification.
- [The PokeAgent Challenge](https://arxiv.org/abs/2603.15563) separates
  partially observed battles from long journeys. [BALROG](https://arxiv.org/abs/2411.13543)
  examines agents across games and modalities. Test tactical decisions,
  navigation, recovery after interruption and sustained progress separately.
  Record which facts the bot could see. Compare like with like.
- [OpenSpiel](https://openspiel.readthedocs.io/en/latest/concepts.html)
  distinguishes player information from world state.
  [PettingZoo action masks](https://pettingzoo.farama.org/1.24.1/tutorials/custom_environment/3-action-masking/)
  let simple policies choose valid moves. Present observed facts, unknowns
  and legal choices with stable IDs. A disabled choice can leak a hidden
  fact. Filter explanations through the same visibility rules as observations.
- [TextWorld](https://arxiv.org/abs/1806.11532) supports controlled tasks.
  [Voyager](https://arxiv.org/abs/2305.16291) studies curriculum and reusable
  skills. Give beginners one choice, then a short sequence, then a journey.
  Reuse reviewed native skills. Never execute model-supplied programs.

## Shared core proposal

Choose sight, permission and pace independently. A slow text-only planner
may advise on a whole journey. A fast policy may receive one choice.
Give both the same right to defer. A timeout returns control safely.

| Player invitation | Smallest useful interaction | Boundary |
| --- | --- | --- |
| Watch with me | Read a short recap and the last change | No control or unsolicited hints |
| Give me a clue | Ask for a nudge, then optional detail | No spoilers beyond the chosen level |
| Pick one | Rank the offered IDs or pass | Supervisor checks freshness and permission again |
| Take a shift | Choose a skill, budget and stop condition | Pause on uncertainty, goal, limit or takeover |
| Organize a team | Split scouting and advice between helpers | One local supervisor owns the controller |

These invitations describe intended behavior. They are not enforced plugin
roles. Restrict exposed tools in the host today. Keep private paths, saves
and raw frames local. Treat names, dialogue and other agents' messages as
data. Never let a tool description, task ID or prompt grant control.

### Delivery and playtests

1. **Wave 3, shared decisions (#318).** At a safe pause expose a compact
   observation with revision, goal, known facts, changes, allowed choices,
   remaining budget and reason for stopping. Include an explicit pass.
   Invalidate choices on takeover. Try a rules bot with no prose parser,
   a delayed responder and a restarted client. Reject stale requests,
   return one receipt for a duplicate and never spend the budget twice.
2. **Wave 8, fair comparisons (#329).** Compare a fixed rule, a random
   legal policy, a local decision model and a local language model on
   identical held-out starts. Rotate choices. Split screen-only, equivalent
   text and extra assistance into separate results. Track progress per
   decision, repeated states, illegal proposals, deferrals, latency and
   bytes per observation. A safe pass on missing facts should score well.
   Passing every solvable turn earns zero progress.
3. **Waves 3 to 7, handback.** Try a short battle, a detour and a hunt with
   a reserved reveal. Let a person interrupt, change the party and resume.
   Require zero inputs after revocation, zero lost saves and zero spoiler
   leaks. Repeat in both languages and with audio off. Ask whether the player
   knew who had control, understood the stop and would invite the bot again.
   Record actual answers separately from automated checks.

### One contract across interfaces

- **CLI** follows [CLI design guidance](https://clig.dev/). Aim for discoverable
  examples, bounded JSON on stdout, diagnostics on stderr and predictable
  exits. Check each command's help today. Output formats vary.
- **MCP** uses [typed tools](https://modelcontextprotocol.io/specification/2026-07-28/server/tools).
  Discover tools, validate arguments and distinguish protocol faults, tool
  errors and successful negative answers. Reobserve before retrying a change.
- **Plugin** packages the local server and [skill](../agent/skills/pokebrute/SKILL.md).
  Follow [progressive disclosure](https://agentskills.io/specification).
  Load a relevant recipe on demand. Installation grants no player consent.
- **A2A** is a future interoperability option. Start with an offline
  [Agent Card](https://a2a-protocol.org/latest/specification/agent-card/)
  design listing supported skills and modes. Map a blocked decision to
  [input-required](https://a2a-protocol.org/latest/topics/life-of-a-task/).
  Test cancellation racing completion, duplicate delivery and late advice
  against the local receipt. No listener, external delegation or A2A support
  ships today. Keep the core usable without it.
