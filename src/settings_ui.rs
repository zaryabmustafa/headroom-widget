//! The Headroom window: `headroom.exe --settings`, opened by double-clicking the widget.
//! A separate process, so the widget's own message loop stays as it is and nothing
//! extra stays in memory once it's closed.
//!
//! Overview first: each limit drawn as a profile climbing toward its 100% ceiling,
//! from the history the widget logs (history.rs); the window itself never fetches.
//! Then a page per provider, This PC, Taskbar (what the widget shows, with a live
//! replica drawn by render.rs) and General. Settings live in the registry; after each
//! change this window tells the widget (WM_APP_RELOAD) and it re-reads them.
//! Light or dark follows Windows (palette "Paper", docs/BRAND.md).

use crate::*;
use slint::{ComponentHandle, Image, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, VecModel};
use std::collections::VecDeque;

slint::slint! {
    #[edition = "1.19"]
    import { ScrollView } from "std-widgets.slint";

    // Settings by registry key; a few keys are special (see ui_get / ui_set).
    export global Api {
        pure callback get(string) -> int;
        callback set(string, int);
        callback refresh-now();
        callback open-usage(int);
        callback open-task-manager();
    }

    // Paper, light and dark.
    export global Theme {
        in-out property <bool> dark;
        out property <color> ground: dark ? #121513 : #F2F3EF;
        out property <color> rail: dark ? #0C0F0D : #E7EAE4;
        out property <color> raised: dark ? #191D1A : #FFFFFF;
        out property <color> lit: dark ? #1F2420 : #EAEEE8;
        out property <color> hair: dark ? #252B27 : #DCE0D9;
        out property <color> edge: dark ? #37403A : #C6CCC3;
        out property <color> text: dark ? #E8ECE8 : #17201C;
        out property <color> soft: dark ? #BCC5BF : #3D4A44;
        out property <color> muted: dark ? #8E9A93 : #5F6D66;
        out property <color> faint: dark ? #7C8882 : #6E7A74;
        out property <color> accent: dark ? #5DB898 : #2F7A63;
        out property <color> on-accent: dark ? #121513 : #FFFFFF;
        out property <color> warn: dark ? #E0A33E : #9A6100;
        out property <color> crit: dark ? #E5533D : #C8381F;
        out property <color> contour: dark ? #1A201C : #E3E7E0;
        out property <color> wash: dark ? #FFFFFF0A : #0000000A;
        out property <color> clay: #D97757;
    }

    // One limit (or RAM / CPU) as a profile over its window. Paths use a 1000 x 100
    // viewbox, y = 100 - percent.
    export struct LimitView {
        name: string,
        sub: string,
        value: string,
        level: int,
        reset: string,
        left: string,
        headroom: string,
        area: string,
        line: string,
        has-graph: bool,
        has-pin: bool,
        now-x: float,
        now-y: float,
        has-reset: bool,
        axis: [string],
    }

    export struct AccountView {
        kind: int,
        label: string,
        note: string,
        limits: [LimitView],
        icon: image,
    }

    export struct PanelRow {
        panels: [AccountView],
    }

    export struct MeterView {
        icon: image,
        name: string,
        note: string,
        value: string,
        unit: string,
        level: int,
        fill: float,
        detail: string,
    }

    export struct DriveView {
        icon: image,
        name: string,
        detail: string,
        level: int,
        key: string,
    }

    export struct SectionItem {
        name: string,
        value: string,
        shown: bool,
        icon: image,
    }

    // A clickable section in the preview, in logical pixels from the image's left edge.
    export struct Spot {
        x: length,
        w: length,
        index: int,
        name: string,
    }

    export struct Chip {
        label: string,
        detail: string,
        key: string,
        invert: bool,
    }

    export struct Art {
        img: image,
        w: length,
        h: length,
    }

    // What one section offers on the Taskbar page.
    export struct PageData {
        index: int,
        prefix: string,
        title: string,
        detail: string,
        hide-key: string,
        icon: image,
        chips-title: string,
        chips: [Chip],
        number-options: [string],
        number-note: string,
        icon-key: string,
        icon-options: [string],
        icon-images: [image],
        icon-note: string,
        sizes: bool,
        labels: bool,
    }

    // Lucide icon paths (24-unit grid).
    global Glyphs {
        out property <string> mountain: "M 8 3 L 12 11 L 17 6 L 22 21 L 2 21 Z";
        out property <string> panel: "M 5 3 L 19 3 Q 21 3 21 5 L 21 19 Q 21 21 19 21 L 5 21 Q 3 21 3 19 L 3 5 Q 3 3 5 3 Z M 3 15 L 21 15 M 7 18 L 10 18";
        out property <string> refresh: "M 3 12 A 9 9 0 0 1 18.7 5.7 L 21 8 M 21 3 L 21 8 L 16 8 M 21 12 A 9 9 0 0 1 5.3 18.3 L 3 16 M 8 16 L 3 16 L 3 21";
        out property <string> external: "M 15 3 L 21 3 L 21 9 M 10 14 L 21 3 M 18 13 L 18 19 Q 18 21 16 21 L 5 21 Q 3 21 3 19 L 3 8 Q 3 6 5 6 L 11 6";
        out property <string> folder: "M 4 20 L 20 20 Q 22 20 22 18 L 22 8 Q 22 6 20 6 L 12 6 L 10 3 L 4 3 Q 2 3 2 5 L 2 18 Q 2 20 4 20 Z";
    }

    global Levels {
        public pure function color(level: int) -> color {
            if level == 2 { return Theme.crit; }
            if level == 1 { return Theme.warn; }
            if level < 0 { return Theme.faint; }
            Theme.text
        }
    }

    component Glyph inherits Path {
        in property <string> d;
        in property <color> tint: Theme.soft;
        width: 16px;
        height: 16px;
        viewbox-width: 24;
        viewbox-height: 24;
        commands: root.d;
        stroke: root.tint;
        stroke-width: 1.6px;
        stroke-line-cap: round;
        stroke-line-join: round;
        fill: transparent;
    }

    // Anything you can click or reach with Tab; Space and Enter press it.
    component Pressable inherits Rectangle {
        callback clicked;
        in property <bool> enabled: true;
        out property <bool> hovered: ta.has-hover;
        accessible-role: button;
        accessible-action-default => { root.clicked(); }
        fs := FocusScope {
            enabled: root.enabled;
            key-pressed(e) => {
                if (e.text == " " || e.text == "\n") {
                    root.clicked();
                    return accept;
                }
                reject
            }
        }
        ta := TouchArea {
            enabled: root.enabled;
            mouse-cursor: root.enabled ? pointer : default;
            clicked => {
                root.clicked();
            }
        }
        Rectangle {
            x: -3px;
            y: -3px;
            width: parent.width + 6px;
            height: parent.height + 6px;
            border-radius: parent.border-radius + 3px;
            border-width: fs.has-focus ? 2px : 0px;
            border-color: Theme.accent;
        }
        @children
    }

    // Headroom's mark "Levels" (assets/logo.svg's 16-unit grid at 1.5x).
    component Logo inherits Rectangle {
        width: 24px;
        height: 24px;
        border-radius: 5px;
        background: #121513;
        border-width: 1px;
        border-color: #2C3530;
        Rectangle { x: 4.5px; y: 4.5px; width: 15px; height: 1.5px; border-radius: 0.75px; background: #F2F3EF; }
        Rectangle { x: 4.5px; y: 9px; width: 6px; height: 3px; border-radius: 1.5px; background: #E0A33E; }
        Rectangle { x: 4.5px; y: 13.5px; width: 10.5px; height: 3px; border-radius: 1.5px; background: #5DB898; }
        Rectangle { x: 4.5px; y: 18px; width: 15px; height: 3px; border-radius: 1.5px; background: #3E8A70; }
    }

    // A quiet button: glyph and words, a hairline frame.
    component Button inherits Pressable {
        in property <string> label;
        in property <string> glyph;
        in property <bool> ghost;
        accessible-label: root.label;
        height: 30px;
        border-radius: 6px;
        background: root.hovered ? Theme.lit : (root.ghost ? transparent : Theme.raised);
        border-width: root.ghost ? 0px : 1px;
        border-color: Theme.edge;
        HorizontalLayout {
            padding-left: 10px;
            padding-right: 12px;
            spacing: 7px;
            if root.glyph != "": VerticalLayout {
                alignment: center;
                Glyph { d: root.glyph; width: 14px; height: 14px; }
            }
            Text {
                text: root.label;
                vertical-alignment: center;
                font-size: 12px;
                color: Theme.text;
            }
        }
    }

    component Link inherits Pressable {
        in property <string> label;
        accessible-label: root.label;
        width: t.preferred-width;
        height: t.preferred-height;
        t := Text {
            text: root.label;
            font-size: 12px;
            color: root.hovered ? Theme.text : Theme.muted;
        }
    }

    component Toggle inherits Pressable {
        in property <string> key;
        in property <bool> invert;
        in property <string> label;
        in-out property <bool> on: root.invert ? Api.get(root.key) == 0 : Api.get(root.key) == 1;
        callback toggled;
        accessible-role: switch;
        accessible-checkable: true;
        accessible-checked: root.on;
        accessible-label: root.label;
        width: 40px;
        height: 20px;
        border-radius: 10px;
        background: root.on ? Theme.accent : (root.hovered ? Theme.edge : Theme.hair);
        border-width: 1px;
        border-color: root.on ? Theme.accent : Theme.edge;
        clicked => {
            root.on = !root.on;
            Api.set(root.key, (root.on != root.invert) ? 1 : 0);
            root.toggled();
        }
        Rectangle {
            width: 12px;
            height: 12px;
            y: 4px;
            x: root.on ? parent.width - self.width - 4px : 4px;
            border-radius: 6px;
            background: root.on ? Theme.on-accent : Theme.soft;
        }
    }

    // A row of mutually exclusive choices; the setting holds the picked index.
    component Segmented inherits Rectangle {
        in property <string> key;
        in property <[string]> options;
        // Drawn marks beside the words (the Claude icon choice); empty images draw nothing.
        in property <[image]> icons;
        in property <string> label;
        in-out property <int> current: Api.get(root.key);
        height: 32px;
        border-radius: 7px;
        background: Theme.rail;
        border-width: 1px;
        border-color: Theme.hair;
        HorizontalLayout {
            padding: 2px;
            spacing: 2px;
            for o[i] in root.options: Pressable {
                horizontal-stretch: 1;
                min-width: 52px;
                border-radius: 5px;
                accessible-role: radio-button;
                accessible-label: root.label + ": " + o;
                accessible-checkable: true;
                accessible-checked: root.current == i;
                background: root.current == i ? Theme.raised : (self.hovered ? Theme.wash : transparent);
                border-width: root.current == i ? 1px : 0px;
                border-color: Theme.edge;
                clicked => {
                    root.current = i;
                    Api.set(root.key, i);
                }
                HorizontalLayout {
                    alignment: center;
                    padding-left: 10px;
                    padding-right: 10px;
                    spacing: 6px;
                    if i < root.icons.length && root.icons[i].width > 0: VerticalLayout {
                        alignment: center;
                        Image {
                            source: root.icons[i];
                            width: 14px;
                            height: 14px;
                            colorize: root.current == i ? Theme.accent : Theme.muted;
                        }
                    }
                    Text {
                        text: o;
                        vertical-alignment: center;
                        font-size: 12px;
                        font-weight: root.current == i ? 600 : 400;
                        color: root.current == i ? Theme.text : Theme.muted;
                    }
                }
            }
        }
    }

    // A tick: what a section shows (a limit, a drive).
    component Check inherits Pressable {
        in property <string> label;
        in property <string> detail;
        in property <string> key;
        in property <bool> invert;
        in-out property <bool> on: root.invert ? Api.get(root.key) == 0 : Api.get(root.key) == 1;
        accessible-role: checkbox;
        accessible-checkable: true;
        accessible-checked: root.on;
        accessible-label: root.label;
        height: 32px;
        border-radius: 6px;
        background: root.hovered ? Theme.lit : (root.on ? Theme.raised : transparent);
        border-width: 1px;
        border-color: root.on ? Theme.edge : Theme.hair;
        clicked => {
            root.on = !root.on;
            Api.set(root.key, (root.on != root.invert) ? 1 : 0);
        }
        HorizontalLayout {
            padding-left: 8px;
            padding-right: 12px;
            spacing: 8px;
            VerticalLayout {
                alignment: center;
                Rectangle {
                    width: 15px;
                    height: 15px;
                    border-radius: 3px;
                    background: root.on ? Theme.accent : transparent;
                    border-width: root.on ? 0px : 1.5px;
                    border-color: Theme.faint;
                    if root.on: Path {
                        x: 2px;
                        y: 2px;
                        width: 11px;
                        height: 11px;
                        viewbox-width: 12;
                        viewbox-height: 12;
                        commands: "M 2 6.5 L 5 9.5 L 10.5 3";
                        stroke: Theme.on-accent;
                        stroke-width: 2px;
                    }
                }
            }
            Text {
                text: root.detail == "" ? root.label : root.label + "  ·  " + root.detail;
                vertical-alignment: center;
                font-size: 12px;
                color: root.on ? Theme.text : Theme.muted;
            }
        }
    }

    // One style, shown as the section rendered that way.
    component StyleTile inherits Pressable {
        in property <string> label;
        in property <string> note;
        in property <Art> art;
        in property <bool> selected;
        in property <color> bar;
        accessible-checkable: true;
        accessible-checked: root.selected;
        accessible-label: root.label;
        horizontal-stretch: 1;
        border-radius: 8px;
        background: root.selected ? Theme.lit : (root.hovered ? Theme.lit : Theme.raised);
        border-width: 1px;
        border-color: root.selected ? Theme.accent : Theme.hair;
        VerticalLayout {
            padding: 8px;
            padding-bottom: 10px;
            spacing: 8px;
            Rectangle {
                height: 60px;
                border-radius: 5px;
                background: root.bar;
                clip: true;
                Image {
                    source: root.art.img;
                    width: min(root.art.w, parent.width - 12px);
                    height: min(root.art.h, parent.height);
                    image-fit: contain;
                }
            }
            VerticalLayout {
                padding-left: 2px;
                spacing: 1px;
                Text {
                    text: root.label;
                    font-size: 12px;
                    font-weight: 600;
                    color: Theme.text;
                }
                Text {
                    text: root.note;
                    font-size: 11px;
                    color: Theme.muted;
                    wrap: word-wrap;
                }
            }
        }
    }

    // A framed group of rows with a heading.
    component Group inherits Rectangle {
        in property <string> title;
        border-radius: 10px;
        background: Theme.raised;
        border-width: 1px;
        border-color: Theme.hair;
        VerticalLayout {
            if root.title != "": Rectangle {
                height: 42px;
                Text {
                    x: 18px;
                    text: root.title;
                    font-size: 13px;
                    font-weight: 600;
                    color: Theme.text;
                }
                Rectangle { y: parent.height - 1px; height: 1px; background: Theme.hair; }
            }
            @children
        }
    }

    // A setting row: what it is on the left, its control on the right.
    component Row inherits Rectangle {
        in property <string> label;
        in property <string> note;
        in property <bool> first;
        in property <color> note-color: Theme.muted;
        in property <image> icon;
        in property <color> icon-tint: Theme.muted;
        min-height: 52px;
        if !root.first: Rectangle { y: 0; height: 1px; background: Theme.hair; }
        HorizontalLayout {
            padding-left: 18px;
            padding-right: 14px;
            padding-top: 8px;
            padding-bottom: 8px;
            spacing: 20px;
            if root.icon.width > 0: VerticalLayout {
                alignment: center;
                horizontal-stretch: 0;
                Image { source: root.icon; width: 16px; height: 16px; colorize: root.icon-tint; }
            }
            VerticalLayout {
                alignment: center;
                spacing: 1px;
                horizontal-stretch: 1;
                Text {
                    text: root.label;
                    font-size: 13px;
                    color: Theme.text;
                }
                if root.note != "": Text {
                    text: root.note;
                    font-size: 11px;
                    color: root.note-color;
                    wrap: word-wrap;
                }
            }
            VerticalLayout {
                alignment: center;
                horizontal-stretch: 0;
                @children
            }
        }
    }

    component SwitchRow inherits Row {
        in property <string> key;
        Toggle {
            key: root.key;
            label: root.label;
        }
    }

    component RailItem inherits Pressable {
        in property <image> icon;
        in property <string> glyph;
        in property <color> tint: Theme.text;
        in property <string> name;
        in property <string> value;
        in property <int> level: -1;
        in property <bool> selected;
        accessible-label: root.name;
        accessible-checkable: true;
        accessible-checked: root.selected;
        height: 36px;
        border-radius: 6px;
        background: root.selected ? Theme.raised : (root.hovered ? Theme.wash : transparent);
        if root.selected: Rectangle {
            x: 0;
            y: 10px;
            width: 2px;
            height: parent.height - 20px;
            border-radius: 1px;
            background: Theme.accent;
        }
        HorizontalLayout {
            padding-left: 10px;
            padding-right: 10px;
            spacing: 11px;
            VerticalLayout {
                alignment: center;
                if root.glyph == "": Image {
                    source: root.icon;
                    width: 16px;
                    height: 16px;
                    colorize: root.tint;
                }
                if root.glyph != "": Glyph { d: root.glyph; tint: root.selected ? Theme.text : Theme.soft; }
            }
            Text {
                text: root.name;
                vertical-alignment: center;
                font-size: 13px;
                font-weight: root.selected ? 600 : 400;
                color: root.selected ? Theme.text : Theme.soft;
                horizontal-stretch: 1;
            }
            Text {
                text: root.value;
                vertical-alignment: center;
                font-size: 12px;
                color: root.level == 2 ? Theme.crit : (root.level == 1 ? Theme.warn : Theme.muted);
            }
        }
    }

    // A limit's profile: terrain under a dashed 100% ceiling, tinted by level band
    // (75% amber, 95% red), a pin at the latest reading and a flag at the reset.
    component Graph inherits Rectangle {
        in property <LimitView> v;
        in property <bool> big;
        // Full ink when focused; otherwise the terrain recedes.
        in property <bool> ink: true;
        // The 75% contour, with 25 / 50 hairlines.
        Rectangle { y: parent.height * 0.25; height: 1px; background: Theme.warn.with-alpha(0.28); }
        Rectangle { y: parent.height * 0.5; height: 1px; background: Theme.hair; }
        Rectangle { y: parent.height * 0.75; height: 1px; background: Theme.hair; }
        // Baseline: solid up to now, dotted over the rest of the window.
        Rectangle { x: 0; y: parent.height - 1px; width: parent.width * (root.v.has-pin ? root.v.now-x : 0); height: 1px; background: Theme.hair; }
        Path {
            x: 0;
            y: root.height - 1px;
            width: root.width;
            height: 1px;
            viewbox-width: 1000;
            viewbox-height: 1;
            fit: fill;
            commands: "M " + (root.v.has-pin ? root.v.now-x * 1000 : 0) + " 0.5 L 1000 0.5";
            stroke: Theme.edge;
            stroke-width: 1px;
            stroke-dash-array: [1px, 3px];
        }
        if root.v.has-graph: Rectangle {
            y: root.height * 0.25;
            height: root.height * 0.75;
            clip: true;
            opacity: root.ink ? 1 : 0.6;
            Path {
                y: -root.height * 0.25;
                width: root.width;
                height: root.height;
                viewbox-width: 1000;
                viewbox-height: 100;
                fit: fill;
                commands: root.v.area;
                fill: @linear-gradient(180deg, Theme.accent.with-alpha(0.34) 0%, Theme.accent.with-alpha(0.06) 100%);
            }
            Path {
                y: -root.height * 0.25;
                width: root.width;
                height: root.height;
                viewbox-width: 1000;
                viewbox-height: 100;
                fit: fill;
                commands: root.v.line;
                stroke: Theme.accent;
                stroke-width: 1.5px;
                stroke-line-join: round;
                fill: transparent;
            }
        }
        if root.v.has-graph: Rectangle {
            y: root.height * 0.05;
            height: root.height * 0.2;
            clip: true;
            opacity: root.ink ? 1 : 0.6;
            Path {
                y: -root.height * 0.05;
                width: root.width;
                height: root.height;
                viewbox-width: 1000;
                viewbox-height: 100;
                fit: fill;
                commands: root.v.area;
                fill: Theme.warn.with-alpha(0.3);
            }
            Path {
                y: -root.height * 0.05;
                width: root.width;
                height: root.height;
                viewbox-width: 1000;
                viewbox-height: 100;
                fit: fill;
                commands: root.v.line;
                stroke: Theme.warn;
                stroke-width: 1.5px;
                stroke-line-join: round;
                fill: transparent;
            }
        }
        if root.v.has-graph: Rectangle {
            y: 0;
            height: root.height * 0.05;
            clip: true;
            opacity: root.ink ? 1 : 0.6;
            Path {
                y: 0;
                width: root.width;
                height: root.height;
                viewbox-width: 1000;
                viewbox-height: 100;
                fit: fill;
                commands: root.v.area;
                fill: Theme.crit.with-alpha(0.35);
            }
            Path {
                y: 0;
                width: root.width;
                height: root.height;
                viewbox-width: 1000;
                viewbox-height: 100;
                fit: fill;
                commands: root.v.line;
                stroke: Theme.crit;
                stroke-width: 1.5px;
                fill: transparent;
            }
        }
        // The ceiling.
        Path {
            y: -1px;
            height: 3px;
            width: root.width;
            viewbox-width: 1000;
            viewbox-height: 2;
            fit: fill;
            commands: "M 0 1 L 1000 1";
            stroke: Theme.text.with-alpha(0.55);
            stroke-width: 1px;
            stroke-dash-array: [3px, 3px];
        }
        // The reset, at the window's far end.
        if root.v.has-reset: Rectangle {
            x: root.width - 1px;
            width: 1px;
            background: Theme.faint;
        }
        if root.v.has-reset: Path {
            x: root.width - 9px;
            y: 0;
            width: 9px;
            height: 8px;
            viewbox-width: 9;
            viewbox-height: 8;
            commands: "M 9 0 L 0 0 L 3 4 L 0 8 L 9 8 Z";
            fill: Theme.faint;
        }
        if root.v.has-pin: Rectangle {
            x: root.width * root.v.now-x;
            y: root.height * root.v.now-y;
            width: 1px;
            height: root.height * (1 - root.v.now-y);
            background: Theme.text.with-alpha(0.3);
        }
        if root.v.has-pin: Rectangle {
            x: root.width * root.v.now-x - 4px;
            y: root.height * root.v.now-y - 4px;
            width: 8px;
            height: 8px;
            border-radius: 4px;
            background: Theme.raised;
            border-width: 1.5px;
            border-color: Theme.text;
        }
    }

    // An Overview row: name, profile, figure.
    component LimitRow inherits Rectangle {
        in property <LimitView> v;
        in property <bool> first;
        height: 96px;
        if !root.first: Rectangle { y: 0; height: 1px; background: Theme.hair; }
        focus-ta := TouchArea { }
        HorizontalLayout {
            padding-left: 18px;
            padding-right: 18px;
            padding-top: 16px;
            padding-bottom: 14px;
            spacing: 16px;
            VerticalLayout {
                width: 66px;
                alignment: center;
                Text { text: root.v.name; font-size: 13px; color: Theme.soft; }
                Text { text: root.v.sub; font-size: 11px; color: Theme.faint; }
            }
            Graph { v: root.v; horizontal-stretch: 1; ink: focus-ta.has-hover || root.v.level >= 1; }
            VerticalLayout {
                width: 104px;
                alignment: center;
                spacing: 5px;
                Text {
                    text: root.v.value;
                    horizontal-alignment: right;
                    font-family: "Segoe UI Variable Display";
                    font-size: 26px;
                    font-weight: 600;
                    color: Levels.color(root.v.level);
                }
                Text {
                    text: root.v.reset;
                    horizontal-alignment: right;
                    font-size: 11px;
                    color: Theme.muted;
                }
            }
        }
    }

    // A provider page's limit: heading, a tall profile, its time axis.
    component BigLimit inherits Rectangle {
        in property <LimitView> v;
        in property <bool> first;
        if !root.first: Rectangle { y: 0; height: 1px; background: Theme.hair; }
        VerticalLayout {
            padding-left: 18px;
            padding-right: 18px;
            padding-top: 16px;
            padding-bottom: 12px;
            spacing: 8px;
            HorizontalLayout {
                spacing: 12px;
                Text { text: root.v.name; font-size: 14px; font-weight: 600; color: Theme.text; vertical-alignment: center; }
                Text {
                    text: root.v.left == "" ? root.v.reset : root.v.reset + " · in " + root.v.left;
                    font-size: 12px;
                    color: Theme.muted;
                    vertical-alignment: center;
                    horizontal-stretch: 1;
                }
                Text {
                    text: root.v.value;
                    font-family: "Segoe UI Variable Display";
                    font-size: 28px;
                    font-weight: 600;
                    color: Levels.color(root.v.level);
                }
                if root.v.headroom != "": Text {
                    text: root.v.headroom;
                    font-size: 12px;
                    color: Theme.muted;
                    vertical-alignment: center;
                }
            }
            Graph { v: root.v; big: true; height: 120px; }
            HorizontalLayout {
                alignment: space-between;
                for a in root.v.axis: Text { text: a; font-size: 11px; color: Theme.faint; }
            }
        }
    }

    component ProviderHeader inherits Rectangle {
        in property <AccountView> a;
        in property <bool> link;
        height: 48px;
        HorizontalLayout {
            padding-left: 18px;
            padding-right: 10px;
            spacing: 10px;
            // On a provider's own page the page head names the provider; the panel names the account.
            if root.link: VerticalLayout {
                alignment: center;
                Image {
                    source: root.a.icon;
                    width: 18px;
                    height: 18px;
                    colorize: root.a.kind == 0 ? Theme.clay : Theme.text;
                }
            }
            Text {
                text: !root.link ? root.a.label : root.a.kind == 0 ? "Claude Code" : "Codex";
                vertical-alignment: center;
                font-size: 14px;
                font-weight: 600;
                color: Theme.text;
            }
            if root.link: Text {
                text: root.a.label;
                vertical-alignment: center;
                font-size: 12px;
                color: Theme.muted;
                overflow: elide;
                horizontal-stretch: 1;
            }
            if !root.link: Rectangle { horizontal-stretch: 1; }
            Text {
                text: root.a.note;
                vertical-alignment: center;
                font-size: 11px;
                color: Theme.faint;
            }
            if root.link: VerticalLayout {
                alignment: center;
                Pressable {
                    width: 28px;
                    height: 28px;
                    border-radius: 6px;
                    accessible-label: "Open the usage page";
                    background: self.hovered ? Theme.wash : transparent;
                    clicked => { Api.open-usage(root.a.kind); }
                    Glyph { d: Glyphs.external; width: 14px; height: 14px; }
                }
            }
        }
        Rectangle { y: parent.height - 1px; height: 1px; background: Theme.hair; }
    }

    component AccountPanel inherits Rectangle {
        in property <AccountView> a;
        border-radius: 10px;
        background: Theme.raised;
        border-width: 1px;
        border-color: Theme.hair;
        VerticalLayout {
            alignment: start;
            ProviderHeader { a: root.a; link: true; }
            for l[i] in root.a.limits: LimitRow { v: l; first: i == 0; }
            if root.a.limits.length == 0: Rectangle {
                height: 96px;
                Text {
                    text: "No readings yet. The widget adds one each time it checks usage.";
                    font-size: 12px;
                    color: Theme.muted;
                }
            }
        }
    }

    component Meter inherits Rectangle {
        in property <MeterView> m;
        horizontal-stretch: 1;
        VerticalLayout {
            padding-left: 18px;
            padding-right: 18px;
            padding-top: 14px;
            padding-bottom: 14px;
            spacing: 4px;
            HorizontalLayout {
                spacing: 8px;
                VerticalLayout {
                    alignment: center;
                    Image { source: root.m.icon; width: 15px; height: 15px; colorize: Theme.muted; }
                }
                Text { text: root.m.name; font-size: 12px; color: Theme.soft; vertical-alignment: center; }
                Text { text: root.m.note; font-size: 11px; color: Theme.faint; vertical-alignment: center; horizontal-stretch: 1; }
            }
            HorizontalLayout {
                spacing: 4px;
                alignment: start;
                Text {
                    text: root.m.value;
                    font-family: "Segoe UI Variable Display";
                    font-size: 22px;
                    font-weight: 600;
                    color: Levels.color(root.m.level);
                }
                Text { text: root.m.unit; font-size: 12px; color: Theme.muted; vertical-alignment: bottom; }
            }
            Rectangle {
                height: 10px;
                Rectangle {
                    y: 4px;
                    height: 4px;
                    border-radius: 2px;
                    background: Theme.hair;
                    Rectangle {
                        x: 0;
                        width: parent.width * clamp(root.m.fill, 0, 1);
                        border-radius: 2px;
                        background: root.m.level == 2 ? Theme.crit : (root.m.level == 1 ? Theme.warn : Theme.accent);
                    }
                }
                // The ceiling.
                Rectangle { x: parent.width - 1px; y: 1px; width: 1px; height: 8px; background: Theme.soft.with-alpha(0.6); }
            }
            Text { text: root.m.detail; font-size: 11px; color: Theme.muted; }
        }
    }

    component PageHead inherits HorizontalLayout {
        in property <string> title;
        in property <string> sub;
        in property <image> icon;
        in property <color> tint: Theme.text;
        spacing: 14px;
        padding-bottom: 6px;
        if root.icon.width > 0: VerticalLayout {
            alignment: center;
            Image { source: root.icon; width: 28px; height: 28px; colorize: root.tint; }
        }
        VerticalLayout {
            alignment: center;
            spacing: 3px;
            horizontal-stretch: 1;
            Text {
                text: root.title;
                font-family: "Segoe UI Variable Display";
                font-size: 24px;
                font-weight: 600;
                color: Theme.text;
            }
            if root.sub != "": Text { text: root.sub; font-size: 12px; color: Theme.muted; }
        }
        @children
    }

    component Heading inherits HorizontalLayout {
        in property <string> title;
        padding-top: 6px;
        Text {
            text: root.title;
            font-size: 13px;
            font-weight: 600;
            color: Theme.text;
            horizontal-stretch: 1;
        }
        @children
    }

    component Replica inherits Rectangle {
        in property <image> img;
        in property <length> w;
        in property <length> h;
        in property <color> bar;
        in property <string> label;
        border-radius: 10px;
        background: root.bar;
        height: root.h + 24px;
        HorizontalLayout {
            padding-left: 16px;
            padding-right: 16px;
            padding-top: 12px;
            padding-bottom: 12px;
            spacing: 16px;
            Text { text: root.label; font-size: 12px; color: Theme.muted; vertical-alignment: center; horizontal-stretch: 1; }
            Image { source: root.img; width: root.w; height: root.h; }
        }
    }

    component SectionDetail inherits VerticalLayout {
        in property <PageData> data;
        in property <[Art]> tiles;
        in property <color> bar;
        in-out property <int> style: Api.get(root.data.prefix + "Style");
        spacing: 0px;
        if root.data.chips.length > 0: Row {
            first: true;
            label: root.data.chips-title;
            HorizontalLayout {
                spacing: 8px;
                for c in root.data.chips: Check { label: c.label; detail: c.detail; key: c.key; invert: c.invert; }
            }
        }
        Rectangle {
            if root.data.chips.length > 0: Rectangle { y: 0; height: 1px; background: Theme.hair; }
            HorizontalLayout {
                padding: 14px;
                padding-left: 18px;
                spacing: 20px;
                VerticalLayout {
                    alignment: start;
                    padding-top: 2px;
                    Text { text: "Style"; font-size: 13px; color: Theme.text; width: 120px; }
                }
                HorizontalLayout {
                    spacing: 10px;
                    StyleTile {
                        label: "Numbers";
                        note: "Compact, easiest to read";
                        art: root.tiles[0];
                        bar: root.bar;
                        selected: root.style == 0;
                        clicked => { root.style = 0; Api.set(root.data.prefix + "Style", 0); }
                    }
                    StyleTile {
                        label: "Rings";
                        note: "A ring beside each number";
                        art: root.tiles[1];
                        bar: root.bar;
                        selected: root.style == 1;
                        clicked => { root.style = 1; Api.set(root.data.prefix + "Style", 1); }
                    }
                    StyleTile {
                        label: "Numbers in rings";
                        note: "Best on a tall taskbar";
                        art: root.tiles[2];
                        bar: root.bar;
                        selected: root.style == 2;
                        clicked => { root.style = 2; Api.set(root.data.prefix + "Style", 2); }
                    }
                }
            }
        }
        if root.data.number-options.length > 0: Row {
            label: "Number shows";
            note: root.data.number-note;
            Segmented { key: root.data.prefix + "ShowRemaining"; label: "Number shows"; options: root.data.number-options; }
        }
        Row {
            label: "Icon";
            note: root.data.icon-note;
            Segmented {
                key: root.data.icon-key;
                label: "Icon";
                options: root.data.icon-options;
                icons: root.data.icon-images;
            }
        }
        if root.data.sizes: Row {
            label: "Shows as";
            note: "Size uses Explorer's units.";
            Segmented { key: "DrivesSize"; label: "Shows as"; options: ["Percent", "Size"]; }
        }
        if root.data.labels: Row {
            label: "Labels";
            note: "5h, W and F before the numbers.";
            Segmented { key: root.data.prefix + "HideLabels"; label: "Labels"; options: ["Shown", "Hidden"]; }
        }
    }

    export component SettingsWindow inherits Window {
        title: "Headroom";
        default-font-family: "Segoe UI Variable Text";
        icon: root.app-icon;
        preferred-width: 1100px;
        preferred-height: 760px;
        min-width: 920px;
        min-height: 600px;
        background: Theme.ground;
        in property <image> app-icon;
        in property <int> page: 0;
        // Rail.
        in property <image> claude-icon;
        in property <image> codex-icon;
        in property <image> ram-icon;
        in property <image> gear;
        in property <string> claude-value;
        in property <int> claude-level: -1;
        in property <string> codex-value;
        in property <int> codex-level: -1;
        in property <string> pc-value;
        in property <int> pc-level: -1;
        // Overview.
        in property <string> updated;
        in property <[PanelRow]> panel-rows;
        in property <[MeterView]> meters;
        in property <bool> no-accounts;
        // Provider pages.
        in property <[AccountView]> claude-accounts;
        in property <[AccountView]> codex-accounts;
        // This PC.
        in property <LimitView> ram-graph;
        in property <LimitView> cpu-graph;
        in property <[DriveView]> drives;
        // Taskbar.
        in property <[SectionItem]> sections;
        in property <image> preview;
        in property <length> preview-width;
        in property <length> preview-height;
        in property <[Spot]> spots;
        in property <length> ceiling-x;
        in property <length> ceiling-w;
        in property <color> bar;
        in property <int> edit: 0;
        in property <[PageData]> page-model;
        in property <[Art]> tiles;
        // General.
        in property <[string]> font-sizes;
        in property <[string]> icon-sizes;
        in property <[string]> intervals;
        in property <[AccountView]> account-lines;
        in property <string> version;
        in property <string> contours;
        callback select(int);
        callback edit-section(int);

        HorizontalLayout {
            Rectangle {
                width: 216px;
                background: Theme.rail;
                VerticalLayout {
                    padding: 10px;
                    padding-top: 16px;
                    padding-bottom: 14px;
                    spacing: 2px;
                    HorizontalLayout {
                        padding-left: 10px;
                        padding-bottom: 18px;
                        spacing: 10px;
                        Logo { }
                        Text {
                            text: "Headroom";
                            vertical-alignment: center;
                            font-family: "Segoe UI Variable Display";
                            font-size: 15px;
                            font-weight: 600;
                            color: Theme.text;
                        }
                    }
                    RailItem { glyph: Glyphs.mountain; name: "Overview"; selected: root.page == 0; clicked => { root.select(0); } }
                    RailItem { icon: root.claude-icon; tint: Theme.clay; name: "Claude Code"; value: root.claude-value; level: root.claude-level; selected: root.page == 1; clicked => { root.select(1); } }
                    RailItem { icon: root.codex-icon; tint: Theme.text; name: "Codex"; value: root.codex-value; level: root.codex-level; selected: root.page == 2; clicked => { root.select(2); } }
                    RailItem { icon: root.ram-icon; tint: Theme.soft; name: "This PC"; value: root.pc-value; level: root.pc-level; selected: root.page == 3; clicked => { root.select(3); } }
                    Rectangle {
                        height: 21px;
                        Rectangle { x: 6px; width: parent.width - 12px; height: 1px; background: Theme.hair; }
                    }
                    RailItem { glyph: Glyphs.panel; name: "Taskbar"; selected: root.page == 4; clicked => { root.select(4); } }
                    RailItem { icon: root.gear; tint: Theme.soft; name: "General"; selected: root.page == 5; clicked => { root.select(5); } }
                    Rectangle { vertical-stretch: 1; }
                    Text {
                        text: "Unofficial. Not affiliated with Anthropic or OpenAI.";
                        wrap: word-wrap;
                        font-size: 11px;
                        color: Theme.faint;
                    }
                }
            }
            Rectangle { width: 1px; background: Theme.hair; }
            Rectangle {
                horizontal-stretch: 1;
                clip: true;
                // Contour lines in the ground, top right.
                Path {
                    x: parent.width - 470px;
                    y: -170px;
                    width: 620px;
                    height: 620px;
                    viewbox-x: -310;
                    viewbox-y: -310;
                    viewbox-width: 620;
                    viewbox-height: 620;
                    commands: root.contours;
                    stroke: Theme.contour;
                    stroke-width: 1px;
                    fill: transparent;
                }
                ScrollView {
                    content-width: self.visible-width;
                    VerticalLayout {
                        alignment: start;
                        padding-left: 32px;
                        padding-right: 32px;
                        padding-top: 26px;
                        padding-bottom: 28px;
                        spacing: 14px;

                        // Overview.
                        if root.page == 0: PageHead {
                            title: "Overview";
                            sub: root.updated;
                            VerticalLayout {
                                alignment: center;
                                horizontal-stretch: 0;
                                Button { label: "Refresh"; glyph: Glyphs.refresh; ghost: true; clicked => { Api.refresh-now(); } }
                            }
                        }
                        if root.page == 0 && root.no-accounts: Group {
                            Row {
                                first: true;
                                label: "No Claude Code or Codex login found";
                                note: "Sign in to Claude Code or the Codex CLI, or add an account folder from the widget's menu.";
                            }
                        }
                        if root.page == 0: VerticalLayout {
                            spacing: 16px;
                            for r in root.panel-rows: HorizontalLayout {
                                spacing: 16px;
                                // Equal halves, whatever the account names.
                                for p in r.panels: AccountPanel { a: p; horizontal-stretch: 1; preferred-width: 0px; min-width: 0px; }
                                if r.panels.length == 1: Rectangle { horizontal-stretch: 1; preferred-width: 0px; }
                            }
                        }
                        if root.page == 0: Heading {
                            title: "This PC";
                            Link { label: "Details"; clicked => { root.select(3); } }
                        }
                        if root.page == 0: Rectangle {
                            border-radius: 10px;
                            background: Theme.raised;
                            border-width: 1px;
                            border-color: Theme.hair;
                            HorizontalLayout {
                                for m[i] in root.meters: HorizontalLayout {
                                    horizontal-stretch: 1;
                                    preferred-width: 0px;
                                    min-width: 0px;
                                    if i > 0: Rectangle { width: 1px; background: Theme.hair; }
                                    Meter { m: m; }
                                }
                            }
                        }
                        if root.page == 0: Heading {
                            title: "On your taskbar";
                            Link { label: "Customize"; clicked => { root.select(4); } }
                        }
                        if root.page == 0: Replica { img: root.preview; w: root.preview-width * 0.8; h: root.preview-height * 0.8; bar: root.bar; label: "Updates every " + root.intervals[Api.get("IntervalSeconds")]; }

                        // Claude Code and Codex.
                        if root.page == 1 || root.page == 2: PageHead {
                            icon: root.page == 1 ? root.claude-icon : root.codex-icon;
                            tint: root.page == 1 ? Theme.clay : Theme.text;
                            title: root.page == 1 ? "Claude Code" : "Codex";
                            sub: root.page == 1 ? "Usage limits from your Claude Code login." : "Usage limits from your Codex CLI login.";
                            VerticalLayout {
                                alignment: center;
                                horizontal-stretch: 0;
                                Button { label: "Usage page"; glyph: Glyphs.external; clicked => { Api.open-usage(root.page - 1); } }
                            }
                        }
                        if (root.page == 1 && root.claude-accounts.length == 0) || (root.page == 2 && root.codex-accounts.length == 0): Group {
                            Row { first: true; label: "No login found"; note: "Sign in with the CLI, or add its folder from the widget's menu (Accounts)."; }
                        }
                        if root.page == 1 || root.page == 2: VerticalLayout {
                            spacing: 16px;
                            for a in (root.page == 1 ? root.claude-accounts : root.codex-accounts): Rectangle {
                                border-radius: 10px;
                                background: Theme.raised;
                                border-width: 1px;
                                border-color: Theme.hair;
                                VerticalLayout {
                                    ProviderHeader { a: a; }
                                    for l[i] in a.limits: BigLimit { v: l; first: i == 0; }
                                    if a.limits.length == 0: Rectangle {
                                        height: 80px;
                                        Text { text: "No readings yet. The widget adds one each time it checks usage."; font-size: 12px; color: Theme.muted; }
                                    }
                                }
                            }
                        }

                        // This PC.
                        if root.page == 3: PageHead {
                            icon: root.ram-icon;
                            tint: Theme.soft;
                            title: "This PC";
                            sub: "Memory and processor while this window is open, every 2 seconds.";
                            VerticalLayout {
                                alignment: center;
                                horizontal-stretch: 0;
                                Button { label: "Task Manager"; glyph: Glyphs.external; clicked => { Api.open-task-manager(); } }
                            }
                        }
                        if root.page == 3: Rectangle {
                            border-radius: 10px;
                            background: Theme.raised;
                            border-width: 1px;
                            border-color: Theme.hair;
                            VerticalLayout {
                                BigLimit { v: root.ram-graph; first: true; }
                                BigLimit { v: root.cpu-graph; }
                            }
                        }
                        if root.page == 3: Group {
                            title: "Drives";
                            for d[i] in root.drives: Row {
                                first: i == 0;
                                icon: d.icon;
                                label: d.name;
                                note: d.detail;
                                note-color: d.level >= 1 ? Levels.color(d.level) : Theme.muted;
                                Check { label: "On the taskbar"; key: d.key; }
                            }
                        }

                        // Taskbar.
                        if root.page == 4: PageHead {
                            title: "Taskbar";
                            sub: "What the widget shows, and how. Claude Code and Codex use sample numbers here.";
                        }
                        if root.page == 4: Rectangle {
                            border-radius: 10px;
                            background: Theme.rail;
                            border-width: 1px;
                            border-color: Theme.hair;
                            height: root.preview-height + 92px;
                            VerticalLayout {
                                alignment: center;
                                spacing: 12px;
                                HorizontalLayout {
                                    alignment: center;
                                    Rectangle {
                                        width: root.preview-width + 24px;
                                        height: root.preview-height + 20px;
                                        border-radius: 10px;
                                        background: root.bar;
                                        Image {
                                            x: 12px;
                                            y: 10px;
                                            source: root.preview;
                                            width: root.preview-width;
                                            height: root.preview-height;
                                        }
                                        for s in root.spots: Pressable {
                                            x: 12px + s.x;
                                            y: 6px;
                                            width: s.w;
                                            height: root.preview-height + 8px;
                                            border-radius: 6px;
                                            accessible-label: "Edit " + s.name;
                                            background: self.hovered && s.index != root.edit ? #80808026 : transparent;
                                            clicked => { root.edit-section(s.index); }
                                        }
                                        Rectangle {
                                            x: 12px + root.ceiling-x + 8px;
                                            y: 3px;
                                            width: max(0px, root.ceiling-w - 16px);
                                            height: 2px;
                                            border-radius: 1px;
                                            background: Theme.accent;
                                            opacity: root.ceiling-w > 0 ? 1 : 0;
                                        }
                                    }
                                }
                                Text {
                                    text: "Click a section to edit it.";
                                    horizontal-alignment: center;
                                    font-size: 11px;
                                    color: Theme.muted;
                                }
                            }
                        }
                        if root.page == 4: Group {
                            for s[i] in root.sections: Pressable {
                                height: 46px;
                                accessible-label: "Edit " + s.name;
                                background: root.edit == i ? Theme.lit : (self.hovered ? Theme.wash : transparent);
                                clicked => { root.edit-section(i); }
                                if i > 0: Rectangle { y: 0; height: 1px; background: Theme.hair; }
                                if root.edit == i: Rectangle { x: 0; y: 12px; width: 2px; height: parent.height - 24px; background: Theme.accent; }
                                HorizontalLayout {
                                    padding-left: 18px;
                                    padding-right: 14px;
                                    spacing: 12px;
                                    VerticalLayout {
                                        alignment: center;
                                        Image { source: s.icon; width: 16px; height: 16px; colorize: s.shown ? Theme.soft : Theme.faint; }
                                    }
                                    Text {
                                        text: s.name;
                                        width: 110px;
                                        vertical-alignment: center;
                                        font-size: 13px;
                                        font-weight: 600;
                                        color: s.shown ? Theme.text : Theme.faint;
                                    }
                                    Text {
                                        text: s.value;
                                        vertical-alignment: center;
                                        font-size: 12px;
                                        color: Theme.muted;
                                        horizontal-stretch: 1;
                                    }
                                    VerticalLayout {
                                        alignment: center;
                                        Toggle {
                                            key: "Section:" + i;
                                            label: "Show " + s.name + " on the taskbar";
                                            on: s.shown;
                                        }
                                    }
                                }
                            }
                        }
                        for p in root.page-model: VerticalLayout {
                            spacing: 14px;
                            Heading { title: p.title; }
                            Group {
                                opacity: Api.get(p.hide-key) == 0 ? 1 : 0.6;
                                SectionDetail { data: p; tiles: root.tiles; bar: root.bar; }
                            }
                        }

                        // General.
                        if root.page == 5: PageHead { title: "General"; sub: "Applies to the whole widget."; }
                        if root.page == 5: Group {
                            title: "Look";
                            Row { first: true; label: "Text size"; Segmented { key: "FontSize"; label: "Text size"; options: root.font-sizes; } }
                            Row { label: "Icon size"; Segmented { key: "IconSize"; label: "Icon size"; options: root.icon-sizes; } }
                            SwitchRow { label: "Roll numbers when they change"; key: "RollNumbers"; }
                        }
                        if root.page == 5: Group {
                            title: "Layout";
                            Row {
                                first: true;
                                label: "Position";
                                note: "Left end means the top on a vertical taskbar.";
                                Segmented { key: "OnLeft"; label: "Position"; options: ["Next to the tray", "Left end"]; }
                            }
                            Row {
                                label: "Accounts per column";
                                note: "With more than one account.";
                                Segmented { key: "AccountsPerColumn"; label: "Accounts per column"; options: ["1", "2", "3"]; }
                            }
                        }
                        if root.page == 5: Group {
                            title: "Updates";
                            Row { first: true; label: "Check usage every"; Segmented { key: "IntervalSeconds"; label: "Check usage every"; options: root.intervals; } }
                            SwitchRow { label: "Start with Windows"; note: "Launch Headroom when you sign in."; key: "Autostart"; }
                        }
                        if root.page == 5: Group {
                            title: "Accounts";
                            for a[i] in root.account-lines: Row {
                                first: i == 0;
                                icon: a.icon;
                                icon-tint: a.kind == 0 ? Theme.clay : Theme.soft;
                                label: a.label;
                                note: a.note;
                            }
                            Row { label: "Add or remove"; note: "From the widget's right-click menu, under Accounts."; }
                        }
                        if root.page == 5: Text {
                            text: root.version + " · MIT license";
                            font-size: 11px;
                            color: Theme.faint;
                        }
                    }
                }
            }
        }
    }
}

const TITLE: *const u16 = w!("Headroom");
/// The preview's widget is drawn larger than on the taskbar, up to this zoom.
const PREVIEW_ZOOM: f32 = 1.5;
/// Room for the preview strip in the window, logical pixels.
const PREVIEW_ROOM: f32 = 680.0;
/// RAM and CPU graphs span this much time.
const PC_SPAN: i64 = 1800;
const FIVE_HOURS: i64 = 5 * 3600;
const WEEK: i64 = 7 * 86_400;

/// What only this window keeps: the usage log as last read, RAM/CPU samples.
struct Win {
    history: std::collections::BTreeMap<(u8, String), Vec<history::Record>>,
    read_at: Option<std::time::SystemTime>,
    ram: VecDeque<(i64, f64)>,
    cpu: VecDeque<(i64, f64)>,
    dark: Option<bool>,
}

thread_local! {
    static WIN: std::cell::RefCell<Win> = const { std::cell::RefCell::new(Win {
        history: std::collections::BTreeMap::new(), read_at: None, ram: VecDeque::new(), cpu: VecDeque::new(), dark: None,
    }) };
    /// Section marks for the rail and the Taskbar page, drawn once.
    static SECTION_ICONS: Vec<Image> = (0..SECTIONS.len()).map(|i| icon(section_mark(i))).collect();
}

pub fn run() {
    unsafe {
        // One window: a second double-click brings the open one forward.
        CreateMutexW(null(), 0, w!("Local\\Headroom.Settings"));
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let open = FindWindowW(null(), TITLE);
            if !open.is_null() {
                ShowWindow(open, SW_RESTORE);
                SetForegroundWindow(open);
            }
            return;
        }
    }
    with(|s| {
        s.dark = system_dark();
        load_settings(s);
        // The Taskbar preview never fetches: accounts show sample numbers.
        let sample = |p: f64| Some(api::Limit { percent: p, resets_at: None });
        for (i, (dir, kind)) in load_account_dirs().into_iter().enumerate() {
            let mut a = Account::new(i as u32, dir, kind);
            let codex = kind == Provider::Codex;
            a.usage = Some(api::Usage {
                five_hour: sample(if codex { 12.0 } else { 42.0 }),
                has_five_hour: true,
                weekly: sample(if codex { 31.0 } else { 78.0 }),
                fable: sample(18.0).filter(|_| !codex),
                from_log: false,
            });
            s.accounts.push(a);
        }
    });
    sample_ram();
    sample_cpu();
    sample_drives();
    record_pc();

    let ui = SettingsWindow::new().expect("Headroom window");
    let strings = |v: Vec<&str>| ModelRc::new(VecModel::from(v.into_iter().map(SharedString::from).collect::<Vec<_>>()));
    ui.set_gear(icon(render::Mark::None));
    ui.set_claude_icon(icon(render::Mark::Claude));
    ui.set_codex_icon(icon(render::Mark::Codex));
    ui.set_ram_icon(icon(render::Mark::Ram));
    ui.set_app_icon(logo(64));
    ui.set_contours(contours().into());
    ui.set_version(format!("Headroom {}", env!("CARGO_PKG_VERSION")).into());
    ui.set_font_sizes(strings(FONT_SIZES.iter().map(|f| f.1).collect()));
    ui.set_icon_sizes(strings(ICON_SIZES.iter().map(|f| f.1).collect()));
    ui.set_intervals(strings(INTERVALS.iter().map(|f| f.1.trim_end_matches("utes").trim_end_matches("ute")).collect()));
    apply_theme(&ui);

    let api = ui.global::<Api>();
    api.on_get(|key| ui_get(&key) as i32);
    let weak = ui.as_weak();
    api.on_set(move |key, v| {
        ui_set(&key, v.max(0) as u32);
        with(load_settings);
        tell_widget(WM_APP_RELOAD);
        if let Some(ui) = weak.upgrade() {
            edit(&ui, ui.get_edit());
        }
    });
    api.on_refresh_now(|| tell_widget(WM_APP_REFRESH));
    api.on_open_usage(|kind| open_url(if kind == 1 { CODEX_USAGE_URL } else { USAGE_URL }));
    api.on_open_task_manager(|| unsafe {
        ShellExecuteW(null_mut(), w!("open"), w!("taskmgr.exe"), null(), null(), SW_SHOWNORMAL);
    });
    let weak = ui.as_weak();
    ui.on_select(move |i| {
        if let Some(ui) = weak.upgrade() {
            ui.set_page(i);
            edit(&ui, ui.get_edit());
        }
    });
    let weak = ui.as_weak();
    ui.on_edit_section(move |i| {
        if let Some(ui) = weak.upgrade() {
            edit(&ui, i);
        }
    });
    usage_views(&ui);
    pc_views(&ui);
    edit(&ui, 0);
    when_shown(ui.as_weak(), 100);
    // Keep RAM and CPU moving, pick up new fetches and changes made from the widget's menu.
    let weak = ui.as_weak();
    let timer = slint::Timer::default();
    let mut ticks = 0u32;
    timer.start(slint::TimerMode::Repeated, std::time::Duration::from_millis(RAM_EVERY_MS as u64), move || {
        ticks += 1;
        sample_cpu();
        sample_ram();
        record_pc();
        let before = with(|s| (s.hidden, s.dark));
        with(|s| {
            load_settings(s);
            s.dark = system_dark();
        });
        let Some(ui) = weak.upgrade() else { return };
        apply_theme(&ui);
        // Countdowns move every minute; the log changes when the widget fetches.
        if ticks % 30 == 0 || WIN.with(|w| w.borrow().read_at) != history::modified() {
            usage_views(&ui);
        }
        pc_views(&ui);
        if with(|s| (s.hidden, s.dark)) != before {
            edit(&ui, ui.get_edit());
        } else {
            refresh(&ui);
        }
    });
    ui.run().expect("Headroom window");
}

fn tell_widget(msg: u32) {
    unsafe {
        let widget = FindWindowW(w!("HeadroomCtl"), null());
        if !widget.is_null() {
            PostMessageW(widget, msg, 0, 0);
        }
    }
}

/// Follows Windows' light or dark mode: the palette, the preview strip, the title bar.
fn apply_theme(ui: &SettingsWindow) {
    let dark = with(|s| s.dark);
    if WIN.with(|w| w.borrow_mut().dark.replace(dark)) == Some(dark) {
        return;
    }
    ui.global::<Theme>().set_dark(dark);
    ui.set_bar(if dark { slint::Color::from_rgb_u8(0x20, 0x20, 0x20) } else { slint::Color::from_rgb_u8(0xEE, 0xEE, 0xEE) });
    caption_colors(dark);
}

/// The title bar in the rail's colour instead of system grey. COLORREF is 0x00BBGGRR.
fn caption_colors(dark: bool) -> bool {
    use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE};
    use windows_sys::Win32::System::Threading::GetCurrentProcessId;
    unsafe {
        let hwnd = FindWindowW(null(), TITLE);
        let mut pid = 0;
        if !hwnd.is_null() {
            GetWindowThreadProcessId(hwnd, &mut pid);
        }
        if hwnd.is_null() || pid != GetCurrentProcessId() {
            return false;
        }
        let (caption, text) = if dark { (0x000D_0F0Cu32, 0x00E8_ECE8u32) } else { (0x00E4_EAE7, 0x001C_2017) };
        for (attr, v) in [(DWMWA_USE_IMMERSIVE_DARK_MODE, dark as u32), (DWMWA_CAPTION_COLOR, caption), (DWMWA_TEXT_COLOR, text)] {
            DwmSetWindowAttribute(hwnd, attr as u32, &v as *const u32 as *const _, 4);
        }
        true
    }
}

/// Once the window exists: colour its title bar and redraw the previews at its real
/// scale. Tries every 50 ms.
fn when_shown(weak: slint::Weak<SettingsWindow>, tries: u32) {
    slint::Timer::single_shot(std::time::Duration::from_millis(50), move || {
        if !caption_colors(with(|s| s.dark)) {
            if tries > 0 {
                when_shown(weak, tries - 1);
            }
            return;
        }
        if let Some(ui) = weak.upgrade() {
            refresh(&ui);
        }
    });
}

/// Puts `rows` into a window list in place when its length is unchanged, so the
/// items (and keyboard focus, hover) survive the 2-second refresh.
fn sync<T: Clone + 'static>(model: ModelRc<T>, rows: Vec<T>, set: impl FnOnce(ModelRc<T>)) {
    match model.as_any().downcast_ref::<VecModel<T>>() {
        Some(list) if list.row_count() == rows.len() => {
            for (i, row) in rows.into_iter().enumerate() {
                list.set_row_data(i, row);
            }
        }
        _ => set(ModelRc::new(VecModel::from(rows))),
    }
}

fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(v))
}

