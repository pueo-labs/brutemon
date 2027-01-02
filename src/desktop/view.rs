//! The window layout: a one-line header, the game as the largest element,
//! and a companion panel whose content follows the current activity. See
//! the screen plan in DESIGN.md.

slint::slint! {
    #[edition = "1.19"]
    import "assets/summit.ttf";
    import { Keycap } from "console.slint";
    import { ComboBox, LineEdit, Palette, SpinBox } from "std-widgets.slint";

    export global Theme {
        in-out property <int> art-style;
        out property <bool> modern: self.art-style == 2;
        out property <bool> eight: self.art-style == 1;
        out property <string> heading: self.modern ? "" : "Summit Pixel";
        in-out property <color> background: #0e1416;
        in-out property <color> surface: #172124;
        in-out property <color> surface-header: #1c2729;
        in-out property <color> surface-popover: #1c2729;
        in-out property <color> screen-bg: #070b0c;
        in-out property <color> line: #283538;
        in-out property <color> line-dim: #354447;
        in-out property <color> text: #f4f0df;
        in-out property <color> text-body: #c9d3d2;
        in-out property <color> text-dim: #8fa1a2;
        in-out property <color> text-muted: #6f8284;
        in-out property <color> muted: #2a383b;
        in-out property <color> accent: #e5c15b;
        in-out property <color> accent-dim: #3a3219;
        in-out property <color> accent-bright: #f1d98a;
        in-out property <color> info: #6e9fd4;
        in-out property <color> info-dim: #1a2d44;
        in-out property <color> info-bright: #e4f0fb;
        in-out property <color> success: #5cb85c;
        in-out property <color> warning: #e8a65c;
        in-out property <color> error: #d9534f;
    }

    component Button inherits Keycap {
        art-style: Theme.art-style;
        paper: Theme.surface-header; ink: Theme.text;
        edge: Theme.line-dim; highlight: Theme.accent;
    }

    component BoxFrame inherits Rectangle {
        background: Theme.art-style == 0 ? @linear-gradient(180deg, Theme.surface-header, Theme.surface) : Theme.surface;
        border-width: Theme.modern ? 1px : 3px;
        border-radius: Theme.modern ? 16px : 0px;
        border-color: Theme.modern ? Theme.line : Theme.accent;
        if !Theme.modern: Rectangle {
            x: 5px; y: 5px; width: parent.width - 10px; height: parent.height - 10px;
            border-width: Theme.eight ? 1px : 2px; border-color: Theme.line-dim;
        }
        for i in (Theme.art-style == 0 ? 4 : 0): Rectangle {
            x: Math.mod(i,2) == 0 ? -2px : parent.width - 9px;
            y: i < 2 ? -2px : parent.height - 9px;
            width: 11px; height: 11px; background: Theme.accent-bright; border-width: 2px; border-color: Theme.background;
        }
    }

    component StylePicker inherits HorizontalLayout {
        spacing: 6px;
        callback picked(int);
        for label[i] in ["16-bit","8-bit","Modern"]: Button {
            text: label; primary: Theme.art-style == i;
            height: 36px;
            clicked => { root.picked(i); }
        }
    }

    // A palette-driven skyline. Each tower is built on the same cell grid.
    component Skyline inherits Rectangle {
        background: Theme.background;
        for i in 42: Rectangle {
            x: Math.mod(i*127,997)*parent.width/1000;
            y: Math.mod(i*67,503)*parent.height/1000;
            width: 3px; height: 3px; background: Theme.text;
        }
        for i in 13: Rectangle {
            y: parent.height * (0.19 + i * 0.023);
            width: parent.width * (0.24 - Math.abs(6 - i) * Math.abs(6 - i) * 0.004);
            x: parent.width * 0.71 - self.width / 2;
            height: parent.height * 0.023 + 1px; background: Theme.accent;
        }
        for i in 32: Rectangle {
            x: parent.width * i / 32; width: parent.width / 32 + 1px;
            height: parent.height * (0.22 + Math.mod(i * 7 + i * i,11) / 42);
            y: parent.height * 0.82 - self.height;
            background: Theme.line;
            for j in 3: Rectangle {
                x: parent.width * 0.20; y: 8px + j * 14px;
                width: parent.width * 0.22; height: 6px;
                background: Math.mod(j+i,3) == 0 ? Theme.accent : Theme.background;
            }
        }
        Rectangle { y: 0.75 * parent.height; height: parent.height * 0.25; background: Theme.background;
            Rectangle { height: 6px; background: Theme.accent; }
            for i in 36: Rectangle { x: i * parent.width / 36; y: 12px; width: parent.width / 72; height: 5px; background: Theme.line; }
        }
    }

    export struct TeamMember { name: string, level: int, hp: int, max-hp: int, note: string }
    export struct HuntRoll {
        known: bool, delay: string, total: int, attack: int, defense: int,
        speed: int, special: int, hp: int, shiny: bool, capsule: bool,
    }
    export struct StatBar { label: string, value: int, maximum: int }
    export struct TaskOption { title: string, detail: string, available: bool }
    export struct HistoryRow {
        label: string,
        detail: string,
        status: string,
        ok: bool,
        accessible-label: string,
    }
    export struct SaveRow {
        title: string,
        detail: string,
        history: [HistoryRow],
    }
    // kind: 0 opens, 1 cannot be opened, 2 waits for a recovery to be accepted
    export struct AchievementRow { name: string, detail: string, name-ja: string, detail-ja: string, earned: bool }
    export struct BrowserRow { name: string, path: string, folder: bool }
    export struct GameCard { crystal: bool, stats: string, stats-ja: string, when-ja: string, team-ja: string, goal-text: string, can-cancel: bool, can-start: bool, can-retarget: bool, can-check: bool, can-resume: bool, title: string, player: string, team: string, when: string, note: string, kind: int, primary: bool, reviewing: bool }
    export struct Ability { name: string, note: string, available: bool }

    export global Cast {
        pure callback draw(int, int, int) -> image;
    }

    // Each event plays once. Hidden panels have no timer and no queued animation.
    component Portrait inherits Image {
        in property <int> avatar;
        in property <int> reaction: 1;
        in property <int> replay;
        in property <bool> motion: true;
        private property <int> frame;
        changed reaction => { root.frame = 0; }
        changed avatar => { root.frame = 0; }
        changed replay => { root.frame = 0; }
        changed motion => { root.frame = 0; }
        Timer {
            interval: 100ms;
            running: root.motion && root.frame < 23;
            triggered => { root.frame += 1; }
        }
        image-rendering: pixelated;
        source: Cast.draw(root.avatar, root.reaction, root.motion ? root.frame : 12);
    }

    // Each clip includes the cream edge of a single co-player.
    component CrewArt inherits Image {
        in property <int> avatar;
        source: @image-url("assets/crew.png");
        source-clip-x: [0, 516, 1024, 0, 491, 1024][root.avatar];
        source-clip-y: root.avatar < 3 ? 0 : 512;
        source-clip-width: [516, 508, 512, 491, 533, 512][root.avatar];
        source-clip-height: 512;
        image-fit: contain;
    }

    component Caption inherits Text {
        color: Theme.accent-bright; font-family: Theme.heading; font-size: 14px; letter-spacing: 1px;
    }

    component Body inherits Text {
        color: Theme.text-body; font-size: 13px; wrap: word-wrap;
    }

    component Meter inherits Rectangle {
        in property <float> fraction;
        in property <color> fill: Theme.text-dim;
        height: 8px; border-radius: Theme.modern ? 4px : 0px; background: Theme.muted;
        Rectangle {
            x: 0; y: 0; height: parent.height; border-radius: 0px; background: root.fill;
            width: parent.width * max(0, min(1, root.fraction));
        }
        for i in (Theme.eight ? 19 : 0): Rectangle {
            x: (i+1) * parent.width / 20; width: 2px; background: Theme.surface;
        }
    }

    component Card inherits Rectangle {
        background: Theme.art-style == 0 ? @linear-gradient(180deg, Theme.surface-header, Theme.surface) : Theme.surface;
        border-width: Theme.modern ? 1px : Theme.eight ? 3px : 2px;
        border-radius: Theme.modern ? 12px : 0px; border-color: Theme.line;
        if Theme.art-style == 0: Rectangle { x: 4px; y: 4px; width: parent.width - 8px; height: parent.height - 8px;
            border-width: 1px; border-color: Theme.line-dim;
        }
    }

    // Keep the choices in one popup. A second popup for a combo box
    // dismisses the parent before its selection reaches the window.
    component Appearance inherits VerticalLayout {
        in property <[string]> names;
        in property <int> selected;
        callback choose(int);
        spacing: 6px;
        for pair in Math.ceil(root.names.length / 2): HorizontalLayout {
            spacing: 6px;
            for col in 2: Button {
                property <int> slot: pair * 2 + col;
                height: 32px;
                horizontal-stretch: 1;
                visible: self.slot < root.names.length;
                text: root.names[self.slot];
                primary: self.slot == root.selected;
                accessible-label: self.text + (self.primary ? ", current appearance" : "");
                clicked => { root.choose(self.slot); }
            }
        }
    }

    component StatRow inherits HorizontalLayout {
        in property <string> label;
        in property <int> value;
        in property <int> maximum;
        spacing: 8px;
        Text { text: root.label; width: 85px; color: Theme.text-dim; font-size: 11px; vertical-alignment: center; }
        VerticalLayout {
            alignment: center; horizontal-stretch: 1;
            Meter { fraction: root.value / max(1, root.maximum); fill: root.value == root.maximum ? Theme.accent : Theme.text-dim; }
        }
        Text { text: root.value + " / " + root.maximum; width: 52px; color: Theme.text-body; font-size: 12px; horizontal-alignment: right; vertical-alignment: center; }
    }

    // A pair of immutable previews, with no input handlers. Distinguish an
    // unknown value from a real zero and always label the colour accents.
    component RollCard inherits Rectangle {
        in property <HuntRoll> roll;
        in property <bool> best;
        in property <bool> japanese;
        in property <float> zoom: 1;
        private property <color> ink: root.best ? Theme.accent-bright : Theme.info-bright;
        private property <color> fill: root.best ? Theme.accent : Theme.info;
        private property <string> heading: root.japanese ? (root.best ? "これまでの最良" : "直近の候補") : (root.best ? "BEST SO FAR" : "LATEST");
        accessible-role: groupbox;
        accessible-label: root.heading;
        background: Theme.background;
        border-color: root.best ? Theme.accent : Theme.line-dim;
        border-width: Theme.eight ? 3px : 1px;
        border-radius: Theme.modern ? 8px : 0px;
        VerticalLayout {
            padding: 8px * root.zoom; spacing: 4px * root.zoom;
            Text {
                text: root.heading; color: root.ink; font-family: root.japanese ? "" : Theme.heading;
                font-size: 15px * root.zoom; horizontal-alignment: center;
            }
            Text {
                text: root.roll.known ? root.roll.total + "/60" : "--/60";
                color: root.roll.known ? Theme.text : Theme.text-dim;
                font-size: 23px * root.zoom; font-weight: 700; font-family: Theme.heading;
                horizontal-alignment: center;
            }
            Text {
                text: !root.roll.known ? (root.japanese ? "読取待ち" : "Waiting for DVs")
                    : (root.japanese ? "遅延 " : "Delay ") + root.roll.delay;
                color: Theme.text-body; font-size: 13px * root.zoom; horizontal-alignment: center;
            }
            Rectangle { background: Theme.line-dim; height: 1px; }
            for value[i] in [root.roll.attack, root.roll.defense, root.roll.speed, root.roll.special, root.roll.hp]: HorizontalLayout {
                spacing: 4px * root.zoom;
                Text {
                    text: root.japanese ? ["攻撃","防御","速さ","特殊","HP"][i] : ["ATK","DEF","SPD","SPC","HP"][i];
                    color: i == 4 ? Theme.text-dim : Theme.text-body;
                    width: 31px * root.zoom; font-size: 13px * root.zoom; vertical-alignment: center;
                }
                VerticalLayout {
                    alignment: center; horizontal-stretch: 1;
                    Rectangle {
                        height: 9px * root.zoom; background: Theme.muted;
                        Rectangle {
                            x: 0px; width: parent.width * min(15,max(0,value)) / 15;
                            background: i == 4 ? Theme.text-dim : root.fill;
                        }
                        for mark in (Theme.modern ? 0 : 14): Rectangle {
                            x: round((mark + 1) * parent.width / 15 / 1px) * 1px;
                            width: 1px; background: Theme.background;
                        }
                    }
                }
                Text {
                    text: root.roll.known ? "" + value : "-"; horizontal-alignment: right;
                    color: i == 4 ? Theme.text-dim : Theme.text;
                    font-size: 14px * root.zoom; font-weight: 600;
                    width: 20px * root.zoom; vertical-alignment: center;
                }
            }
            Rectangle {
                height: 21px * root.zoom;
                background: root.roll.shiny || root.roll.capsule ? Theme.accent : Theme.surface;
                Text {
                    text: !root.roll.known ? "-" : root.roll.shiny ? (root.japanese ? "色違い" : "SHINY")
                        : root.roll.capsule ? (root.japanese ? "第2世代で色違い" : "SHINY IN GEN 2")
                        : (root.japanese ? "通常色" : "REGULAR");
                    color: root.roll.shiny || root.roll.capsule ? Theme.background : Theme.text-body;
                    font-size: 13px * root.zoom; font-weight: 600;
                    horizontal-alignment: center; vertical-alignment: center;
                }
            }
        }
    }

    export component App inherits Window {
        icon: @image-url("assets/mark.svg");
        title: "Brutémon";
        preferred-width: 1120px; preferred-height: 700px;
        min-width: 900px; min-height: 600px;
        background: Theme.background;
        default-font-size: 14px;

        in property <string> buddy-name: "Brute";
        in property <int> avatar;
        in property <bool> guide-visible: true;
        in property <bool> still-portraits;
        private property <bool> low-hp: root.team.length > 0 && root.team[0].max-hp > 0
            && root.team[0].hp > 0 && root.team[0].hp * 5 <= root.team[0].max-hp;
        in property <int> team-reaction: -1;
        private property <int> play-reaction: root.failed ? 4 : root.panel == "result" ? 2
            : root.low-hp ? 40 : root.team-reaction >= 0 ? root.team-reaction : root.panel == "search-setup" ? 32
            : root.owner-kind == 1 ? 6 : root.owner-kind == 2 ? 13 : 0;
        in property <image> game-image;
        in property <string> game-line: "Starting your session";
        in property <string> save-line;
        in property <bool> save-warning: false;
        in property <string> owner-text: "You";
        // 0 you, 1 co-player, 2 paused, 3 stopped
        in property <int> owner-kind: 0;
        in property <int> pad-layout;
        private property <string> pad-confirm: root.pad-layout == 3 ? "×" : root.pad-layout == 6 ? root.label-for("South","下") : "A";
        private property <string> pad-back: root.pad-layout == 3 ? "○" : root.pad-layout == 6 ? root.label-for("West","左") : "B";
        private property <string> pad-menu: root.pad-layout == 3 ? "□" : root.pad-layout == 1 ? "Y" : root.pad-layout == 6 || root.pad-layout == 0 ? "H" : "X";
        private property <string> pad-stop: root.pad-layout == 3 ? "△" : root.pad-layout == 1 ? "X" : "Y";
        private property <string> pad-actions: root.pad-confirm + root.label-for("  Select     ","  決定     ") + root.pad-back + root.label-for("  Back","  戻る");
        private property <string> pad-guide: root.panel == "search-setup" ? root.label-for("Left/Right  Change     L/R  100     ","左右  変更     L/R  100     ") + root.pad-actions
            : root.panel == "tasks" ? root.label-for("Up/Down  Choose     ","上下  選択     ") + root.pad-actions
            : root.panel == "result" ? root.pad-back + root.label-for("  Not now","  あとで")
            : root.panel == "task" ? (root.pad-layout == 6 ? root.label-for("Hold Start + Select to take control","スタートとセレクトを長押しで交代") : root.pad-stop + root.label-for("  Take control","  操作を取り戻す"))
            : root.pad-confirm + " = A     " + root.pad-back + " = B" + (root.tasks-supported ? "     " + root.pad-menu + root.label-for("  Hand over","  相棒に任せる") : "") + (root.pad-layout == 6 ? "" : "     " + root.pad-stop + (root.owner-kind == 2 ? root.label-for("  Resume","  再開") : root.label-for("  Pause","  一時停止")));
        in property <string> speed-text: "1x";
        in property <bool> failed: false;
        in property <bool> recovering: false;
        in property <bool> closing: false;
        in property <bool> close-failed: false;
        in property <bool> show-hint: true;
        in-out property <bool> help-open: false;
        in-out property <bool> japanese;
        pure function label-for(en: string, ja: string) -> string {
            return root.japanese ? ja : en;
        }
        in-out property <bool> details-open: false;
        in property <string> details-text;
        in property <[TeamMember]> team;
        in property <string> team-note: "Your team appears once the game shows it.";

        // play, tasks, search-setup, task, result
        in-out property <string> panel: "play";
        in property <string> activity-title: "Starting";
        in property <string> activity-text;
        in property <bool> progress-visible: false;
        in property <float> progress: 0;
        in property <string> progress-text;
        in property <[string]> facts;
        in property <[StatBar]> stats;
        in property <string> stats-title;
        in property <string> primary-text: "Take control";
        in property <[TaskOption]> tasks;
        in property <[string]> events;
        in-out property <bool> library-open: false;
        in property <[string]> library-dex: ["Reading the saved revisions."];
        in property <string> library-proof-badge;
        in property <string> library-proof-note;
        in property <[SaveRow]> library-saves;
        in property <[string]> library-cartridge;

        in-out property <int> art-style <=> Theme.art-style;
        in property <string> theme-name: "Night";
        in property <bool> theme-dark: true;
        in property <int> theme-index;
        in property <[string]> theme-names;
        out property <bool> system-dark;
        callback select-theme(int);

        in property <bool> shiny-supported: false;
        // False for a game with no task to hand over yet.
        in property <bool> tasks-supported: true;
        in property <bool> choose-starter: false;
        in property <bool> kanto-starters: false;
        in-out property <int> hunt-target: 0;
        in-out property <int> hunt-starter: 0;
        in-out property <int> hunt-budget: 3;
        in-out property <int> batch-size: 100;
        in-out property <int> hunt-mode: 0;
        in-out property <int> hunt-limit: 500;
        in property <int> budget-id;
        in property <bool> budget-yes;
        callback budget-input(int, int);
        in-out property <int> hunt-workers: 8;
        in-out property <string> hunt-nickname;

        in property <HuntRoll> hunt-latest;
        in property <HuntRoll> hunt-best;
        in property <bool> hunt-running;
        private property <bool> has-rolls: root.live-hunt && root.hunt-running;
        // Commit a size tier on resize. Binding the button's preferred
        // width back to the live window size creates a layout cycle.
        private property <float> monitor-scale: 1;
        private property <float> hunt-zoom: root.has-rolls ? root.monitor-scale : 1;
        function size-monitor() {
            root.monitor-scale = root.width >= 1650px && root.height >= 960px ? 1.45
                : root.width >= 1230px && root.height >= 750px ? 1.15 : 1;
        }
        changed width => { root.size-monitor(); }
        changed height => { root.size-monitor(); }
        in property <string> hunt-clock;
        in property <string> hunt-pace;
        in property <bool> hunt-waiting;
        private property <length> activity-y;
        private property <length> activity-end;
        private property <bool> live-hunt: root.show-active && root.show-phase == 1;
        in property <bool> show-active: false;
        // 0 dot map (first), 1 wall of games
        in-out property <int> show-view: 0;
        in property <bool> show-shared;
        // 0 = 12 tiles, 1 = 24 tiles (default), 2 = 48 tiles
        in-out property <int> show-wall-size: 1;
        // 0 idle, 1 hunting, 2 hit/replay, 3 keep card
        in property <int> show-phase: 0;
        in property <image> show-dot-image;
        in property <image> show-wall-image;
        in property <string> show-wall-label;
        in property <string> show-hover-text: "Point at any dot to see which starter and try it was.";
        in property <string> show-replay-badge: "REPLAY";
        in property <string> show-replay-caption;
        in property <bool> show-replay-paused: false;
        in property <string> show-replay-speed: "1x";
        in property <string> show-celebration-title;
        in property <string> show-celebration-subtitle;
        in property <[string]> show-near-misses;
        in property <string> nickname-note: "Leave blank to keep the game's default name.";

        in-out property <bool> flash-limiter-enabled: true;
        in-out property <bool> reduced-motion: false;
        in-out property <bool> clean-capture: false;
        in property <int> flashes-limited: 0;
        in-out property <bool> story-open: false;
        in-out property <bool> fanout-open: false;
        in-out property <bool> fanout-muted: false;
        in property <image> story-image;
        in property <image> fanout-image;
        in property <string> story-summary-text;
        in property <string> fanout-summary-text;
        in property <[string]> fanout-branches;
        in-out property <int> fanout-pick-index: 0;

        callback key-input(int, bool);
        callback takeover-key();
        callback toggle-flash-limiter();
        callback toggle-reduced-motion();
        callback toggle-clean-capture();
        callback toggle-story-view();
        callback toggle-fanout-view();
        callback toggle-fanout-mute();
        callback pick-fanout-winner(int);
        callback open-set-aside-branch();
        callback release-keys();
        out property <bool> review-focus: game-input.has-focus;
        out property <bool> shortcuts-enabled: game-input.has-focus && !root.library-open && !root.help-open && (root.panel == "play" || root.panel == "task");
        out property <bool> menu-focus: game-input.has-focus && !root.help-open && !root.library-open;
        in-out property <int> task-cursor: 0;
        in-out property <int> setup-row: 0;
        changed hunt-mode => { if root.setup-row == 5 && root.hunt-mode != 1 { root.setup-row = 4; } }
        changed hunt-budget => { if root.setup-row == 3 && root.hunt-budget != 4 { root.setup-row = 2; } }
        callback panel-step(int);
        function move-setup(step: int) {
            // Skip hidden rows. Always leave a reachable confirm row.
            let next = Math.mod(root.setup-row + step + 8,8);
            if (next == 1 && !root.choose-starter) || (next == 3 && root.hunt-budget != 4) || (next == 5 && root.hunt-mode != 1) {
                root.setup-row = next + step;
            } else { root.setup-row = next; }
        }
        function edit-setup(step: int) {
            if root.setup-row == 0 {
                let choices = root.shiny-supported ? 3 : 2;
                root.hunt-target = Math.mod(root.hunt-target + step + choices,choices);
            }
            if root.setup-row == 1 && root.choose-starter { root.hunt-starter = Math.mod(root.hunt-starter + step + 3,3); }
            if root.setup-row == 2 { root.hunt-budget = Math.mod(root.hunt-budget + step + 5,5); }
            if root.setup-row == 3 && root.hunt-budget == 4 { root.batch-size = Math.clamp(root.batch-size + step,1,5000000); }
            if root.setup-row == 4 { root.hunt-mode = 1 - root.hunt-mode; }
            if root.setup-row == 5 && root.hunt-mode == 1 { root.hunt-limit = Math.clamp(root.hunt-limit + step,1,5000000); }
            if root.setup-row == 6 { root.hunt-workers = Math.clamp(root.hunt-workers + step,1,16); }
        }
        panel-step(step) => {
            if step == 2 && (root.panel == "tasks" || root.panel == "search-setup")
                && !root.library-open && !root.help-open && !root.failed && !root.closing
                && !root.clean-capture && root.owner-kind != 1 {
                root.cancel-pending();
                root.panel = root.panel == "search-setup" && !root.recovering && !root.close-failed ? "tasks" : "play";
                root.focus-game();
                return;
            }
            if root.close-failed { return; }
            if root.library-open || root.help-open || root.failed || root.closing || root.recovering || root.clean-capture || root.owner-kind != 0 { return; }
            if root.panel == "result" && step == 2 { root.later-result(); root.focus-game(); return; }
            if root.panel == "play" && step == 5 && root.tasks-supported {
                root.details-open = false;
                root.release-keys();
                root.task-cursor = root.tasks.length > 1 && !root.tasks[0].available && root.tasks[1].available ? 1 : 0;
                root.panel = "tasks";
                root.focus-game();
                return;
            }
            if root.panel == "tasks" {
                if root.tasks.length == 0 { return; }
                if Math.abs(step) == 1 {
                    root.task-cursor = Math.mod(root.task-cursor + step + root.tasks.length,root.tasks.length);
                }
                if step == 0 && root.task-cursor < root.tasks.length && root.tasks[root.task-cursor].available {
                    root.setup-row = 0; root.choose-task(root.task-cursor); root.focus-game();
                }
                return;
            }
            if root.panel == "search-setup" {
                if Math.abs(step) == 1 { root.move-setup(step); }
                if Math.abs(step) == 3 { root.edit-setup(step > 0 ? 1 : -1); }
                if Math.abs(step) == 4 && (root.setup-row == 3 || root.setup-row == 5) { root.edit-setup(step > 0 ? 100 : -100); }
                if step == 0 {
                    if root.setup-row == 7 { root.start-hunt(); root.focus-game(); }
                    else { root.move-setup(1); }
                }
            }
        }
        callback focus-game();
        callback cancel-pending();
        callback resume-recovered();
        callback retry-close();
        callback toggle-pause();
        callback export-save();
        callback open-library();
        callback force-close();
        callback cycle-speed();
        callback choose-task(int);
        callback start-hunt();
        callback take-control();
        callback keep-result();
        callback search-more();
        callback later-result();
        callback set-show-view(int);
        callback set-show-wall-size(int);
        callback show-inspect(float, float);
        callback toggle-replay-pause();
        callback cycle-replay-speed();

        focus-game => { game-input.focus(); }
        // A portal may report the platform preference after the window opens.
        // Leave the native binding intact until an explicit override. Once
        // overridden, keep the last system value separate from our own writes.
        private property <bool> follows-platform: true;
        private property <bool> platform-dark: Palette.color-scheme == ColorScheme.dark;
        init => { root.system-dark = root.platform-dark; root.size-monitor(); }
        changed platform-dark => {
            if root.follows-platform {
                root.system-dark = root.platform-dark;
                root.select-theme(0);
            }
        }
        changed theme-index => {
            if root.theme-index != 0 { root.follows-platform = false; }
            if !root.follows-platform {
                Palette.color-scheme = root.theme-dark ? ColorScheme.dark : ColorScheme.light;
            }
        }
        changed theme-dark => {
            if !root.follows-platform {
                Palette.color-scheme = root.theme-dark ? ColorScheme.dark : ColorScheme.light;
            }
        }

        function key-code(text: string) -> int {
            if text == Key.UpArrow { return 64; }
            if text == Key.DownArrow { return 128; }
            if text == Key.LeftArrow { return 32; }
            if text == Key.RightArrow { return 16; }
            if text == "z" || text == "Z" { return 1; }
            if text == "x" || text == "X" { return 2; }
            if text == Key.Return { return 8; }
            if text == " " { return 4; }
            if text == "e" || text == "E" { return 256; }
            if text == "q" || text == "Q" { return 512; }
            return 0;
        }

        private property <bool> game-themes;
        private property <int> game-family: -1;
        private property <[int]> game-indices: self.game-family == 0 ? [0,1,2,6,7,8] : self.game-family == 1 ? [10,11,9] : self.game-family == 2 ? [3,4,5] : [12,13,14];
        game-appearance := PopupWindow {
            close-policy: close-on-click-outside;
            x: root.width - 380px; y: 64px; width: 360px;
            Rectangle {
                background: Theme.surface-popover; border-radius: 0px; border-width: 1px; border-color: Theme.line;
                VerticalLayout {
                    padding: 14px; spacing: 10px;
                    Text { text: root.label-for("Game settings", "ゲーム設定"); color: Theme.text; font-family: root.japanese ? "" : Theme.heading; font-size: 18px; font-weight: 700; }
                    Button { text: root.game-themes ? (root.game-family < 0 ? root.label-for("Back to game settings", "ゲーム設定に戻る") : root.label-for("Back to colors", "配色に戻る")) : root.label-for("Theme  ·  ", "テーマ  ·  ") + root.theme-name; clicked => { if root.game-family >= 0 { root.game-family = -1; } else { root.game-themes = !root.game-themes; } } }
                    if root.game-themes: StylePicker { picked(i) => { root.art-style = i; } }
                    if root.game-themes && root.game-family < 0: Appearance {
                        names: [root.label-for("System", "システム"), root.label-for("Consoles", "ゲーム機"), "Wada 1933", root.label-for("My palettes", "マイパレット")]; selected: -1;
                        choose(index) => { root.game-family = index; }
                    }
                    if root.game-themes && root.game-family >= 0: VerticalLayout {
                        spacing: 5px;
                        for index in root.game-indices: Button {
                            text: root.theme-names[index]; primary: index == root.theme-index;
                            clicked => { root.select-theme(index); game-appearance.close(); root.focus-game(); }
                        }
                    }
                    if !root.game-themes: Button { text: root.flash-limiter-enabled ? root.label-for("Flash limiter: On", "点滅を抑える：オン") : root.label-for("Flash limiter: Off", "点滅を抑える：オフ"); clicked => { root.toggle-flash-limiter(); } }
                    if !root.game-themes: Button { text: root.reduced-motion ? root.label-for("Reduced motion: On", "動きを減らす：オン") : root.label-for("Reduced motion: Off", "動きを減らす：オフ"); clicked => { root.toggle-reduced-motion(); } }
                }
            }
        }

        more-menu := PopupWindow {
            x: root.width - 276px; y: 64px; width: 260px;
            Rectangle {
                background: Theme.surface-popover; border-radius: 0px; border-width: 1px; border-color: Theme.line-dim;
                VerticalLayout {
                    padding: 8px; spacing: 6px;
                    Button { height: 32px; text: root.label-for("Controls help", "操作方法"); clicked => { root.library-open = false; root.help-open = true; } }
                    Button { height: 32px; text: root.label-for("Library and saves", "ライブラリとセーブ"); accessible-label: root.label-for("Library: what your saved games hold, read only", "セーブの内容を確認します。閲覧専用です。"); clicked => { root.help-open = false; root.story-open = false; root.fanout-open = false; root.library-open = true; root.open-library(); } }
                    Button { height: 32px; text: root.clean-capture ? root.label-for("Exit clean 1080p capture", "1080p 表示を終了") : root.label-for("Clean 1080p capture", "ゲームのみ表示（1080p）"); accessible-label: root.label-for("Chrome-free 1080p local window. Connects to nothing.", "操作パネルを隠します。外部には接続しません。"); clicked => { root.toggle-clean-capture(); root.focus-game(); } }
                    Button { height: 32px; text: root.story-open ? root.label-for("Close story view", "ストーリーを閉じる") : root.label-for("Crystal story view", "クリスタルのストーリー"); clicked => { root.help-open = false; root.library-open = false; root.toggle-story-view(); root.focus-game(); } }
                    Button { height: 32px; text: root.fanout-open ? root.label-for("Close fan-out view", "分岐を閉じる") : root.label-for("Fan-out & family tree", "分岐と系統図"); clicked => { root.help-open = false; root.library-open = false; root.toggle-fanout-view(); root.focus-game(); } }
                    Button { height: 32px; text: root.label-for("Export saved progress", "セーブを書き出す"); enabled: !root.failed && !root.closing && !root.recovering; clicked => { root.export-save(); } }
                    Button { height: 32px; text: root.details-open ? root.label-for("Hide details", "詳細を隠す") : root.label-for("Show details", "詳細を表示"); clicked => { root.details-open = !root.details-open; } }
                }
            }
        }

        VerticalLayout {
            padding: root.clean-capture ? 0px : 16px;
            spacing: root.clean-capture ? 0px : 14px;

            if !root.clean-capture: HorizontalLayout {
                height: 44px; spacing: 12px;
                if !root.guide-visible: Image { source: @image-url("assets/mark.svg"); width: 40px; height: 40px; }
                if root.guide-visible: Portrait { avatar: root.avatar; width: 44px; height: 44px;
                    motion: !root.still-portraits && !root.reduced-motion; reaction: root.play-reaction; }
                VerticalLayout {
                    alignment: center; horizontal-stretch: 1;
                    Text { text: root.game-line; color: Theme.text; font-family: Theme.heading; font-size: 16px; font-weight: 600; overflow: elide; }
                    Text { text: root.save-line; color: root.save-warning ? Theme.warning : Theme.text-dim; font-size: 12px; overflow: elide; }
                }
                VerticalLayout {
                    alignment: center;
                    Rectangle {
                        width: 190px; height: 32px; border-radius: 0px; border-width: 1px;
                        background: root.owner-kind == 1 ? Theme.info-dim : root.owner-kind == 0 ? Theme.accent-dim : Theme.muted;
                        border-color: root.owner-kind == 1 ? Theme.info : root.owner-kind == 0 ? Theme.accent : Theme.line-dim;
                        accessible-role: text;
                        accessible-label: root.label-for("Controller: ", "操作：") + root.owner-text;
                        Text {
                            text: root.label-for("Controller: ", "操作：") + root.owner-text; font-size: 13px; font-weight: 600;
                            color: root.owner-kind == 1 ? Theme.info-bright : root.owner-kind == 0 ? Theme.accent-bright : Theme.text-body;
                            horizontal-alignment: center; vertical-alignment: center;
                        }
                    }
                }
                Button {
                    text: root.owner-kind == 2 ? root.label-for("Resume", "再開") : root.label-for("Pause", "一時停止"); width: 92px;
                    accessible-label: root.owner-kind == 2 ? root.label-for("Resume the game", "ゲームを再開") : root.label-for("Pause the game", "ゲームを一時停止");
                    enabled: !root.failed && !root.closing && !root.recovering && !root.close-failed;
                    clicked => { root.toggle-pause(); root.focus-game(); }
                }
                Button {
                    text: root.speed-text; width: 64px;
                    accessible-label: root.label-for("Game speed. Faster speeds mute audio.", "ゲーム速度。倍速時は音声がオフになります。");
                    enabled: !root.failed && !root.closing;
                    clicked => { root.cycle-speed(); root.focus-game(); }
                }
                Button { icon: @image-url("assets/gear.svg"); width: 42px; accessible-label: root.label-for("Game settings", "ゲーム設定"); clicked => { root.game-themes = false; root.game-family = -1; game-appearance.show(); } }
                Button { text: root.label-for("More", "その他"); width: 76px; accessible-label: root.label-for("More: library, export, views, controls help", "その他：ライブラリ、書き出し、表示、操作方法"); clicked => { more-menu.show(); } }
            }

            HorizontalLayout {
                spacing: root.clean-capture ? 0px : 16px; vertical-stretch: 1;

                VerticalLayout {
                    horizontal-stretch: 1; spacing: root.clean-capture ? 0px : 8px;
                    Rectangle {
                        vertical-stretch: 1; background: Theme.screen-bg;
                        border-radius: 0px;
                        border-width: root.clean-capture ? 0px : 1px; border-color: Theme.line;
                        game-input := FocusScope {
                            accessible-role: groupbox;
                            accessible-label: root.label-for("Game screen. Arrow keys move, Z is A, X is B, Enter is Start, Space is Select, Q is L, E is R on GBA. During a hunt, T, the top face button or Stop search takes control.", "ゲーム画面。方向キーで移動。Z は A、X は B、Enter はスタート、スペースはセレクト。GBA では Q が L、E が R。探索中は T、上のフェイスボタン、または停止ボタンで操作を取り戻せます。");
                            property <int> game-scale: max(1, min(floor((self.width - 16px) / 160px), floor((self.height - 16px) / 144px)));
                            key-pressed(event) => {
                                if event.modifiers.control || event.modifiers.alt || event.modifiers.meta { return reject; }
                                if root.panel == "task" || root.panel == "play" {
                                    if event.text == Key.PageUp { root.activity-y = min(0px,root.activity-y + 120px); return accept; }
                                    if event.text == Key.PageDown { root.activity-y = max(root.activity-end,root.activity-y - 120px); return accept; }
                                }
                                if event.text == Key.Escape && root.clean-capture { root.toggle-clean-capture(); return accept; }
                                if event.text == "t" || event.text == "T" { if !event.repeat { root.takeover-key(); } return accept; }
                                if (event.text == "p" || event.text == "P") && root.shortcuts-enabled && !root.recovering {
                                    if !event.repeat { root.toggle-pause(); }
                                    return accept;
                                }
                                let code = root.key-code(event.text);
                                if root.panel == "play" && (event.text == "h" || event.text == "H") && root.menu-focus {
                                    if !event.repeat { root.panel-step(5); }
                                    return accept;
                                }
                                if root.panel == "result" {
                                    if !event.repeat && root.owner-kind == 0 && (event.text == Key.Escape || code == 2) {
                                        root.panel-step(2);
                                    }
                                    return accept;
                                }
                                if root.panel == "tasks" || root.panel == "search-setup" {
                                    if event.repeat { return accept; }
                                    if event.text == Key.Escape || code == 2 { root.panel-step(2); }
                                    if code == 1 || code == 8 { root.panel-step(0); }
                                    if code == 64 { root.panel-step(-1); }
                                    if code == 128 { root.panel-step(1); }
                                    if code == 32 { root.panel-step(-3); }
                                    if code == 16 { root.panel-step(3); }
                                    if code == 512 { root.panel-step(-4); }
                                    if code == 256 { root.panel-step(4); }
                                    return accept;
                                }
                                if root.panel == "budget" {
                                    if !event.repeat {
                                        root.budget-input(root.budget-id, event.text == Key.Escape ? 2 : event.text == Key.Return ? 1 : code);
                                    }
                                    return accept;
                                }
                                if code != 0 {
                                    // Key-down state persists until release. An OS repeat after a
                                    // panel closes must not become a fresh game press.
                                    if !event.repeat { root.key-input(code, true); }
                                    return accept;
                                }
                                return reject;
                            }
                            key-released(event) => {
                                let code = root.key-code(event.text);
                                if code != 0 {
                                    if root.panel == "play" || root.panel == "task" { root.key-input(code, false); }
                                    return accept;
                                }
                                return reject;
                            }
                            focus-lost => { root.release-keys(); }
                            if !root.show-active: Image {
                                width: parent.game-scale * 160px;
                                height: parent.game-scale * 144px;
                                x: (parent.width - self.width) / 2;
                                y: (parent.height - self.height) / 2;
                                source: root.game-image; image-fit: contain; image-rendering: pixelated;
                            }
                        }
                        if root.show-active && !root.help-open && !root.library-open: Rectangle {
                            background: Theme.screen-bg; border-radius: 0px;
                            border-width: root.show-phase >= 2 ? 3px : 1px;
                            border-color: root.show-phase >= 2 ? Theme.accent : Theme.line;
                            VerticalLayout {
                                padding: 12px; spacing: 10px;

                                if root.has-rolls && root.progress-visible: VerticalLayout {
                                    spacing: 5px;
                                    HorizontalLayout {
                                        spacing: 8px;
                                        Text { text: root.progress-text; color: Theme.text; font-family: root.japanese ? "" : Theme.heading; font-size: 18px * root.hunt-zoom; font-weight: 700; overflow: elide; horizontal-stretch: 1; }
                                        Text { text: root.hunt-clock; color: Theme.accent-bright; font-size: 15px * root.hunt-zoom; font-weight: 600; }
                                    }
                                    Meter { fraction: root.progress; fill: Theme.accent; }
                                    Text { text: root.hunt-pace; color: root.hunt-waiting ? Theme.warning : Theme.text-body; font-size: 14px * root.hunt-zoom; overflow: elide; }
                                }
                                if root.show-phase == 1: HorizontalLayout {
                                    spacing: 8px;
                                    Button {
                                        text: root.label-for("Dot map", "分布図"); primary: root.show-view == 0;
                                        height: 32px * root.hunt-zoom; label-size: 15px * root.hunt-zoom;
                                        clicked => { root.show-view = 0; root.set-show-view(0); root.focus-game(); }
                                    }
                                    if root.show-shared: Body { text: root.label-for("Shared batch / played attempts", "共有枠で試行中"); vertical-alignment: center; }
                                    if !root.show-shared: Button {
                                        text: root.label-for("Wall of games", "リプレイ一覧"); primary: root.show-view == 1;
                                        height: 32px * root.hunt-zoom; label-size: 15px * root.hunt-zoom;
                                        clicked => { root.show-view = 1; root.set-show-view(1); root.focus-game(); }
                                    }
                                    if root.show-view == 1: HorizontalLayout {
                                        spacing: 4px;
                                        Button {
                                            text: "12"; width: 44px * root.hunt-zoom; height: 32px * root.hunt-zoom; label-size: 15px * root.hunt-zoom; primary: root.show-wall-size == 0;
                                            clicked => { root.show-wall-size = 0; root.set-show-wall-size(0); root.focus-game(); }
                                        }
                                        Button {
                                            text: "24"; width: 44px * root.hunt-zoom; height: 32px * root.hunt-zoom; label-size: 15px * root.hunt-zoom; primary: root.show-wall-size == 1;
                                            clicked => { root.show-wall-size = 1; root.set-show-wall-size(1); root.focus-game(); }
                                        }
                                        Button {
                                            text: "48"; width: 44px * root.hunt-zoom; height: 32px * root.hunt-zoom; label-size: 15px * root.hunt-zoom; primary: root.show-wall-size == 2;
                                            clicked => { root.show-wall-size = 2; root.set-show-wall-size(2); root.focus-game(); }
                                        }
                                    }
                                    Rectangle { horizontal-stretch: 1; }
                                    if root.show-view == 1 && root.show-wall-label != "": Text {
                                        text: root.show-wall-label; color: Theme.text-body;
                                        font-size: 13px * root.hunt-zoom; overflow: elide; vertical-alignment: center;
                                    }
                                }

                                if root.show-phase >= 2: HorizontalLayout {
                                    spacing: 8px;
                                    Rectangle {
                                        width: 84px; height: 28px; border-radius: 0px;
                                        background: Theme.accent-dim; border-width: 1px; border-color: Theme.accent;
                                        Text {
                                            text: "FOUND"; color: Theme.accent-bright;
                                            font-size: 12px; font-weight: 700; letter-spacing: 1px;
                                            horizontal-alignment: center; vertical-alignment: center;
                                        }
                                    }
                                    Rectangle {
                                        width: 84px; height: 28px; border-radius: 0px;
                                        background: Theme.info-dim; border-width: 1px; border-color: Theme.info;
                                        Text {
                                            text: root.show-replay-badge; color: Theme.info-bright;
                                            font-size: 12px; font-weight: 700; letter-spacing: 1px;
                                            horizontal-alignment: center; vertical-alignment: center;
                                        }
                                    }
                                    Text {
                                        text: root.show-replay-caption; color: Theme.text-body;
                                        font-size: 12px; vertical-alignment: center; horizontal-stretch: 1; overflow: elide;
                                    }
                                    Button {
                                        text: root.show-replay-paused ? "Resume" : "Pause"; width: 78px; height: 28px;
                                        clicked => { root.toggle-replay-pause(); }
                                    }
                                    Button {
                                        text: root.show-replay-speed; width: 52px; height: 28px;
                                        clicked => { root.cycle-replay-speed(); }
                                    }
                                }

                                if root.show-phase == 1 && root.show-view == 0: VerticalLayout {
                                    vertical-stretch: 1; spacing: 6px;
                                    Rectangle {
                                        vertical-stretch: 1; background: Theme.background; border-radius: 0px;
                                        border-width: 1px; border-color: Theme.line;
                                        dot-area := TouchArea {
                                            // Match the contained image, excluding the letterbox.
                                            width: min(parent.width, parent.height * root.show-dot-image.width / max(1, root.show-dot-image.height));
                                            height: min(parent.height, parent.width * root.show-dot-image.height / max(1, root.show-dot-image.width));
                                            x: (parent.width - self.width) / 2;
                                            y: (parent.height - self.height) / 2;
                                            moved => {
                                                root.show-inspect(
                                                    self.mouse-x / max(1px, self.width),
                                                    self.mouse-y / max(1px, self.height)
                                                );
                                            }
                                            Image {
                                                width: parent.width; height: parent.height;
                                                source: root.show-dot-image; image-fit: contain;
                                            }
                                        }
                                    }
                                    HorizontalLayout {
                                        spacing: 12px;
                                        Text { text: root.label-for("Y   ATK  (0-15)     X   DEF + SPD + SPC  (0-45)", "縦  攻撃 (0-15)   横  防御＋速さ＋特殊 (0-45)"); color: Theme.text-body; font-size: 12px * root.hunt-zoom; overflow: elide; horizontal-stretch: 1; }
                                        Text { text: root.label-for("Dots   Attempts      Ring   Best or hit", "点   試行    枠   最良または達成"); color: Theme.text-body; font-size: 12px * root.hunt-zoom; }
                                    }
                                }

                                if root.show-phase == 1 && root.show-view == 1: Rectangle {
                                    vertical-stretch: 1; background: Theme.screen-bg;
                                    Image {
                                        width: parent.width; height: parent.height;
                                        source: root.show-wall-image; image-fit: contain; image-rendering: pixelated;
                                    }
                                }

                                if root.show-phase >= 2: Rectangle {
                                    vertical-stretch: 1; background: Theme.background; border-radius: 0px;
                                    border-width: 2px; border-color: Theme.accent-dim;
                                    property <int> replay-scale: max(1, min(floor((self.width - 16px) / 160px), floor((self.height - 16px) / 144px)));
                                    Image {
                                        width: parent.replay-scale * 160px;
                                        height: parent.replay-scale * 144px;
                                        x: (parent.width - self.width) / 2;
                                        y: (parent.height - self.height) / 2;
                                        source: root.game-image; image-fit: contain; image-rendering: pixelated;
                                    }
                                }

                                if root.show-phase == 1: Text {
                                    text: (root.show-shared ? root.label-for("No extra replays","追加再生なし")
                                        : root.show-view == 0 ? root.label-for("Right   Wall of games","右   リプレイ一覧")
                                        : root.label-for("Left   Dot map      Up / Down   Wall size","左   分布図      上下   表示数"))
                                        + root.label-for("      T / Top button   Stop","      T / 上のボタン   停止");
                                    color: Theme.accent-bright; font-size: 14px * root.hunt-zoom; horizontal-alignment: center;
                                }
                                if root.show-phase == 1 && root.show-view == 0: Text {
                                    text: root.show-hover-text; color: Theme.text-body;
                                    font-size: 13px * root.hunt-zoom; horizontal-alignment: center; overflow: elide;
                                }
                                if root.show-phase == 1 && root.show-view == 1: Text {
                                    text: root.label-for("Each tile replays a sample from the search checkpoint.", "探索のチェックポイントから試行の一部を再生しています。");
                                    color: Theme.text-dim; font-size: 13px * root.hunt-zoom; horizontal-alignment: center; overflow: elide;
                                }
                                if root.show-phase >= 2: VerticalLayout {
                                    spacing: 2px;
                                    Text {
                                        text: root.show-celebration-title; color: Theme.accent-bright;
                                        font-family: Theme.heading; font-size: 16px; font-weight: 600; horizontal-alignment: center;
                                    }
                                    Text {
                                        text: root.show-celebration-subtitle; color: Theme.text-body;
                                        font-size: 12px; horizontal-alignment: center; overflow: elide;
                                    }
                                }
                            }
                        }
                        if root.story-open && !root.clean-capture && !root.help-open && !root.library-open: Rectangle {
                            background: Theme.background; border-radius: 0px;
                            accessible-role: groupbox;
                            accessible-label: "Crystal story view showing goal, team, legal options, chooser, pacing, and timeline markers.";
                            VerticalLayout {
                                padding: 10px; spacing: 8px;
                                HorizontalLayout {
                                    spacing: 8px;
                                    Text { text: root.story-summary-text; color: Theme.text-body; font-size: 12px; horizontal-stretch: 1; vertical-alignment: center; overflow: elide; }
                                    Button { text: "Close"; width: 80px; height: 28px; clicked => { root.toggle-story-view(); root.focus-game(); } }
                                }
                                Image {
                                    vertical-stretch: 1;
                                    source: root.story-image; image-fit: contain;
                                }
                            }
                        }
                        if root.fanout-open && !root.clean-capture && !root.help-open && !root.library-open: Rectangle {
                            background: Theme.background; border-radius: 0px;
                            accessible-role: groupbox;
                            accessible-label: "Fan-out race and family tree view with 1.4-second delayed recorded effects.";
                            VerticalLayout {
                                padding: 10px; spacing: 8px;
                                HorizontalLayout {
                                    spacing: 6px;
                                    Text { text: "Pick winner:"; color: Theme.text-dim; font-size: 12px; vertical-alignment: center; }
                                    ComboBox { model: root.fanout-branches; current-index <=> root.fanout-pick-index; width: 150px; }
                                    Button { text: "Pick"; width: 60px; height: 28px; clicked => { root.pick-fanout-winner(root.fanout-pick-index); root.focus-game(); } }
                                    Button { text: root.reduced-motion ? "Calm: On" : "Calm: Off"; width: 84px; height: 28px; clicked => { root.toggle-reduced-motion(); root.focus-game(); } }
                                    Button { text: root.fanout-muted ? "Mute: On" : "Mute: Off"; width: 84px; height: 28px; clicked => { root.toggle-fanout-mute(); root.focus-game(); } }
                                    Button { text: "Open set-aside"; width: 112px; height: 28px; clicked => { root.open-set-aside-branch(); root.focus-game(); } }
                                    Rectangle { horizontal-stretch: 1; }
                                    Button { text: "Close"; width: 68px; height: 28px; clicked => { root.toggle-fanout-view(); root.focus-game(); } }
                                }
                                Text { text: root.fanout-summary-text; color: Theme.text-body; font-size: 11px; overflow: elide; }
                                Image {
                                    vertical-stretch: 1;
                                    source: root.fanout-image; image-fit: contain;
                                }
                            }
                        }
                        if root.help-open: Rectangle {
                            background: Theme.background; border-radius: 0px;
                            VerticalLayout {
                                alignment: center; padding: 48px; spacing: 12px;
                                Text { text: root.japanese ? "操作方法" : "Controls"; color: Theme.text; font-family: root.japanese ? "" : Theme.heading; font-size: 22px; font-weight: 600; }
                                Body { text: root.japanese ? "方向キーで移動、Z で A、X で B、Enter でスタート、スペースでセレクト。GBA では Q が L、E が R です。ゲーム画面をクリックしてから操作します。" : "Keyboard: arrow keys move, Z is A, X is B, Enter is Start, Space is Select, Q is L and E is R on GBA. Click the game first so it has keyboard focus."; }
                                Body { text: root.japanese ? "十字キーか左スティックで移動します。GBA では肩ボタンかトリガーが L と R です。設定の「操作」で配置を確認できます。" : "Move with the D-pad or left stick. Shoulders or triggers are L and R on GBA. Check Settings > Controls for your layout."; }
                                Body { text: root.japanese ? "A と B は、NES / SNES では右と下、Xbox・PS5・Steam では下と右、USB two-button では下と左です。" : "A / B by layout: NES / SNES uses east / south. Xbox, PS5 and Steam use south / east. USB two-button uses south / west."; }
                                Body { text: root.japanese ? "トレーニング中はゲームのキーで操作を取り戻せます。探索中やエピソード中は T または停止ボタンを押してください。" : "During training, press a game key to take over. During a hunt or Crystal episode, use T or the Stop button. Use Resume if paused."; }
                                Body { text: root.japanese ? "P で一時停止・再開。上のフェイスボタンでタスクを停止、手動プレイ中は一時停止します。同じボタンで一時停止した場合はもう一度押して再開できます。" : "Press P to pause or resume. The top face button stops an active task or pauses manual play. Press it again to resume a pad pause."; }
                                Body { text: root.japanese ? "探索中やエピソード中にコントローラーを１台だけ接続している場合は、スタートとセレクトの同時長押し（１秒）でも停止できます。" : "With one pad, hold Start + Select for a second to stop a hunt or episode. This never answers a result prompt."; }
                                Body { text: root.japanese ? "探索中、左で分布図、右で一覧に切り替えます。上下で一覧の表示数を変更します。" : "During a hunt, Left shows the dot map. Right shows the wall. Up and Down change its size."; }
                                HorizontalLayout {
                                    alignment: start; spacing: 10px;
                                    Button { text: root.japanese ? "閉じる" : "Got it"; width: 120px; clicked => { root.help-open = false; root.focus-game(); } }
                                    Button { text: root.japanese ? "English" : "日本語 (JA)"; width: 120px; clicked => { root.japanese = !root.japanese; } }
                                }
                            }
                        }
                        if root.library-open: Rectangle {
                            background: Theme.background; border-radius: 0px;
                            accessible-role: groupbox;
                            accessible-label: root.label-for("Library. Read only.", "ライブラリ。閲覧専用です。");
                            VerticalLayout {
                                padding: 24px; spacing: 12px;
                                HorizontalLayout {
                                    spacing: 12px;
                                    VerticalLayout {
                                        horizontal-stretch: 1; spacing: 2px;
                                        Text { text: root.label-for("Library", "ライブラリ"); color: Theme.text; font-family: root.japanese ? "" : Theme.heading; font-size: 22px; font-weight: 600; }
                                        Body { text: root.label-for("Read only. Nothing here changes a save, a Pokémon, or a cartridge.", "閲覧専用です。セーブ、ポケモン、カートリッジの内容は変更しません。"); color: Theme.text-dim; font-size: 12px; }
                                    }
                                    HorizontalLayout {
                                        alignment: start; spacing: 8px;
                                        Button {
                                            text: root.label-for("Export saved progress", "セーブを書き出す");
                                            enabled: !root.failed && !root.closing && !root.recovering;
                                            accessible-label: root.label-for("Export saved progress: writes a cartridge save.sav with receipt, leaving imported clock data on the backup", "カートリッジ用の save.sav と記録を書き出します。取り込んだ時計データはバックアップに残ります。");
                                            clicked => { root.export-save(); }
                                        }
                                        Button { text: root.label-for("Close", "閉じる"); width: 92px; accessible-label: root.label-for("Close the library", "ライブラリを閉じる"); clicked => { root.library-open = false; root.focus-game(); } }
                                    }
                                }
                                Flickable {
                                    vertical-stretch: 1;
                                    content-height: library-content.preferred-height;
                                    library-content := VerticalLayout {
                                        width: parent.width; spacing: 8px; alignment: start;
                                        Caption { text: root.label-for("THIS GAME", "このゲーム"); }
                                        for line in root.library-dex: Body { text: line; }
                                        if root.library-proof-badge != "": Rectangle {
                                            background: Theme.surface;
                                            border-radius: 0px;
                                            border-width: 1px;
                                            border-color: Theme.accent;
                                            accessible-role: text;
                                            accessible-label: root.library-proof-badge + ". " + root.library-proof-note;
                                            VerticalLayout {
                                                padding: 8px; spacing: 2px;
                                                Text { text: root.library-proof-badge; color: Theme.accent-bright; font-size: 12px; font-weight: 600; wrap: word-wrap; }
                                                Body { text: root.library-proof-note; font-size: 11px; }
                                            }
                                        }
                                        Rectangle { height: 6px; }
                                        Caption { text: root.label-for("SAVED GAMES & HISTORY", "セーブと履歴"); }
                                        for save in root.library-saves: VerticalLayout {
                                            spacing: 4px;
                                            accessible-role: groupbox;
                                            accessible-label: save.title + ". " + save.detail;
                                            Text { text: save.title; color: Theme.text; font-size: 14px; font-weight: 600; overflow: elide; }
                                            Body { text: save.detail; font-size: 12px; }
                                            for rev in save.history: Rectangle {
                                                background: Theme.surface;
                                                border-radius: 0px;
                                                border-width: 1px;
                                                border-color: rev.ok ? Theme.line : Theme.accent;
                                                accessible-role: list-item;
                                                accessible-label: rev.accessible-label;
                                                VerticalLayout {
                                                    padding: 8px; spacing: 2px;
                                                    HorizontalLayout {
                                                        spacing: 8px;
                                                        Text { text: rev.label; color: Theme.text; font-size: 12px; font-weight: 600; overflow: elide; horizontal-stretch: 1; }
                                                        Text { text: rev.status; color: rev.ok ? Theme.accent-bright : Theme.accent; font-size: 11px; font-weight: 700; }
                                                    }
                                                    Body { text: rev.detail; font-size: 11px; }
                                                }
                                            }
                                            Rectangle { height: 4px; }
                                        }
                                        Rectangle { height: 6px; }
                                        Caption { text: root.label-for("TAKING A SAVE TO A CARTRIDGE", "実機へのセーブの移行"); }
                                        for line in root.library-cartridge: Body { text: line; font-size: 12px; }
                                    }
                                }
                            }
                        }
                    }
                    if root.show-hint && !root.help-open && !root.library-open && !root.show-active && !root.clean-capture: Text {
                        text: root.pad-layout > 0 ? root.pad-guide : root.label-for("Arrow keys move. Z is A, X is B, Enter is Start, Space is Select. Click the game to play.", "画面をクリックして操作。方向キーで移動、Z は A、X は B、Enter はスタート、スペースはセレクト。");
                        color: root.pad-layout > 0 ? Theme.text-body : Theme.text-muted; font-size: root.pad-layout > 0 ? 16px : 12px; horizontal-alignment: center;
                    }
                }

                if !root.clean-capture: VerticalLayout {
                    width: 340px * root.hunt-zoom; spacing: 12px;

                    if !root.live-hunt: Card {
                        VerticalLayout {
                            padding: 12px; spacing: 7px;
                            Caption { text: root.label-for("TEAM", "手持ち"); }
                            if root.team.length == 0: Body { text: root.team-note; color: Theme.text-dim; font-size: 12px; }
                            for member in root.team: HorizontalLayout {
                                spacing: 8px; height: 20px;
                                Text { text: member.name; color: Theme.text; font-weight: 600; horizontal-stretch: 1; overflow: elide; vertical-alignment: center; }
                                if member.note != "": Text { text: member.note; color: Theme.accent; font-size: 12px; vertical-alignment: center; }
                                Text { text: "Lv " + member.level; color: Theme.text-body; font-size: 12px; width: 40px; vertical-alignment: center; }
                                VerticalLayout {
                                    alignment: center; width: 76px;
                                    Meter {
                                        fraction: member.hp / max(1, member.max-hp);
                                        fill: member.hp * 5 <= member.max-hp ? Theme.error : member.hp * 2 <= member.max-hp ? Theme.warning : Theme.success;
                                    }
                                }
                            }
                        }
                    }

                    Card {
                        vertical-stretch: 1;
                        VerticalLayout {
                            padding: 14px; spacing: 9px;

                            if root.has-rolls: VerticalLayout {
                                spacing: 7px * root.hunt-zoom;
                                Text {
                                    text: root.activity-title; font-family: root.japanese ? "" : Theme.heading;
                                    font-size: 20px * root.hunt-zoom; color: Theme.text; wrap: word-wrap;
                                }
                                HorizontalLayout {
                                    spacing: 8px * root.hunt-zoom;
                                    RollCard { roll: root.hunt-latest; japanese: root.japanese; zoom: root.hunt-zoom; horizontal-stretch: 1; }
                                    RollCard { roll: root.hunt-best; best: true; japanese: root.japanese; zoom: root.hunt-zoom; horizontal-stretch: 1; }
                                }
                                Text {
                                    text: root.label-for("DVs   0 to 15   /   HP is derived", "個体値  0〜15    HP は計算値");
                                    color: Theme.text-body; font-size: 13px * root.hunt-zoom; horizontal-alignment: center;
                                }
                            }
                            if root.panel == "play" || root.panel == "task": activity-view := Flickable {
                                vertical-stretch: 1;
                                content-width: self.width;
                                content-height: max(self.height,activity-content.preferred-height);
                                content-y <=> root.activity-y;
                                property <length> bottom: min(0px,self.height - self.content-height);
                                init => { root.activity-y = 0px; root.activity-end = self.bottom; }
                                changed bottom => {
                                    root.activity-end = self.bottom;
                                    root.activity-y = max(self.bottom,root.activity-y);
                                }
                                property <string> current-panel: root.panel;
                                changed current-panel => { root.activity-y = 0px; }
                                activity-content := VerticalLayout {
                                    width: activity-view.width;
                                    alignment: start;
                                    spacing: 8px;
                                    if !root.has-rolls: Caption { text: root.label-for("NOW", "いまの状況"); }
                                    if !root.has-rolls: Text { text: root.activity-title; color: Theme.text; font-family: root.japanese ? "" : Theme.heading; font-size: 20px; font-weight: 600; wrap: word-wrap; }
                                    Body { text: root.activity-text; font-size: 13px * root.hunt-zoom; }
                                    if root.progress-visible && !root.live-hunt: VerticalLayout {
                                        spacing: 4px;
                                        Meter { fraction: root.progress; }
                                        Text { text: root.progress-text; color: Theme.text-dim; font-size: 12px; }
                                    }
                                    for fact in root.facts: Body { text: fact; font-size: (root.has-rolls ? 13px : 12px) * root.hunt-zoom; color: Theme.text-body; }
                                    if root.stats.length > 0 && !root.has-rolls: VerticalLayout {
                                        spacing: 5px;
                                        Caption { text: root.stats-title; }
                                        for stat in root.stats: StatRow { label: stat.label; value: stat.value; maximum: stat.maximum; }
                                    }
                                    if root.show-active && root.show-near-misses.length > 0: VerticalLayout {
                                        spacing: 3px;
                                        Caption { text: root.label-for("NEAR MISSES", "惜しい候補"); font-size: 14px * root.hunt-zoom; }
                                        for miss in root.show-near-misses: Text {
                                            text: miss; color: Theme.info-bright; font-size: (root.has-rolls ? 12px : 11px) * root.hunt-zoom; wrap: word-wrap;
                                        }
                                    }
                                }
                            }
                            if (root.panel == "play" || root.panel == "task") && root.activity-end < 0px: Body {
                                text: root.label-for("Scroll or use Page Up / Down for details", "スクロールか Page Up / Down で詳細を表示"); color: Theme.text-dim; font-size: 12px;
                            }

                            if root.panel == "tasks": VerticalLayout {
                                alignment: start;
                                spacing: 8px;
                                Caption { text: root.label-for("HAND OVER", "相棒に任せる"); }
                                HorizontalLayout {
                                    spacing: 10px;
                                    if root.guide-visible: Portrait { avatar: root.avatar; width: 48px; height: 48px; motion: !root.still-portraits && !root.reduced-motion; reaction: 5; }
                                    Body { text: root.japanese ? (root.guide-visible ? root.buddy-name + "に任せる作業を選びます。" : "作業を選びます。") + "T で操作を取り戻せます。" : (root.guide-visible ? "Choose a task for " + root.buddy-name + "." : "Choose a task.") + " Press T to take the controller back."; vertical-alignment: center; wrap: char-wrap; }
                                }
                                for task[index] in root.tasks: VerticalLayout {
                                    spacing: 3px;
                                    Button { text: (root.task-cursor == index ? "> " : "") + task.title; primary: root.task-cursor == index; enabled: task.available; clicked => { root.task-cursor = index; root.panel-step(0); } }
                                    Body { text: task.detail; font-size: 12px; color: Theme.text-dim; }
                                }
                            }

                            if root.panel == "search-setup": VerticalLayout {
                                alignment: start;
                                spacing: 6px;
                                Text { text: root.label-for("Starter   /   Arrows  A  B","最初の１匹   /   方向  A  B"); color: Theme.text; font-family: Theme.heading; font-size: 20px; font-weight: 600; }
                                Caption { text: (root.setup-row == 0 ? "> " : "") + root.label-for("GOAL","目標"); }
                                ComboBox { model: root.shiny-supported ? [root.label-for("The perfect shiny (15/10/10/10)","最高個体値の色違い (15/10/10/10)"), root.label-for("Any shiny","色違い"), root.label-for("Best stats in the budget","回数内で一番の個体値")] : [root.label-for("Perfect stats (15/15/15/15)","最高個体値 (15/15/15/15)"), root.label-for("Best stats in the budget","回数内で一番の個体値")]; current-index <=> root.hunt-target; }
                                if root.choose-starter: Caption { text: (root.setup-row == 1 ? "> " : "") + root.label-for("STARTER","最初の１匹"); }
                                if root.choose-starter: ComboBox { model: root.kanto-starters ? [root.label-for("Charmander","ヒトカゲ"), root.label-for("Squirtle","ゼニガメ"), root.label-for("Bulbasaur","フシギダネ")] : [root.label-for("Cyndaquil","ヒノアラシ"), root.label-for("Totodile","ワニノコ"), root.label-for("Chikorita","チコリータ")]; current-index <=> root.hunt-starter; }
                                Caption { text: (root.setup-row == 2 ? "> " : "") + root.label-for("ATTEMPTS","試行回数"); }
                                HorizontalLayout {
                                    spacing: 8px;
                                    ComboBox { model: ["500", "5,000", "50,000", root.label-for("Until found","見つかるまで"), root.label-for("Custom","指定する")]; current-index <=> root.hunt-budget; horizontal-stretch: 1; }
                                    if root.hunt-budget == 4 && root.setup-row == 3: Caption { text: ">"; vertical-alignment: center; }
                                    if root.hunt-budget == 4: SpinBox { minimum: 1; maximum: 5000000; value <=> root.batch-size; accessible-label: root.label-for("Attempts per batch","今回の試行回数"); }
                                }
                                Caption { text: (root.setup-row == 4 ? "> " : "") + root.label-for("CHECKPOINT BUDGET","チェックポイントの試行上限"); }
                                HorizontalLayout {
                                    spacing: 8px;
                                    ComboBox { model: [root.label-for("One search","今回のみ"), root.label-for("Shared limit","上限を共有")]; current-index <=> root.hunt-mode; horizontal-stretch: 1; }
                                    if root.hunt-mode == 1 && root.setup-row == 5: Caption { text: ">"; vertical-alignment: center; }
                                    if root.hunt-mode == 1: SpinBox { minimum: 1; maximum: 5000000; value <=> root.hunt-limit; accessible-label: root.label-for("Shared limit for this checkpoint","このチェックポイントの共有上限"); }
                                }
                                Caption { text: (root.setup-row == 6 ? "> " : "") + root.label-for("BACKGROUND COPIES","同時に動かすコピー"); }
                                HorizontalLayout {
                                    spacing: 8px;
                                    Text { text: root.label-for("Up to","最大"); color: Theme.text-body; vertical-alignment: center; }
                                    SpinBox { minimum: 1; maximum: 16; value <=> root.hunt-workers; }
                                    Text { text: root.label-for("at once","個"); color: Theme.text-body; vertical-alignment: center; }
                                }
                                Caption { text: root.label-for("STARTER NICKNAME","最初の１匹のニックネーム"); }
                                LineEdit {
                                    text <=> root.hunt-nickname;
                                    placeholder-text: root.label-for("Optional (blank uses default name)","任意（空欄なら元の名前）");
                                    accessible-label: root.label-for("Starter nickname, optional. Leave blank to keep the default game name.","ニックネームは任意です。空欄なら元の名前を使います。");
                                }
                                Body {
                                    font-size: 12px; color: Theme.text-dim;
                                    text: root.label-for(root.nickname-note,root.shiny-supported ? "結果を選んだ後にゲーム内で入力します。空欄なら元の名前を使います。" : "空欄なら元の名前を使います。");
                                }
                                Body {
                                    font-size: 12px; color: Theme.text-dim;
                                    text: root.label-for("The co-player walks to the starter, then background copies try different timings. Press Stop search or T to end the hunt. Your save changes only if you keep a result.","相棒が最初の１匹のところまで歩き、コピーでタイミングを変えて探します。停止ボタンか T で終了。残す候補を選ぶまでセーブは変わりません。");
                                }
                            }

                            if root.panel == "budget": VerticalLayout {
                                alignment: start;
                                spacing: 12px;
                                Caption { text: root.label-for("SHARED BUDGET","共有上限を確認"); }
                                Text { text: root.activity-title; color: Theme.text; font-family: Theme.heading; font-size: 20px; font-weight: 600; wrap: word-wrap; }
                                Body { text: root.activity-text; wrap: char-wrap; }
                                Body { text: root.label-for("Left or Right to choose. A or Enter to confirm. B or Esc to cancel.","左右で選び、A または Enter で決定。B または Esc でキャンセル。"); color: Theme.accent-bright; }
                            }

                            if root.panel == "result": VerticalLayout {
                                alignment: start;
                                spacing: 8px;
                                Caption { text: "KEEP CARD"; }
                                Text { text: root.activity-title; color: Theme.text; font-family: Theme.heading; font-size: 20px; font-weight: 600; wrap: word-wrap; }
                                Body { text: root.activity-text; }
                                if root.stats.length > 0: VerticalLayout {
                                    spacing: 5px;
                                    Caption { text: root.stats-title; }
                                    for stat in root.stats: StatRow { label: stat.label; value: stat.value; maximum: stat.maximum; }
                                }
                                Caption { text: "STARTER NICKNAME"; }
                                LineEdit {
                                    text <=> root.hunt-nickname;
                                    placeholder-text: "Blank uses default name";
                                    accessible-label: "Editable starter nickname before keeping.";
                                }
                                for fact in root.facts: Body { text: fact; font-size: 12px; color: Theme.text-body; }
                            }

                            if root.panel != "play" && root.panel != "task": Rectangle { vertical-stretch: 1; }

                            if root.panel == "play" && root.recovering && !root.close-failed: Button {
                                text: root.label-for("Resume recovered save", "復旧したセーブから再開");
                                height: 38px; primary: true; enabled: !root.failed && !root.closing;
                                clicked => { root.resume-recovered(); root.focus-game(); }
                            }
                            if root.panel == "play" && root.close-failed: Button {
                                text: root.label-for("Retry saving and close", "もう一度保存して閉じる");
                                height: 38px; primary: true; enabled: !root.failed && !root.closing;
                                clicked => { root.retry-close(); }
                            }
                            if root.panel == "play" && root.close-failed: Button {
                                text: root.label-for("Close using last saved revision", "前回のセーブを使って閉じる");
                                height: 38px; enabled: !root.failed && !root.closing;
                                clicked => { root.force-close(); }
                            }
                            if root.panel == "play" && root.tasks-supported && !root.recovering && !root.close-failed: Button {
                                text: root.label-for("Hand over", "相棒に任せる") + "   [" + root.pad-menu + "]";
                                primary: true;
                                accessible-label: root.label-for("Hand over: choose a task for the co-player", "相棒に任せる作業を選ぶ");
                                height: 40px; enabled: root.owner-kind == 0 && !root.failed && !root.closing && !root.recovering;
                                clicked => { root.panel-step(5); }
                            }
                            if root.panel == "task": Button { text: root.primary-text; primary: true; height: 40px * root.hunt-zoom; label-size: 15px * root.hunt-zoom; clicked => { root.take-control(); root.focus-game(); } }
                            if root.panel == "tasks": Button { text: root.label-for("Back", "戻る"); height: 36px; clicked => { root.panel-step(2); } }
                            if root.panel == "budget": HorizontalLayout {
                                spacing: 8px;
                                Button { text: root.label-for("Cancel","キャンセル"); primary: !root.budget-yes; height: 40px; clicked => { root.budget-input(root.budget-id,-1); root.focus-game(); } }
                                Button { text: root.label-for("Reserve batch","回数を確保"); primary: root.budget-yes; height: 40px; clicked => { root.budget-input(root.budget-id,-2); root.focus-game(); } }
                            }
                            if root.panel == "search-setup": HorizontalLayout {
                                spacing: 8px;
                                Button { text: root.label-for("Back","戻る"); height: 38px; clicked => { root.panel-step(2); } }
                                Button { text: (root.setup-row == 7 ? "> " : "") + (root.hunt-mode == 1 ? root.label-for("Walk to preview","確認へ進む") : root.label-for("Start search","探索開始")); primary: root.setup-row == 7; accessible-label: root.hunt-mode == 1 ? root.label-for("Walk to the checkpoint and preview shared attempts","チェックポイントまで進み、共有の試行回数を確認") : root.label-for("Start the starter search","最初の１匹を探す"); height: 38px; horizontal-stretch: 1; clicked => { root.start-hunt(); root.focus-game(); } }
                            }
                            if root.panel == "result": VerticalLayout {
                                spacing: 8px;
                                Button { text: "Keep it in my game"; primary: true; accessible-label: "Keep this starter: replay it and save in your game"; height: 40px; clicked => { root.keep-result(); root.focus-game(); } }
                                HorizontalLayout {
                                    spacing: 8px;
                                    Button { text: "Search more"; height: 36px; horizontal-stretch: 1; clicked => { root.search-more(); root.focus-game(); } }
                                    Button { text: "Not now"; accessible-label: "Not now: leave this result recorded and return to the game"; height: 36px; horizontal-stretch: 1; clicked => { root.later-result(); root.focus-game(); } }
                                }
                            }
                        }
                    }

                    if !root.live-hunt && root.events.length > 0 && (root.panel == "play" || root.panel == "task"): Card {
                        VerticalLayout {
                            padding: 12px; spacing: 4px;
                            Caption { text: root.label-for("RECENT", "最近の出来事"); }
                            for event in root.events: Text { text: event; color: Theme.text-body; font-size: 12px; overflow: elide; }
                        }
                    }

                    if root.details-open: Card {
                        VerticalLayout {
                            padding: 12px; spacing: 4px;
                            Caption { text: root.label-for("DETAILS", "詳細"); }
                            Text { text: root.details-text; color: Theme.text-dim; font-size: 12px; wrap: word-wrap; }
                        }
                    }
                }
            }
        }
    }

    component CartridgeIcon inherits Rectangle {
        in property <string> title;
        width: 32px; height: 36px;
        background: #101530;
        property <color> tint: title == "Crystal" ? #62dcf7 : title == "Red" ? #ff696d : title == "Yellow" ? #ffda52 : title == "Blue" ? #6591fa : title == "LeafGreen" ? #aeef6b : title == "Emerald" ? #4ce4ad : #b5a1d6;
        Rectangle { x: 2px; y: 2px; width: 28px; height: 32px; background: root.tint; }
        Rectangle { x: 5px; y: 4px; width: 21px; height: 3px; background: #ffffff91; }
        Rectangle { x: 5px; y: 10px; width: 22px; height: 16px; background: #272142;
            Rectangle { x: 2px; y: 2px; width: 18px; height: 12px; background: root.tint.darker(0.45); }
            Rectangle { x: 9px; y: 3px; width: 4px; height: 10px; background: #ffefab; }
            Rectangle { x: 6px; y: 6px; width: 10px; height: 4px; background: #ffefab; }
        }
        for i in 5: Rectangle { x: 7px + i * 4px; y: 30px; width: 2px; height: 4px; background: #2d194c99; }
    }

    component Milestone inherits Card {
        in property <AchievementRow> entry;
        in property <bool> japanese;
        property <string> title: root.japanese ? entry.name-ja : entry.name;
        property <string> status: root.japanese ? (entry.earned ? "達成" : "未達成") : (entry.earned ? "Earned" : "Open");
        property <string> condition: root.japanese ? entry.detail-ja : entry.detail;
        accessible-role: groupbox;
        accessible-label: root.title + " " + root.status + " " + root.condition;
        border-color: entry.earned ? Theme.success : Theme.line;
        VerticalLayout {
            padding: 12px; spacing: 5px;
            HorizontalLayout {
                Text { text: root.title; font-family: root.japanese ? "" : Theme.heading; font-size: 16px; font-weight: 700; color: Theme.text; horizontal-stretch: 1; }
                Text { text: root.status + (root.entry.earned ? "   +25 XP" : "   25 XP"); color: root.entry.earned ? Theme.success : Theme.text-dim; font-size: 13px; }
            }
            Body { text: root.condition; color: Theme.text-body; }
        }
    }

    // The Library start screen: the player's games on the left, adding one
    // on the right. The same two columns as the session window.
    export component StartWindow inherits Window {
        icon: @image-url("assets/mark.svg");
        title: "Brutémon";
        preferred-width: 1120px; preferred-height: 700px;
        min-width: 760px; min-height: 480px;
        background: Theme.background;
        default-font-size: 14px;

        in-out property <int> art-style <=> Theme.art-style;
        in property <string> theme-name: "Night";
        in property <bool> theme-dark: true;
        in property <int> theme-index;
        in property <[string]> theme-names;
        out property <bool> system-dark;
        callback select-theme(int);
        in property <string> folder-line;
        in property <int> guide-level: 1;
        in property <int> guide-xp;
        in property <string> guide-title;
        in property <[AchievementRow]> achievements;
        in-out property <bool> japanese;
        pure function label-for(en: string, ja: string) -> string {
            return root.japanese ? ja : en;
        }
        in-out property <bool> notebook-open;
        changed japanese => {
            if root.preference-notice == "Applies now. Save settings to keep this layout." || root.preference-notice == "配置を変更しました。次回も使うには設定を保存してください。" {
                root.preference-notice = root.label-for("Applies now. Save settings to keep this layout.", "配置を変更しました。次回も使うには設定を保存してください。");
            }
        }
        function switch-language() {
            if root.saving-preferences || root.changing-folder { return; }
            root.japanese = !root.japanese;
            root.notebook-y = 0px;
            start-keys.focus();
        }
        in-out property <int> filter-index;
        in property <[AchievementRow]> earned-milestones;
        in property <[AchievementRow]> open-milestones;
        out property <[AchievementRow]> filtered-milestones: root.filter-index == 0 ? root.achievements : root.filter-index == 1 ? root.open-milestones : root.earned-milestones;
        private property <int> earned-count: root.earned-milestones.length;
        private property <int> remaining: root.open-milestones.length;
        private property <int> columns: root.wide ? 2 : 1;
        private property <length> book-height;
        function filter-book(index: int) {
            root.filter-index = index;
            root.notebook-y = 0px;
            start-keys.focus();
        }
        function scroll-book(direction: int) {
            root.notebook-y = Math.clamp(root.notebook-y - direction * max(80px, root.book-height - 75px), root.notebook-end, 0px);
        }
        in-out property <bool> guide-visible: true;
        in property <bool> has-custom;
        in-out property <int> avatar;
        in-out property <string> buddy-name: "Brute";
        in-out property <string> name-input: "Brute";
        in-out property <bool> name-valid: true;
        in-out property <bool> still-portraits;
        in property <[string]> reactions;
        in-out property <int> preview-index: 1;
        private property <int> preview-page: Math.floor(root.preview-index / 8);
        in-out property <int> replay;
        function preview-step(step: int) {
            if root.saving-preferences || root.reactions.length == 0 { return; }
            if Math.abs(step) == 3 {
                root.preview-index = Math.mod(root.preview-index + step / 3 + root.reactions.length,root.reactions.length);
            }
            if step == 0 && !root.still-portraits { root.replay += 1; }
            if step == 5 {
                root.still-portraits = !root.still-portraits;
                root.preference-notice = "";
            }
            if step == 4 && root.name-valid { root.save-preferences(); }
            start-keys.focus();
        }
        private property <int> library-reaction: root.add-problem != "" || root.notice-warning ? 4
            : root.busy != "" || root.loading ? 3 : root.found-title != "" ? 7 : 1;
        callback edit-name(string);
        private property <bool> wide: root.width >= 1050px;
        private property <float> shelf-scale: Math.clamp(min(root.width / 1120px, root.height / 650px),1.0,3.0);
        // A result or a problem that belongs to no single card.
        in property <string> notice;
        in property <bool> notice-warning: false;
        // What is running now. Nothing else starts until it ends.
        in property <string> busy;
        in property <bool> loading: true;
        in property <[GameCard]> games;
        in property <int> copies: 0;
        changed loading => { root.detail-index = -1; root.selected-game = 0; }
        in property <bool> copies-shown: false;

        in-out property <string> rom-path;
        in-out property <string> save-path;
        in property <string> add-problem;
        in property <string> found-title;
        in property <string> found-save;
        in property <[Ability]> found-abilities;
        in property <bool> reader-found: false;
        in property <string> reader-line;
        in property <string> reader-line-ja;
        in-out property <bool> tools-open: false;
        in-out property <int> lets-play-goal: 0;
        in-out property <int> lets-play-value: 0;
        in property <string> tools-notice;

        callback refresh();
        in property <bool> history-open;
        in property <bool> history-earlier;
        in property <bool> history-later;
        in-out property <int> goal-row: -1;
        in-out property <int> goal-target: 10;
        in-out property <int> goal-cursor;
        in-out property <string> goal-pending;
        in-out property <bool> goal-confirm;
        property <bool> goal-open: root.goal-row >= 0 && root.goal-row < root.games.length && root.goal-row == root.selected-game && !root.menu-open && !root.tools-open && !root.settings-open && !root.notebook-open && root.add-cursor < 0;
        property <[string]> goal-options: !root.goal-open ? ["status"]
            : root.games[root.goal-row].can-start ? ["start","history","status"]
            : root.games[root.goal-row].can-check ? (root.games[root.goal-row].can-retarget ? ["check","pause","retarget","cancel","history","status"] : ["check","pause","cancel","history","status"])
            : root.games[root.goal-row].can-resume ? (root.games[root.goal-row].can-retarget ? ["resume","retarget","cancel","history","status"] : ["resume","cancel","history","status"])
            : root.games[root.goal-row].can-cancel ? ["cancel","history","status"] : ["history","status"];
        property <string> goal-choice: root.goal-options[min(root.goal-cursor,root.goal-options.length - 1)];
        property <bool> level-choice: root.goal-choice == "start" || root.goal-choice == "retarget";
        property <string> goal-label: root.goal-choice == "start" ? "Start goal" : root.goal-choice == "retarget" ? "Change target"
            : root.goal-choice == "pause" ? "Pause" : root.goal-choice == "resume" ? "Resume"
            : root.goal-choice == "cancel" ? "Cancel goal" : root.goal-choice == "check" ? "Check progress" : root.goal-choice == "history" ? "History" : "Refresh";
        changed goal-open => { root.goal-pending = ""; root.goal-cursor = 0; }
        function show-goal(i: int) {
            root.selected-game = i;
            root.detail-index = -1;
            root.add-cursor = -1;
            root.goal-pending = "";
            start-keys.focus();
            root.goal-action(i,root.goal-row == i ? "close" : "status",0);
        }
        function goal-step(step: int) {
            if !root.idle || !root.goal-open { return; }
            start-keys.focus();
            if root.history-open {
                if step == 2 || step == 0 { root.goal-action(root.goal-row,"status",0); }
                else if step == -3 && root.history-earlier { root.goal-action(root.goal-row,"earlier",0); }
                else if step == 3 && root.history-later { root.goal-action(root.goal-row,"later",0); }
                return;
            }
            if root.goal-pending != "" {
                if Math.abs(step) == 3 { root.goal-confirm = step == 3; }
                if step == 0 || step == 2 {
                    if step == 0 && root.goal-confirm && root.goal-pending == root.goal-choice {
                        root.goal-action(root.goal-row,root.goal-choice,root.level-choice ? root.goal-target : 0);
                        root.goal-cursor = 0;
                    }
                    root.goal-pending = "";
                }
                return;
            }
            if step == 2 { root.show-goal(root.goal-row); }
            if Math.abs(step) == 1 { root.goal-cursor = Math.mod(root.goal-cursor + step + root.goal-options.length,root.goal-options.length); }
            if Math.abs(step) == 3 && root.level-choice { root.goal-target = Math.clamp(root.goal-target + step / 3,1,100); }
            if step == 0 {
                if root.goal-choice == "status" || root.goal-choice == "history" { root.goal-action(root.goal-row,root.goal-choice,0); }
                else { root.goal-confirm = false; root.goal-pending = root.goal-choice; }
            }
        }
        callback goal-action(int,string,int);
        callback budget-action(int,int);
        in property <int> budget-row: -1;
        in property <string> budget-text;
        in property <string> budget-text-ja;
        in property <bool> budget-back;
        in property <bool> budget-forward;
        function stats(i: int) {
            if !root.idle || i < 0 || i >= root.games.length { return; }
            root.selected-game = i;
            root.detail-index = root.detail-index == i ? -1 : i;
            if root.detail-index == i && root.games[i].kind == 0 {
                root.budget-action(i,0);
            }
            start-keys.focus();
        }
        callback open-game(int);
        callback review-game(int);
        callback accept-game(int);
        callback leave-review();
        callback toggle-copies();
        callback paths-edited();
        callback check-files();
        callback add-game(bool);
        callback read-cartridge();
        callback toggle-tools();
        callback set-lets-play-goal(int);
        callback set-lets-play-value(int);
        callback open-tool(string);
        callback focus-tools();

        focus-tools => { tools-btn.focus(); }

        // A portal may report the platform preference after the window opens.
        // Leave the native binding intact until an explicit override. Once
        // overridden, keep the last system value separate from our own writes.
        private property <bool> follows-platform: true;
        private property <bool> platform-dark: Palette.color-scheme == ColorScheme.dark;
        init => { root.system-dark = root.platform-dark; }
        changed platform-dark => {
            if root.follows-platform {
                root.system-dark = root.platform-dark;
                root.select-theme(0);
            }
        }
        changed theme-index => {
            if root.theme-index != 0 { root.follows-platform = false; }
            if !root.follows-platform {
                Palette.color-scheme = root.theme-dark ? ColorScheme.dark : ColorScheme.light;
            }
        }
        changed theme-dark => {
            if !root.follows-platform {
                Palette.color-scheme = root.theme-dark ? ColorScheme.dark : ColorScheme.light;
            }
        }

        property <bool> idle: root.busy == "" && !root.loading;
        in property <bool> library-empty;
        in property <bool> changing-folder;
        in property <string> folder-problem;
        callback use-folder(string);
        callback save-preferences();
        in property <bool> saving-preferences;
        in-out property <string> preference-notice;
        out property <bool> settings-open;
        in-out property <int> section;
        private property <string> folder-input;
        in-out property <int> folder-cursor;
        property <bool> can-use-folder: root.idle && !root.changing-folder && root.folder-input != "" && root.folder-input != root.folder-line;
        function folder-step(step:int) {
            if root.changing-folder || root.saving-preferences || root.browsing { return; }
            if Math.abs(step) == 3 {
                root.folder-cursor = Math.mod(root.folder-cursor + step / 3 + 4,4);
                if root.folder-cursor == 1 && !root.can-use-folder { root.folder-cursor = root.folder-cursor + step / 3; }
            }
            if step == 0 {
                if root.folder-cursor == 0 && root.idle { root.browse(2,root.folder-line,0); }
                else if root.folder-cursor == 1 && root.can-use-folder { root.attempted = true; root.use-folder(root.folder-input); }
                else if root.folder-cursor == 2 { root.browse(3,root.import-folder,0); }
                else if root.folder-cursor == 3 && root.name-valid { root.save-preferences(); }
            }
        }
        function cycle-copies() {
            if root.idle && root.copies > 0 && root.goal-row < 0 {
                root.detail-index = -1;
                root.toggle-copies();
                start-keys.focus();
            }
        }
        in-out property <string> import-folder;
        in-out property <int> browser-kind: -1;
        in property <bool> browsing;
        private property <bool> address-dirty;
        private property <int> file-cursor;
        private property <int> add-cursor: -1;
        changed browsing => {
            root.address-dirty = false;
            root.file-cursor = 0;
            if root.picking { start-keys.focus(); }
        }
        changed rom-path => { if root.rom-path == "" { root.add-cursor = -1; } }
        function files-step(step: int) {
            if step == 2 { root.browser-kind = -1; start-keys.focus(); return; }
            if root.browsing || root.address-dirty { return; }
            if step == -3 { root.browse(root.browser-kind,root.browser-dir,3); }
            if step == 3 { root.browse(root.browser-kind,"",2); }
            if root.browser-error != "" { return; }
            if step == 4 && root.browser-kind >= 2 { root.pick(root.browser-dir); return; }
            if root.browser-rows.length == 0 { return; }
            if Math.abs(step) == 1 {
                root.file-cursor = Math.clamp(root.file-cursor + step,0,root.browser-rows.length - 1);
            }
            if step == 0 {
                let item = root.browser-rows[root.file-cursor];
                if item.folder { root.browse(root.browser-kind,item.path,0); }
                else { root.pick(item.path); }
            }
        }
        function add-step(step: int) {
            if step == 2 || step == 5 { root.add-cursor = -1; return; }
            if !root.idle || root.browsing { return; }
            if Math.abs(step) == 1 { root.add-cursor = Math.mod(root.add-cursor + step + 3,3); }
            if step == 0 {
                if root.add-cursor < 2 { root.browse(root.add-cursor,root.import-folder,0); }
                else if root.found-title == "" && root.rom-path != "" { root.check-files(); }
                else if root.found-title != "" { root.add-game(false); }
            }
        }
        in-out property <string> browser-dir;
        in property <string> browser-error;
        in property <[BrowserRow]> browser-rows;
        callback browse(int,string,int);
        private property <bool> picking: root.browser-kind >= 0;
        function pick(path: string) {
            if root.browser-kind == 0 { root.rom-path = path; root.paths-edited(); }
            if root.browser-kind == 1 { root.save-path = path; root.paths-edited(); }
            if root.browser-kind == 2 { root.folder-input = path; root.attempted = false; }
            if root.browser-kind == 3 { root.import-folder = path; root.preference-notice = root.label-for("Save settings to remember this folder.", "このフォルダを記憶するには設定を保存してください。"); }
            root.browser-kind = -1;
            start-keys.focus();
        }
        in-out property <bool> plain-backdrop;
        in-out property <string> draft-bg;
        in-out property <string> draft-panel;
        in-out property <string> draft-text;
        in-out property <string> draft-accent;
        in-out property <string> draft-error;
        callback copy-palette();
        callback apply-palette(int);
        in-out property <bool> menu-open: true;
        in-out property <int> pad-profile;
        in property <[string]> profiles;
        in property <int> pad-count;
        in property <int> pad-keys;
        in-out property <bool> testing-pad;
        changed section => { root.folder-cursor = 0; root.testing-pad = false; root.look-page = 0; root.look-cursor = 0; }
        // Appearance > Style / Colors / Companion. Colors > Family > Palette > Editor.
        in-out property <int> look-page;
        in-out property <int> look-cursor;
        in-out property <int> family;
        in-out property <int> slot;
        private property <[string]> style-labels: ["16-bit", "8-bit", root.label-for("Modern", "モダン")];
        private property <[string]> families: [root.label-for("System and neutrals", "システムと無彩色"), root.label-for("Consoles", "ゲーム機"), "Wada   1933", root.label-for("My palettes", "マイパレット")];
        private property <[int]> family-indices: root.family == 0 ? [0,1,2,6,7,8] : root.family == 1 ? [10,11,9] : root.family == 2 ? [3,4,5] : [12,13,14];
        private property <[string]> look-items: root.look-page == 0 ?
            [root.label-for("Interface   /   ", "画面   /   ") + root.style-labels[root.art-style], root.label-for("Colors   /   ", "配色   /   ") + root.theme-name, root.label-for("Co-player   /   ", "相棒   /   ") + (root.name-valid ? root.name-input : root.buddy-name)] :
            root.look-page == 1 ? ["16-bit", "8-bit", root.label-for("Modern", "モダン"), root.plain-backdrop ? root.label-for("Scenery   Off", "背景なし") : root.label-for("Scenery   On", "背景あり")] :
            root.look-page == 2 ? root.families : [];
        private property <[string]> crew-names: ["Brute","Cragowl","Ramjet","Anvil","Dozer","Mob",root.label-for("Custom", "カスタム")];
        private property <[string]> crew-roles: [
            root.label-for("Hunt partner", "色違い探しの相棒"), root.label-for("Route scout", "道案内"),
            root.label-for("Pacesetter", "タイム担当"), root.label-for("Team mechanic", "チームの整備士"),
            root.label-for("Night shift", "夜ふかし担当"), root.label-for("Cheering section", "応援団"),
            root.label-for("Your own design", "あなたのデザイン")];
        private property <[string]> crew-lines: [
            root.label-for("“I’ll take the next hundred tries. You get the first look.”", "「あと100回は任せて。見つけたら、君が最初に見るんだよ」"),
            root.label-for("“Want the whole map, or just a hint at the next fork?”", "「地図を見たい？ それとも次の分かれ道だけ教えようか？」"),
            root.label-for("“One more run. I know where we can save three steps.”", "「もう一回！ あそこ、あと３歩は縮められるよ」"),
            root.label-for("“One fish against the League? Let me see that moveset.”", "「魚１匹でリーグに挑むって？ まずは技を見せてよ」"),
            root.label-for("“Rest your thumbs. I’ll wake you at the next level.”", "「指を休めて。次のレベルで起こすからね」"),
            root.label-for("“Two votes to keep watching. One vote for more popcorn.”", "「続きを見るのに２票。ポップコーンのおかわりに１票！」"),
            root.label-for("Your local portrait and its accessory.", "あなたの相棒とアクセサリー。")];
        private property <int> crew-count: root.has-custom ? 7 : 6;
        private property <int> crew-preview: root.look-cursor < root.crew-count ? root.look-cursor : root.avatar;
        private property <int> look-count: root.look-page == 3 ? root.crew-count + 2 : root.look-page == 4 ? root.family-indices.length + (root.family == 3 ? 1 : 0) : root.look-items.length;
        function look-back() {
            if root.look-page == 3 && root.name-valid { root.buddy-name = root.name-input; }
            if root.look-page == 5 { root.look-page = 4; root.look-cursor = root.slot; }
            else if root.look-page == 4 { root.look-page = 2; root.look-cursor = root.family; }
            else { root.look-cursor = max(0, root.look-page - 1); root.look-page = 0; }
            start-keys.focus();
        }
        function look-select(i: int) {
            if root.saving-preferences { return; }
            root.preference-notice = "";
            if root.look-page == 0 {
                root.look-page = i + 1; root.look-cursor = i == 0 ? root.art-style : i == 2 ? root.avatar : 0;
            } else if root.look-page == 1 {
                if i == 3 { root.plain-backdrop = !root.plain-backdrop; }
                else { root.art-style = i; }
                root.look-cursor = i;
            } else if root.look-page == 2 {
                root.family = i; root.look-page = 4; root.look-cursor = 0;
            } else if root.look-page == 3 {
                root.look-cursor = i;
                if i == root.crew-count {
                    root.guide-visible = !root.guide-visible;
                } else if i == root.crew-count + 1 {
                    root.name-input = "Brute"; root.name-valid = true; root.buddy-name = "Brute";
                    root.avatar = 0; root.look-cursor = 0; root.guide-visible = true;
                } else if i >= 0 && i < root.crew-count {
                    // Preserve custom names while changing the artwork.
                    if i < 6 && root.avatar < 6 && root.name-input == root.crew-names[root.avatar] {
                        root.name-input = root.crew-names[i];
                        root.buddy-name = root.name-input;
                        root.name-valid = true;
                    }
                    root.avatar = i;
                }
            } else if root.look-page == 4 {
                if root.family == 3 && i == 3 {
                    root.slot = Math.clamp(root.theme-index - 12,0,2);
                    root.copy-palette(); root.look-page = 5;
                } else { root.select-theme(root.family-indices[i]); root.look-cursor = i; }
            }
            start-keys.focus();
        }
        function appearance-step(step: int) {
            if step == 2 { root.look-back(); return; }
            if step == 4 && root.name-valid && !root.saving-preferences && root.look-page != 5 { root.save-preferences(); return; }
            if root.look-count == 0 { return; }
            if step == 0 { root.look-select(root.look-cursor); }
            else if Math.abs(step) == 1 || Math.abs(step) == 3 {
                root.look-cursor = Math.mod(root.look-cursor + root.look-count + (step > 0 ? 1 : -1),root.look-count);
            }
        }
        function set-profile(i: int) {
            if !root.saving-preferences && !root.testing-pad {
                root.pad-profile = i;
                root.preference-notice = root.label-for("Applies now. Save settings to keep this layout.", "配置を変更しました。次回も使うには設定を保存してください。");
            }
            start-keys.focus();
        }
        in property <string> pad-hint: "A Select   B Back";
        in property <string> pad-aux: "Select";
        in-out property <int> cursor;
        in-out property <int> selected-game;
        private property <int> tool-index;
        private property <int> detail-index: -1;
        private property <bool> watch-setup;
        in-out property <bool> watch-library: false;
        in property <bool> fullscreen-display: false;
        private property <bool> couch: root.fullscreen-display || root.pad-count > 0 || root.watch-library;
        out property <bool> import-visible: !root.couch || !root.wide || root.library-empty || root.add-cursor >= 0 || root.reader-found || root.tools-open;
        private property <bool> quick-stats: root.wide && !root.import-visible;
        in property <int> first-crystal: -1;
        function pick-episode() {
            root.settings();
            root.watch-library = true;
            root.detail-index = -1;
            if root.first-crystal >= 0 { root.selected-game = root.first-crystal; }
        }
        out property <bool> menu-focus: start-keys.has-focus;
        property <[string]> choices: root.japanese
            ? ["プレイ", "おまかせプレイ", "実績", "ツール", "設定"]
            : ["Play", "Let's Play", "Achievements", "Utilities", "Settings"];
        property <[string]> tips: root.japanese
            ? ["ゲームを選ぶか、ファイルから追加しましょう。", "クリスタルで目標を選び、相棒に任せてみましょう。", "すべてのセーブの実績を確認します。", "カートリッジの読み取り、探索、セーブの管理はこちら。", "フォルダ、外観、相棒、ボタン配置を選びます。"]
            : ["Choose a game or add one from your files.", "Choose a goal in Crystal, then hand over the controller.", "See your milestones across all saved games.", "Find the cartridge reader, searches and save tools.", "Choose folders, change your look or meet your co-player."];
        function home() {
            if root.changing-folder { return; }
            if root.settings-open { root.settings(); }
            if root.tools-open { root.toggle-tools(); }
            root.notebook-open = false;
            root.menu-open = true; root.add-cursor = -1; root.watch-library = false;
            start-keys.focus();
        }
        function choose(i: int) {
            root.cursor = i;
            root.menu-open = false;
            if i == 1 || i == 4 { root.settings(); root.watch-setup = i == 1; root.section = i == 1 ? 1 : 0; }
            if i == 2 { root.notebook-open = true; }
            if i == 3 { root.toggle-tools(); }
            start-keys.focus();
        }
        public function navigate(step: int) {
            if root.testing-pad {
                if step == 2 { root.testing-pad = false; }
                return;
            }
            if root.picking { root.files-step(step); return; }
            if step == 5 && (root.menu-open || (root.settings-open && root.section == 0)) {
                root.switch-language();
                return;
            }
            if !root.menu-open && !root.settings-open && !root.notebook-open && !root.tools-open {
                if root.goal-open { root.goal-step(step); return; }
                if root.detail-index >= 0 && step == 2 { root.detail-index = -1; return; }
                if root.add-cursor >= 0 { root.add-step(step); return; }
                if step == 4 { root.cycle-copies(); return; }
                if step == 5 || (step == 0 && root.library-empty) { root.add-cursor = 0; return; }
            }
            if root.settings-open && root.section == 3 && step != 2 && Math.abs(step) != 1 {
                root.preview-step(step); return;
            }
            if root.settings-open && root.section == 0 && (Math.abs(step) == 3 || step == 0) { root.folder-step(step); return; }
            if root.settings-open && root.section == 2 && (root.look-page != 0 || (Math.abs(step) != 1 && step != 2)) {
                root.appearance-step(step); return;
            }
            if step == 5 { return; }
            if step == 4 && !(root.settings-open && root.section == 4) { return; }
            if root.menu-open {
                if step == 0 { root.choose(root.cursor); }
                else if Math.abs(step) == 1 { root.cursor = Math.mod(root.cursor + step + root.choices.length, root.choices.length); }
            } else if step == 2 { root.home(); }
            else if root.notebook-open {
                if step == 0 { root.switch-language(); }
                if Math.abs(step) == 3 { root.filter-book(Math.mod(root.filter-index + step / 3 + 3,3)); }
                else if Math.abs(step) == 1 { root.scroll-book(step); }
            } else if root.settings-open {
                if root.watch-setup {
                    if Math.abs(step) == 1 { root.set-lets-play-goal(1 - root.lets-play-goal); }
                    if Math.abs(step) == 3 { root.set-lets-play-value(Math.mod(root.lets-play-value + step / 3 + 3,3)); }
                } else if Math.abs(step) == 1 && !root.changing-folder { root.section = Math.mod(root.section + step + 5, 5); }
                if root.section == 4 && Math.abs(step) == 3 && root.profiles.length > 0 {
                    root.set-profile(Math.mod(root.pad-profile + step / 3 + root.profiles.length, root.profiles.length));
                }
                if root.section == 4 && step == 0 { root.testing-pad = true; }
                if root.section == 4 && step == 4 && !root.saving-preferences && root.name-valid { root.save-preferences(); }
                if step == 0 && root.section == 1 {
                    if root.watch-setup { root.pick-episode(); } else { root.settings(); }
                }
            } else if root.tools-open {
                if step == 0 { root.open-tool(["starter-search","wild-hunt","library","cartridge","export"][root.tool-index]); }
                else { root.tool-index = Math.mod(root.tool-index + (step > 0 ? 1 : -1) + 5,5); }
            } else if root.games.length > 0 && root.idle {
                if step == -3 && root.detail-index == -1 && root.selected-game < root.games.length && root.games[root.selected-game].kind == 0 { root.show-goal(root.selected-game); return; }
                if Math.abs(step) == 3 {
                    if root.detail-index == root.selected-game && root.budget-row == root.selected-game && ((step == -3 && root.budget-back) || (step == 3 && root.budget-forward)) {
                        root.budget-action(root.selected-game, step / 3);
                    } else if step == 3 { root.stats(root.selected-game); }
                    else { root.detail-index = -1; }
                }
                if Math.abs(step) == 1 {
                    root.detail-index = -1;
                    root.selected-game = Math.mod(root.selected-game + step + root.games.length,root.games.length);
                }
                if step == 0 && root.selected-game < root.games.length && root.games[root.selected-game].kind == 0 {
                    root.open-game(root.selected-game);
                }
            }
        }
        private property <bool> attempted;
        changed folder-line => { if root.settings-open { root.settings(); } }
        function settings() {
            if root.tools-open { root.toggle-tools(); }
            root.notebook-open = false;
            root.folder-input = ""; root.folder-cursor = 0; root.attempted = false;
            root.testing-pad = false;
            root.watch-setup = false;
            root.section = 0;
            if root.settings-open && root.name-valid { root.buddy-name = root.name-input; }
            root.name-input = root.buddy-name;
            root.name-valid = true;
            root.settings-open = !root.settings-open;
            start-keys.focus();
        }

        forward-focus: start-keys;
        in-out property <length> notebook-y;
        private property <length> notebook-end;
        changed notebook-open => {
            root.notebook-y = 0px;
            if root.notebook-open { root.filter-index = 0; start-keys.focus(); }
        }
        start-keys := FocusScope {
            key-pressed(event) => {
                if root.picking {
                    if event.text == Key.Escape { root.browser-kind = -1; start-keys.focus(); return accept; }
                    if start-keys.has-focus {
                        if event.text == Key.UpArrow { root.files-step(-1); return accept; }
                        if event.text == Key.DownArrow { root.files-step(1); return accept; }
                        if event.text == Key.LeftArrow { root.files-step(-3); return accept; }
                        if event.text == Key.RightArrow { root.files-step(3); return accept; }
                        if event.text == Key.Return { if !event.repeat { root.files-step(0); } return accept; }
                    }
                    return reject;
                }
                if start-keys.has-focus && (event.text == "c" || event.text == "C") && !event.repeat && !root.menu-open && !root.settings-open && !root.tools-open && !root.notebook-open { root.navigate(4); return accept; }
                if start-keys.has-focus && (event.text == "i" || event.text == "I") && !event.repeat { root.navigate(5); return accept; }
                if event.text == Key.Escape && root.add-cursor >= 0 && !root.settings-open && !root.notebook-open && !root.tools-open { root.add-cursor = -1; return accept; }
                if event.text == Key.Escape && root.goal-open { root.goal-step(2); return accept; }
                if event.text == Key.Escape && root.testing-pad { root.testing-pad = false; return accept; }
                if start-keys.has-focus {
                    if event.text == Key.LeftArrow { root.navigate(-3); return accept; }
                    if event.text == Key.RightArrow { root.navigate(3); return accept; }
                    if !root.notebook-open {
                        if event.text == Key.DownArrow { root.navigate(1); return accept; }
                        if event.text == Key.UpArrow { root.navigate(-1); return accept; }
                        if event.text == Key.Return { if !event.repeat { root.navigate(0); } return accept; }
                    }
                }
                if event.text == Key.Escape && root.settings-open && root.section == 2 && root.look-page != 0 { root.look-back(); return accept; }
                if event.text == Key.Escape && root.settings-open {
                    if !root.changing-folder { root.settings(); gear.focus(); }
                    return accept;
                }
                if root.notebook-open {
                    if start-keys.has-focus && event.text == Key.Return { if !event.repeat { root.switch-language(); } return accept; }
                    if event.text == Key.Home { root.notebook-y = 0px; return accept; }
                    if event.text == Key.End { root.notebook-y = root.notebook-end; return accept; }
                    if event.text == Key.PageDown || event.text == Key.DownArrow {
                        root.scroll-book(1);
                        return accept;
                    }
                    if event.text == Key.PageUp || event.text == Key.UpArrow {
                        root.scroll-book(-1);
                        return accept;
                    }
                }
                if event.text == Key.Escape && root.notebook-open {
                    root.notebook-open = false;
                    notebook-btn.focus();
                    return accept;
                }
                if event.text == Key.Escape && root.tools-open {
                    root.toggle-tools();
                    root.focus-tools();
                    return accept;
                }
                if event.text == Key.Escape && !root.menu-open { root.home(); return accept; }
                return reject;
            }
            VerticalLayout {
            x: 0px; y: 0px; width: parent.width; height: parent.height;
            padding: root.wide ? 24px : 14px; spacing: 16px;
            if root.picking: VerticalLayout {
                height: root.height - (root.wide ? 48px : 28px); width: root.width - (root.wide ? 48px : 28px);
                spacing: 12px;
                Text { text: [root.label-for("Choose a game", "ゲームを選ぶ"), root.label-for("Choose a save", "セーブを選ぶ"), root.label-for("Choose a library", "ライブラリを選ぶ"), root.label-for("Choose an import folder", "読み込み元を選ぶ")][root.browser-kind]; font-family: root.japanese ? "" : Theme.heading; font-size: 24px; font-weight: 700; color: Theme.text; }
                HorizontalLayout {
                    spacing: 8px;
                    Button { text: root.label-for("Home", "ホーム"); enabled: !root.browsing; clicked => { root.browse(root.browser-kind,"",1); } }
                    Button { text: root.label-for("Downloads", "ダウンロード"); enabled: !root.browsing; clicked => { root.browse(root.browser-kind,"",2); } }
                    Button { text: root.label-for("Up", "上へ"); enabled: !root.browsing; clicked => { root.browse(root.browser-kind,root.browser-dir,3); } }
                    LineEdit { text <=> root.browser-dir; enabled: !root.browsing; accessible-label: root.label-for("Folder address", "フォルダのパス"); edited => { root.address-dirty = true; } accepted => { root.browse(root.browser-kind,self.text,0); } }
                    Button { text: root.label-for("Go", "開く"); enabled: !root.browsing; clicked => { root.browse(root.browser-kind,root.browser-dir,0); } }
                }
                Body { text: root.browsing ? root.label-for("Reading folder...", "読み込み中…") : root.browser-error != "" ? root.browser-error : root.address-dirty ? root.label-for("Select Go to open the typed path.", "「開く」で入力したパスを開きます。") : root.browser-rows.length == 0 ? root.label-for("No matching entries in this folder.", "対象のファイルやフォルダがありません。") : root.browser-kind == 0 ? root.label-for("Folders and extracted .gb, .gbc and .gba files", "フォルダと展開済みの .gb、.gbc、.gba ファイル") : root.browser-kind == 1 ? root.label-for("Folders and .sav or .srm files", "フォルダと .sav、.srm ファイル") : root.label-for("Open a folder, then select it.", "フォルダを開いてから選んでください。"); color: root.browser-error != "" ? Theme.warning : Theme.text-dim; }
                Flickable {
                    vertical-stretch: 1; content-width: self.width; content-height: max(self.height,files.preferred-height);
                    property <int> selected: root.file-cursor;
                    changed selected => {
                        let top = self.selected * 40px;
                        if top + self.content-y < 0px { self.content-y = -top; }
                        else if top + 36px + self.content-y > self.height { self.content-y = self.height - top - 36px; }
                    }
                    changed content-height => { self.content-y = 0px; }
                    width: root.width - (root.wide ? 48px : 28px); min-height: 140px;
                    files := VerticalLayout {
                        width: root.width - (root.wide ? 48px : 28px); spacing: 4px; alignment: start;
                        for entry[i] in root.browser-rows: Button {
                            primary: root.file-cursor == i;
                            height: 36px; enabled: !root.address-dirty; text: (entry.folder ? root.label-for("[Folder]   ", "[フォルダ]   ") : "") + entry.name;
                            clicked => { if entry.folder { root.browse(root.browser-kind,entry.path,0); } else { root.pick(entry.path); } }
                        }
                    }
                }
                HorizontalLayout {
                    spacing: 8px;
                    Body { text: root.label-for("Left   Parent folder     Right   Downloads", "左   上の階層へ     右   ダウンロード"); vertical-alignment: center; }
                    Button { text: root.label-for("Cancel", "キャンセル"); clicked => { root.browser-kind = -1; start-keys.focus(); } }
                    if root.browser-kind >= 2: Button { primary: true; text: root.label-for("Select this folder", "このフォルダを選ぶ"); enabled: !root.browsing && !root.address-dirty && root.browser-error == ""; clicked => { root.pick(root.browser-dir); } }
                }
            }
            }
            if root.menu-open && !root.picking: Rectangle {
                width: root.width; height: root.height;
                background: Theme.modern ? @linear-gradient(150deg, Theme.background, Theme.surface-header) : Theme.background;
                if Theme.eight && !root.plain-backdrop: Skyline { }
                if Theme.modern && !root.plain-backdrop: Rectangle {
                    width: parent.height * 0.56; height: self.width; x: parent.width * 0.71 - self.width/2; y: parent.height * 0.16;
                    border-radius: self.width/2; background: Theme.accent-dim;
                }
                if Theme.art-style == 0 && !root.plain-backdrop: Image { source: @image-url("assets/summit.png"); width: 100%; height: 100%; image-fit: fill; image-rendering: pixelated; }
                property <length> unit: min(self.height / 240, self.width / 384);
                property <length> title-size: min(96px, self.unit * 30);
                if Theme.art-style != 0 || root.plain-backdrop: Text {
                    text: Theme.modern ? "Brutémon" : "BRUTÉMON";
                    x: parent.width * 0.06; y: parent.height * 0.055;
                    color: Theme.text; font-family: Theme.heading; font-weight: 800; font-size: parent.title-size * 0.83;
                }
                for c[i] in [#14102f, #14102f, #8e384e, #fa8d46, #ffe381]: Text {
                    visible: Theme.art-style == 0 && !root.plain-backdrop;
                    x: parent.width * 0.05; y: parent.height * 0.08 - i * parent.unit;
                    text: "BRUTÉMON"; font-family: Theme.heading; font-size: parent.title-size;
                    font-weight: 700; color: c;
                }
                Button {
                    x: parent.width - self.width - 24px; y: 20px; width: 190px; height: 36px;
                    text: (root.pad-count > 0 ? root.pad-aux : "I / Select") + root.label-for("   日本語", "   English");
                    enabled: !root.saving-preferences && !root.changing-folder;
                    clicked => { root.switch-language(); }
                }
                BoxFrame {
                    x: parent.width * 0.06; y: parent.height * 0.25; width: min(parent.width * 0.40, 480px); height: 51%;
                    VerticalLayout {
                        padding: 13px; spacing: 2px;
                        for option[i] in root.choices: Button {
                            menu: true; label-size: root.height >= 600px ? 30px : 22px; vertical-stretch: 1; text: option;
                            primary: root.cursor == i;
                            clicked => { root.choose(i); }
                            changed hovered => { if self.hovered { root.cursor = i; } }
                            changed has-focus => { if self.has-focus { root.cursor = i; } }
                        }
                    }
                }
                if root.guide-visible && root.avatar < 6 && !Theme.eight: CrewArt {
                    x: parent.width * 0.71 - self.width / 2;
                    y: parent.height * 0.77 - self.height;
                    avatar: root.avatar; width: min(parent.width * 0.34, parent.height * 0.45); height: self.width;
                    accessible-label: root.crew-names[root.avatar];
                }
                if root.guide-visible && (root.avatar == 6 || Theme.eight): Portrait {
                    x: parent.width * 0.71 - self.width / 2;
                    y: parent.height * 0.785 - self.height;
                    avatar: root.avatar; width: parent.unit * 69; height: self.width;
                    motion: !root.still-portraits; reaction: root.cursor + 1;
                }
                BoxFrame {
                    x: parent.width * 0.06; y: parent.height * 0.82; width: 88%; height: 15%;
                    VerticalLayout {
                        padding-left: 22px; padding-right: 22px; alignment: center; spacing: 5px;
                        HorizontalLayout {
                            Text { text: (root.guide-visible ? root.buddy-name + "   " : "") + "Lv." + root.guide-level + "   " + root.guide-xp + " XP"; color: Theme.accent-bright; font-family: Theme.heading; font-size: root.height >= 620px ? 20px : 16px; horizontal-stretch: 1; overflow: elide; }
                            Text { text: root.loading ? root.label-for("Loading...", "読み込み中…") : root.games.length + (root.japanese ? " 件" : root.games.length == 1 ? " game" : " games") + "   /   " + (root.pad-count > 0 ? root.pad-hint : root.label-for("Arrows Move    Enter Select", "方向キーで移動   Enter で決定")); color: Theme.text-body; font-family: root.japanese ? "" : Theme.heading; font-size: root.height >= 620px ? 18px : 15px; }
                        }
                        Text { text: root.tips[root.cursor]; color: Theme.text; font-family: root.japanese ? "" : Theme.heading; font-size: root.height >= 620px ? 20px : 16px; wrap: word-wrap; }
                    }
                }
            }
            if root.settings-open && root.watch-setup && !root.picking: watch := Rectangle {
                width: root.width; height: root.height;
                background: Theme.modern ? @linear-gradient(150deg, Theme.background, Theme.surface-header) : Theme.background;
                property <length> unit: min(self.height / 240, self.width / 384);
                property <length> body-size: max(15px, self.unit * 6.2);
                property <length> choice-size: max(16px, self.unit * 6.9);
                if Theme.eight && !root.plain-backdrop: Skyline { }
                if Theme.art-style == 0 && !root.plain-backdrop: Image {
                    source: @image-url("assets/summit.png"); width: 100%; height: 100%;
                    image-fit: fill; image-rendering: pixelated;
                }
                if Theme.modern && !root.plain-backdrop: Rectangle {
                    width: watch.unit * 122; height: self.width; border-radius: self.width / 2;
                    x: watch.width * 0.761 - self.width / 2; y: watch.height * 0.496 - self.height / 2;
                    background: Theme.accent-dim;
                }
                for c[i] in [#14102f, #9c385f, #ff984a, #ffe381]: Text {
                    visible: (Theme.art-style == 0 && !root.plain-backdrop) || i == 3;
                    x: watch.width * 0.06; y: watch.height * 0.06 - i * watch.unit;
                    text: root.label-for("Let's Play", "おまかせプレイ");
                    font-family: root.japanese ? "" : Theme.heading; font-size: watch.unit * 19;
                    font-weight: 700; color: Theme.art-style == 0 && !root.plain-backdrop ? c : Theme.text;
                }
                Button {
                    x: watch.width * 0.94 - self.width; y: watch.height * 0.065;
                    width: watch.unit * 55; height: watch.unit * 15;
                    text: root.label-for("Menu", "メニュー"); label-size: watch.body-size;
                    clicked => { root.home(); }
                }
                if root.guide-visible && root.avatar != 6 && !Theme.eight: CrewArt {
                    x: watch.width * 0.761 - self.width / 2; y: watch.height * 0.764 - self.height;
                    avatar: root.avatar; width: watch.unit * 128; height: self.width;
                    accessible-label: root.crew-names[root.avatar];
                }
                if root.guide-visible && (root.avatar == 6 || Theme.eight): Portrait {
                    x: watch.width * 0.761 - self.width / 2; y: watch.height * 0.685 - self.height;
                    avatar: root.avatar; width: watch.unit * 87; height: self.width;
                    motion: !root.still-portraits; reaction: root.lets-play-value + 1;
                }
                BoxFrame {
                    x: watch.width * 0.06; y: watch.height * 0.205; width: watch.width * 0.51; height: watch.height * 0.56;
                    VerticalLayout {
                        padding: watch.unit * 9; spacing: watch.unit * 3;
                        Text {
                            text: root.label-for("CRYSTAL   /   GOAL", "クリスタル   /   目標");
                            color: Theme.accent-bright; font-size: watch.body-size; font-family: root.japanese ? "" : Theme.heading;
                        }
                        for title[i] in [root.label-for("Next badge", "次のバッジ"), root.label-for("Episode 1   /   Headbutt", "第１話   /   ずつき")]: Button {
                            height: watch.unit * 18; text: title; label-size: watch.choice-size;
                            primary: root.lets-play-goal == i;
                            clicked => { root.set-lets-play-goal(i); start-keys.focus(); }
                        }
                        Text {
                            text: root.label-for("PRIORITY", "優先すること");
                            color: Theme.accent-bright; font-size: watch.body-size;
                            font-family: root.japanese ? "" : Theme.heading; vertical-alignment: bottom;
                        }
                        HorizontalLayout {
                            spacing: watch.unit * 3;
                            for title[i] in [root.label-for("Safe", "安全"), root.label-for("Rare finds", "色違い"), root.label-for("Fast", "速さ")]: Button {
                                height: watch.unit * 17; text: title; label-size: watch.choice-size;
                                primary: root.lets-play-value == i;
                                clicked => { root.set-lets-play-value(i); start-keys.focus(); }
                            }
                        }
                        Text {
                            text: root.lets-play-value == 2 ? root.label-for("Repeat walks at 8x. Battles at 1x.", "通った道は８倍速、バトルは等速。")
                                : root.lets-play-value == 1 ? root.label-for("Pause on a shiny. Same odds in all modes.", "色違いで一時停止。確率は全モード共通。")
                                : root.label-for("Repeat walks at 4x. Battles at 1x.", "通った道は４倍速、バトルは等速。");
                            color: Theme.text; font-family: root.japanese ? "" : Theme.heading;
                            font-size: watch.body-size; wrap: word-wrap; vertical-alignment: center;
                        }
                    }
                }
                BoxFrame {
                    x: watch.width * 0.06; y: watch.height * 0.815; width: watch.width * 0.88; height: watch.height * 0.15;
                    HorizontalLayout {
                        padding: watch.unit * 6; padding-left: watch.unit * 9; spacing: watch.unit * 4;
                        VerticalLayout {
                            alignment: center; spacing: watch.unit * 2; horizontal-stretch: 1;
                            Text {
                                text: root.label-for("Up / Down   Goal      Left / Right   Priority", "上下で目標を、左右で優先項目を変更");
                                color: Theme.text; font-size: watch.body-size; font-family: root.japanese ? "" : Theme.heading;
                            }
                            Text {
                                text: root.pad-count > 0 ? root.pad-hint : root.label-for("Enter   Choose a game      Esc   Back", "Enter  ゲームを選ぶ     Esc  戻る");
                                color: Theme.accent-bright; font-size: watch.body-size; font-family: root.japanese ? "" : Theme.heading;
                            }
                        }
                        Button {
                            width: watch.unit * 94; height: watch.unit * 22; primary: true;
                            text: root.label-for("Choose a game", "ゲームを選ぶ"); label-size: watch.choice-size;
                            clicked => { root.pick-episode(); }
                        }
                    }
                }
            }
            VerticalLayout {
            visible: !root.menu-open && !root.picking && !root.watch-setup;
            x: 0px; y: 0px; width: parent.width; height: parent.height;
            padding: root.wide ? 24px : 14px; spacing: 16px;
            HorizontalLayout {
                height: 46px * root.shelf-scale; spacing: 10px * root.shelf-scale;
                Image { source: @image-url("assets/mark.svg"); width: 40px * root.shelf-scale; height: 40px * root.shelf-scale; }
                VerticalLayout {
                    alignment: center; horizontal-stretch: 1;
                    Text { text: "Brutémon"; color: Theme.text; font-family: Theme.heading; font-size: 26px * root.shelf-scale; font-weight: 800; letter-spacing: -0.7px; }
                }
                Button { label-size: 15px * root.shelf-scale; text: root.label-for("Menu", "メニュー"); enabled: !root.changing-folder; width: 80px * root.shelf-scale; clicked => { root.home(); } }
                notebook-btn := Button { label-size: 15px * root.shelf-scale; visible: !root.settings-open;
                    text: root.notebook-open ? root.label-for("Back to library", "ライブラリに戻る") : root.label-for("Achievements", "実績");
                    width: 146px * root.shelf-scale;
                    clicked => { if root.tools-open { root.toggle-tools(); } root.notebook-open = !root.notebook-open; }
                }
                tools-btn := Button { label-size: 15px * root.shelf-scale; visible: !root.settings-open;
                    text: root.tools-open ? root.label-for("Hide tools", "閉じる") : root.label-for("Tools", "ツール"); width: 100px * root.shelf-scale;
                    accessible-label: root.label-for("Tools menu: starter search, wild hunt, library, cartridge reader, export save. Press Escape while open to close.", "ツール：最初の１匹の探索、野生の探索、ライブラリ、カートリッジ、セーブの書き出し。Esc で閉じます。");
                    clicked => { root.notebook-open = false; root.toggle-tools(); }
                }
                Button { label-size: 15px * root.shelf-scale; visible: !root.settings-open; text: root.label-for("Refresh", "更新"); width: 94px * root.shelf-scale; enabled: root.idle; accessible-label: root.label-for("Look again for games and for a cartridge reader", "ゲームと読み取り機を再検出"); clicked => { root.refresh(); } }
                gear := Button { label-size: 15px * root.shelf-scale;
                    icon: @image-url("assets/gear.svg"); accessible-label: root.settings-open ? root.label-for("Back to library", "ライブラリに戻る") : root.label-for("App settings", "アプリの設定");
                    text: root.settings-open ? root.label-for("Done", "完了") : ""; width: (root.settings-open ? 104px : 44px) * root.shelf-scale;
                    enabled: !root.changing-folder; clicked => { root.settings(); }
                }
            }

            if root.tools-open: Card {
                border-color: Theme.line-dim;
                accessible-role: groupbox;
                accessible-label: root.label-for("Tools menu. Keyboard reachable with Tab and Enter.", "ツール。Tab と Enter で操作できます。");
                VerticalLayout {
                    padding: 12px; spacing: 8px;
                    Caption { text: root.label-for("TOOLS", "ツール"); }
                    HorizontalLayout {
                        spacing: 8px;
                        Button {
                            text: root.label-for("Starter search", "最初の１匹を探す"); primary: root.tool-index == 0; height: 34px;
                            accessible-label: "Starter search tool: opens a game to search starter DVs or shinies";
                            clicked => { root.open-tool("starter-search"); }
                        }
                        Button {
                            text: root.label-for("Wild hunt (CLI)", "野生の探索 (CLI)"); primary: root.tool-index == 1; height: 34px;
                            accessible-label: "Wild hunt tool: command-line wild, fishing, headbutt, and Odd Egg hunts";
                            clicked => { root.open-tool("wild-hunt"); }
                        }
                        Button {
                            text: root.label-for("Library", "ライブラリ"); primary: root.tool-index == 2; height: 34px;
                            accessible-label: "Library tool: inspect saved games and collections read only";
                            clicked => { root.open-tool("library"); }
                        }
                        Button {
                            text: root.label-for("Cartridge", "カートリッジ"); primary: root.tool-index == 3; height: 34px;
                            accessible-label: "Cartridge reader tool: read-only GB Operator backup";
                            clicked => { root.open-tool("cartridge"); }
                        }
                        Button {
                            text: root.label-for("Export save", "セーブを書き出す"); primary: root.tool-index == 4; height: 34px;
                            accessible-label: "Export save tool: write a 32,768-byte save with receipt from an open game";
                            clicked => { root.open-tool("export"); }
                        }
                    }
                    if root.tools-notice != "": Body { text: root.tools-notice; color: Theme.text-dim; font-size: 12px; }
                }
            }

            if root.busy != "" || root.notice != "": Rectangle {
                background: Theme.surface; border-radius: 0px; border-width: 1px;
                border-color: root.busy == "" && root.notice-warning ? Theme.warning : Theme.line-dim;
                accessible-role: text;
                accessible-label: root.busy != "" ? root.busy : root.notice;
                VerticalLayout {
                    padding: 10px; padding-left: 14px; padding-right: 14px;
                    Body { text: root.busy != "" ? root.busy : root.notice; color: root.busy == "" && root.notice-warning ? Theme.warning : Theme.text; }
                }
            }

            if root.notebook-open: VerticalLayout {
                width: root.width - (root.wide ? 48px : 28px);
                vertical-stretch: 1; spacing: 10px;
                    Card {
                        HorizontalLayout {
                            padding: root.wide ? 16px : 10px; spacing: 14px;
                            if root.guide-visible: Portrait { avatar: root.avatar; width: root.wide ? 84px : 60px; height: self.width; motion: !root.still-portraits; reaction: root.guide-xp > 0 ? 2 : 0; }
                            VerticalLayout {
                                spacing: 6px;
                                HorizontalLayout {
                                    Text { text: root.japanese ? "実績" : "Achievements"; color: Theme.text; font-family: root.japanese ? "" : Theme.heading; font-size: 22px; font-weight: 700; horizontal-stretch: 1; }
                                    Text { text: root.earned-count + " / " + root.achievements.length + (root.japanese ? " 達成" : " earned"); color: Theme.accent-bright; font-family: root.japanese ? "" : Theme.heading; font-size: 17px; font-weight: 700; }
                                }
                                Meter { fraction: root.earned-count / max(1,root.achievements.length); fill: Theme.accent; }
                                Body { text: root.japanese ? "レベル " + root.guide-level + "   /   " + root.guide-xp + " XP   /   " + (root.remaining == 0 ? "全実績を達成" : "次のレベルまであと " + (4 - Math.mod(root.earned-count,4)) * 25 + " XP") : "Level " + root.guide-level + "   ·   " + root.guide-title + "   ·   " + root.guide-xp + " XP     /     " + (root.remaining == 0 ? "All milestones earned" : (4 - Math.mod(root.earned-count,4)) * 25 + " XP to next level"); color: Theme.text-body; }
                                Body { text: root.japanese ? "コピーを含む各ゲームのセーブを集計します。セーブを削除するとレベルが下がることがあります。" : "Counts published saves across games and copies. Removing saves can change your level."; color: Theme.text-dim; font-size: 12px; }
                            }
                        }
                    }
                    HorizontalLayout {
                        spacing: 8px;
                        for label[i] in [(root.japanese ? "すべて" : "All"), (root.japanese ? "未達成" : "Open") + " (" + root.remaining + ")", (root.japanese ? "達成済み" : "Earned") + " (" + root.earned-count + ")"]: Button {
                            text: label; primary: root.filter-index == i; height: 36px;
                            clicked => { root.filter-book(i); }
                        }
                    }
                    if root.filtered-milestones.length == 0: Body {
                        text: root.japanese ? (root.filter-index == 1 ? "すべての実績を達成しました！" : "まずはゲームを遊んでセーブしましょう。") : root.filter-index == 1 ? "You earned every milestone!" : "No milestones yet. Play a game and save to get started.";
                    }
                    shelf := Flickable {
                        width: root.width - (root.wide ? 48px : 28px);
                        vertical-stretch: 1; content-width: self.width;
                        content-height: max(self.height, book.preferred-height);
                        content-y <=> root.notebook-y;
                        property <length> bottom: min(0px,self.height - self.content-height);
                        init => { root.notebook-end = self.bottom; root.book-height = self.height; }
                        changed height => { root.book-height = self.height; }
                        changed bottom => {
                            root.notebook-end = self.bottom;
                            root.notebook-y = max(self.bottom, root.notebook-y);
                        }
                        book := VerticalLayout {
                            width: shelf.width; spacing: 10px; alignment: start;
                            for row in Math.ceil(root.filtered-milestones.length / root.columns): HorizontalLayout {
                                spacing: 10px;
                                Milestone {
                                    width: (shelf.width - 10px * (root.columns - 1)) / root.columns;
                                    japanese: root.japanese;
                                    entry: root.filtered-milestones[row * root.columns];
                                }
                                if root.wide && row * 2 + 1 < root.filtered-milestones.length: Milestone {
                                    width: (shelf.width - 10px) / 2;
                                    japanese: root.japanese;
                                    entry: root.filtered-milestones[row * 2 + 1];
                                }
                                if root.wide && row * 2 + 1 == root.filtered-milestones.length: Rectangle { horizontal-stretch: 1; }
                            }
                        }
                    }
                    HorizontalLayout {
                        spacing: 8px;
                        Body { text: root.japanese ? "左右   絞り込み      上下   移動" : "Left / Right   Filter      Up / Down   Browse"; vertical-alignment: center; }
                        Button { text: root.japanese ? "A / Enter   English" : "A / Enter   日本語 (JA)"; clicked => { root.switch-language(); } }
                        Button { text: root.japanese ? "前へ" : "Previous"; enabled: root.notebook-y < 0px; clicked => { root.scroll-book(-1); start-keys.focus(); } }
                        Button { text: root.japanese ? "次へ" : "Next"; enabled: root.notebook-y > root.notebook-end; clicked => { root.scroll-book(1); start-keys.focus(); } }
                    }
            }
            if root.settings-open: Flickable {
                property <int> page: root.section * 10 + root.look-page;
                changed page => { self.content-y = 0px; }
                property <bool> lower: root.section == 0 && root.folder-cursor >= 2;
                changed lower => { self.content-y = self.lower ? min(0px,self.height - self.content-height) : 0px; }
                width: root.width - (root.wide ? 48px : 28px);
                vertical-stretch: 1; content-width: self.width;
                content-height: max(self.height, options.preferred-height);
                options := VerticalLayout {
                    width: min(680px, root.width - 56px);
                    x: (root.width - (root.wide ? 48px : 28px) - self.width) / 2;
                    alignment: start; spacing: 18px;
                    Text { text: root.label-for("Settings", "設定"); color: Theme.text; font-family: root.japanese ? "" : Theme.heading; font-size: 26px; font-weight: 700; }
                    HorizontalLayout {
                        spacing: 8px;
                        for label[i] in [root.label-for("Library", "ライブラリ"), root.label-for("Play", "プレイ"), root.label-for("Appearance", "外観"), root.label-for("Reactions", "リアクション"), root.label-for("Controls", "操作")]: Button {
                            text: label; primary: root.section == i; height: 38px;
                            enabled: !root.changing-folder;
                            clicked => { root.section = i; start-keys.focus(); }
                        }
                    }
                    if root.section == 4: Card {
                        VerticalLayout {
                            padding: root.height < 560px ? 12px : 20px; spacing: root.height < 560px ? 6px : 12px;
                            HorizontalLayout {
                                Text { text: root.label-for("Controller map", "ボタン配置"); font-family: root.japanese ? "" : Theme.heading; font-size: 22px; color: Theme.text; horizontal-stretch: 1; }
                                Caption { text: root.pad-count > 0 ? root.pad-count + root.label-for(" CONNECTED", " 台接続") : root.label-for("NO PAD CONNECTED", "未接続"); }
                            }
                            Body { text: root.label-for("Up / Down changes tabs. Left / Right changes the layout. Select to test. Start saves settings.", "上下でタブ、左右で配置を変更。決定でテスト、スタートで保存します。"); }
                            for row in 2: HorizontalLayout {
                                spacing: 6px;
                                for col in 4: Button {
                                    property <int> slot: row * 4 + col;
                                    visible: self.slot < root.profiles.length;
                                    enabled: !root.testing-pad && !root.saving-preferences;
                                    text: self.slot == 0 && root.japanese ? "自動" : root.profiles[self.slot]; primary: root.pad-profile == self.slot;
                                    clicked => { root.set-profile(self.slot); }
                                }
                            }
                            Body { color: Theme.accent-bright; text: [
                                root.label-for("Automatic uses the detected pad. Unknown pads use the Nintendo layout.", "自動判別できない場合は任天堂の配置を使います。"),
                                root.label-for("NES / SNES   East selects. South goes back. Try USB two-button for other adapters.", "NES / SNES   右で決定、下で戻る。変換器によっては USB two-button をお試しください。"),
                                root.label-for("Xbox   A selects. B goes back. View and Menu are Select and Start.", "Xbox   A で決定、B で戻る。ビューがセレクト、メニューがスタートです。"),
                                root.label-for("PS5   Cross selects. Circle goes back. Create and Options are Select and Start.", "PS5   × で決定、○ で戻る。クリエイトがセレクト、オプションがスタートです。"),
                                root.label-for("Steam Deck   A selects. B goes back. Use a gamepad layout in Steam Input.", "Steam Deck   A で決定、B で戻る。Steam 入力でゲームパッドを選びます。"),
                                root.label-for("Steam Controller   A selects. B goes back. Map the left pad to D-pad in Steam Input.", "Steam Controller   A で決定、B で戻る。Steam 入力で左パッドに十字キーを割り当てます。"),
                                root.label-for("USB adapters   South selects. West goes back.", "USB 変換器   下で決定、左で戻る。")
                            ][root.pad-profile]; }
                            HorizontalLayout {
                                spacing: 5px;
                                for key[i] in ["A","B","SEL","START","RGT","LFT","UP","DN","R","L"]: Rectangle {
                                    height: 36px;
                                    property <bool> down: Math.mod(Math.floor(root.pad-keys / [1,2,4,8,16,32,64,128,256,512][i]),2) == 1;
                                    background: self.down ? Theme.accent : Theme.muted;
                                    Text { text: key; font-family: Theme.heading; font-size: 14px; color: parent.down ? Theme.surface : Theme.text-body; horizontal-alignment: center; vertical-alignment: center; }
                                }
                            }
                            Body { text: root.testing-pad ? root.label-for("Press buttons to light up their mapped actions. Back or Esc ends the test.", "ボタンを押すと対応する操作が点灯します。戻るか Esc で終了します。") : root.label-for("In game, use the D-pad or stick to move. Keyboard controls are arrows, Z / X, Space / Enter and Q / E.", "十字キーかスティックで移動。キーボードは方向キー、Z / X、スペース / Enter、Q / E を使います。"); }
                            HorizontalLayout {
                                spacing: 8px;
                                Button { text: root.testing-pad ? root.label-for("End test", "テスト終了") : root.label-for("Test buttons", "ボタンテスト"); primary: true; clicked => { root.testing-pad = !root.testing-pad; start-keys.focus(); } }
                                Button { text: root.label-for("Save settings", "設定を保存"); enabled: !root.testing-pad && !root.saving-preferences && root.name-valid; clicked => { root.save-preferences(); start-keys.focus(); } }
                            }
                            if root.preference-notice != "": Body { text: root.preference-notice; }
                        }
                    }
                    if root.section == 0: Card {
                        VerticalLayout {
                            padding: root.height < 560px ? 12px : 20px; spacing: root.height < 560px ? 7px : 12px;
                            HorizontalLayout {
                                Text { text: root.label-for("Games and saves", "ゲームとセーブ"); font-family: root.japanese ? "" : Theme.heading; font-size: 18px; color: Theme.text; font-weight: 600; horizontal-stretch: 1; vertical-alignment: center; }
                                Button { text: root.label-for("I / Select   日本語", "I / Select   English"); enabled: !root.saving-preferences && !root.changing-folder; clicked => { root.switch-language(); } }
                            }
                            Body { text: root.label-for("Save settings to remember your language.", "次回も日本語で使うには「設定を保存」を選んでください。"); color: Theme.text-dim; }
                            Body { text: root.label-for("Left / Right   Choose an action      Confirm   Select", "左右で選択、決定で実行"); color: Theme.accent-bright; }
                            Body { text: root.label-for("Session library", "セッションの保存先"); color: Theme.text-dim; }
                            Body { text: root.folder-line; wrap: char-wrap; }
                            HorizontalLayout {
                                spacing: 10px;
                                LineEdit { text <=> root.folder-input; placeholder-text: root.label-for("Full path to another folder", "別のフォルダのフルパス"); edited => { root.attempted = false; } accessible-label: root.label-for("Library folder path", "ライブラリのパス"); enabled: root.idle && !root.changing-folder; }
                                Button { text: root.label-for("Browse", "参照"); primary: root.folder-cursor == 0; enabled: root.idle && !root.browsing; clicked => { root.folder-cursor = 0; root.folder-step(0); } }
                                Button { text: root.label-for("Use folder", "ここを使う"); primary: root.folder-cursor == 1; enabled: root.can-use-folder;
                                    clicked => { root.attempted = true; root.use-folder(root.folder-input); } }
                            }
                            Body { text: root.label-for("Import folder for games and saves", "ゲームとセーブの読み込み元"); }
                            Body { text: root.import-folder == "" ? root.label-for("Home", "ホーム") : root.import-folder; wrap: char-wrap; color: Theme.text-dim; }
                            HorizontalLayout {
                                spacing: 8px;
                                Button { text: root.label-for("Choose folder", "フォルダを選ぶ"); primary: root.folder-cursor == 2; enabled: !root.browsing && !root.saving-preferences; clicked => { root.folder-cursor = 2; root.folder-step(0); } }
                                Button { text: root.label-for("Save settings", "設定を保存"); primary: root.folder-cursor == 3; enabled: !root.saving-preferences && root.name-valid; clicked => { root.folder-cursor = 3; root.folder-step(0); start-keys.focus(); } }
                            }
                            if root.preference-notice != "": Body { text: root.preference-notice; }
                            if root.attempted && root.folder-problem != "": Body { text: root.folder-problem; color: Theme.warning; }
                            Body { text: root.label-for("Enter a full path. You can create a new folder inside an existing one. Switching libraries lasts for this launch and leaves existing files in place.", "フルパスを入力してください。既存のフォルダの中に新しいフォルダも作れます。保存先の切り替えは今回限りで、元のファイルは移動しません。"); color: Theme.text-dim; }
                        }
                    }
                        if root.section == 1: Card {
                            accessible-role: groupbox; accessible-label: root.label-for("Let's Play preferences", "おまかせプレイの設定");
                            VerticalLayout {
                                padding: 14px; spacing: 10px;
                                Text { text: root.label-for("Let's Play", "おまかせプレイ"); color: Theme.text; font-family: root.japanese ? "" : Theme.heading; font-size: 17px; font-weight: 600; }
                                HorizontalLayout {
                                    spacing: 12px;
                                    VerticalLayout {
                                        spacing: 4px; horizontal-stretch: 1;
                                        Caption { text: root.label-for("GOAL", "目標"); }
                                        ComboBox {
                                            model: [root.label-for("Next badge", "次のバッジ"), root.label-for("Episode 1 / Headbutt", "第１話 / ずつき")];
                                            current-index <=> root.lets-play-goal;
                                            accessible-label: root.label-for("Goal: next badge or Episode 1 through Headbutt", "次のバッジか、第１話のずつきまでを目標にします。");
                                            selected => { root.set-lets-play-goal(root.lets-play-goal); }
                                        }
                                    }
                                    VerticalLayout {
                                        spacing: 4px; horizontal-stretch: 1;
                                        Caption { text: root.label-for("PRIORITY", "優先すること"); }
                                        ComboBox {
                                            model: [root.label-for("Safe (fewest losses)", "安全（負けを減らす）"), root.label-for("Rare finds (shinies)", "珍しさ（色違い）"), root.label-for("Fastest time", "最短時間")];
                                            current-index <=> root.lets-play-value;
                                            accessible-label: root.label-for("What to value: safe, rare finds, or fastest time", "安全、珍しさ、最短時間から選びます。");
                                            selected => { root.set-lets-play-value(root.lets-play-value); }
                                        }
                                    }
                                }
                                Body { text: root.label-for("For this launch. In Crystal, use Hand over to watch Episode 1.", "今回限りの設定です。クリスタルで「相棒に任せる」から第１話を選びます。"); font-size: 12px; color: Theme.text-dim; }
                            }
                        }

                    if root.section == 3: Card {
                        VerticalLayout {
                            padding: root.height < 560px ? 10px : 18px; spacing: 10px;
                            HorizontalLayout {
                                spacing: 20px;
                                Portrait { avatar: root.avatar; width: root.height < 560px ? 114px : 192px; height: self.width; motion: !root.still-portraits;
                                    reaction: root.preview-index; replay: root.replay; }
                                VerticalLayout {
                                    alignment: center; spacing: 10px;
                                    Text { text: root.buddy-name + "   ·   " + (root.preview-index + 1) + " / " + root.reactions.length;
                                        color: Theme.text; font-weight: 700; font-family: Theme.heading; font-size: 17px; overflow: elide; }
                                    ComboBox { model: root.reactions; current-index <=> root.preview-index; accessible-label: root.label-for("Preview a reaction", "リアクションを確認"); }
                                    HorizontalLayout {
                                        spacing: 6px;
                                        Button { text: root.label-for("Previous", "前へ"); clicked => { root.preview-step(-3); } }
                                        Button { text: root.label-for("Replay", "もう一度"); enabled: !root.still-portraits; clicked => { root.preview-step(0); } }
                                        Button { text: root.label-for("Next", "次へ"); clicked => { root.preview-step(3); } }
                                    }
                                    Body { text: root.still-portraits ? root.label-for("Left / Right   Preview      Select   Turn motion on", "左右で確認、セレクトで動きをオン") : root.label-for("Left / Right   Preview      A   Replay      Select   Motion", "左右で確認、A で再生、セレクトで動きを切り替え"); color: Theme.text-dim; }
                                }
                            }
                            if root.height >= 680px: VerticalLayout {
                                spacing: 6px;
                                HorizontalLayout {
                                    spacing: 10px;
                                    Button { text: root.label-for("Previous set", "前の組"); enabled: root.preview-page > 0;
                                        clicked => { root.preview-index = (root.preview-page - 1) * 8; } }
                                    Text { text: root.preview-page < 4 ? root.label-for("Expressions   ", "表情   ") + (root.preview-page + 1) + " / 4"
                                            : root.label-for("Game moments   ", "プレイ中   ") + (root.preview-page - 3) + " / 3";
                                        color: Theme.text-dim; horizontal-alignment: center; vertical-alignment: center; }
                                    Button { text: root.label-for("Next set", "次の組"); enabled: root.preview-page < 6;
                                        clicked => { root.preview-index = (root.preview-page + 1) * 8; } }
                                }
                                for row in 2: HorizontalLayout {
                                    spacing: 6px;
                                    for col in 4: Rectangle {
                                        property <int> pick: root.preview-page * 8 + row * 4 + col;
                                        height: 78px; horizontal-stretch: 1;
                                        Button {
                                            width: parent.width; height: parent.height;
                                            accessible-label: root.reactions[parent.pick];
                                            clicked => { root.preview-index = parent.pick; root.replay += 1; }
                                        }
                                        Image { x: (parent.width - self.width) / 2; y: 3px; width: 48px; height: 48px;
                                            image-rendering: pixelated; source: Cast.draw(root.avatar, parent.pick, 12); }
                                        Text { y: 53px; width: parent.width; text: root.reactions[parent.pick]; horizontal-alignment: center;
                                            font-size: 12px; font-weight: parent.pick == root.preview-index ? 700 : 400;
                                            color: parent.pick == root.preview-index ? Theme.accent-bright : Theme.text; overflow: elide; }
                                    }
                                }
                            }
                            HorizontalLayout {
                                spacing: 12px;
                                Button { text: root.still-portraits ? root.label-for("Motion off", "動きなし") : root.label-for("Motion on", "動きあり"); enabled: !root.saving-preferences;
                                    clicked => { root.preview-step(5); } }
                                Button { text: root.label-for("Save appearance", "外観を保存"); primary: true; enabled: !root.saving-preferences && root.name-valid;
                                    clicked => { root.preview-step(4); } }
                            }
                            if root.preference-notice != "": Body { text: root.preference-notice; }
                        }
                    }
                    if root.section == 2 && root.look-page != 3: Card {
                        VerticalLayout {
                            padding: root.height < 600px ? 12px : 18px; spacing: 10px;
                            HorizontalLayout {
                                spacing: 10px;
                                if root.look-page != 0: Button { text: root.label-for("Back", "戻る"); width: 82px; clicked => { root.look-back(); } }
                                Text {
                                    text: [root.label-for("Appearance", "外観"), root.label-for("Interface style", "画面のスタイル"), root.label-for("Color families", "配色の種類"), root.label-for("Co-player", "相棒"), root.families[root.family], root.label-for("Edit palette", "配色の編集")][root.look-page];
                                    horizontal-stretch: 1; color: Theme.text; font-family: root.japanese ? "" : Theme.heading; font-size: 20px; vertical-alignment: center;
                                }
                                for shade in [Theme.background, Theme.surface, Theme.text, Theme.accent]: Rectangle {
                                    width: 24px; height: 24px; border-width: 1px; border-color: Theme.line; background: shade;
                                }
                            }
                            if root.look-page == 0: Body { text: root.label-for("Left / Right to choose a page. Confirm to open it. Start saves the current look.", "左右で選び、決定で開きます。スタートで現在の外観を保存します。"); }
                            if root.look-page == 1: Body { text: [root.label-for("Pixel lettering, layered frames and a sunset.", "ドット文字と重ねた枠、夕焼けの背景。"), root.label-for("Flat panels, segmented meters and a city skyline.", "平らなパネルと目盛り付きのゲージ、街並みの背景。"), root.label-for("System lettering, curved corners and a soft backdrop.", "標準フォントと丸い角、柔らかな背景。")][root.art-style]; }
                            if root.look-page == 2: Body { text: root.label-for("Choose a collection. Your interface style stays the same.", "画面のスタイルはそのままに、配色を選びます。"); }
                            if root.look-page == 4 && root.family == 2: Body { text: root.label-for("Adapted from Sanzo Wada's Japanese color combinations, 1933 to 1934.", "和田三造の配色資料（1933～1934 年）を参考にしています。"); }
                            for item[i] in root.look-items: Button {
                                text: (root.look-cursor == i ? ">  " : "") + item;
                                primary: root.look-page == 1 ? i == root.art-style : root.look-cursor == i;
                                height: root.height < 600px ? 32px : 40px;
                                enabled: !root.saving-preferences;
                                clicked => { root.look-select(i); }
                            }
                            if root.look-page == 4: VerticalLayout {
                                spacing: 6px;
                                for row in Math.ceil(root.look-count / 2): HorizontalLayout {
                                    spacing: 8px;
                                    for col in 2: Button {
                                        property <int> pick: row*2+col;
                                        property <bool> editor: root.family == 3 && self.pick == 3;
                                        visible: self.pick < root.look-count;
                                        height: 38px;
                                        enabled: !root.saving-preferences;
                                        primary: self.pick < root.family-indices.length && root.theme-index == root.family-indices[self.pick];
                                        text: (root.look-cursor == self.pick ? ">  " : "") + (self.editor ? "Edit a copy" : self.pick < root.family-indices.length ? root.theme-names[root.family-indices[self.pick]] : "");
                                        clicked => { root.look-select(self.pick); }
                                    }
                                }
                            }
                            if root.look-page == 5: VerticalLayout {
                                spacing: 8px;
                                Body { text: root.label-for("Edit #RRGGBB values. Apply replaces the selected slot for this launch. Save appearance to keep it.", "#RRGGBB で指定します。「適用」で今回のみ上書きし、「外観を保存」で次回も使えます。"); }
                                HorizontalLayout {
                                    spacing: 8px;
                                    for i in 3: Button { text: root.label-for("Custom ", "カスタム ") + (i+1); primary: i == root.slot; clicked => { root.slot = i; root.draft-error = ""; } }
                                }
                                HorizontalLayout {
                                    spacing: 10px;
                                    VerticalLayout { Caption { text: root.label-for("BACKGROUND", "背景"); } LineEdit { min-width: 96px; preferred-width: 120px; text <=> root.draft-bg; accessible-label: root.label-for("Background color", "背景色"); } }
                                    VerticalLayout { Caption { text: root.label-for("PANEL", "パネル"); } LineEdit { min-width: 96px; preferred-width: 120px; text <=> root.draft-panel; accessible-label: root.label-for("Panel color", "パネルの色"); } }
                                    VerticalLayout { Caption { text: root.label-for("TEXT", "文字"); } LineEdit { min-width: 96px; preferred-width: 120px; text <=> root.draft-text; accessible-label: root.label-for("Text color", "文字色"); } }
                                    VerticalLayout { Caption { text: root.label-for("ACCENT", "強調"); } LineEdit { min-width: 96px; preferred-width: 120px; text <=> root.draft-accent; accessible-label: root.label-for("Accent color", "強調色"); } }
                                }
                                if root.draft-error != "": Body { text: root.draft-error; color: Theme.warning; }
                                HorizontalLayout {
                                    spacing: 10px;
                                    Button { text: root.label-for("Copy current", "現在の配色をコピー"); clicked => { root.copy-palette(); } }
                                    Button { text: root.label-for("Apply to Custom ", "適用先：カスタム ") + (root.slot+1); enabled: !root.saving-preferences; clicked => { root.apply-palette(root.slot); } }
                                }
                            }
                            if root.look-page != 3 && root.look-page != 5: HorizontalLayout {
                                spacing: 12px;
                                Body { text: root.preference-notice != "" ? root.preference-notice : root.style-labels[root.art-style] + "   /   " + root.theme-name; vertical-alignment: center; horizontal-stretch: 1; }
                                Button { text: root.label-for("Reset look", "外観を戻す"); enabled: !root.saving-preferences; clicked => { root.art-style = 0; root.plain-backdrop = false; root.select-theme(0); start-keys.focus(); } }
                                Button { primary: true; text: root.label-for("Save appearance", "外観を保存"); enabled: !root.saving-preferences && root.name-valid; clicked => { root.save-preferences(); start-keys.focus(); } }
                            }
                        }
                    }
                    if root.section == 2 && root.look-page == 3: Card {
                        VerticalLayout {
                            padding: root.height < 600px ? 12px : 18px;
                            spacing: root.height < 600px ? 6px : 12px;
                            HorizontalLayout {
                                spacing: 12px;
                                Button { text: root.label-for("Back", "戻る"); width: 82px; clicked => { root.look-back(); } }
                                Text { text: root.label-for("Choose a co-player", "相棒を選ぶ"); horizontal-stretch: 1; color: Theme.text;
                                    font-family: root.japanese ? "" : Theme.heading; font-size: root.height < 600px ? 17px : 21px; vertical-alignment: center; }
                                Body { text: root.label-for("Your pick   ", "選択中   ") + root.crew-names[root.avatar]; color: Theme.accent-bright; vertical-alignment: center; }
                            }
                            HorizontalLayout {
                                spacing: root.height < 600px ? 12px : 22px;
                                Rectangle {
                                    width: root.height < 600px ? 116px : 188px; height: self.width;
                                    background: Theme.screen-bg;
                                    border-radius: Theme.modern ? 16px : 0px;
                                    if root.crew-preview < 6: CrewArt {
                                        x: 8px; y: 8px; width: parent.width - 16px; height: self.width; avatar: root.crew-preview;
                                    }
                                    if root.crew-preview == 6: Portrait {
                                        width: parent.width; height: self.width; avatar: 6; motion: !root.still-portraits;
                                    }
                                }
                                VerticalLayout {
                                    alignment: center; spacing: root.height < 600px ? 4px : 9px;
                                    HorizontalLayout {
                                        spacing: 10px;
                                        Text { text: root.crew-names[root.crew-preview]; font-family: Theme.heading;
                                            font-size: root.height < 600px ? 20px : 28px; color: Theme.accent-bright; vertical-alignment: center; }
                                        Text { text: root.crew-roles[root.crew-preview]; font-size: 15px; color: Theme.text;
                                            vertical-alignment: center; horizontal-stretch: 1; overflow: elide; }
                                        if root.height >= 600px: Portrait { avatar: root.crew-preview; width: 48px; height: self.width; motion: !root.still-portraits; reaction: root.crew-preview + 1; }
                                    }
                                    Body { text: root.crew-lines[root.crew-preview]; font-size: root.height < 600px ? 13px : 16px; color: Theme.text; }
                                    HorizontalLayout {
                                        spacing: 8px;
                                        Body { text: root.label-for("Name", "名前"); vertical-alignment: center; }
                                        LineEdit {
                                            text <=> root.name-input; accessible-label: root.label-for("Co-player name", "相棒の名前"); enabled: !root.saving-preferences;
                                            horizontal-stretch: 1;
                                            edited => { root.edit-name(self.text); root.preference-notice = ""; }
                                        }
                                        Button { width: root.wide ? 144px : 120px;
                                            text: root.guide-visible ? root.label-for("Hide in game", "ゲームで隠す") : root.label-for("Show in game", "ゲームで表示");
                                            accessible-label: root.guide-visible ? root.label-for("Hide name and avatar", "名前と姿を隠す") : root.label-for("Show name and avatar", "名前と姿を表示");
                                            enabled: !root.saving-preferences; primary: root.look-cursor == root.crew-count;
                                            clicked => { root.look-select(root.crew-count); }
                                        }
                                    }
                                }
                            }
                            HorizontalLayout {
                                spacing: root.height < 600px ? 4px : 8px;
                                for i in root.crew-count: Button {
                                    height: root.height < 600px ? 45px : 92px;
                                    horizontal-stretch: 1;
                                    accessible-label: root.crew-names[i] + "   " + root.crew-roles[i];
                                    primary: root.look-cursor == i;
                                    enabled: !root.saving-preferences;
                                    clicked => { root.look-select(i); }
                                    if root.height >= 600px && i < 6: CrewArt {
                                        x: (parent.width - self.width) / 2; y: 6px; width: min(parent.width - 10px, 58px); height: self.width; avatar: i;
                                    }
                                    if root.height >= 600px && i == 6: Portrait {
                                        x: (parent.width - self.width) / 2; y: 7px; width: 54px; height: self.width; avatar: 6; motion: false;
                                    }
                                    Text {
                                        text: root.crew-names[i]; horizontal-alignment: center; vertical-alignment: center; overflow: elide;
                                        font-size: root.height < 600px ? 12px : 14px; font-weight: root.avatar == i ? 800 : 500;
                                        x: 2px; width: parent.width - 4px; y: root.height < 600px ? 0px : 64px; height: parent.height - self.y - 3px;
                                        color: parent.primary || parent.has-focus ? Theme.surface-header : Theme.text;
                                    }
                                }
                            }
                            HorizontalLayout {
                                spacing: 10px;
                                Body { text: !root.name-valid ? root.label-for("Use 1 to 20 characters. Include a letter or number. Leave no spaces at either end.", "文字か数字を含む１～20文字。前後に空白は使えません。") :
                                    root.preference-notice != "" ? root.preference-notice : root.label-for("Move to preview. Confirm to choose. Start saves.", "移動でプレビュー、決定で選択、スタートで保存。");
                                    color: !root.name-valid ? Theme.warning : Theme.text-body; vertical-alignment: center; horizontal-stretch: 1; }
                                Button { text: root.label-for("Reset", "初期化"); enabled: !root.saving-preferences; primary: root.look-cursor == root.crew-count + 1;
                                    clicked => { root.look-select(root.crew-count + 1); } }
                                Button { primary: true; text: root.saving-preferences ? root.label-for("Saving...", "保存中…") : root.label-for("Save appearance", "外観を保存");
                                    enabled: !root.saving-preferences && root.name-valid; clicked => { root.save-preferences(); start-keys.focus(); } }
                            }
                        }
                    }
                }
            }
            if !root.notebook-open && !root.settings-open: HorizontalLayout {
                width: root.width - (root.wide ? 48px : 28px); spacing: 16px; vertical-stretch: 1;

                games-view := Flickable {
                    width: parent.width - (root.import-visible ? side-view.width + 16px : 0px);
                    content-width: self.width;
                    content-height: max(self.height, games-column.preferred-height);
                    // Tab can reach a button that is scrolled out of view.
                    function reveal(top: length, bottom: length) {
                        if top + self.content-y < 0px { self.content-y = min(0px, 8px - top); }
                        else if bottom + self.content-y > self.height { self.content-y = self.height - bottom; }
                    }
                    games-column := VerticalLayout {
                        width: games-view.width; spacing: 10px; alignment: start;

                        if root.library-empty: VerticalLayout {
                            padding: root.wide ? 28px : 12px; spacing: 18px;
                            if root.guide-visible: HorizontalLayout {
                                alignment: start;
                                Portrait { avatar: root.avatar; width: root.wide ? 144px : 96px; height: self.width; motion: !root.still-portraits; reaction: root.library-reaction; }
                            }
                            Text { text: root.label-for("Welcome to Brutémon", "Brutémon へようこそ"); color: Theme.text; font-size: root.wide ? 30px : 23px; font-family: root.japanese ? "" : Theme.heading; font-weight: 700; }
                            Body { text: root.guide-visible ? root.label-for("Play alongside ", "一緒に遊ぶ相棒は") + root.buddy-name + root.label-for(". Hand over a supported task and take the controller back whenever you like.", "。作業を任せても、好きなときに操作を取り戻せます。") : root.label-for("Play at your pace. Hand over a supported task and take the controller back whenever you like.", "自分のペースで遊びましょう。作業を任せても、好きなときに操作を取り戻せます。"); font-family: root.japanese ? "" : Theme.heading; font-size: 16px; }
                            Card {
                                VerticalLayout {
                                    padding: 18px; spacing: 12px;
                                    Text { text: root.label-for("Your games and saves", "ゲームとセーブ"); color: Theme.text; font-family: root.japanese ? "" : Theme.heading; font-size: 16px; font-weight: 600; }
                                    Body { text: root.folder-line; wrap: char-wrap; }
                                    Body { text: root.label-for("We work on copies here. Your originals stay untouched.", "コピーを使います。元のファイルは変更しません。"); color: Theme.text-dim; }
                                    HorizontalLayout {
                                        alignment: start;
                                        Button { text: root.label-for("Change folder", "フォルダを変更"); clicked => { root.settings(); } }
                                    }
                                }
                            }
                            Body { text: root.label-for("English Red, Blue, Yellow and Crystal support automation. LeafGreen 1.0 and Emerald support manual play.", "英語版の赤・青・ピカチュウ・クリスタルは自動操作に対応。リーフグリーン 1.0 とエメラルドは手動で遊べます。"); color: Theme.text-dim; }
                        }
                        if !root.library-empty: HorizontalLayout {
                            Text { text: root.watch-library ? root.label-for("Let's Play", "おまかせプレイ") : root.label-for("Game library", "ゲームライブラリ"); color: Theme.text; font-family: root.japanese ? "" : Theme.heading; font-size: 26px * root.shelf-scale; font-weight: 700; }
                            if root.wide: Body { font-size: 15px * root.shelf-scale; text: root.goal-open && root.history-open ? root.label-for("Back   Return to goal", "戻る   目標へ") : root.goal-open ? root.label-for("Back   Close panel", "戻る   閉じる") : root.label-for("Left   Level goal      Right   Stats", "左   レベル目標      右   記録") + (root.copies > 0 ? root.label-for("      Start / C   Copies", "      スタート / C   コピー") : ""); horizontal-alignment: right; vertical-alignment: center; }
                        }
                        if root.loading: Body { font-size: 15px * root.shelf-scale; text: root.label-for("Reading your games.", "ゲームを読み込んでいます。"); color: Theme.text-dim; }
                        if !root.library-empty && !root.loading: HorizontalLayout {
                            spacing: 14px * root.shelf-scale;
                            if root.guide-visible: Portrait { avatar: root.avatar; width: 48px * root.shelf-scale; height: 48px * root.shelf-scale; motion: !root.still-portraits; reaction: root.library-reaction; }
                            Body { font-size: 15px * root.shelf-scale; text: root.guide-visible ? root.buddy-name + "   ·   " + root.label-for(root.guide-title,["かけだし","道案内","攻略研究員","リーグコーチ","記録の守り手"][Math.clamp(root.guide-level - 1,0,4)]) + "   ·   Lv. " + root.guide-level + "   ·   " + root.guide-xp + " XP" : root.label-for("Goal   ·   ", "目標   ·   ") + (root.lets-play-goal == 0 ? root.label-for("Next badge", "次のバッジ") : root.label-for("Headbutt", "ずつき")); vertical-alignment: center; }
                            if root.couch && root.wide && !root.reader-found && !root.tools-open && !root.goal-open: Button {
                                height: 34px * root.shelf-scale; width: 195px * root.shelf-scale;
                                text: root.add-cursor >= 0 ? root.label-for("Close", "閉じる") : root.pad-count > 0 ? root.pad-aux + root.label-for("   Add a game", "   ゲームを追加") : root.label-for("I   Add a game", "I   ゲームを追加");
                                label-size: 15px * root.shelf-scale; primary: root.add-cursor >= 0;
                                clicked => { root.navigate(5); start-keys.focus(); }
                            }
                            Button { label-size: 15px * root.shelf-scale; text: root.label-for("Play options", "プレイ設定"); height: 34px * root.shelf-scale; width: 136px * root.shelf-scale; clicked => { root.settings(); root.section = 1; } }
                        }
                        for game[index] in root.games: card := Card {
                            property <bool> expanded: root.detail-index == index;
                            property <bool> current: root.selected-game == index;
                            changed height => { if self.current { games-view.reveal(self.y,self.y+self.height); } }
                            changed current => { if self.current { games-view.reveal(self.y,self.y+self.height); } }
                            border-width: self.current ? 2px : 1px;
                            border-color: game.kind == 2 ? Theme.warning : self.current ? Theme.accent : Theme.line;
                            accessible-role: groupbox;
                            accessible-label: game.title + ". " + game.player + ". " + root.label-for(game.team,game.team-ja) + " " + root.label-for(game.when,game.when-ja) + " " + game.note;
                            VerticalLayout {
                                padding: 14px * root.shelf-scale; spacing: 8px * root.shelf-scale;
                                HorizontalLayout {
                                    spacing: 14px * root.shelf-scale;
                                    if root.wide: CartridgeIcon { title: game.title; }
                                    VerticalLayout {
                                        horizontal-stretch: 1; spacing: 4px * root.shelf-scale; alignment: center;
                                        HorizontalLayout {
                                            spacing: 10px * root.shelf-scale;
                                            Text { text: game.title; color: Theme.text; font-family: Theme.heading; font-size: 19px * root.shelf-scale; vertical-alignment: center; }
                                            Text { text: game.player; color: Theme.text-body; font-size: 15px * root.shelf-scale; horizontal-stretch: 1; overflow: elide; vertical-alignment: center; }
                                        }
                                        if game.team != "": Body { font-size: 15px * root.shelf-scale; text: root.label-for(game.team,game.team-ja); }
                                        if game.when != "": Body { text: root.label-for(game.when,game.when-ja); color: Theme.text-dim; font-size: 14px * root.shelf-scale; }
                                    }
                                    if root.quick-stats: VerticalLayout {
                                        alignment: center; width: 176px * root.shelf-scale;
                                        Button {
                                            label-size: 16px * root.shelf-scale;
                                            text: card.expanded ? root.label-for("Hide stats", "記録を隠す") : root.label-for("Stats & activity", "記録と履歴");
                                            width: 176px * root.shelf-scale; height: 40px * root.shelf-scale; enabled: root.idle;
                                            clicked => { root.stats(index); }
                                            changed has-focus => { if self.has-focus { games-view.reveal(card.y, card.y + card.height); } }
                                        }
                                    }
                                    if game.kind == 0: VerticalLayout {
                                        alignment: center; width: (root.wide ? 136px : 108px) * root.shelf-scale;
                                        Button { label-size: 16px * root.shelf-scale; width: (root.wide ? 136px : 108px) * root.shelf-scale;
                                            text: game.goal-text == "" ? root.label-for("Level goal", "レベル目標") : root.label-for("Close goal", "目標を閉じる");
                                            enabled: root.idle; height: 40px * root.shelf-scale;
                                            clicked => { root.show-goal(index); }
                                        }
                                    }
                                    VerticalLayout {
                                        alignment: center;
                                        if game.kind == 0: Button { label-size: 15px * root.shelf-scale;
                                            text: root.watch-library && game.crystal ? root.label-for("Episode 1", "第１話") : root.label-for("Play", "プレイ"); width: 100px * root.shelf-scale; height: 40px * root.shelf-scale; primary: card.current && root.add-cursor < 0 && !root.goal-open; enabled: root.idle && root.goal-pending == "";
                                            accessible-label: (root.watch-library && game.crystal ? root.label-for("Choose an episode for ", "第１話の確認 ") : root.label-for("Play ", "プレイ ")) + game.title + " " + game.player;
                                            clicked => { root.open-game(index); }
                                            changed has-focus => { if self.has-focus { games-view.reveal(card.y, card.y + card.height); } }
                                        }
                                        if game.kind == 2 && !game.reviewing: Button { label-size: 15px * root.shelf-scale;
                                            text: root.label-for("Review", "確認"); width: 92px * root.shelf-scale; height: 40px * root.shelf-scale; enabled: root.idle;
                                            accessible-label: root.label-for("Review the interrupted save of ", "中断したセーブを確認 ") + game.title + " " + game.player;
                                            clicked => { root.review-game(index); }
                                            changed has-focus => { if self.has-focus { games-view.reveal(card.y, card.y + card.height); } }
                                        }
                                    }
                                }
                                if !root.quick-stats || card.expanded: HorizontalLayout {
                                    spacing: 8px * root.shelf-scale;
                                    if !root.quick-stats: Button { label-size: 15px * root.shelf-scale; text: card.expanded ? root.label-for("Hide stats", "記録を隠す") : root.label-for("Stats & activity", "記録と履歴"); height: 30px * root.shelf-scale; enabled: root.idle; clicked => { root.stats(index); } }
                                    if card.expanded: Body { font-size: 15px * root.shelf-scale; text: root.label-for(game.stats,game.stats-ja); color: Theme.text-body; }
                                }
                                if card.expanded && root.budget-row == index: VerticalLayout {
                                    spacing: 4px;
                                    Body { text: root.label-for(root.budget-text,root.budget-text-ja); color: Theme.accent-bright; wrap: char-wrap; }
                                    HorizontalLayout {
                                        spacing: 6px;
                                        if root.budget-back || root.budget-forward: Button { text: root.label-for("Previous","前へ"); enabled: root.idle && root.budget-back; clicked => { root.budget-action(index,-1); } }
                                        if root.budget-back || root.budget-forward: Button { text: root.label-for("Next","次へ"); enabled: root.idle && root.budget-forward; clicked => { root.budget-action(index,1); } }
                                        Button { text: root.label-for("Refresh","更新"); enabled: root.idle; clicked => { root.budget-action(index,0); } }
                                        Body { text: root.label-for("Charged includes attempts that may never have started.","開始前の試行も計上済みに含まれます。"); font-size: 12px; vertical-alignment: center; color: Theme.text-dim; }
                                    }
                                }
                                if game.note != "": Body { text: game.note; font-size: 12px; color: game.kind == 0 ? Theme.text-dim : Theme.warning; }
                                if game.goal-text != "": Body { text: game.goal-text; }
                                if card.current && root.goal-open && root.history-open: VerticalLayout {
                                    spacing: 6px;
                                    Body { text: "Goal history   /   Read only      Left   Earlier      Right   Later"; color: Theme.accent-bright; }
                                    HorizontalLayout {
                                        spacing: 8px; alignment: start;
                                        Button { text: "Earlier"; enabled: root.idle && root.history-earlier; clicked => { root.goal-step(-3); } }
                                        Button { text: "Later"; enabled: root.idle && root.history-later; clicked => { root.goal-step(3); } }
                                        Button { text: "Back to goal"; primary: true; enabled: root.idle; clicked => { root.goal-step(2); } }
                                    }
                                }
                                if card.current && root.goal-open && !root.history-open && root.goal-pending == "": VerticalLayout {
                                    spacing: 6px;
                                    Body { text: root.level-choice ? "Up / Down   Action      Left / Right   Target level" : "Up / Down   Action      Back   Close panel"; color: Theme.accent-bright; }
                                    HorizontalLayout {
                                        spacing: 8px; alignment: start;
                                        Button { text: "Prev"; enabled: root.idle && root.goal-options.length > 1; clicked => { root.goal-step(-1); } }
                                        Button { text: root.goal-label; primary: true; enabled: root.idle; clicked => { root.goal-step(0); } }
                                        Button { text: "Next"; enabled: root.idle && root.goal-options.length > 1; clicked => { root.goal-step(1); } }
                                        if root.level-choice: SpinBox { minimum: 1; maximum: 100; value <=> root.goal-target; enabled: root.idle; accessible-label: "Target level"; }
                                    }
                                }
                                if card.current && root.goal-open && !root.history-open && root.goal-pending != "": HorizontalLayout {
                                    spacing: 8px;
                                    Body { text: root.goal-label + (root.level-choice ? " at Lv. " + root.goal-target : "") + "?"; vertical-alignment: center; }
                                    Button { text: "Back"; primary: !root.goal-confirm; clicked => { root.goal-step(2); } }
                                    Button { text: "Confirm"; enabled: root.idle; primary: root.goal-confirm; clicked => { root.goal-confirm = true; root.goal-step(0); } }
                                }
                                if game.reviewing: HorizontalLayout {
                                    spacing: 8px; alignment: start;
                                    Button {
                                        text: "Accept this save"; height: 36px; primary: true; enabled: root.idle;
                                        accessible-label: "Accept this save and stop asking about the entries listed";
                                        clicked => { root.accept-game(index); }
                                        changed has-focus => { if self.has-focus { games-view.reveal(card.y, card.y + card.height); } }
                                    }
                                    Button {
                                        text: "Not now"; height: 36px; enabled: root.idle;
                                        accessible-label: "Not now: change nothing";
                                        clicked => { root.leave-review(); }
                                        // Where Review was pressed. The safe answer, so that
                                        // pressing Enter twice accepts nothing.
                                        init => { self.focus(); }
                                    }
                                }
                            }
                        }

                        if root.copies > 0: HorizontalLayout {
                            alignment: start;
                            Button {
                                text: root.copies-shown ? "Hide search copies" : root.copies == 1 ? "Show 1 search copy" : "Show " + root.copies + " search copies";
                                accessible-label: self.text + ": copies of your games that a starter search left with a find";
                                enabled: root.idle && root.goal-row < 0;
                                clicked => { root.cycle-copies(); }
                            }
                        }
                    }
                }

                side-view := Flickable {
                    visible: root.import-visible;
                    width: root.wide ? (root.library-empty ? min(root.width * 0.39, 580px * root.shelf-scale) : 360px * root.shelf-scale) : 318px;
                    content-width: self.width;
                    content-height: max(self.height, side.preferred-height);
                    // The cartridge card can be below a small window.
                    function to-end() { self.content-y = min(0px, self.height - self.content-height); }
                    side := VerticalLayout {
                        width: side-view.width; spacing: 14px * root.shelf-scale; alignment: start;
                        padding-top: root.library-empty && root.wide ? 28px : 0px;
                        Card {
                            VerticalLayout {
                                padding: 14px * root.shelf-scale; spacing: 8px * root.shelf-scale;
                                Text { text: root.add-cursor >= 0 ? root.label-for("Add a game   /   Back to exit", "ゲームを追加   /   戻るで終了") : root.label-for("Add a game   [I / Select]", "ゲームを追加   [I / セレクト]"); color: Theme.text; font-family: root.japanese ? "" : Theme.heading; font-size: 18px * root.shelf-scale; font-weight: 600; }
                                HorizontalLayout { Text { text: root.label-for("Game file", "ゲームファイル"); horizontal-stretch: 1; color: Theme.text-body; font-size: 14px * root.shelf-scale; } Button { label-size: 15px * root.shelf-scale; height: 32px * root.shelf-scale; width: 96px * root.shelf-scale; text: root.label-for("Browse", "参照"); primary: root.add-cursor == 0; accessible-label: root.label-for("Browse games", "ゲームを探す"); enabled: root.idle && !root.browsing; clicked => { root.browse(0,root.import-folder,0); } } }
                                LineEdit { font-size: 14px * root.shelf-scale;
                                    text <=> root.rom-path; placeholder-text: root.label-for("Path to a .gb, .gbc or .gba file", ".gb、.gbc、.gba のパス"); enabled: root.idle;
                                    accessible-label: root.label-for("Game file: path to a .gb, .gbc or .gba file", "ゲームファイルのパス（.gb、.gbc、.gba）");
                                    edited => { root.paths-edited(); }
                                    accepted => { root.check-files(); }
                                    changed has-focus => { if self.has-focus { side-view.content-y = 0px; } }
                                }
                                HorizontalLayout { Text { text: root.label-for("Save file, if you have one", "セーブファイル（任意）"); horizontal-stretch: 1; color: Theme.text-body; font-size: 14px * root.shelf-scale; } Button { label-size: 15px * root.shelf-scale; height: 32px * root.shelf-scale; width: 96px * root.shelf-scale; text: root.label-for("Browse", "参照"); primary: root.add-cursor == 1; accessible-label: root.label-for("Browse saves", "セーブを探す"); enabled: root.idle && !root.browsing; clicked => { root.browse(1,root.import-folder,0); } } }
                                LineEdit { font-size: 14px * root.shelf-scale;
                                    text <=> root.save-path; placeholder-text: root.label-for("Empty starts a new game", "空欄なら最初から"); enabled: root.idle;
                                    accessible-label: root.label-for("Save file, optional. Empty starts a new game.", "セーブファイルは任意です。空欄なら最初から遊びます。");
                                    edited => { root.paths-edited(); }
                                    accepted => { root.check-files(); }
                                }
                                if root.add-problem != "": Body { text: root.add-problem; color: Theme.warning; }
                                if root.found-title == "": Button { label-size: 15px * root.shelf-scale;
                                    text: root.label-for("Check the files", "ファイルを確認"); primary: root.add-cursor == 2; height: 36px * root.shelf-scale; enabled: root.idle && root.rom-path != "";
                                    accessible-label: root.label-for("Check the files: identify the game before anything is added", "追加の前にゲームを判別します。");
                                    clicked => { root.check-files(); }
                                }
                                if root.found-title != "": VerticalLayout {
                                    spacing: 8px * root.shelf-scale;
                                    Rectangle { height: 1px * root.shelf-scale; background: Theme.line; }
                                    Text { text: root.found-title; color: Theme.text; font-family: Theme.heading; font-size: 20px * root.shelf-scale; font-weight: 600; wrap: word-wrap; }
                                    Body { text: root.found-save; }
                                    HorizontalLayout {
                                        spacing: 8px * root.shelf-scale;
                                        Button { label-size: 15px * root.shelf-scale; text: root.label-for("Add and play", "追加して遊ぶ"); height: 38px * root.shelf-scale; primary: root.add-cursor < 0; horizontal-stretch: 1; enabled: root.idle; clicked => { root.add-game(true); } }
                                        Button { label-size: 15px * root.shelf-scale; text: root.label-for("Just add", "追加のみ"); primary: root.add-cursor == 2; height: 38px * root.shelf-scale; enabled: root.idle; accessible-label: root.label-for("Just add: keep it in the library and stay here", "ライブラリに追加し、この画面に戻ります。"); clicked => { root.add-game(false); } }
                                    }
                                    for ability in root.found-abilities: VerticalLayout {
                                        spacing: 1px * root.shelf-scale;
                                        Text { text: ability.name + (ability.available ? "" : ": not here"); color: ability.available ? Theme.text : Theme.text-dim; font-size: 14px * root.shelf-scale; font-weight: 600; }
                                        Body { text: ability.note; color: Theme.text-dim; font-size: 14px * root.shelf-scale; }
                                    }
                                }
                            }
                        }
                        Card {
                            VerticalLayout {
                                padding: 14px * root.shelf-scale; spacing: 8px * root.shelf-scale;
                                Text { text: root.label-for("Cartridges", "カートリッジ"); color: Theme.text; font-family: root.japanese ? "" : Theme.heading; font-size: 18px * root.shelf-scale; font-weight: 600; }
                                Body { text: root.label-for(root.reader-line, root.reader-line-ja); font-size: 14px * root.shelf-scale; color: Theme.text-dim; }
                                if root.reader-found: Button { label-size: 15px * root.shelf-scale;
                                    text: root.label-for("Read the cartridge", "カートリッジを読み取る"); height: 36px * root.shelf-scale; enabled: root.idle;
                                    accessible-label: root.label-for("Read the cartridge: copy its game and save. Nothing is written to it.", "ゲームとセーブをコピーします。カートリッジには書き込みません。");
                                    clicked => { root.read-cartridge(); }
                                    changed has-focus => { if self.has-focus { side-view.to-end(); } }
                                }
                            }
                        }
                    }
                }
            }
            }
        }
    }
}
