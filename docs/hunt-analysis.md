# Hunt analysis

These measurements come from the owner's cartridges, played in an emulator with 12 workers on one Framework 13 laptop (Ryzen 7 7840U) between 2026-12-21 and 2026-12-23. The charts and [archived summary](charts/summary.json) show the original analysis. The table below flags the two resumed hunts whose earlier rolls are missing from the reports. See [How PokeBrute hunts a shiny](shiny-hunting.md) for the method.

## Every hunt

| Hunt | Target | Odds | Found at | Average | Luck | Attempts | Time | Rate | Average time | By hand | Faster | Repeats vs fair |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Crystal Cyndaquil (shiny) | any shiny | 1 in 8,192 | 9,741 | 8,192 | 70% | 9,750 | 3 min | 53.0/s | 3 min | 5.1 days | 2,385x | 114.8% (fair 93.2 to 106.8%) |
| Crystal Chikorita (shiny) | any shiny | 1 in 8,192 | 3,531 | 8,192 | 35% | 3,545 | 46 s | 77.7/s | 105 s | 44.3 h | 3,499x | 126.4% (fair 80.5 to 119.5%) |
| Crystal Totodile (perfect shiny) | shiny 15/10/10/10 | 1 in 65,536 | 16,648 | 65,536 | 22% | 16,659 | 4 min | 73.0/s | 15 min | 8.7 days | 3,283x | 103.6% (fair 96.3 to 103.7%) |
| Crystal Cyndaquil (perfect shiny) | shiny 15/10/10/10 | 1 in 65,536 | 50,768 | 65,536 | 54% | 50,781 | 12 min | 72.2/s | 15 min | 26.4 days | 3,249x | 102.4% (fair 99.1 to 100.9%) |
| Crystal Chikorita (perfect shiny resumed) | shiny 15/10/10/10 | 1 in 65,536 | delay 261,780 | 65,536 | - | 61,772 | 20 min | 51.4/s | - | 32.2 days | 2,312x | 100.5% (fair 99.3 to 100.7%) |
| Yellow Pikachu (Gen 2 perfect shiny) | shiny 15/10/10/10 | 1 in 65,536 | 51,560 | 65,536 | 54% | 51,576 | 52 min | 16.5/s | 66 min | 26.9 days | 741x | 100.1% (fair 99.1 to 100.9%) |
| Blue Charmander (perfect) | 15/15/15/15 | 1 in 65,536 | 12,813 | 65,536 | 18% | 12,823 | 3 min | 73.5/s | 15 min | 6.7 days | 3,305x | 101.2% (fair 95.0 to 105.0%) |
| Blue Squirtle (perfect) | 15/15/15/15 | 1 in 65,536 | 82,927 | 65,536 | 72% | 82,941 | 20 min | 69.2/s | 16 min | 43.2 days | 3,115x | 100.1% (fair 99.6 to 100.4%) |
| Blue Bulbasaur (perfect resumed) | 15/15/15/15 | 1 in 65,536 | delay 215,756 | 65,536 | - | 15,769 | 6 min | 42.6/s | - | 8.2 days | 1,918x | 110.1% (fair 96.0 to 104.0%) |

### Reading the table