fn level(p: f64) -> i32 {
    if p >= 95.0 {
        2
    } else if p >= 75.0 {
        1
    } else {
        0
    }
}

fn pct(p: f64) -> String {
    format!("{}%", p.round().clamp(0.0, 100.0) as i64)
}

/// A profile over [start, start + span]: `samples` are (unix, percent), oldest first.
fn profile(name: &str, sub: &str, samples: &[(i64, f64)], start: i64, span: i64, axis: Vec<String>) -> LimitView {
    let x = |t: i64| ((t - start) as f64 / span as f64 * 1000.0).clamp(0.0, 1000.0);
    let y = |p: f64| 100.0 - p.clamp(0.0, 100.0);
    let pts: Vec<(f64, f64)> = samples.iter().filter(|(t, _)| *t >= start).map(|&(t, p)| (x(t), y(p))).collect();
    let mut line = String::new();
    for (i, (px, py)) in pts.iter().enumerate() {
        line += &format!("{} {px:.1} {py:.2} ", if i == 0 { "M" } else { "L" });
    }
    let area = match (pts.first(), pts.last()) {
        (Some(f), Some(l)) => format!("M {:.1} 100 L {}L {:.1} 100 Z", f.0, &line[2..], l.0),
        _ => String::new(),
    };
    let last = pts.last().copied();
    LimitView {
        name: name.into(),
        sub: sub.into(),
        value: samples.last().map_or("–".into(), |s| pct(s.1)).into(),
        level: samples.last().map_or(-1, |s| level(s.1)),
        reset: SharedString::new(),
        left: SharedString::new(),
        headroom: SharedString::new(),
        area: area.into(),
        line: line.into(),
        has_graph: pts.len() >= 2,
        has_pin: last.is_some(),
        now_x: last.map_or(0.0, |l| l.0 / 1000.0) as f32,
        now_y: last.map_or(1.0, |l| l.1 / 100.0) as f32,
        has_reset: false,
        axis: model(axis.into_iter().map(SharedString::from).collect()),
    }
}

