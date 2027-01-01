# Native desktop gallery

These are the [current source](../README.md) windows rendered offscreen
by Slint with fictional fixtures. No ROM or save is needed. Counts,
timings, tasks and story events illustrate the interface. See the
[game matrix](capabilities.md) for gameplay evidence. Open an image
at full size to read small labels.

## Main menu

Choose a game with the arrow keys and Enter, the mouse, or a D-pad and the confirm button. The original Summit landscape, pixel lettering and companion share the title screen. The desktop keeps small descriptions in a system font.

![Main menu with Play selected](images/menu.png)

**Let's Play** chooses a goal and priority for this launch. Choose a game and hand over inside Crystal when the task is available.

![Crystal watch setup with goal and priority controls](images/watch.png)

## Choose a game

Six recognized games appear here. Gold, Silver, Ruby, Sapphire and
FireRed cannot be added yet. Each game has its own saves.

![Library with six fictional game entries and a form for adding a game](images/start.png)

**Stats & activity** shows the publication count, unfinished writes and the Pokédex count where available. Refresh for a new snapshot.

![Expanded activity on a sample Crystal session](images/stats.png)

Open **Level goal** for a saved party. The number is the minimum level
you want each current non-egg member to reach. It starts a tracker only.

![A fictional saved level of eight with a target of ten](images/goal.png)

Select a game and press Left for its goal or Right for stats. Close stats
before opening the goal. Up and Down cycle through actions. Left and
Right adjust the level. Confirm opens a question with Back selected.
Press Right and confirm again to proceed. Escape backs out.

![A pause request with Back selected by default](images/confirm.png)

Choose **History** in Level goal to see who was on track when you passed
the controller. Left goes earlier and Right goes later. Back checks the
latest save and goal before showing the current actions again.

![A previous target and the party levels recorded at that handoff](images/history.png)

## Set up the co-player

Open the gear. Library changes the folder for this launch. Play sets
a goal and priority. These controls cannot unlock an unsupported route.

![Library settings with the current folder and change folder controls](images/settings.png)

![Play settings with Next badge and Safe selected](images/play.png)

## Appearance

Choose Interface, Colors or Co-player. Left and Right move between these choices. Confirm opens a page and Back returns one level. In Interface, try switching scenery off to keep the menu quiet.

![Appearance pages](images/appearance.png)

| 8-bit skyline | Modern |
| --- | --- |
| ![8-bit title](images/eight.png) | ![Modern title](images/modern.png) |

Colors opens a family first. The three Wada palettes adapt combinations from [A Dictionary of Color Combinations](https://en.seigensha.com/books/978-4-86152-247-5/) to screen contrast and interface roles.

| Color families | Wada-inspired options |
| --- | --- |
| ![Families](images/families.png) | ![Wada colors](images/wada.png) |

In My palettes, open the editor to copy the current look. Choose a destination, type four hex colors, then Apply. Save appearance keeps all three slots across launches. Back leaves an unapplied draft behind.

![Palette editor rejecting an unreadable text color](images/custom.png)

Co-player lets you rename your companion and choose a portrait.
Reactions offers a preview, motion controls and a way to save the look.

![Wave selected in the 56-reaction browser with eight choices visible](images/reactions.png)

Achievements tracks published progress across games. This example
shows open goals with no XP earned.

![Achievement list including the first published save and a full team](images/achievements.png)

## Track a level goal

The saved party card counts how many members reached the target and how
many levels remain across the team. It points out the lowest slot first.
When someone hands back the controller, save in game and close play before
checking progress.

![Active goal with two levels left](images/progress.png)

## Check a controller

Select **Controls** in Settings to try a [button layout](compatibility.md#controller-layouts). The sample shows the logical Up and A buttons illuminated.

![Controller map with seven choices and a simulated button test](images/controls.png)

## Hand over a task

The original pixel sunset fills the game area for publication.

![Full handoff window with a pixel sunset in place of gameplay](images/handoff.png)

These are separate side panel crops. The first shows a Crystal start
where Route 1 training is unavailable. The second shows a starter
decision. Check the nickname and stats before keeping a result.

![Hand over menu with Find a starter and Watch Crystal Episode 1](images/tasks.png)

![Starter stats, nickname and the options to keep, search more or decline](images/result.png)

## Follow the action

The search display plots sample attempts. The story board shows
a fictional decision and timeline. These are separate views.

![A synthetic search dot map and example search statistics](images/search.png)

![Story demo showing the current goal, party and timeline markers](images/story.png)

The replay operator can open the audience window with **C** or
take control with **T**. The pixel landscape replaces gameplay
only in this fixture. Check what a real audience can see before sharing.

![Operator replay with the Audience, pause, speed and take control buttons](images/replay.png)

See [how to regenerate and inspect these images](development.md#public-desktop-images).