- **Odds** and **Average** use a model where each of the 65,536 DV combinations is equally likely and draws are independent. Eight combinations give a Gen 2 shiny, one gives the strongest shiny and one gives the perfect Gen 1 spread. [Crystal measurements](mathematics.md#the-test) suggest about 1 in 7,530 for any shiny and 1 in 65,800 for the strongest shiny on the tested save.
- **Found at** counts verified rolls in delay order, starting at one. An explicit **delay** is the number of idle frames from the checkpoint, starting at zero. **Attempts** counts all completed rolls in the reported run, including rolls other workers finished after the first match.
- **Luck** gives the model probability of at least one match by that draw. The current tools leave it blank if they cannot establish a complete sequence of verified rolls through the match.
- **By hand** assumes 45 seconds per completed roll from reset to the stats screen. **Faster** compares that estimate with the measured time.
- **Repeats vs fair** divides the observed number of repeats by the model expectation. The range is an approximate 95% reference interval under that model.

The two resumed hunts started again at `--from-delay 200000` after reaching the old search limit. At the time, the program produced no report for a missed hunt. Only the resumed segments have measured counts, times, rates and repeats. The original charts assumed 200,000 earlier verified rolls and plotted cumulative luck for both runs. Current charts omit those points without ledger evidence.

## How long a hunt takes

![The chance of a hit by each attempt, with each hunt's result](charts/time-to-target.svg)

Under the uniform independent model, a perfect result takes eight times as many rolls on average as any shiny. About one in five perfect hunts passes 100,000 rolls.

## How lucky each hunt was

![Luck of each hunt](charts/luck.svg)

The shiny Cyndaquil hunt shares its first 9,750 rolls with the perfect Cyndaquil hunt. Counting each as independent would double-count those rolls. The archived Chikorita and Bulbasaur points at 98% and 96% also rely on the unverified earlier segments described above.

## Speed

![Attempts per second](charts/speed.svg)

A worker does not reboot the game. It keeps the moment before the choice in memory and waits only the extra frames for each new delay, so an attempt costs a fraction of a second. All hunts used 12 workers on the same laptop. Yellow ran at 16.5 attempts a second against about 70 for Blue and Crystal, which has not been measured to a cause yet. The two resumed runs were slower because each worker first had to play up to delay 200,000, and the Chikorita run also lost five of its twelve workers. Their average time is left out for that reason.

These hunts were made before 2026-12-23. Searches now start at the last press before the game rolls the starter and run about 25 times as many attempts per second; see [attempt cost](development.md#attempt-cost).

## Are the dice fair?

![Repeated DVs against fair dice](charts/repeats.svg)

Crystal's two shiny hunts, its perfect Cyndaquil hunt and the resumed Blue Bulbasaur hunt have more repeats than the upper edge of the model's gray band. Excess repeats can reflect unequal probabilities, dependence between draws, or both. The ratio alone cannot identify the cause.

Five Crystal hunts shared 228,247 equal pairs across saves, close to the model expectation of 228,045. Within individual hunts, the spacing of repeats points to timing effects. These searches pressed a button every 16 frames, so waits 16 frames apart could roll at the same instant. The game's clock also returns to the same point of a frame every 4,096 frames. `hunt-stats` counts pairs at both scales.

| Hunt | Equal pairs up to 64 waits apart (fair) | At multiples of 4,096 waits (fair) |
| --- | --- | --- |
| Crystal Cyndaquil (shiny) | 114 (9.5) | 0 (0.1) |
| Crystal Chikorita (shiny) | 33 (3.4) | none that far |
| Crystal Totodile | 114 (16.2) | 78 (0.4) |
| Crystal Cyndaquil (perfect shiny) | 502 (49.6) | 257 (4.4) |
| Crystal Chikorita (resumed) | 591 (60.3) | 199 (6.6) |
| Yellow Pikachu | 246 (50.3) | 104 (4.6) |
| Blue Charmander | 33 (12.5) | 6 (0.2) |
| Blue Squirtle | 227 (81.0) | 467 (12.2) |
| Blue Bulbasaur (resumed) | 49 (15.4) | 257 (0.3) |

A [separate experiment](mathematics.md#the-test) measured Crystal's excess of equal stat bytes directly. Each stat can still look evenly distributed on its own.

## DVs in each hunt

Each chart counts how often each value of each stat came up in one hunt. A fair hunt shows flat bars around the dashed line, 1 in 16 each.

![Blue Charmander](charts/dvs-blue-charmander-perfect.svg)
![Blue Squirtle](charts/dvs-blue-squirtle-perfect.svg)
![Blue Bulbasaur, resumed](charts/dvs-blue-bulbasaur-perfect-resumed.svg)
![Yellow Pikachu](charts/dvs-yellow-pikachu-gen-2-perfect-shiny.svg)
![Crystal Cyndaquil, shiny](charts/dvs-crystal-cyndaquil-shiny.svg)
![Crystal Cyndaquil, perfect shiny](charts/dvs-crystal-cyndaquil-perfect-shiny.svg)
![Crystal Totodile, perfect shiny](charts/dvs-crystal-totodile-perfect-shiny.svg)
![Crystal Chikorita, perfect shiny, resumed](charts/dvs-crystal-chikorita-perfect-shiny-resumed.svg)

## Recompute it

```sh
pokebrute starter-search --session DIR --starter cyndaquil --target perfect --workers 12 --save best > hunt.json
pokebrute hunt-charts --reports "Crystal Cyndaquil (perfect shiny)=hunt.json" --out charts
```

`hunt-charts` takes any number of `LABEL=FILE` pairs and writes the SVG charts, `summary.json` with every figure, and `table.md`. The reports themselves hold save-derived values and are kept out of the repository.