/// A usage limit: its samples within the current window, which ends at the reset.
fn limit_view(name: &str, span: i64, samples: &[(i64, api::Limit)], show_left: bool) -> LimitView {
    let t = now();
    let current = samples.last().map(|s| s.1);
    let end = current.and_then(|l| l.resets_at).filter(|&r| r > t - 60).unwrap_or(t);
    let start = end - span;
    let axis: Vec<String> = if span == FIVE_HOURS {
        (0..=5).map(|h| local_time(start + h * 3600, false)).collect()
    } else {
        (0..=7).map(|d| local_time(start + d * 86_400, true).split(' ').next().unwrap_or("").to_string()).collect()
    };
    let pts: Vec<(i64, f64)> = samples.iter().map(|(t, l)| (*t, l.percent)).collect();
    let mut v = profile(name, if span == FIVE_HOURS { "5 h window" } else { "7 d window" }, &pts, start, span, axis);
    if let Some(l) = current {
        if show_left {
            v.value = format!("{}% left", 100 - l.percent.round().clamp(0.0, 100.0) as i64).into();
        }
        v.headroom = format!("{}% headroom", 100 - l.percent.round().clamp(0.0, 100.0) as i64).into();
        if let Some(r) = l.resets_at.filter(|&r| r > t) {
            v.reset = format!("resets {}", local_time(r, r - t >= 86_400)).into();
            v.left = countdown(r - t).into();
            v.has_reset = true;
        }
    }
    v
}

