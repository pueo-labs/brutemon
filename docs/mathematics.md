# The mathematics of Brutémon

Why do these games feel lucky, what does a hunt really prove, and which copy of a run deserves to go on? This page answers with the games' own code, 2.3 million real rolls, and 30 recorded runs. It was written for people who love these games first and the maths second.

For a new hunt, start with [what a save can offer](#what-a-save-can-offer).
The proposed audit is research. Check [current capabilities](capabilities.md)
before assuming a method is playable.

The original study uses four marks:

- **Exact**: derived, and counted over every case by a program.
- **Measured**: seen in the real game, in the emulator.
- **Model**: simulated from the published rules. Not yet played.
- **Open**: nobody here knows.

The work was done in four parts, and a fifth pass recomputed the main results with separate programs. Where they disagreed, this page gives the settled figure. The issue is #184, and nothing here adds prediction, seed tables, or number manipulation to the app.

## In short

1. **Crystal's dice stutter.** The two bytes that make a starter's stats come up equal about 1.73 times as often as even dice give (measured, one save). That makes the shiny with 10 in everything about 1 in 37,800 instead of 1 in 65,536, and any shiny about 1 in 7,530 instead of 1 in 8,192 (computed from the byte counts; the shiny count itself cannot tell yet).
2. **A shiny starter in Crystal is always a boy.** Female needs an Attack value of 0 or 1. Shiny needs at least 2.
3. **Six generator states give flawless IVs in the plain LeafGreen starter model.** Among 4,294,967,296 states of its generator, six give 31 in every stat: three Modest, one Timid, one Calm, one Docile.
4. **A repeated checkpoint can repeat its luck.** With the same complete state, clock and inputs on a deterministic engine, the same wait gives the same Pokemon. A cartridge save alone need not reproduce that state.
5. **A potion beats a perfect roll.** In the early fights a good roll is worth about one level, and a Super Potion with a Berry two to four. Healing before Falkner may matter more than training (model).
6. **Luck climbs like a staircase.** Keeping the best copy at each of 25 milestones gains five times as much as picking the best of as many whole runs (exact for equal, independent stages whose luck adds up).

## 1. Crystal's dice

### The routine

Crystal keeps two bytes of randomness. Each call adds a fast hardware clock, D, to the first and subtracts it from the second:

    A = A + D + carry
    S = S - D - carry

The second byte is the result. A starter calls it twice in a row: the first byte is Attack and Defense, the next is Speed and Special. So

    first byte - second byte = D + c

where c is the carry out of the second addition. The bytes are equal when D + c is 0: either D = 0 with no carry, or D = 255 with a carry, which wraps around to 0. Every difference has two such ways, but the carry is likelier the larger D is. For most differences the two chances add up to one full share. At D = 0 there is almost never a carry, and at D = 255 almost always, so equal bytes get nearly two shares. **Two doors lead to doubles, and both stand open.**

Counted over all 2^30 cases, with 11 machine cycles between the routine's two clock readings and no interrupt between them, equal bytes should come up 1.826 times as often as with even dice (exact for that model, averaged over random starts). Each byte on its own stays even, which is why checking each stat separately never showed this.

### The test

The prediction and its pass marks were [written down first](https://github.com/pueo-labs/brutemon/issues/184). Then the real game rolled 2,097,152 new Cyndaquils: 1,024 different arrivals in the lab, with 2,048 waits each. Nothing was read before the last one was in.

| Count | Even dice | Predicted | Seen | |
| --- | --- | --- | --- | --- |
| Equal bytes | 8,192 | 14,957 | **14,207** | Even dice rejected. So is the predicted size |
| 10/10/10/10 | 32 | 58 | **54** | The pass mark was 45 |
| The other seven shinies | 224 | 223 | **223** | |
| Any shiny | 256 | 281.5 | **277** | Too close to tell apart |

The favour is real, and in this save its size is **1.73, range 1.68 to 1.79** (95 percent), not 1.83. The range groups rolls by total wait, because they are not independent. That grouping was chosen after the data, and it is the cautious one: the planned grouping, by arrival, gives 1.71 to 1.76. An earlier 208,226 rolls gave 1.70, range 1.52 to 1.89. The missing part sits one step away: equal, or one apart, come up 2.990 times as often as even dice together, where 2.996 was predicted. Only the split between them is off, as if the two clock readings were about 17 cycles apart and not 11. A likely cause is in the game's code: an interrupt at the end of each visible screen line takes about 27 cycles, and sometimes it falls between the two readings. In a simulation with random timing it lowers 1.826 to 1.78, so it explains part of the gap. The rest is open.

What follows (computed from those byte counts, not counted directly):

| Crystal | Even dice | Crystal's dice |
| --- | --- | --- |
| Any shiny | 1 in 8,192 | about 1 in 7,530 |
| 10/10/10/10 | 1 in 65,536 | about 1 in 37,800 |
| 15/10/10/10, the app's default target | 1 in 65,536 | about 1 in 65,800 |

The app goes on printing the usual odds for even dice. All of these rolls come from one emulator, and the big sample from one save. To see the shiny rate itself, and not its cause, would take about 12 million rolls over many saves.

Red, Blue, and Yellow use the other byte of the same routine. There the extra weight falls on differences of 1 and 2 (measured, 1.48 and 1.56 times over 183,800 rolls). No shiny and no perfect roll has such a difference, so nobody gains.

### Why hunts repeated themselves

For two independent rolls with combination probabilities `p_i`, the chance of a match is the sum of `p_i²`. That sum is smallest when all combinations are equally likely. Skew alone can therefore increase repeats even when rolls are independent. Dependence between rolls can also change the count.

Across five Crystal hunts, the 228,247 equal pairs between hunts were close to the uniform expectation of 228,045 (measured). That comparison cannot rule out the smaller effect of equal stat bytes. Within each hunt, the spacing of repeats gives two clues about timing.

- **Our own rhythm.** The first search pressed a button every 16 frames. Waiting 16 frames longer sometimes saved one press, so two attempts met the same moment of the same game. The first Cyndaquil hunt has 114 equal pairs at most 64 waits apart, where even dice give 9.5. The search in use since 2026-12-23 does not do this.
- **The clock's carousel.** The clock is a 16-bit counter of cycles, and a frame is 70,224 of them. The two share a factor of 16, so the clock is back at the same point of a frame after 65,536 / 16 = 4,096 frames, 68.6 seconds. The resumed Bulbasaur hunt has 257 equal pairs at multiples of 4,096 waits, where even dice give 0.3. The return is common, not certain: some hunts show no such pairs.

`hunt-stats` counts both kinds of pair next to what even dice give.

### Special cases

All exact for even dice.

| Case | Odds |
| --- | --- |
| A female Crystal starter | 1 in 8 |
| A shiny female Crystal starter | never |
| A shiny Unown | only the letters I and V |
| The Odd Egg | 14.0 percent shiny |
| An egg from a shiny parent that passes on its values | 1 in 64 |

## 2. LeafGreen's dice

LeafGreen has one 32-bit number that visits all 4,294,967,296 values in a fixed order. In the plain Method 1 model, personality and IVs come from four consecutive calls. All 46,943 starters rolled here follow that rule (measured).

So everything can be counted (exact):

- **Every mix of six stats exists**, but only six states give 31 in all six (for the usual order of the rolls, which all 46,943 starters had). An Adamant Charmander with six perfect stats never comes from that order.
- **30 percent of personalities never occur.**
- **Only three of 8,192 original trainer classes admit a flawless shiny in this model**, two generator states per class. The game might never present either state on the chosen route.

LeafGreen tests personality and original trainer IDs for shininess. The same stream also supplies IVs, so filtering on shininess can restrict the IVs available. Crystal tests the DVs themselves.

## 3. What a hunt proves

**What is random.** A particular Yellow new-game route produced a perfect Pikachu at wait 124. Replaying those inputs from that exact state tests repeatability. Assigning odds to the next player requires a distribution over starts, clocks and inputs.

**Luck.** For independent tries with constant hit probability `p`, the chance of a hit by try `n` is `1 - (1 - p)^n`. Separately, for a target chosen uniformly from 65,536 possibilities independently of a recorded sequence, the chance it appears is the fraction of distinct possibilities observed. That counting identity holds even if the sequence repeats. Across eleven real streams the two estimates agreed within 0.55 percentage points. Agreement alone cannot establish independence.

**Waiting.** In the independent model with odds of 1 in N and large N, half of hunts finish by about 0.69 N. The approximate share still waiting follows.

| Tries | 1x the odds | 2x | 3x | 4x | 5x |
| --- | --- | --- | --- | --- | --- |
| Still waiting | 37% | 14% | 5% | 1.8% | 0.7% |

Only under that constant independent model is the next try worth exactly what the first one was. In real roulette play, bets against a streak rose from half to 85 percent after six in a row. Viewers will feel that a shiny is due, so the show must never say so.

**Traps.**

- One find in N tries is not a rate of 1/N. Hunts stop at a find, and that guess is 9 to 11 times too high on average.
- Watching a fairness score live and stopping when it looks odd gives a false alarm in half of all fair hunts.
- Zero losses in 96 is not zero risk. A two-sided 95 percent exact binomial interval has an upper end of about 4 percent for 96 independent trials with the same loss probability. Correlated waits from one save do not supply that guarantee.
- Nine published hunts are eight: the shiny Cyndaquil hunt is the first 9,750 tries of the perfect one.

## 4. The best of many runs

**When a tree beats whole runs.** Say stage i costs c and goes well with chance p. Replaying whole runs until one is clean costs the sum of `c_i / (p_i p_(i+1) ... p_m)`. Going on from a kept state costs the sum of `c_i / p_i`. The second is never larger. The gain comes only from stages that fail, so split where the chance of a clean result is below about 80 percent.

**How many copies.** For one clean copy with 95 percent certainty, about 3 / p: 29 copies at 10 percent, 14 at 20, 6 at 40. Take them from several parents. Copies of one parent share its fate.

**The staircase.** Keep the best of N at each of m equal stages, and luck adds up m times. Pick once among N whole runs, and it adds up only like the square root of m. At equal cost the tree gains sqrt(m): 1.7 times for three stages, 5 times for 25.

**How lucky is the luckiest run?** Count luck in bits: a run with b bits is one that honest dice give 1 time in 2^b. Then subtract what the search was worth. For n copies a layer, K kept, and m layers, that price is `log2(n) + (m - 1) log2(n / K)`. What is left over is real surprise, and a surplus of s bits has a chance of at most 2^-s. That holds only if the dice counted, the layers, and the copies are all fixed before play. In 200,000 simulated trees of each of four shapes the bound was never passed. Dividing by the number of copies instead is wrong every time.

**A fair contest between a tree and whole runs.** One tree is one sample, however many leaves it has. Give both sides the same number of frames, let each hand in one champion, and do that eight times. The tree must win seven. A coin does that 3.5 percent of the time. A tree that truly wins 90 percent passes 81 percent of the time.

## 5. The early walls

Thirty recorded runs to Headbutt lost 153 battles (measured). Where depends on the starter:

| First try won | Chikorita | Cyndaquil | Totodile |
| --- | --- | --- | --- |
| First rival | 9 of 10 | 2 of 10 | 9 of 10 |
| Falkner | 1 of 10 | 10 of 10 | 10 of 10 |
| Bugsy | 0 of 10 | 10 of 10 | 4 of 10 |
| Rival in Azalea | 9 of 10 | 1 of 10 | 4 of 10 |

**The rival in Azalea.** Quilava won 10 of 66 tries. It used Tackle on Croconaw 289 times out of 289, because the co-player scores a move without looking at the stats, and Croconaw's Defense is high. The chance to win, by level:

| Quilava (model) | Tackle, as now | Best expected damage | Two Smokescreens first | Super Potion and Berry, Tackle |
| --- | --- | --- | --- | --- |
| Level 21 | 9% | 17% | 36% | 77% |
| Level 22 | 16% | 30% | 46% | 86% |
| Level 23 | 41% | 61% | 64% | 94% |
| Level 24 | 66% | 79% | 76% | 97% |

The first column predicts 10.9 wins for the 66 recorded tries, and play gave 10. The others have not been played.

**Chikorita at Falkner.** It lost 9 of 9 at level 14 and won 9 of 9 at level 16. It looks like a matter of level. At 16 it had also evolved into Bayleef, and the gym's trainers were already beaten. And at 14 the road went from those trainers straight to Falkner, so Chikorita arrived hurt. At 16 it came back with full health. The model gives level 14 a 63 percent chance at full health and 4 percent at half.

**Chikorita at Bugsy.** Scyther's Fury Cutter doubles with each hit, 10, 20, 40, 80, 160, so healing only feeds it. A Geodude from Union Cave, on the way there, beats Scyther alone 84 to 93 percent of the time at level 11, and better than 99 percent at level 15 (model). A level 15 Geodude is nine levels below the level 24 Bayleef that wins about one time in five (model).

**One Growl is genius and two are a blunder.** For a level 14 Chikorita against Falkner, one Growl lifts 59 percent to 71, and always using a second drops it to 42 (model). Damage is rounded down: the first Growl cuts Gust from 12 to 8, the second leaves it at 8.

**What a perfect roll is worth.** The best shiny, 15/10/10/10, gives up about 4 percent of the stats of 15 in everything: 6 to 8 points at level 14, 54 at level 100. In these fights that is half a level to one level. It is hunted because it is beautiful.

### What the co-player should learn, in order

1. Choose moves by expected damage from the real stats.
2. Heal between a gym's trainers and its leader.
3. Buy Super Potions and hold a Berry. The largest gain, and the most new code.
4. Train to a level set for the starter and the fight, not one level for all.
5. Smokescreen twice, for that rival below level 24 only.
6. Bring a Geodude for Scyther, once it can switch.

Training two levels after each loss to that rival is *not* on the list. It costs about 122,000 frames, and trying again costs about 37,000 (model). A lost try also trains faster than the grass does.

## 6. Why anyone cares

One hunter spent five years on a shiny Mewtwo, by hand, and would not manipulate the numbers because it seemed like cheating ([Kotaku](https://kotaku.com/one-mans-five-year-quest-to-find-a-shiny-pokemon-1603763304)). A machine that finds one in seconds takes that story away. It must not pretend otherwise.

But it can keep what mattered there: the roll is the game's own, nothing is written in, and the report can count every attempt, including replays. And it adds something no player has had. Everyone can show their one shiny. This can show the thousands that were not.

## What a save can offer

Research note R1, 2026-12-30. [#333](https://github.com/pueo-labs/brutemon/issues/333)
uses [250b90c](https://github.com/pueo-labs/brutemon/tree/250b90c52b8dd58e618a085d9c0dcfeb78aaeb95)
as the baseline. Six English builds are admitted to different degrees.
The [eleven-title plan](coverage-plan.md) requires separate evidence
for every revision and method. DS follows in phase two. The calculations
below are arithmetic controls. They add no new playable encounter, save
rating or automated training goal.

### Can this target exist?

**Generation I** has no native shiny flag. A DV spread that would
qualify after transfer still needs a compatible transfer route.

**Generation II.** Enumerate the 65,536 Attack, Defense, Speed and
Special DV tuples. [Crystal's shiny test](https://github.com/pret/pokecrystal/blob/cd787f948bdf0d9b3ecf63912e98511fe5c96d66/engine/gfx/color.asm#L3-L30)
and [the native predicate](../src/game.rs) require 10 in the last
three positions and bit 1 set in Attack. The eight Attack values are
2, 3, 6, 7, 10, 11, 14 and 15. Their parity supplies the high bit of
the HP DV. The three even tens supply zeros, so HP is 0 or 8.
A shiny with four 15s is impossible. The highest raw shiny spread
before species, gender, form or encounter restrictions is 15/10/10/10
with HP 8. Eight qualifying tuples do not imply eight equally likely
outcomes on a given route.

**Generation III.** Fix the original trainer. The [native shiny check](../src/game/gen3.rs)
requires the XOR of both 16-bit trainer IDs and both halves of the
personality value (PID) to be below eight. Equivalently, the upper 13
bits of the XOR of the two IDs must match the upper 13 bits of the XOR
of the PID halves. These are the trainer and PID classes below.

For the [plain nonbred methods](https://www.smogon.com/ingame/rng/pid_iv_creation)
take the high 16 bits after each step
`x' = (0x41c64e6d * x + 0x6073) mod 2^32`. Number calls from one.
The first two give PID low then high. Each IV word packs three
five-bit values, leaving its top bit unused. For six 31s, enumerate
the two possible first IV words times 65,536 hidden low halves. Step
to the second IV word and keep only states with all 15 used bits set.
The odd multiplier gives each state a unique predecessor, so the PID
calls are determined. Verify by enumerating from the second word as
well and replaying the complete call order.

| Model | IV calls | Flawless states | Compatible trainer classes |
| --- | --- | ---: | --- |
| 1 | 3, 4 | 6 | 3903, 4806, 5743 |
| 2 | 4, 5 | 6 | 1341, 3413, 4507 |
| 4 | 3, 5 | 4 | 1209, 4736 |

Each listed class matches two states in its row. An incompatible
class rules out that exact shiny target under that call order. A
compatible class leaves timing, species, gender and ability to check.
A verified flawless shiny Method 1 starter already demonstrates
compatibility for its original trainer under those assumptions.
Breeding, rejected wild encounters and special generation rules need
their own models. Treating these counts as reset odds would assume
access to the whole state space with a specified sampling distribution.

### Which stats matter?

For a plain Method 1 example, relax one IV and require the other five
to be 31. Include all-six results. Mask out the relaxed field before
testing each IV word and use `PID mod 25` for nature. These are
[reproducible model controls](https://github.com/pueo-labs/brutemon/issues/333),
before filtering for species or actual access.

| Relaxed IV | Accepted natures | IV states | Also match nature | Distinct trainer classes for shiny |
| --- | --- | ---: | ---: | ---: |
| Special Attack | Adamant or Jolly | 130 | 9 | 9 |
| Attack | Timid or Modest | 128 | 15 | 13 |
| Speed | Brave, Relaxed, Quiet or Sassy | 132 | 21 | 16 |

These three class sets are disjoint for these exact masks and natures.
Changing a threshold or the method requires recomputation. A regression
should compare the complete candidate sets from both directions, then
check each forward replay, including the unused bit in each IV word.
A matching count alone could hide a wrong PID or stat order.

Source scope for the arithmetic includes Emerald's reconstructed
[random output](https://github.com/pret/pokeemerald/blob/d2e25d26edb99e4341377c8c42af1c41e452a635/src/random.c#L8-L16),
[creation path](https://github.com/pret/pokeemerald/blob/d2e25d26edb99e4341377c8c42af1c41e452a635/src/pokemon.c#L2172-L2260),
[shiny value](https://github.com/pret/pokeemerald/blob/d2e25d26edb99e4341377c8c42af1c41e452a635/include/pokemon.h#L353)
and [nature IDs and effort limits](https://github.com/pret/pokeemerald/blob/d2e25d26edb99e4341377c8c42af1c41e452a635/include/constants/pokemon.h#L43-L190).
These references describe mechanics. They cannot establish which
call order a particular LeafGreen encounter uses.

### Proposed read-only advice

For [collection](https://github.com/pueo-labs/brutemon/issues/324) and
[training](https://github.com/pueo-labs/brutemon/issues/325), keep the
player's save and preferences local. Show a brief reason for a suggested
build based on species, moves, team role and goal. A special attacker
can often relax Attack. A collector may prefer six high IVs. A slow
build can explicitly require low Speed. Respect party-wide defaults
and individual overrides for nature, ability, shininess, Hidden Power,
moves, evolution and level caps. Ask once about contradictions and
irreversible choices. Routine reversible actions within an approved
goal should not need repeated approval.

Level 100, innate values and trained stats are distinct objectives.
Generation III allows 255 effort values per stat and 510 total, so
maxing all six is impossible. Check rounded stats at the requested
level. Keep Generation I and II stat experience separate.

Report each target by build, method and original trainer. Use
**impossible under this method** only after a proof, **conditional**
for a candidate with outstanding prerequisites, **unknown** when data
or mechanics are missing, and **verified** only for the observed result.
A timeout leaves the question open. Avoid a universal save score.
Consider breeding, a legal paired trade or a separately authorized new
adventure as options. Two branches spending the same one-time gift
cannot populate a single collection. Track individuals, storage,
consumables and story access together. Never edit IDs, memory, random
state or saves to make a target fit. Never automatically restart.

### What would count as proof?

For [goal benchmarks](https://github.com/pueo-labs/brutemon/issues/326),
record the exact build, method, starting state type, clock assumptions,
input sequence, budget and observed result privately. An arithmetic
candidate, a synthetic test, an emulator replay and a cold boot answer
different questions. Generator calls do not count game frames. Require
normal inputs, fresh observations after actions and a reopened in-game
save to claim persistence. A cold boot cannot prove continuous play
from a blank start.

Compare policies on paired starts with fixed budgets and held-out
origins. Group related branches by origin. Keep timeouts, losses,
unknowns, takeovers and resets in the denominator. Separate game time
from wall time and report competing outcomes alongside time to goal.
A replay of the same wait checks repeatability. Count it once for
strategy comparison. For example, the [60 League attempts](development.md#three-league-policies-on-paired-starts)
share two checkpoints. They cannot estimate a general win rate.
Compare optional local scorers with a deterministic CPU baseline and
record abstentions and wrong decisions separately. Unknown state
cannot authorize a move.

## Open questions

- Whether the screen-line interrupt explains all of the 17 cycles. Logging the clock readings in the emulator would settle it.
- The shiny rate itself, counted over about 12 million rolls from many saves.
- Gold and Silver, wild Pokemon, and a real console. Nothing here has checked them.
- Every line marked model. First on the list: better moves at the rival (130 to 210 copies a side), then potions there, and Falkner with and without a heal (36 a side each).
- Who first worked out the hidden stats and the shiny rule. The earliest dated source found is a [fan guide begun in September 2001](https://www.oocities.org/thelegendarydogs/faqs/all/genes/genesfaq.htm).

## Sources

**Game code, by [pret](https://github.com/pret):** Crystal's [random routine](https://github.com/pret/pokecrystal/blob/master/home/random.asm), [frame interrupt](https://github.com/pret/pokecrystal/blob/master/home/vblank.asm), and [starter stats](https://github.com/pret/pokecrystal/blob/master/engine/pokemon/move_mon.asm); the same files of [Red](https://github.com/pret/pokered) and [Yellow](https://github.com/pret/pokeyellow); [FireRed and LeafGreen](https://github.com/pret/pokefirered).

**Community:** [TASVideos on Generation 2](https://tasvideos.org/GameResources/GB/PokemonGen2); [The Cave of Dragonflies on Generation 1's dice](https://www.dragonflycave.com/mechanics/gen-i-rng/), which describes the carry but calls the next number evenly likely. A short search found no earlier statement of the doubled carry. That does not prove that it is new.

**Research, read in the parts used:**

- Aldous and Vazirani, ["Go with the winners" algorithms](https://www.cs.berkeley.edu/%7Evazirani/pubs/winners.pdf): keeping the survivors beats starting over.
- Paninski, [testing evenness by coincidences](https://sites.stat.columbia.edu/liam/research/pubs/sparse-unif-test.pdf).
- Croson and Sundali, [streaks and bets in real casinos](https://www.stat.berkeley.edu/~aldous/157/Papers/croson.pdf).
- Ferguson, [optimal stopping](https://www.math.ucla.edu/~tom/Stopping/sr4.pdf).
- The [report on a disputed Minecraft record](https://mcspeedrun.com/dream.pdf): how to judge luck after someone went looking for it.
- Aloupis and others, [classic Nintendo games are hard](https://arxiv.org/abs/1203.1895): a general Pokemon map can encode any puzzle.