/// Accounts from the saved folders, their numbers from the widget's log.
fn accounts() -> Vec<AccountView> {
    let show_left = with(|s| [s.looks[CLAUDE].show_left, s.looks[CODEX].show_left]);
    WIN.with(|w| {
        let w = w.borrow();
        load_account_dirs()
            .into_iter()
            .map(|(dir, kind)| {
                let k = kind as u8;
                let recs = w.history.get(&(k, dir.to_string_lossy().to_lowercase()));
                let latest = recs.and_then(|r| r.last());
                let folder = dir.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned());
                let mut limits = Vec::new();
                if let Some(last) = latest {
                    let series = |pick: fn(&api::Usage) -> Option<api::Limit>| -> Vec<(i64, api::Limit)> {
                        recs.unwrap().iter().filter_map(|r| pick(&r.usage).map(|l| (r.t, l))).collect()
                    };
                    let left = show_left[k as usize];
                    let u = last.usage;
                    if u.has_five_hour || u.five_hour.is_some() {
                        limits.push(limit_view("5-hour", FIVE_HOURS, &series(|u| u.five_hour), left));
                    }
                    if u.weekly.is_some() {
                        limits.push(limit_view("Weekly", WEEK, &series(|u| u.weekly), left));
                    }
                    if kind == Provider::Claude && u.fable.is_some() {
                        limits.push(limit_view("Fable", WEEK, &series(|u| u.fable), left));
                    }
                }
                let note = match latest {
                    Some(r) if r.usage.from_log => format!("From Codex's logs · {}", local_time(r.t, now() - r.t >= 86_400)),
                    Some(r) => format!("Updated {}", local_time(r.t, now() - r.t >= 86_400)),
                    None => String::new(),
                };
                AccountView {
                    kind: k as i32,
                    label: latest.map_or(folder, |r| r.label.clone()).into(),
                    note: note.into(),
                    limits: model(limits),
                    icon: icon(if kind == Provider::Claude { render::Mark::Claude } else { render::Mark::Codex }),
                }
            })
            .collect()
    })
}

/// The highest reading among a provider's accounts, for the rail.
fn rail_value(list: &[AccountView]) -> (String, i32) {
    let best = list
        .iter()
        .flat_map(|a| (0..a.limits.row_count()).filter_map(move |i| a.limits.row_data(i)))
        .filter(|l| l.level >= 0)
        .max_by_key(|l| l.value.trim_end_matches('%').trim_end_matches("% left").parse::<i64>().unwrap_or(0));
    match (list.is_empty(), best) {
        (true, _) => ("–".into(), -1),
        (_, Some(l)) => (l.value.split(' ').next().unwrap_or("").into(), l.level),
        _ => ("–".into(), -1),
    }
}

/// Everything drawn from the usage log: Overview panels, provider pages, the rail.
fn usage_views(ui: &SettingsWindow) {
    WIN.with(|w| {
        let mut w = w.borrow_mut();
        w.read_at = history::modified();
        w.history = history::read();
    });
    let all = accounts();
    let (claude, codex): (Vec<_>, Vec<_>) = all.iter().cloned().partition(|a| a.kind == 0);
    let rows: Vec<PanelRow> = all.chunks(2).map(|c| PanelRow { panels: model(c.to_vec()) }).collect();
    let latest = WIN.with(|w| w.borrow().history.values().filter_map(|r| r.last()).map(|r| r.t).max());
    ui.set_updated(latest.map_or("Waiting for the widget's first update".into(), |t| format!("Updated {}", local_time(t, now() - t >= 86_400))).into());
    ui.set_no_accounts(all.is_empty());
    let (cv, cl) = rail_value(&claude);
    let (xv, xl) = rail_value(&codex);
    ui.set_claude_value(cv.into());
    ui.set_claude_level(cl);
    ui.set_codex_value(xv.into());
    ui.set_codex_level(xl);
    ui.set_panel_rows(model(rows));
    ui.set_claude_accounts(model(claude));
    ui.set_codex_accounts(model(codex));
    let lines: Vec<AccountView> = load_account_dirs()
        .iter()
        .map(|(d, k)| AccountView {
            kind: *k as i32,
            label: k.name().into(),
            note: d.to_string_lossy().as_ref().into(),
            limits: model(vec![]),
            icon: icon(if *k == Provider::Claude { render::Mark::Claude } else { render::Mark::Codex }),
        })
        .collect();
    ui.set_account_lines(model(lines));
}

/// Keeps the last half hour of RAM and CPU samples.
fn record_pc() {
    let t = now();
    let (ram, cpu) = with(|s| (s.ram.map(|r| r.0), s.cpu));
    WIN.with(|w| {
        let w = &mut *w.borrow_mut();
        for (q, v) in [(&mut w.ram, ram), (&mut w.cpu, cpu)] {
            if let Some(v) = v {
                q.push_back((t, v));
            }
            while q.front().is_some_and(|(t0, _)| t - t0 > PC_SPAN) {
                q.pop_front();
            }
        }
    });
}

/// RAM, CPU and drives: Overview meters, This PC graphs and drive rows, the rail.
fn pc_views(ui: &SettingsWindow) {
    let t = now();
    let (ram_pts, cpu_pts) = WIN.with(|w| {
        let w = w.borrow();
        (w.ram.iter().copied().collect::<Vec<_>>(), w.cpu.iter().copied().collect::<Vec<_>>())
    });
    // The window grows with the samples (3 to 30 minutes), so a fresh window isn't a sliver at the right edge.
    let mins = ram_pts.first().map_or(3, |f| ((t - f.0 + 59) / 60).clamp(3, PC_SPAN / 60));
    let span = mins * 60;
    let axis = || vec![format!("{mins} min ago"), format!("{} min", mins * 2 / 3), format!("{} min", mins / 3), "now".into()];
    let (ram, cpu, drives, hidden, hidden_drives) = with(|s| (s.ram, s.cpu, s.drives.clone(), s.hidden, s.hidden_drives));
    let gb = |b: u64| b as f64 / (1u64 << 30) as f64;
    let mut rg = profile("Memory", "", &ram_pts, t - span, span, axis());
    if let Some((_, used, total)) = ram {
        rg.headroom = format!("{:.1} of {:.0} GB", gb(used), gb(total)).into();
    }
    let cg = profile("Processor", "", &cpu_pts, t - span, span, axis());
    ui.set_ram_graph(rg);
    ui.set_cpu_graph(cg);
    ui.set_pc_value(ram.map_or("–".into(), |r| pct(r.0)).into());
    ui.set_pc_level(ram.map_or(-1, |r| level(r.0)));

    let off = |i: usize| if hidden[i] { "Off on taskbar" } else { "" };
    let mut meters = vec![
        MeterView {
            icon: icon(render::Mark::Ram),
            name: "Memory".into(),
            note: off(RAM).into(),
            value: ram.map_or("–".into(), |r| format!("{}", r.0.round() as i64)).into(),
            unit: "%".into(),
            level: ram.map_or(-1, |r| level(r.0)),
            fill: ram.map_or(0.0, |r| r.0 / 100.0) as f32,
            detail: ram.map_or(String::new(), |(_, u, tot)| format!("{:.1} of {:.0} GB in use", gb(u), gb(tot))).into(),
        },
        MeterView {
            icon: icon(render::Mark::Cpu),
            name: "Processor".into(),
            note: off(CPU).into(),
            value: cpu.map_or("–".into(), |c| format!("{}", c.round() as i64)).into(),
            unit: "%".into(),
            level: cpu.map_or(-1, level),
            fill: cpu.map_or(0.0, |c| c / 100.0) as f32,
            detail: "All cores".into(),
        },
    ];
    let shown: Vec<&(u8, u64, u64)> = drives.iter().filter(|(n, _, _)| hidden_drives & (1 << n) == 0).collect();
    for &&(n, used, total) in shown.iter().take(2) {
        let p = used as f64 / total.max(1) as f64 * 100.0;
        let free = size_text(total - used);
        let (value, unit) = free.rsplit_once(' ').map_or((free.clone(), String::new()), |(v, u)| (v.to_string(), format!("{u} free")));
        meters.push(MeterView {
            icon: icon(render::Mark::Drive),
            name: format!("Drive {}:", DRIVE_LETTERS[n as usize]).into(),
            note: off(DRIVES).into(),
            value: value.into(),
            unit: unit.into(),
            level: level(p),
            fill: (p / 100.0) as f32,
            detail: format!("of {}", size_text(total)).into(),
        });
    }
    sync(ui.get_meters(), meters, |m| ui.set_meters(m));
    let rows: Vec<DriveView> = drives
        .iter()
        .map(|&(n, used, total)| {
            let l = DRIVE_LETTERS[n as usize];
            DriveView {
                icon: icon(render::Mark::Drive),
                name: format!("{l}:").into(),
                detail: format!("{} free of {}", size_text(total - used), size_text(total)).into(),
                level: level(used as f64 / total.max(1) as f64 * 100.0),
                key: format!("Drive:{l}").into(),
            }
        })
        .collect();
    sync(ui.get_drives(), rows, |m| ui.set_drives(m));
}

/// Picks the section (0 to 4) the Taskbar page edits.
fn edit(ui: &SettingsWindow, i: i32) {
    ui.set_edit(i);
    let page: Vec<PageData> = if ui.get_page() == 4 { page_data(i as usize).into_iter().collect() } else { Vec::new() };
    ui.set_page_model(model(page));
    refresh(ui);
}

/// Redraws everything that follows the settings: the preview, the section list, the style tiles.
fn refresh(ui: &SettingsWindow) {
    let scale = ui.window().scale_factor();
    let edit = ui.get_edit();

    // The preview, zoomed to fit its room.
    let (models, dark) = with(|s| (build_models(s), s.dark));
    let draw = |zoom: f32| {
        let h = (48.0 * zoom * scale).round() as i32; // Windows 11's taskbar height
        let frames: Vec<render::Frame> = models.iter().map(|(m, _)| render::render(m, h, scale * zoom)).collect();
        render::compose(&frames, h, scale * zoom, dark, false, false)
    };
    let (mut frame, mut ends) = draw(PREVIEW_ZOOM);
    if frame.w as f32 / scale > PREVIEW_ROOM {
        (frame, ends) = draw((PREVIEW_ZOOM * PREVIEW_ROOM * scale / frame.w as f32).max(0.6));
    }
    let px = |v: i32| v as f32 / scale;
    let mut spots = Vec::new();
    let mut left = 0;
    for ((_, index), end) in models.iter().zip(&ends) {
        let index = *index;
        spots.push(Spot { x: px(left), w: px(end - left), index: index as i32, name: SECTION_NAMES[index].into() });
        left = *end;
    }
    let ceiling = spots.iter().find(|s| s.index == edit);
    ui.set_ceiling_x(ceiling.map_or(0.0, |s| s.x));
    ui.set_ceiling_w(ceiling.map_or(0.0, |s| s.w));
    ui.set_preview(image(&frame));
    ui.set_preview_width(px(frame.w));
    ui.set_preview_height(px(frame.h));
    sync(ui.get_spots(), spots, |m| ui.set_spots(m));

    // The section list: name, what it shows, whether it's on.
    let items: Vec<SectionItem> = with(|s| {
        let limits = |five: bool, week: bool| match (five, week) {
            (true, true) => "5-hour and weekly",
            (true, false) => "5-hour",
            (false, true) => "Weekly",
            _ => "No limits",
        };
        let style = |i: usize| match (s.looks[i].rings, s.looks[i].ring_text) {
            (true, true) => "numbers in rings",
            (true, false) => "rings",
            _ => "numbers",
        };
        let drives = shown_drives(&s.drives, false, s.hidden_drives).len();
        let what = [
            format!("{}, {}", limits(!s.hide_five, !s.hide_week), style(CLAUDE)),
            format!("{}, {}", limits(!s.codex_hide_five, !s.codex_hide_week), style(CODEX)),
            format!("Memory in use, {}", style(RAM)),
            format!("Load, {}", style(CPU)),
            format!("{drives} drive{}, {}", if drives == 1 { "" } else { "s" }, style(DRIVES)),
        ];
        (0..SECTIONS.len())
            .map(|i| SectionItem {
                name: ["Claude Code", "Codex", "Memory", "Processor", "Drives"][i].into(),
                value: if s.hidden[i] { "Hidden".into() } else { what[i].clone().into() },
                shown: !s.hidden[i],
                icon: SECTION_ICONS.with(|icons| icons[i].clone()),
            })
            .collect()
    });
    sync(ui.get_sections(), items, |m| ui.set_sections(m));

    // The three style tiles: this section drawn plain, with rings, with numbers in rings.
    if ui.get_page() == 4 && (0..5).contains(&edit) {
        let tiles: Vec<Art> = style_frames(edit as usize, scale).iter().map(|f| Art { img: image(f), w: px(f.w), h: px(f.h) }).collect();
        ui.set_tiles(model(tiles));
    }
}

/// Contour rings for the page ground, in a 620-unit box centred on 0.
fn contours() -> String {
    let mut d = String::new();
    for k in 1..=11 {
        let r0 = k as f64 * 26.0;
        for a in 0..=72 {
            let t = a as f64 / 72.0 * std::f64::consts::TAU;
            let kf = k as f64;
            let r = r0 * (1.0 + 0.16 * (3.0 * t + 1.1 + kf * 0.13).sin() + 0.08 * (5.0 * t + 2.3 - kf * 0.07).sin() + 0.04 * (9.0 * t + kf * 0.3).sin());
            d += &format!("{} {:.1} {:.1} ", if a == 0 { "M" } else { "L" }, r * t.cos(), r * t.sin());
        }
        d += "Z ";
    }
    d
}

fn section_mark(i: usize) -> render::Mark {
    [render::Mark::Claude, render::Mark::Codex, render::Mark::Ram, render::Mark::Cpu, render::Mark::Drive][i]
}

/// Section `i` rendered in each of the three styles, at taskbar size, shown or not.
fn style_frames(i: usize, scale: f32) -> Vec<render::Frame> {
    let h = (48.0 * scale).round() as i32;
    with(|s| {
        let (look, hidden) = (s.looks[i], s.hidden[i]);
        s.hidden[i] = false;
        let mut out = Vec::new();
        for (rings, ring_text) in [(false, false), (true, false), (true, true)] {
            s.looks[i].rings = rings;
            s.looks[i].ring_text = ring_text;
            let mut frame = None;
            for (mut m, section) in build_models(s) {
                if section == i {
                    m.last = true;
                    frame = Some(render::render(&m, h, scale));
                }
            }
            out.push(frame.unwrap_or(render::Frame { w: 1, h: 1, px: vec![[0, 0, 0, 0]] }));
        }
        s.looks[i] = look;
        s.hidden[i] = hidden;
        out
    })
}

/// The Taskbar page's options for section `i`.
fn page_data(i: usize) -> Option<PageData> {
    let strings = |v: &[&str]| ModelRc::new(VecModel::from(v.iter().map(|s| SharedString::from(*s)).collect::<Vec<_>>()));
    let chip = |label: &str, key: &str| Chip { label: label.into(), detail: SharedString::new(), key: key.into(), invert: true };
    let chips: Vec<Chip> = match i {
        CLAUDE => vec![chip("5-hour", "HideFiveHour"), chip("Weekly", "HideWeekly"), chip("Fable", "HideFable")],
        CODEX => vec![chip("5-hour", "CodexHideFiveHour"), chip("Weekly", "CodexHideWeekly")],
        DRIVES => with(|s| {
            s.drives
                .iter()
                .map(|&(n, _, _)| {
                    let l = DRIVE_LETTERS[n as usize];
                    Chip { label: format!("{l}:").into(), detail: SharedString::new(), key: format!("Drive:{l}").into(), invert: false }
                })
                .collect()
        }),
        _ => Vec::new(),
    };
    let (title, chips_title) = match i {
        CLAUDE => ("Claude Code", "Limits"),
        CODEX => ("Codex", "Limits"),
        RAM => ("Memory", ""),
        CPU => ("Processor", ""),
        DRIVES => ("Drives", "Drives (up to three fit)"),
        _ => return None,
    };
    let number: &[&str] = match i {
        CLAUDE | CODEX => &["Used", "Remaining"],
        DRIVES => &["Used", "Free"],
        _ => &[],
    };
    let (icon_key, icon_options): (String, &[&str]) =
        if i == CLAUDE { ("ClaudeIcon".into(), &["Asterisk", "Pixel", "None"]) } else { (format!("{}HideIcon", SECTIONS[i]), &["Shown", "Hidden"]) };
    // Each icon choice drawn as the mark it gives; "None" and "Hidden" draw nothing.
    let icon_images: Vec<Image> = if i == CLAUDE {
        vec![icon(render::Mark::Claude), icon(render::Mark::Pixel), Image::default()]
    } else {
        vec![icon(section_mark(i)), Image::default()]
    };
    let number_note = match i {
        DRIVES => "Free shows the space left.",
        _ => "Remaining counts down to the limit.",
    };
    let icon_note = match i {
        CLAUDE | CODEX | DRIVES => "Before the numbers.",
        _ => "Without it, a label names the number.",
    };
    Some(PageData {
        index: i as i32,
        prefix: SECTIONS[i].into(),
        title: title.into(),
        detail: SharedString::new(),
        hide_key: SECTION_HIDE_KEYS[i].into(),
        icon: icon(section_mark(i)),
        chips_title: chips_title.into(),
        chips: model(chips),
        number_options: strings(number),
        number_note: number_note.into(),
        icon_key: icon_key.into(),
        icon_options: strings(icon_options),
        icon_images: model(icon_images),
        icon_note: icon_note.into(),
        sizes: i == DRIVES,
        labels: matches!(i, CLAUDE | CODEX),
    })
}

/// A section mark as a white image the window tints.
fn icon(mark: render::Mark) -> Image {
    const SIZE: i32 = 56; // drawn at 28 or 16 logical px, crisp to 200% scaling
    let cov = render::mark_mask(mark, SIZE);
    let mut buf = SharedPixelBuffer::<Rgba8Pixel>::new(SIZE as u32, SIZE as u32);
    for (d, c) in buf.make_mut_slice().iter_mut().zip(cov) {
        let a = (c.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        *d = Rgba8Pixel { r: a, g: a, b: a, a };
    }
    Image::from_rgba8_premultiplied(buf)
}

/// Headroom's mark (assets/logo.svg, "Levels"), drawn at `size` pixels.
fn logo(size: u32) -> Image {
    // Rounded rects on the 16-unit grid: (x, y, w, h, radius, colour), back to front.
    const SHAPES: [(f32, f32, f32, f32, f32, [u8; 3]); 6] = [
        (0.0, 0.0, 16.0, 16.0, 3.5, [0x2C, 0x35, 0x30]), // edge
        (0.5, 0.5, 15.0, 15.0, 3.0, [0x12, 0x15, 0x13]), // tile
        (3.0, 3.0, 10.0, 1.0, 0.5, [0xF2, 0xF3, 0xEF]),  // ceiling
        (3.0, 6.0, 4.0, 2.0, 1.0, [0xE0, 0xA3, 0x3E]),   // levels
        (3.0, 9.0, 7.0, 2.0, 1.0, [0x5D, 0xB8, 0x98]),
        (3.0, 12.0, 10.0, 2.0, 1.0, [0x3E, 0x8A, 0x70]),
    ];
    let k = size as f32 / 16.0;
    let mut buf = SharedPixelBuffer::<Rgba8Pixel>::new(size, size);
    for (n, d) in buf.make_mut_slice().iter_mut().enumerate() {
        let (x, y) = ((n as u32 % size) as f32 + 0.5, (n as u32 / size) as f32 + 0.5);
        let mut c = [0f32; 4]; // premultiplied
        for &(l, t, w, h, rad, rgb) in &SHAPES {
            let a = render::rounded_rect_cov(x, y, l * k, t * k, (l + w) * k, (t + h) * k, rad * k);
            for (ch, v) in c.iter_mut().zip([rgb[0] as f32, rgb[1] as f32, rgb[2] as f32, 255.0]) {
                *ch = v * a + *ch * (1.0 - a);
            }
        }
        let q = |v: f32| v.round().clamp(0.0, 255.0) as u8;
        *d = Rgba8Pixel { r: q(c[0]), g: q(c[1]), b: q(c[2]), a: q(c[3]) };
    }
    Image::from_rgba8_premultiplied(buf)
}

fn image(f: &render::Frame) -> Image {
    let mut buf = SharedPixelBuffer::<Rgba8Pixel>::new(f.w as u32, f.h as u32);
    for (d, p) in buf.make_mut_slice().iter_mut().zip(&f.px) {
        *d = Rgba8Pixel { r: p[2], g: p[1], b: p[0], a: p[3] };
    }
    Image::from_rgba8_premultiplied(buf)
}

/// A setting as the window shows it. Most are registry values as they are; segmented
/// controls hold an index, drives a "shown" tick, a style 0 to 2, the Claude icon a
/// choice of three, sections "shown".
fn ui_get(key: &str) -> u32 {
    let index = |v: u32, list: &[(u32, &str)]| list.iter().position(|(x, _)| *x == v).unwrap_or(0) as u32;
    if let Some(p) = key.strip_suffix("Style") {
        return match (setting(&format!("{p}Rings")), setting(&format!("{p}RingText"))) {
            (1, 1) => 2,
            (1, _) => 1,
            _ => 0,
        };
    }
    if let Some(i) = key.strip_prefix("Section:").and_then(|i| i.parse::<usize>().ok()) {
        return (setting(SECTION_HIDE_KEYS[i.min(SECTIONS.len() - 1)]) == 0) as u32;
    }
    match key {
        "Autostart" => autostart_enabled() as u32,
        "ClaudeIcon" => if setting("ClaudeHideIcon") == 1 { 2 } else { setting("PixelIcon") },
        "FontSize" => index(with(|s| s.font_size), &FONT_SIZES),
        "IconSize" => index(with(|s| s.icon_size), &ICON_SIZES),
        "IntervalSeconds" => index(with(|s| s.interval), &INTERVALS),
        "AccountsPerColumn" => with(|s| s.rows_per_col) - 1,
        k => match drive_bit(k) {
            Some(bit) => (setting("HiddenDrives") & bit == 0) as u32,
            None => setting(k),
        },
    }
}

fn ui_set(key: &str, v: u32) {
    let at = |list: &[(u32, &str)]| list[(v as usize).min(list.len() - 1)].0;
    if let Some(p) = key.strip_suffix("Style") {
        write_setting(&format!("{p}Rings"), (v > 0) as u32);
        write_setting(&format!("{p}RingText"), (v == 2) as u32);
        return;
    }
    if let Some(i) = key.strip_prefix("Section:").and_then(|i| i.parse::<usize>().ok()) {
        // A section's switch: 1 shows it.
        write_setting(SECTION_HIDE_KEYS[i.min(SECTIONS.len() - 1)], (v == 0) as u32);
        return;
    }
    match key {
        "Autostart" => set_autostart(v == 1),
        "ClaudeIcon" => {
            write_setting("ClaudeHideIcon", (v == 2) as u32);
            if v < 2 {
                write_setting("PixelIcon", v);
            }
        }
        "FontSize" => write_setting("FontSize", at(&FONT_SIZES)),
        "IconSize" => write_setting("IconSize", at(&ICON_SIZES)),
        "IntervalSeconds" => write_setting("IntervalSeconds", at(&INTERVALS)),
        "AccountsPerColumn" => write_setting("AccountsPerColumn", v + 1),
        k => match drive_bit(k) {
            Some(bit) => {
                let mask = setting("HiddenDrives");
                write_setting("HiddenDrives", if v == 1 { mask & !bit } else { mask | bit });
            }
            None => write_setting(k, v),
        },
    }
}

/// "Drive:D" → D's bit in HiddenDrives.
fn drive_bit(key: &str) -> Option<u32> {
    let letter = key.strip_prefix("Drive:")?.bytes().next()?;
    letter.is_ascii_uppercase().then(|| 1 << (letter - b'A'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_paths_follow_samples() {
        let v = profile("5-hour", "", &[(0, 0.0), (500, 40.0), (1000, 80.0)], 0, 1000, vec![]);
        assert_eq!(v.line.as_str(), "M 0.0 100.00 L 500.0 60.00 L 1000.0 20.00 ");
        assert_eq!(v.area.as_str(), "M 0.0 100 L 0.0 100.00 L 500.0 60.00 L 1000.0 20.00 L 1000.0 100 Z");
        assert!(v.has_graph && v.has_pin && v.level == 1 && v.value.as_str() == "80%");
        assert!((v.now_x - 1.0).abs() < 1e-6 && (v.now_y - 0.2).abs() < 1e-6);
        // Samples before the window are dropped.
        let v = profile("x", "", &[(-5, 99.0), (10, 5.0)], 0, 100, vec![]);
        assert!(!v.has_graph && v.line.as_str() == "M 100.0 95.00 ");
    }
}
