pub use makepad_widgets;
#[cfg(not(target_os = "android"))]
use makepad_widgets::makepad_platform::OpenUrlInPlace;
use makepad_widgets::makepad_platform::{
    SafeAreaInsets, SystemBarAppearance, VirtualKeyboardEvent,
};
use makepad_widgets::*;

mod android_bubbles;
mod ime;
mod joystick;
mod scrubber;
mod state;
mod terminal_view;
mod theme;

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use android_bubbles::BubbleResult;
use collie_core::{
    Authentication, DEFAULT_SHELL_ID, Endpoint, Geometry, HarnessInfo, HostKeyPrompt, KeyAlgorithm,
    ListeningPort, LoginKey, PQ_KEX_ALGORITHM, Session, Status, TunnelEvent, TunnelInfo,
    default_harnesses, is_loopback_remote_url,
    profile::{Address, Diagnostics, LoginMode, PROFILE_VERSION, Profile},
    store::{
        CollieStore, STORE_VERSION, SavedJump, SavedPc, StoredKey, StoredKnownHost,
        StoredQuickReply,
    },
};
use ime::ImeBuffer;
use joystick::{CursorJoystick, CursorJoystickAction};
use scrubber::{EdgeScrubber, EdgeScrubberAction, short_scrubber_label};
use state::{
    HerdrSpaceItem, ModifierState, QuickReply, Screen, SessionItem,
    SessionStatus, build_session_items, default_quick_replies, nf,
};
use terminal_view::{TerminalView, TerminalViewAction};
use theme::{AppearanceMode, Palette, ThemeId, resolve_palette};

app_main!(
    App,
    font_set: System,
    font_assets: ["collie_app/resources/CaskaydiaMonoNerdFontMono-Regular.ttf"]
);

script_mod! {
    use mod.prelude.widgets.*
    use mod.text.*
    use mod.widgets.*
    use mod.draw.DrawColor
    use mod.draw.DrawText

    let collie_font = TextStyle{
        font_family: FontFamily{
            latin := FontMember{
                res: crate_resource("self:resources/CaskaydiaMonoNerdFontMono-Regular.ttf")
                asc: 0.0
                desc: 0.0
                weight: 400.0
            }
        }
        font_size: 11.5
        line_spacing: 1.25
    }

    let collie_logo_font = TextStyle{
        font_family: FontFamily{
            latin := FontMember{
                res: crate_resource("self:resources/CaskaydiaMonoNerdFontMono-Regular.ttf")
                asc: 0.0
                desc: 0.0
                weight: 400.0
            }
        }
        font_size: 9.5
        line_spacing: 0.95
    }

    let CollieLabel = Label{
        draw_text +: {
            color: #e6e8ec
            text_style: collie_font{font_size: 11.5}
        }
    }

    let CollieMuted = Label{
        draw_text +: {
            color: #7b8089
            text_style: collie_font{font_size: 10.0}
        }
    }

    let CollieHairline = SolidView{
        width: Fill height: 1.0
        draw_bg.color: #1e2024
    }

    let CollieCard = RoundedView{
        width: Fill height: Fit
        flow: Down
        draw_bg +: {
            color: #080809
            border_size: 1.0
            border_color: #1e2024
            border_radius: 8.0
        }
    }

    let CollieBtn = ButtonFlat{
        width: Fit height: Fit
        align: Align{x: 0.5 y: 0.5}
        padding: Inset{top: 5 bottom: 5 left: 8 right: 8}
        margin: Inset{top: 0 bottom: 0 left: 0 right: 0}
        draw_bg +: {
            color: #080809
            color_hover: #111214
            color_down: #1b1d21
            color_focus: #111214
            border_size: 1.0
            border_radius: 6.0
            border_color: #1e2024
            border_color_hover: #363a42
            border_color_down: #e6e8ec
        }
        draw_text +: {
            color: #e6e8ec
            color_hover: #ffffff
            color_down: #ffffff
            text_style: collie_font{font_size: 10.5}
        }
    }

    let CollieIconBtn = CollieBtn{
        width: 40.0 height: 40.0
        align: Align{x: 0.5 y: 0.5}
        padding: Inset{top: 0 bottom: 0 left: 0 right: 0}
        draw_text +: {
            text_style: collie_font{font_size: 13.5}
        }
    }

    let ColliePrimaryBtn = CollieBtn{
        draw_bg +: {
            color: #e6e8ec
            color_hover: #ffffff
            color_down: #cfd3da
            border_color: #e6e8ec
        }
        draw_text +: {
            color: #000000
            color_hover: #000000
            color_down: #000000
        }
    }

    let CollieFilterChip = CollieBtn{
        height: 38.0
        padding: Inset{top: 0 bottom: 0 left: 13 right: 13}
        draw_bg +: {
            color: #080809
            border_color: #1e2024
            border_radius: 99.0
        }
        draw_text +: {
            text_style: collie_font{font_size: 10.5}
        }
    }

    let CollieQuickChip = CollieBtn{
        width: 35.0 height: 34.0
        padding: Inset{top: 0 bottom: 0 left: 0 right: 0}
        draw_bg +: {
            color: #080809
            border_color: #1e2024
            border_radius: 6.0
        }
        draw_text +: {
            text_style: collie_font{font_size: 13.0}
        }
    }

    let CollieToggle = CollieBtn{
        width: Fill height: Fit
        align: Align{x: 0.0 y: 0.5}
        padding: Inset{top: 7 bottom: 7 left: 9 right: 9}
        draw_bg +: {
            color: #080809
            border_size: 1.0
            border_radius: 2.0
            border_color: #2c303a
        }
        draw_text +: {
            color: #e6e8ec
            text_style: collie_font{font_size: 10.5}
        }
    }

    let CollieEkKey = CollieBtn{
        width: Fill height: 32.0
        align: Align{x: 0.5 y: 0.5}
        padding: Inset{top: 0 bottom: 0 left: 0 right: 0}
        draw_bg +: {
            color: #080809
            color_hover: #111214
            color_down: #1b1d21
            border_size: 1.0
            border_radius: 5.0
            border_color: #1e2024
        }
        draw_text +: {
            color: #e6e8ec
            text_style: collie_font{font_size: 9.5}
        }
    }

    let CollieInput = TextInputFlat{
        width: Fill height: Fit
        padding: Inset{top: 8 bottom: 8 left: 9 right: 9}
        margin: Inset{top: 0 bottom: 0 left: 0 right: 0}
        draw_bg +: {
            color: #050506
            color_hover: #0a0b0d
            color_focus: #000000
            border_size: 1.0
            border_radius: 2.0
            border_color: #363a42
            border_color_hover: #525760
            border_color_focus: #e6e8ec
        }
        draw_text +: {
            color: #e6e8ec
            color_empty: #7b8089
            text_style: collie_font{font_size: 11.0}
        }
    }

    let StatusDot = RoundedView{
        width: 7.0 height: 7.0
        draw_bg +: {
            color: #525760
            border_radius: 3.5
            border_size: 0.0
        }
    }

    let SwatchDot = RoundedView{
        width: 10.0 height: 10.0
        draw_bg +: {
            color: #363a42
            border_radius: 2.0
            border_size: 1.0
            border_color: #525760
        }
    }

    let SessionRow = View{
        visible: false
        width: Fill height: Fit
        flow: Down
        divider := CollieHairline{}
        inner := View{
            width: Fill height: Fit
            flow: Right align: Align{y: 0.5}
            padding: Inset{top: 12 bottom: 12 left: 8 right: 10}
            spacing: 10
            dot := StatusDot{
                width: 3.0 height: 22.0
                draw_bg.border_radius: 1.5
            }
            info := View{
                width: Fill height: Fit
                flow: Down spacing: 2
                open_btn := CollieBtn{
                    width: Fill height: Fit
                    align: Align{x: 0.0 y: 0.5}
                    padding: Inset{top: 1 bottom: 1 left: 0 right: 0}
                    draw_bg +: { color: #0000 color_hover: #0000 color_down: #0000 border_size: 0.0 }
                    draw_text +: { text_style: collie_font{font_size: 11.0} }
                    text: "ssh-shell [sh]"
                }
                meta := CollieMuted{
                    width: Fill
                    draw_text.text_style: collie_font{font_size: 9.5}
                    text: "~"
                }
            }
            pin_btn := CollieBtn{
                width: 38.0 height: 38.0
                padding: Inset{top: 0 bottom: 0 left: 0 right: 0}
                draw_text.text_style: collie_font{font_size: 13.0}
                text: "\u{f08d} active"
            }
        }
    }

    let PcCard = CollieCard{
        visible: false
        head := SolidView{
            width: Fill height: Fit
            flow: Right align: Align{y: 0.5}
            padding: Inset{top: 9 bottom: 9 left: 10 right: 10}
            spacing: 6
            draw_bg.color: #111214
            dot := StatusDot{}
            info := View{
                flow: Down width: Fill height: Fit spacing: 2
                name_row := View{
                    flow: Right width: Fill height: Fit align: Align{y: 0.5} spacing: 6
                    name := CollieLabel{ text: "workstation" }
                    route := CollieMuted{ text: "[direct]" }
                }
                sub := CollieMuted{
                    width: Fill
                    draw_text.text_style: collie_font{font_size: 9.5}
                    text: "user@host:22 · key"
                }
            }
            edit_btn := CollieBtn{
                width: 38.0 height: 38.0
                padding: Inset{top: 0 bottom: 0 left: 0 right: 0}
                draw_bg +: {
                    color: #0000
                    color_hover: #14171c
                    color_down: #1f232b
                    border_size: 0.0
                }
                draw_text.text_style: collie_font{font_size: 13.5}
                text: "\u{f013}"
            }
            disconnect_btn := CollieBtn{
                visible: false
                width: 36.0 height: 38.0
                padding: Inset{top: 0 bottom: 0 left: 0 right: 0}
                draw_bg +: {
                    color: #0000
                    color_hover: #2a1414
                    color_down: #3d1c1c
                    border_size: 0.0
                }
                draw_text.text_style: collie_font{font_size: 13.0}
                text: "\u{f00d}"
            }
            connect_btn := ColliePrimaryBtn{
                height: 38.0
                padding: Inset{top: 0 bottom: 0 left: 12 right: 12}
                text: "\u{f120} connect"
            }
        }
    }

    let QrRow = View{
        visible: false
        width: Fill height: Fit
        flow: Right align: Align{y: 0.5}
        spacing: 6
        edit_btn := CollieToggle{ width: Fill text: "" }
        del_btn := CollieBtn{ text: "\u{f1f8}" }
    }

    let TunnelRow = View{
        visible: false
        width: Fill height: Fit
        flow: Right align: Align{y: 0.5}
        spacing: 6
        open_btn := CollieToggle{ width: Fill text: "" }
        close_btn := CollieBtn{ text: "\u{f00d}" }
    }

    let ThemeCardRow = RoundedView{
        width: Fill height: Fit
        flow: Right align: Align{y: 0.5}
        padding: Inset{top: 4 bottom: 4 left: 6 right: 8}
        spacing: 6
        draw_bg +: {
            color: #080809
            border_size: 1.0
            border_color: #1e2024
            border_radius: 2.0
        }
        btn := CollieBtn{
            width: Fill height: Fit
            align: Align{x: 0.0 y: 0.5}
            padding: Inset{top: 5 bottom: 5 left: 4 right: 4}
            draw_bg +: { color: #0000 color_hover: #0000 color_down: #0000 border_size: 0.0 }
            draw_text +: { text_style: collie_font{font_size: 10.5} }
            text: "Pi / Ink"
        }
        sw0 := SwatchDot{}
        sw1 := SwatchDot{}
        sw2 := SwatchDot{}
    }

    let TerminalView = #(TerminalView::register_widget(vm)){
        width: Fill height: Fill
        background: DrawColor{}
        text: DrawText{
            text_style: collie_font{font_size: 10.8}
        }
    }

    let EdgeScrubber = #(EdgeScrubber::register_widget(vm)){
        width: 30.0 height: Fill
        draw_quad: DrawColor{}
        draw_text: DrawText{
            color: #7b8089
            text_style: collie_font{font_size: 7.5}
        }
    }

    let CursorJoystick = #(CursorJoystick::register_widget(vm)){
        width: 58.0 height: 32.0
        draw_quad: DrawColor{}
    }

    startup() do #(App::script_component(vm)){
        ui: Root{
            main_window := Window{
                window.inner_size: vec2(400, 800)
                pass.clear_color: #000000
                body +: {
                    keyboard_resize: true
                    root_bg := SolidView{
                        flow: Down width: Fill height: Fill
                        padding: Inset{
                            top: mod.widgets.SAFE_INSET_PAD_TOP
                            right: mod.widgets.SAFE_INSET_PAD_RIGHT
                            bottom: mod.widgets.SAFE_INSET_PAD_BOTTOM
                            left: mod.widgets.SAFE_INSET_PAD_LEFT
                        }
                        draw_bg.color: #000000

                        // =================================================
                        // PERSISTENT TOP BAR (v10: ASCII Collie Home top-left)
                        // =================================================
                        top_bar := SolidView{
                            flow: Right width: Fill height: 46.0
                            align: Align{y: 0.5}
                            padding: Inset{top: 4 bottom: 4 left: 8 right: 8}
                            spacing: 6
                            draw_bg.color: #000000

                            View{
                                width: 40.0 height: 40.0
                                flow: Overlay
                                align: Align{x: 0.5 y: 0.5}
                                collie_home := CollieBtn{
                                    width: Fill height: Fill
                                    padding: Inset{top: 0 bottom: 0 left: 0 right: 0}
                                    draw_bg +: {
                                        color: #000000
                                        border_color: #363a42
                                        border_radius: 6.0
                                    }
                                    text: ""
                                }
                                Image{
                                    width: 26.0 height: 20.0
                                    fit: ImageFit.Smallest
                                    src: crate_resource("self://resources/collie_solid.png")
                                }
                            }
                            btn_back := CollieIconBtn{ visible: false text: "\u{f060}" }
                            ctx_dot := StatusDot{ visible: false }
                            ctx_host := CollieBtn{
                                visible: false
                                height: 36.0
                                padding: Inset{top: 0 bottom: 0 left: 10 right: 10}
                                text: "host"
                            }
                            ctx_session_btn := CollieBtn{
                                visible: false
                                width: Fill height: 38.0
                                align: Align{x: 0.0 y: 0.5}
                                padding: Inset{top: 0 bottom: 0 left: 6 right: 6}
                                draw_bg +: { color: #0000 color_hover: #0000 color_down: #0000 border_size: 0.0 }
                                draw_text.text_style: collie_font{font_size: 11.0}
                                text: "ssh-shell [sh]"
                            }
                            ctx_net_badge := CollieBtn{
                                visible: false
                                width: 36.0 height: 36.0
                                padding: Inset{top: 0 bottom: 0 left: 0 right: 0}
                                draw_text.text_style: collie_font{font_size: 11.0}
                                text: "\u{f012}"
                            }
                            ctx_title := CollieLabel{
                                width: Fill
                                text: "0 up"
                                draw_text.color: #7b8089
                                draw_text.text_style: collie_font{font_size: 11.0}
                            }
                            btn_new_session := CollieIconBtn{ visible: false text: "\u{f067}" }
                            btn_tunnels := CollieIconBtn{ visible: false text: "\u{f0ac}" }
                            btn_bubble := CollieIconBtn{ visible: false text: "\u{f075}" }
                            btn_keys := CollieIconBtn{ visible: false text: "\u{f084}" }
                            btn_replies := CollieIconBtn{ visible: false text: "\u{f0e7}" }
                            btn_themes := CollieIconBtn{ text: "\u{f013}" }
                            btn_add_pc := ColliePrimaryBtn{
                                height: 40.0
                                padding: Inset{top: 0 bottom: 0 left: 12 right: 12}
                                text: "\u{f067} pc"
                            }
                            btn_disconnect := CollieIconBtn{ visible: false text: "\u{f00d}" }
                        }
                        top_divider := CollieHairline{}

                        // Subtle 1-line status strip (errors / feedback + optional Undo close)
                        status_strip := SolidView{
                            visible: false
                            width: Fill height: Fit
                            flow: Right align: Align{y: 0.5}
                            padding: Inset{top: 5 bottom: 5 left: 10 right: 10}
                            spacing: 8
                            draw_bg.color: #080809
                            status_label := CollieMuted{ width: Fill text: "" }
                            status_undo_btn := CollieBtn{
                                visible: false
                                height: 34.0
                                padding: Inset{top: 0 bottom: 0 left: 12 right: 12}
                                text: "undo"
                            }
                        }

                        // 1-tap SSH TOFU host-key verification card
                        tofu_wrap := View{
                            visible: false
                            width: Fill height: Fit
                            padding: Inset{top: 8 bottom: 4 left: 10 right: 10}
                            tofu_card := CollieCard{
                                padding: Inset{top: 10 bottom: 10 left: 10 right: 10}
                                spacing: 8
                                tofu_title := CollieLabel{
                                    width: Fill
                                    text: "\u{f084} verify ssh host key (first connect)"
                                }
                                tofu_host_label := CollieMuted{
                                    width: Fill
                                    text: "host:22 · ssh-ed25519"
                                }
                                tofu_fp_box := RoundedView{
                                    width: Fill height: Fit
                                    padding: Inset{top: 7 bottom: 7 left: 8 right: 8}
                                    draw_bg +: {
                                        color: #000000
                                        border_size: 1.0
                                        border_color: #363a42
                                        border_radius: 2.0
                                    }
                                    tofu_fp_label := CollieLabel{
                                        width: Fill
                                        draw_text.text_style: collie_font{font_size: 10.0}
                                        text: "SHA256:..."
                                    }
                                }
                                tofu_hint := CollieMuted{
                                    width: Fill
                                    text: "No credentials were sent yet. Trust this key to connect?"
                                }
                                View{
                                    flow: Right width: Fill height: Fit spacing: 8
                                    tofu_cancel := CollieBtn{ text: "\u{f00d} cancel" }
                                    tofu_trust := ColliePrimaryBtn{ width: Fill text: "\u{f00c} trust & connect" }
                                }
                            }
                        }

                        // Active Windows Browser (Pinned Sessions · Herdr Spaces · Launch Harness)
                        harness_wrap := View{
                            visible: false
                            width: Fill height: Fit
                            padding: Inset{top: 8 bottom: 4 left: 10 right: 10}
                            harness_card := CollieCard{
                                padding: Inset{top: 10 bottom: 10 left: 10 right: 10}
                                spacing: 7
                                View{
                                    flow: Right width: Fill height: Fit align: Align{y: 0.5} spacing: 6
                                    harness_title := CollieLabel{
                                        width: Fill
                                        text: "\u{f0e8} active windows & spaces"
                                    }
                                    harness_bubble_btn := CollieBtn{
                                        width: 38.0 height: 38.0
                                        padding: Inset{top: 0 bottom: 0 left: 0 right: 0}
                                        draw_text.text_style: collie_font{font_size: 13.0}
                                        text: "\u{f075}"
                                    }
                                    harness_cancel := CollieBtn{
                                        width: 38.0 height: 38.0
                                        padding: Inset{top: 0 bottom: 0 left: 0 right: 0}
                                        draw_text.text_style: collie_font{font_size: 13.0}
                                        text: "\u{f00d}"
                                    }
                                }
                                View{
                                    flow: Right width: Fill height: Fit spacing: 5
                                    browser_tab_pinned := CollieBtn{ width: Fill height: 38.0 text: "\u{f08d} pin" }
                                    browser_tab_spaces := CollieBtn{ width: Fill height: 38.0 text: "\u{f0e8} spaces" }
                                    browser_tab_tunnels := CollieBtn{ width: Fill height: 38.0 text: "\u{f0ac} port" }
                                    browser_tab_new := CollieBtn{ width: Fill height: 38.0 text: "\u{f067} new" }
                                }
                                harness_sub := CollieMuted{
                                    width: Fill
                                    text: "Tap any Herdr session or space to switch:"
                                }
                                // Herdr Spaces filter chips (shown on Spaces tab)
                                browser_space_bar := ScrollXView{
                                    visible: false
                                    width: Fill height: 44.0
                                    flow: Right align: Align{y: 0.5}
                                    spacing: 5
                                    bs_all := CollieFilterChip{ text: "all spaces" }
                                    bs_0 := CollieFilterChip{ visible: false text: "" }
                                    bs_1 := CollieFilterChip{ visible: false text: "" }
                                    bs_2 := CollieFilterChip{ visible: false text: "" }
                                    bs_3 := CollieFilterChip{ visible: false text: "" }
                                    bs_4 := CollieFilterChip{ visible: false text: "" }
                                    bs_5 := CollieFilterChip{ visible: false text: "" }
                                }
                                // Active windows / Herdr sessions list (Pinned or Spaces tab)
                                browser_windows_panel := ScrollYView{
                                    width: Fill height: 240.0
                                    flow: Down spacing: 5
                                    bw_0 := CollieToggle{ visible: false text: "" }
                                    bw_1 := CollieToggle{ visible: false text: "" }
                                    bw_2 := CollieToggle{ visible: false text: "" }
                                    bw_3 := CollieToggle{ visible: false text: "" }
                                    bw_4 := CollieToggle{ visible: false text: "" }
                                    bw_5 := CollieToggle{ visible: false text: "" }
                                    bw_6 := CollieToggle{ visible: false text: "" }
                                    bw_7 := CollieToggle{ visible: false text: "" }
                                }
                                // SSH Port Forwarding / Browser Tunnels panel (Tunnels tab)
                                browser_tunnels_panel := View{
                                    visible: false
                                    flow: Down width: Fill height: Fit spacing: 6
                                    View{
                                        flow: Right width: Fill height: Fit spacing: 6
                                        tunnel_input := CollieInput{
                                            width: Fill
                                            empty_text: "port or URL (e.g. 3000 or localhost:5173)"
                                        }
                                        tunnel_start_btn := ColliePrimaryBtn{ text: "\u{f08e} open" }
                                        tunnel_refresh_btn := CollieBtn{ text: "\u{f021}" }
                                    }
                                    tunnel_ports_bar := ScrollXView{
                                        visible: false
                                        width: Fill height: 44.0
                                        flow: Right align: Align{y: 0.5}
                                        spacing: 5
                                        tp_0 := CollieFilterChip{ visible: false text: "" }
                                        tp_1 := CollieFilterChip{ visible: false text: "" }
                                        tp_2 := CollieFilterChip{ visible: false text: "" }
                                        tp_3 := CollieFilterChip{ visible: false text: "" }
                                        tp_4 := CollieFilterChip{ visible: false text: "" }
                                        tp_5 := CollieFilterChip{ visible: false text: "" }
                                    }
                                    tun_0 := TunnelRow{}
                                    tun_1 := TunnelRow{}
                                    tun_2 := TunnelRow{}
                                    tun_3 := TunnelRow{}
                                    tun_4 := TunnelRow{}
                                    tun_5 := TunnelRow{}
                                }
                                // Launch New Harness panel (New tab) — scrollable so all harnesses are reachable
                                browser_new_panel := ScrollYView{
                                    visible: false
                                    width: Fill height: 240.0
                                    flow: Down spacing: 6
                                    harness_dir_input := CollieInput{
                                        width: Fill
                                        empty_text: "working dir (optional, e.g. ~/git/app)"
                                    }
                                    hr_0 := CollieToggle{ text: "\u{f120}  Pi Agent [pi]" }
                                    hr_1 := CollieToggle{ text: "\u{f120}  Claude Code [claude]" }
                                    hr_2 := CollieToggle{ text: "\u{f120}  Codex CLI [codex]" }
                                    hr_3 := CollieToggle{ text: "\u{f120}  OpenCode [opencode]" }
                                    hr_4 := CollieToggle{ text: "\u{f120}  Antigravity CLI [agy]" }
                                    hr_5 := CollieToggle{ text: "\u{f120}  Interactive Shell [sh]" }
                                }
                            }
                        }

                        // =================================================
                        // SCREEN 1: HOME (PC & HERDR SESSION OVERVIEW)
                        // =================================================
                        screen_home := ScrollYView{
                            visible: true
                            flow: Down width: Fill height: Fill
                            padding: Inset{top: 10 bottom: 10 left: 10 right: 10}
                            spacing: 10

                            // First-run welcome / handedness card (replayable from Settings)
                            tutorial_card := CollieCard{
                                visible: false
                                padding: Inset{top: 12 bottom: 12 left: 12 right: 12}
                                spacing: 8
                                CollieLabel{
                                    width: Fill
                                    text: "Welcome to Collie — pick your thumb edge"
                                }
                                CollieMuted{
                                    width: Fill
                                    text: "Choose which side holds the session scrubber. You can switch anytime in Settings. Tip: swipe left to close, swipe right to pin, hold a row to rename."
                                }
                                View{
                                    flow: Right width: Fill height: Fit spacing: 8
                                    tutorial_left_btn := CollieBtn{
                                        width: Fill
                                        height: 40.0
                                        text: "Left-handed (left)"
                                    }
                                    tutorial_right_btn := ColliePrimaryBtn{
                                        width: Fill
                                        height: 40.0
                                        text: "Right-handed (right)"
                                    }
                                }
                            }

                            // Empty / onboarding card when no PC configured yet
                            empty_card := CollieCard{
                                padding: Inset{top: 14 bottom: 14 left: 12 right: 12}
                                spacing: 10
                                CollieLabel{
                                    text: "\u{f233} no pc connected"
                                    draw_text.text_style: collie_font{font_size: 12.5}
                                }
                                CollieMuted{
                                    width: Fill
                                    text: "Connect over SSH (direct or jump host) to inspect Herdr sessions or open a native GPU terminal."
                                }
                                View{
                                    flow: Right width: Fill height: Fit spacing: 8
                                    home_import_json := CollieBtn{ text: "\u{f019} import json" }
                                    home_add_pc := ColliePrimaryBtn{ text: "\u{f067} add pc" }
                                }
                            }

                            // Live sessions card (shown at top when connected to a PC)
                            live_sessions_card := CollieCard{
                                visible: false
                                home_host_bar := ScrollXView{
                                    visible: false
                                    width: Fill height: 42.0
                                    flow: Right align: Align{y: 0.5}
                                    padding: Inset{top: 4 bottom: 2 left: 8 right: 8}
                                    spacing: 6
                                    hh_0 := CollieFilterChip{ visible: false text: "" }
                                    hh_1 := CollieFilterChip{ visible: false text: "" }
                                    hh_2 := CollieFilterChip{ visible: false text: "" }
                                    hh_3 := CollieFilterChip{ visible: false text: "" }
                                    hh_4 := CollieFilterChip{ visible: false text: "" }
                                    hh_5 := CollieFilterChip{ visible: false text: "" }
                                }
                                live_head := SolidView{
                                    width: Fill height: Fit
                                    flow: Right align: Align{y: 0.5}
                                    padding: Inset{top: 7 bottom: 7 left: 10 right: 10}
                                    spacing: 6
                                    draw_bg.color: #111214
                                    pc_herdr_status := CollieMuted{ width: Fill text: "plain ssh · herdr off" }
                                    pc_tunnels_btn := CollieBtn{
                                        visible: false
                                        padding: Inset{top: 3 bottom: 3 left: 7 right: 7}
                                        text: "\u{f0ac}"
                                    }
                                    pc_new_session_btn := CollieBtn{
                                        visible: false
                                        padding: Inset{top: 3 bottom: 3 left: 7 right: 7}
                                        text: "\u{f067}"
                                    }
                                }
                                home_space_bar := ScrollXView{
                                    visible: false
                                    width: Fill height: 46.0
                                    flow: Right align: Align{y: 0.5}
                                    padding: Inset{top: 4 bottom: 4 left: 8 right: 8}
                                    spacing: 6
                                    hs_pinned := CollieFilterChip{ text: "\u{f08d} pinned" }
                                    hs_all := CollieFilterChip{ text: "all" }
                                    hs_0 := CollieFilterChip{ visible: false text: "" }
                                    hs_1 := CollieFilterChip{ visible: false text: "" }
                                    hs_2 := CollieFilterChip{ visible: false text: "" }
                                    hs_3 := CollieFilterChip{ visible: false text: "" }
                                    hs_4 := CollieFilterChip{ visible: false text: "" }
                                    hs_5 := CollieFilterChip{ visible: false text: "" }
                                }
                                close_confirm_card := CollieCard{
                                    visible: false
                                    padding: Inset{top: 10 bottom: 10 left: 10 right: 10}
                                    spacing: 8
                                    close_confirm_title := CollieLabel{
                                        width: Fill
                                        text: "Close session?"
                                    }
                                    dont_ask_close_toggle := CollieToggle{
                                        text: "\u{f204}  Don't ask again"
                                    }
                                    CollieMuted{
                                        width: Fill
                                        text: "You can change this anytime in Settings."
                                    }
                                    View{
                                        flow: Right width: Fill height: Fit spacing: 6
                                        close_cancel_btn := CollieBtn{
                                            width: Fill
                                            text: "\u{f00d} cancel"
                                        }
                                        close_confirm_btn := ColliePrimaryBtn{
                                            width: Fill
                                            text: "\u{f1f8} close"
                                        }
                                    }
                                }
                                rename_session_card := CollieCard{
                                    visible: false
                                    padding: Inset{top: 10 bottom: 10 left: 10 right: 10}
                                    spacing: 8
                                    rename_session_title := CollieLabel{
                                        width: Fill
                                        text: "Rename session"
                                    }
                                    rename_session_input := CollieInput{
                                        width: Fill
                                        empty_text: "new session name…"
                                    }
                                    View{
                                        flow: Right width: Fill height: Fit spacing: 6
                                        rename_cancel_btn := CollieBtn{
                                            width: Fill
                                            text: "\u{f00d} cancel"
                                        }
                                        rename_reset_btn := CollieBtn{
                                            text: "\u{f0e2} reset"
                                        }
                                        rename_save_btn := ColliePrimaryBtn{
                                            width: Fill
                                            text: "\u{f00c} save"
                                        }
                                    }
                                }
                                sess_0 := SessionRow{}
                                sess_1 := SessionRow{}
                                sess_2 := SessionRow{}
                                sess_3 := SessionRow{}
                                sess_4 := SessionRow{}
                                sess_5 := SessionRow{}
                                sess_6 := SessionRow{}
                                sess_7 := SessionRow{}
                                sess_8 := SessionRow{}
                                sess_9 := SessionRow{}
                            }

                            // Stacked saved PC cards (all saved PCs visible at a glance)
                            pc_0 := PcCard{}
                            pc_1 := PcCard{}
                            pc_2 := PcCard{}
                            pc_3 := PcCard{}
                            pc_4 := PcCard{}
                            pc_5 := PcCard{}

                            home_footer := View{
                                visible: false
                                flow: Right width: Fill height: Fit spacing: 6
                                home_import_json_2 := CollieBtn{ text: "\u{f019} import json" }
                            }
                        }

                        // =================================================
                        // SCREEN 2: FOCUSED TERMINAL (v10 + EDGE SCRUBBER + QUICK REPLIES + TERMUX KEYS)
                        // =================================================
                        screen_terminal := View{
                            visible: false
                            flow: Down width: Fill height: Fill

                            // Scrubber floating HUD bar (appears while dragging right-edge scrubber)
                            scrub_hud := SolidView{
                                visible: false
                                width: Fill height: Fit
                                flow: Right align: Align{y: 0.5}
                                padding: Inset{top: 5 bottom: 5 left: 10 right: 10}
                                spacing: 8
                                draw_bg.color: #111214
                                scrub_hud_title := CollieLabel{ width: Fill text: "ssh-shell" }
                                scrub_hud_pct := CollieMuted{ text: "0-100%" }
                            }

                            // Pinch-to-zoom HUD strip (shows font size & terminal cols×rows)
                            zoom_hud := SolidView{
                                visible: false
                                width: Fill height: Fit
                                flow: Right align: Align{x: 0.5 y: 0.5}
                                padding: Inset{top: 3 bottom: 3 left: 10 right: 10}
                                draw_bg.color: #111214
                                zoom_hud_label := CollieMuted{ text: "10.8pt · 54x38" }
                            }

                            // Terminal canvas + right-edge proportional thumb scrubber + floating bottom pill
                            View{
                                flow: Overlay width: Fill height: Fill
                                View{
                                    flow: Right width: Fill height: Fill
                                    scrubber_left_wrap := View{
                                        visible: false
                                        width: Fit height: Fill
                                        scrubber_left := EdgeScrubber{}
                                    }
                                    terminal := TerminalView{}
                                    scrubber_wrap := View{
                                        visible: false
                                        width: Fit height: Fill
                                        scrubber := EdgeScrubber{}
                                    }
                                }
                                scroll_bottom_bar := View{
                                    visible: false
                                    width: Fill height: Fill
                                    flow: Right align: Align{x: 1.0 y: 1.0}
                                    padding: Inset{top: 0 bottom: 8 left: 0 right: 24}
                                    scroll_bottom_btn := CollieBtn{
                                        height: 38.0
                                        padding: Inset{top: 0 bottom: 0 left: 14 right: 14}
                                        text: "\u{2193} bottom"
                                    }
                                }
                                // Floating zero-shift toast pill (auto-dismisses after ~2.2s)
                                toast_bar := View{
                                    visible: false
                                    width: Fill height: Fill
                                    flow: Right align: Align{x: 0.0 y: 1.0}
                                    padding: Inset{top: 0 bottom: 8 left: 10 right: 110}
                                    toast_pill := RoundedView{
                                        width: Fit height: Fit
                                        flow: Right align: Align{y: 0.5}
                                        padding: Inset{top: 6 bottom: 6 left: 12 right: 12}
                                        spacing: 8
                                        draw_bg +: {
                                            color: #14161a
                                            border_size: 1.0
                                            border_color: #363a42
                                            border_radius: 16.0
                                        }
                                        toast_label := CollieMuted{ text: "" }
                                        toast_undo_btn := CollieBtn{
                                            visible: false
                                            height: 28.0
                                            padding: Inset{top: 0 bottom: 0 left: 10 right: 10}
                                            text: "undo"
                                        }
                                    }
                                }
                                copy_sheet := SolidView{
                                    visible: false
                                    width: Fill height: Fill
                                    flow: Down
                                    padding: Inset{top: 10 bottom: 10 left: 10 right: 10}
                                    spacing: 8
                                    draw_bg.color: #080809
                                    View{
                                        flow: Right width: Fill height: Fit align: Align{y: 0.5}
                                        spacing: 8
                                        CollieLabel{
                                            width: Fill
                                            text: "Select & copy (long-press text)"
                                        }
                                        copy_done_btn := CollieBtn{
                                            height: 36.0
                                            padding: Inset{top: 0 bottom: 0 left: 12 right: 12}
                                            text: "\u{f00d}"
                                        }
                                    }
                                    copy_text_view := CollieInput{
                                        width: Fill height: Fill
                                        is_read_only: true
                                        is_multiline: true
                                        empty_text: "No terminal output yet."
                                        draw_text.text_style: collie_font{font_size: 10.0}
                                    }
                                    View{
                                        flow: Right width: Fill height: Fit spacing: 6
                                        copy_url_btn := CollieBtn{
                                            visible: false
                                            width: Fill
                                            text: "\u{f0c1} copy link"
                                        }
                                        copy_all_btn := ColliePrimaryBtn{
                                            width: Fill
                                            text: "\u{f0c5} copy all"
                                        }
                                    }
                                }
                            }

                            CollieHairline{}

                            // Nerd Font Quick Replies bar (larger touch targets for icon-only chips)
                            quick_bar := ScrollXView{
                                width: Fill height: 42.0
                                flow: Right align: Align{y: 0.5}
                                padding: Inset{top: 4 bottom: 4 left: 5 right: 5}
                                spacing: 4
                                qr_0 := CollieQuickChip{ text: "\u{f00c} y" }
                                qr_1 := CollieQuickChip{ text: "\u{f00d} n" }
                                qr_2 := CollieQuickChip{ text: "\u{f0eb} explain" }
                                qr_3 := CollieQuickChip{ text: "\u{f0c3} tests" }
                                qr_4 := CollieQuickChip{ text: "\u{e725} diff" }
                                qr_5 := CollieQuickChip{ text: "\u{f04c} wait" }
                                qr_6 := CollieQuickChip{ text: "\u{f1f8} clean" }
                                ek_copy_btn := CollieQuickChip{ text: "\u{f0c5}" }
                                ek_img_btn := CollieQuickChip{ text: "\u{f03e}" }
                                qr_add := CollieQuickChip{ text: "\u{f067}" }
                            }

                            CollieHairline{}

                            // Compact Extra Keys Dock (1 row by default, toggle `…` for full 2-row dock)
                            termux_keys_panel := View{
                                width: Fill height: Fit
                                flow: Down
                                padding: Inset{top: 2 bottom: 2 left: 3 right: 3}
                                spacing: 2
                                View{
                                    flow: Right width: Fill height: Fit spacing: 2
                                    ek_esc := CollieEkKey{ text: "ESC" }
                                    ek_tab := CollieEkKey{ text: "TAB" }
                                    ek_ctrl := CollieEkKey{ text: "CTRL" }
                                    ek_alt := CollieEkKey{ text: "ALT" }
                                    ek_ctrl_c := CollieEkKey{ text: "^C" }
                                    ek_joystick := CursorJoystick{}
                                    ek_more_btn := CollieEkKey{ text: "…" }
                                }
                                ek_extra_wrap := View{
                                    visible: false
                                    width: Fill height: Fit
                                    flow: Down spacing: 3
                                    View{
                                        flow: Right width: Fill height: Fit spacing: 2
                                        ek_slash := CollieEkKey{ text: "/" }
                                        ek_dash := CollieEkKey{ text: "-" }
                                        ek_home := CollieEkKey{ text: "HOME" }
                                        ek_end := CollieEkKey{ text: "END" }
                                        ek_pgup := CollieEkKey{ text: "PGUP" }
                                        ek_left := CollieEkKey{ text: "◀" }
                                        ek_right := CollieEkKey{ text: "▶" }
                                        ek_pgdn := CollieEkKey{ text: "PGDN" }
                                    }
                                    View{
                                        flow: Right width: Fill height: Fit spacing: 2
                                        ek_del := CollieEkKey{ text: "DEL" }
                                        ek_bksp := CollieEkKey{ text: "BKSP" }
                                        ek_ctrl_d := CollieEkKey{ text: "^D" }
                                        ek_ctrl_z := CollieEkKey{ text: "^Z" }
                                        ek_pipe := CollieEkKey{ text: "|" }
                                        ek_tilde := CollieEkKey{ text: "~" }
                                        ek_bslash := CollieEkKey{ text: "\\" }
                                    }
                                    View{
                                        flow: Right width: Fill height: Fit spacing: 2
                                        ek_lbrack := CollieEkKey{ text: "[" }
                                        ek_rbrack := CollieEkKey{ text: "]" }
                                        ek_lbrace := CollieEkKey{ text: "{" }
                                        ek_rbrace := CollieEkKey{ text: "}" }
                                        zoom_out_btn := CollieEkKey{ visible: false text: "\u{f010}" }
                                        zoom_in_btn := CollieEkKey{ visible: false text: "\u{f00e}" }
                                    }
                                }
                            }

                            // Prompt Draft panel (shown on demand when a draft-mode Quick Reply is tapped)
                            termux_draft_panel := SolidView{
                                visible: false
                                width: Fill height: Fit
                                flow: Right align: Align{y: 0.5}
                                padding: Inset{top: 5 bottom: 5 left: 6 right: 6}
                                spacing: 6
                                draw_bg.color: #080809
                                draft_close := CollieBtn{ text: "\u{f00d}" }
                                draft_input := CollieInput{
                                    width: Fill
                                    empty_text: "prompt draft · paste/dictate → any harness…"
                                }
                                draft_send := ColliePrimaryBtn{ text: "send" }
                            }
                        }

                        // =================================================
                        // SCREEN 3: ADD / EDIT PC (Real SSH + Jump + Herdr + JSON)
                        // =================================================
                        screen_add_pc := ScrollYView{
                            visible: false
                            flow: Down width: Fill height: Fill
                            padding: Inset{top: 10 bottom: 14 left: 10 right: 10}
                            spacing: 8

                            add_card_host := CollieCard{
                                padding: Inset{top: 10 bottom: 10 left: 10 right: 10}
                                spacing: 8
                                CollieMuted{ text: "\u{f233} PC / HOST / PORT / USER" }
                                pc_name_input := CollieInput{ width: Fill empty_text: "nickname (optional, e.g. lappy)" }
                                View{
                                    flow: Right width: Fill height: Fit spacing: 6
                                    host := CollieInput{ width: Fill empty_text: "192.168.x.x or hostname" }
                                    port := CollieInput{ width: 76.0 empty_text: "22" }
                                }
                                user := CollieInput{ width: Fill empty_text: "username" }
                                use_pin := CollieToggle{ text: "\u{f204}  Pin server key manually (optional)" }
                                pin_fields := View{
                                    visible: false flow: Down width: Fill height: Fit spacing: 6
                                    CollieMuted{ text: "\u{f084} SSH SERVER PUBLIC KEY (OPTIONAL)" }
                                    host_key := CollieInput{ width: Fill empty_text: "ssh-ed25519 AAAA... (blank = TOFU)" }
                                }
                            }

                            add_card_auth := CollieCard{
                                padding: Inset{top: 10 bottom: 10 left: 10 right: 10}
                                spacing: 8
                                CollieMuted{ text: "\u{f023} AUTHENTICATION" }
                                use_key := CollieToggle{ text: "\u{f204}  Use SSH key from Key Vault" }
                                password_fields := View{
                                    flow: Down width: Fill height: Fit
                                    password := CollieInput{ width: Fill empty_text: "SSH password" is_password: true }
                                }
                                login_key_fields := View{
                                    visible: false flow: Down width: Fill height: Fit spacing: 6
                                    add_pc_key_status := CollieMuted{
                                        width: Fill
                                        text: "No keys in Key Vault yet. Create or import one in Key Vault:"
                                    }
                                    apk_0 := CollieToggle{ visible: false text: "" }
                                    apk_1 := CollieToggle{ visible: false text: "" }
                                    apk_2 := CollieToggle{ visible: false text: "" }
                                    apk_3 := CollieToggle{ visible: false text: "" }
                                    apk_4 := CollieToggle{ visible: false text: "" }
                                    apk_5 := CollieToggle{ visible: false text: "" }
                                    add_pc_open_vault := CollieBtn{ width: Fill text: "\u{f084} open key vault" }
                                }
                            }

                            add_card_route := CollieCard{
                                padding: Inset{top: 10 bottom: 10 left: 10 right: 10}
                                spacing: 8
                                CollieMuted{ text: "\u{f0e8} ROUTE & HERDR" }
                                use_jump := CollieToggle{ text: "\u{f204}  Route via SSH jump host" }
                                jump_fields := View{
                                    visible: false flow: Down width: Fill height: Fit spacing: 6
                                    View{
                                        flow: Right width: Fill height: Fit spacing: 6
                                        jump_host := CollieInput{ width: Fill empty_text: "jump hostname or IP" }
                                        jump_port := CollieInput{ width: 76.0 empty_text: "22" }
                                    }
                                    jump_user := CollieInput{ width: Fill empty_text: "jump username" }
                                    use_jump_key := CollieToggle{ text: "\u{f204}  Use SSH key from Key Vault for jump" }
                                    jump_password_fields := View{
                                        flow: Down width: Fill height: Fit
                                        jump_password := CollieInput{ width: Fill empty_text: "jump password" is_password: true }
                                    }
                                    jump_key_fields := View{
                                        visible: false flow: Down width: Fill height: Fit spacing: 6
                                        ajk_0 := CollieToggle{ visible: false text: "" }
                                        ajk_1 := CollieToggle{ visible: false text: "" }
                                        ajk_2 := CollieToggle{ visible: false text: "" }
                                        ajk_3 := CollieToggle{ visible: false text: "" }
                                        ajk_4 := CollieToggle{ visible: false text: "" }
                                        ajk_5 := CollieToggle{ visible: false text: "" }
                                        jump_open_vault := CollieBtn{ visible: false width: Fill text: "\u{f084} open key vault" }
                                    }
                                    jump_key := CollieInput{ width: Fill empty_text: "jump server key (optional — blank for TOFU)" }
                                }
                                use_herdr := CollieToggle{ text: "\u{f204}  Discover Herdr workspaces & panes" }
                                herdr_fields := View{
                                    visible: false flow: Down width: Fill height: Fit
                                    herdr_session := CollieInput{ width: Fill empty_text: "herdr session (blank = default)" }
                                }
                            }

                            View{
                                flow: Right width: Fill height: Fit spacing: 6
                                add_pc_cancel := CollieBtn{ text: "\u{f00d}" }
                                add_pc_delete := CollieBtn{ visible: false text: "\u{f1f8}" }
                                export_json := CollieBtn{ text: "\u{f0c5}" }
                                add_pc_save := CollieBtn{ text: "\u{f0c7} save" }
                                connect := ColliePrimaryBtn{ width: Fill text: "\u{f120} connect" }
                            }
                        }

                        // =================================================
                        // SCREEN 4: SSH KEY VAULT (Saved Keys first + collapsible Gen/Import)
                        // =================================================
                        screen_keys := ScrollYView{
                            visible: false
                            flow: Down width: Fill height: Fill
                            padding: Inset{top: 10 bottom: 14 left: 10 right: 10}
                            spacing: 10

                            keys_card := CollieCard{
                                padding: Inset{top: 12 bottom: 12 left: 12 right: 12}
                                spacing: 8
                                View{
                                    flow: Right width: Fill height: Fit align: Align{y: 0.5} spacing: 6
                                    keys_title := CollieLabel{ width: Fill text: "\u{f084} no key loaded" }
                                    keys_algo_label := CollieMuted{ text: "0 in vault" }
                                }
                                vk_0 := CollieToggle{ visible: false text: "" }
                                vk_1 := CollieToggle{ visible: false text: "" }
                                vk_2 := CollieToggle{ visible: false text: "" }
                                vk_3 := CollieToggle{ visible: false text: "" }
                                vk_4 := CollieToggle{ visible: false text: "" }
                                vk_5 := CollieToggle{ visible: false text: "" }
                                key_pub_box := RoundedView{
                                    width: Fill height: Fit
                                    padding: Inset{top: 8 bottom: 8 left: 8 right: 8}
                                    draw_bg +: {
                                        color: #000000
                                        border_size: 1.0
                                        border_color: #1e2024
                                        border_radius: 2.0
                                    }
                                    key_pub_label := CollieMuted{
                                        width: Fill
                                        text: "Tap + generate or + import below to add your first SSH key."
                                    }
                                }
                                View{
                                    flow: Right width: Fill height: Fit spacing: 6
                                    vault_copy_key := CollieBtn{ width: Fill text: "\u{f0c5} pubkey" }
                                    vault_copy_install := CollieBtn{ width: Fill text: "\u{f120} install cmd" }
                                    vault_clear_key := CollieBtn{ text: "\u{f1f8}" }
                                }
                            }

                            View{
                                flow: Right width: Fill height: Fit spacing: 6
                                vault_tab_gen := CollieBtn{ width: Fill text: "\u{f067} generate key" }
                                vault_tab_import := CollieBtn{ width: Fill text: "\u{f019} import key" }
                            }

                            keys_gen_card := CollieCard{
                                visible: false
                                padding: Inset{top: 12 bottom: 12 left: 12 right: 12}
                                spacing: 8
                                CollieMuted{ text: "\u{f067} GENERATE NEW SSH KEY" }
                                key_gen_name_input := CollieInput{
                                    width: Fill
                                    empty_text: "label (optional, e.g. phone-main)"
                                }
                                View{
                                    flow: Right width: Fill height: Fit spacing: 6
                                    vault_gen_key := ColliePrimaryBtn{ width: Fill text: "\u{f067} ed25519" }
                                    gen_ecdsa_256 := CollieBtn{ width: Fill text: "\u{f067} ecdsa-256" }
                                    gen_ecdsa_384 := CollieBtn{ width: Fill text: "\u{f067} ecdsa-384" }
                                }
                                View{
                                    flow: Right width: Fill height: Fit spacing: 6
                                    gen_rsa_2048 := CollieBtn{ width: Fill text: "\u{f067} rsa-2048" }
                                    gen_rsa_4096 := CollieBtn{ width: Fill text: "\u{f067} rsa-4096" }
                                }
                            }

                            keys_import_card := CollieCard{
                                visible: false
                                padding: Inset{top: 12 bottom: 12 left: 12 right: 12}
                                spacing: 8
                                CollieMuted{ text: "\u{f019} IMPORT YOUR OWN PRIVATE KEY" }
                                key_name_input := CollieInput{
                                    width: Fill
                                    empty_text: "label (optional, e.g. work-rsa)"
                                }
                                key_pass_input := CollieInput{
                                    width: Fill
                                    is_password: true
                                    empty_text: "passphrase (leave blank if unencrypted)"
                                }
                                key_pem_input := CollieInput{
                                    width: Fill height: 82.0
                                    is_multiline: true
                                    empty_text: "-----BEGIN OPENSSH PRIVATE KEY----- / PEM / PPK"
                                }
                                View{
                                    flow: Right width: Fill height: Fit spacing: 6
                                    vault_paste_key := CollieBtn{ width: Fill text: "\u{f019} paste clipboard" }
                                    vault_load_key := ColliePrimaryBtn{ width: Fill text: "\u{f084} save key" }
                                }
                                CollieMuted{
                                    width: Fill
                                    text: "Supports OpenSSH, PEM, and PuTTY .ppk (Ed25519, RSA, ECDSA). Stored locally in app-private storage (0600) and never exported in JSON."
                                }
                            }

                            keys_pq_card := CollieCard{
                                padding: Inset{top: 8 bottom: 8 left: 10 right: 10}
                                spacing: 2
                                keys_pq_title := CollieMuted{
                                    width: Fill
                                    draw_text.text_style: collie_font{font_size: 9.5}
                                    text: "\u{f023} pq hybrid kex · mlkem768x25519-sha256 · saved locally (0600)"
                                }
                            }
                        }

                        // =================================================
                        // SCREEN 5: QUICK REPLIES MANAGER (Tap row to edit/delete)
                        // =================================================
                        screen_quick := ScrollYView{
                            visible: false
                            flow: Down width: Fill height: Fill
                            padding: Inset{top: 10 bottom: 14 left: 10 right: 10}
                            spacing: 10

                            qr_card_list := CollieCard{
                                padding: Inset{top: 10 bottom: 10 left: 10 right: 10}
                                spacing: 6
                                View{
                                    flow: Right width: Fill height: Fit align: Align{y: 0.5} spacing: 6
                                    CollieMuted{ width: Fill text: "TAP A REPLY TO EDIT · 7 MAX" }
                                    qr_reset_btn := CollieBtn{
                                        padding: Inset{top: 3 bottom: 3 left: 7 right: 7}
                                        text: "\u{f021} defaults"
                                    }
                                }
                                qrow_0 := QrRow{}
                                qrow_1 := QrRow{}
                                qrow_2 := QrRow{}
                                qrow_3 := QrRow{}
                                qrow_4 := QrRow{}
                                qrow_5 := QrRow{}
                                qrow_6 := QrRow{}
                            }

                            qr_card_add := CollieCard{
                                padding: Inset{top: 10 bottom: 10 left: 10 right: 10}
                                spacing: 8
                                View{
                                    flow: Right width: Fill height: Fit align: Align{y: 0.5} spacing: 6
                                    qr_editor_title := CollieMuted{ width: Fill text: "ADD NEW QUICK REPLY" }
                                    qr_new_mode_btn := CollieBtn{
                                        visible: false
                                        padding: Inset{top: 3 bottom: 3 left: 7 right: 7}
                                        text: "\u{f067} new"
                                    }
                                }
                                View{
                                    flow: Right width: Fill height: Fit spacing: 6
                                    qr_new_icon := CollieInput{ width: 58.0 empty_text: "\u{f0e7}" }
                                    qr_new_label := CollieInput{ width: Fill empty_text: "short label (e.g. fix)" }
                                }
                                qr_new_text := CollieInput{ width: Fill empty_text: "prompt text sent to active harness" }
                                qr_new_autosend := CollieToggle{ text: "\u{f205}  Send immediately on tap" }
                                qr_save_btn := ColliePrimaryBtn{ width: Fill text: "\u{f067} save quick reply" }
                            }
                        }

                        // =================================================
                        // SCREEN 6: APPEARANCE (SYSTEM/DARK/LIGHT) & THEMES
                        // =================================================
                        screen_themes := ScrollYView{
                            visible: false
                            flow: Down width: Fill height: Fill
                            padding: Inset{top: 10 bottom: 14 left: 10 right: 10}
                            spacing: 10

                            th_card_mode := CollieCard{
                                padding: Inset{top: 10 bottom: 10 left: 10 right: 10}
                                spacing: 8
                                View{
                                    flow: Right width: Fill height: Fit
                                    CollieMuted{ width: Fill text: "APPEARANCE MODE" }
                                    theme_mode_label := CollieMuted{ text: "system (dark)" }
                                }
                                View{
                                    flow: Right width: Fill height: Fit spacing: 4
                                    mode_sys := ColliePrimaryBtn{ width: Fill text: "\u{f042} system" }
                                    mode_dark := CollieBtn{ width: Fill text: "\u{f186} dark" }
                                    mode_light := CollieBtn{ width: Fill text: "\u{f185} light" }
                                }
                            }

                            th_card_list := CollieCard{
                                padding: Inset{top: 10 bottom: 10 left: 10 right: 10}
                                spacing: 6
                                CollieMuted{ text: "THEMES (PAIRED DARK+LIGHT & DARK-ONLY)" }
                                th_pi := ThemeCardRow{ btn.text: "Pi / Ink     · dark+light" }
                                th_gruvbox := ThemeCardRow{ btn.text: "Gruvbox      · dark+light" }
                                th_catppuccin := ThemeCardRow{ btn.text: "Catppuccin   · dark+light" }
                                th_solarized := ThemeCardRow{ btn.text: "Solarized    · dark+light" }
                                th_tokyo := ThemeCardRow{ btn.text: "Tokyo Night  · dark+light" }
                                th_amber := ThemeCardRow{ btn.text: "Amber CRT    · dark only" }
                                th_swiss := ThemeCardRow{ btn.text: "Swiss        · dark only" }
                            }

                            th_card_behavior := CollieCard{
                                padding: Inset{top: 10 bottom: 10 left: 10 right: 10}
                                spacing: 8
                                CollieMuted{ text: "SETTINGS" }
                                View{
                                    flow: Right width: Fill height: Fit spacing: 6
                                    settings_keys_btn := CollieBtn{
                                        width: Fill
                                        text: "\u{f084}  Key Vault"
                                    }
                                    settings_replies_btn := CollieBtn{
                                        width: Fill
                                        text: "\u{f0e7}  Quick Replies"
                                    }
                                }
                                settings_confirm_close_toggle := CollieToggle{
                                    text: "\u{f205}  Confirm before closing sessions"
                                }
                                settings_keep_screen_on_toggle := CollieToggle{
                                    text: "\u{f204}  Keep screen on in terminal"
                                }
                                settings_left_handed_toggle := CollieToggle{
                                    text: "\u{f204}  Left-handed mode (left scrubber)"
                                }
                                settings_tutorial_btn := CollieBtn{
                                    width: Fill
                                    text: "\u{f059}  Handedness & welcome guide"
                                }
                                battery_opt_btn := CollieBtn{
                                    width: Fill
                                    text: "\u{f240}  Battery settings (Unrestricted)"
                                }
                                settings_copy_log_btn := CollieBtn{
                                    width: Fill
                                    text: "\u{f0c5}  Copy debug log"
                                }
                                CollieMuted{
                                    width: Fill
                                    text: "Swipe left to close, right to pin/unpin. Unrestricted battery helps keep background SSH & tunnels active."
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[derive(Clone)]
struct VaultKey {
    label: String,
    key: LoginKey,
}

type KeyGenSlot = Arc<Mutex<Option<Result<VaultKey, &'static str>>>>;
type ImageUploadSlot = Arc<Mutex<Option<Result<String, String>>>>;
type HerdrSpawnSlot = Arc<Mutex<Option<(HarnessInfo, String, Result<String, String>)>>>;
type PinnedEntry = (Option<usize>, usize, SessionStatus, String, String);
type IdPath = &'static [LiveId];
type PcCardIds = (IdPath, IdPath, IdPath, IdPath, IdPath, IdPath, IdPath, IdPath);
type SessionRowIds = (IdPath, IdPath, IdPath, IdPath, IdPath);

#[derive(Clone, Copy, PartialEq, Eq)]
enum ClipboardPurpose {
    ImportProfile,
    ImportPrivateKey,
}

#[derive(Clone)]
struct PendingHop {
    host: String,
    port: u16,
    username: String,
    explicit_pin: String,
    password: Option<String>,
    use_key: bool,
    key_label: Option<String>,
}

#[derive(Clone)]
struct PendingConnect {
    target: PendingHop,
    jump: Option<PendingHop>,
    herdr_session: Option<String>,
}

struct HostConnection {
    session: Session,
    pending_connect: PendingConnect,
    configured_host: String,
    configured_port: u16,
    configured_user: String,
    configured_route: String,
    configured_auth: String,
    terminals: HashMap<String, collie_terminal::Terminal>,
    active_shell_id: String,
    sent_geometries: HashMap<String, Geometry>,
    sessions: Vec<SessionItem>,
    herdr_spaces: Vec<HerdrSpaceItem>,
    herdr_summary: String,
    herdr_enabled: bool,
    attached_herdr_panes: HashSet<String>,
    herdr_seen_first_snapshot: bool,
    herdr_initial_attached: bool,
    closed_session_ids: HashSet<String>,
    active_session_idx: usize,
}

fn scoped_pin_key(host_label: &str, session_id: &str) -> String {
    format!("{}::{session_id}", host_label.trim().to_ascii_lowercase())
}

/// Merge a fresh Herdr snapshot into an existing host's session list while preserving
/// live non-Herdr SSH shells, manual pin overrides, and closed-session tombstones.
#[allow(clippy::too_many_arguments)]
fn merge_herdr_snapshot(
    host_label: &str,
    ssh_status: Status,
    herdr_enabled: bool,
    snap: collie_core::HostStateSnapshot,
    current_sessions: &[SessionItem],
    manual_pins: &BTreeMap<String, bool>,
    closed_session_ids: &HashSet<String>,
    session_aliases: &BTreeMap<String, String>,
) -> (Vec<SessionItem>, Vec<HerdrSpaceItem>, String) {
    let extra_live: Vec<SessionItem> = current_sessions
        .iter()
        .filter(|s| s.is_live_ssh && s.id != DEFAULT_SHELL_ID)
        .cloned()
        .collect();
    let (mut items, spaces, summary) =
        build_session_items(host_label, ssh_status, herdr_enabled, Some(snap));
    items.extend(extra_live);
    for item in &mut items {
        let scoped = scoped_pin_key(host_label, &item.id);
        if let Some(&pin_override) = manual_pins
            .get(&scoped)
            .or_else(|| manual_pins.get(&item.id))
        {
            item.pinned = pin_override;
            item.herdr_pinned = pin_override;
        }
        if let Some(alias) = session_aliases.get(&item.id)
            && !alias.trim().is_empty()
        {
            item.title = alias.clone();
        }
    }
    let had_fallback = items
        .iter()
        .find(|item| item.id == DEFAULT_SHELL_ID)
        .cloned();
    items.retain(|item| !closed_session_ids.contains(&item.id));
    if items.is_empty()
        && let Some(fallback) = had_fallback
    {
        items.push(fallback);
    }
    (items, spaces, summary)
}

#[derive(Script, ScriptHook)]
struct App {
    #[live]
    ui: WidgetRef,
    #[rust]
    screen: Option<Screen>,
    #[rust]
    back_stack: Vec<Screen>,
    #[rust]
    theme_id: Option<ThemeId>,
    #[rust]
    appearance: Option<AppearanceMode>,
    #[rust]
    vault_keys: Vec<VaultKey>,
    #[rust]
    active_key_idx: Option<usize>,
    #[rust]
    pending_keygen: Option<KeyGenSlot>,
    #[rust]
    pending_image_upload: Option<ImageUploadSlot>,
    #[rust]
    pending_herdr_spawn: Option<HerdrSpawnSlot>,
    #[rust]
    event_log: Arc<Mutex<VecDeque<String>>>,
    #[rust]
    trusted_hosts: HashMap<(String, u16), String>,
    #[rust]
    pending_tofu: Option<HostKeyPrompt>,
    #[rust]
    pending_connect: Option<PendingConnect>,
    #[rust]
    clipboard_request: Option<(u64, ClipboardPurpose)>,
    #[rust]
    last_ssh_result: Option<&'static str>,
    #[rust]
    quick_replies: Vec<QuickReply>,
    #[rust]
    sessions: Vec<SessionItem>,
    #[rust]
    herdr_spaces: Vec<HerdrSpaceItem>,
    #[rust]
    attached_herdr_panes: HashSet<String>,
    #[rust]
    manual_pins: BTreeMap<String, bool>,
    #[rust]
    closed_session_ids: HashSet<String>,
    #[rust]
    prev_session_statuses: HashMap<String, SessionStatus>,
    #[rust]
    herdr_seen_first_snapshot: bool,
    #[rust]
    notif_permission_checked: bool,
    #[rust]
    herdr_initial_attached: bool,
    #[rust]
    desired_session_id: Option<String>,
    #[rust]
    pending_restore_tunnels: Vec<String>,
    #[rust]
    active_session_idx: usize,
    #[rust]
    detected_harnesses: Vec<HarnessInfo>,
    #[rust]
    listening_ports: Vec<ListeningPort>,
    #[rust]
    active_tunnels: Vec<TunnelInfo>,
    #[rust]
    harness_picker_open: bool,
    #[rust]
    browser_tab: u8,
    #[rust]
    selected_space_id: Option<String>,
    #[rust]
    home_filter_pinned: bool,
    #[rust]
    next_harness_seq: usize,
    #[rust]
    zoom_hide_timer: Timer,
    #[rust]
    toast_hide_timer: std::cell::Cell<Timer>,
    #[rust]
    has_unread_error: std::cell::Cell<bool>,
    #[rust]
    herdr_enabled: bool,
    #[rust]
    herdr_summary: String,
    #[rust]
    saved_pcs: Vec<SavedPc>,
    #[rust]
    active_pc_idx: Option<usize>,
    #[rust]
    editing_pc_idx: Option<usize>,
    #[rust]
    connected_pc_idx: Option<usize>,
    #[rust]
    parked_hosts: BTreeMap<usize, HostConnection>,
    #[rust]
    storage_dir: Option<PathBuf>,
    #[rust]
    storage_loaded: bool,
    #[rust]
    system_dark: bool,
    #[rust]
    configured_host: String,
    #[rust]
    configured_port: u16,
    #[rust]
    configured_user: String,
    #[rust]
    configured_route: String,
    #[rust]
    configured_auth: String,
    #[rust]
    draft_mode: bool,
    #[rust]
    form_use_pin: bool,
    #[rust]
    form_use_key: bool,
    #[rust]
    form_use_jump: bool,
    #[rust]
    form_use_jump_key: bool,
    #[rust]
    form_use_herdr: bool,
    #[rust]
    form_qr_autosend: bool,
    #[rust]
    confirm_close_session: bool,
    #[rust]
    keep_screen_on: bool,
    #[rust]
    session_font_sizes: BTreeMap<String, f32>,
    #[rust]
    session_aliases: BTreeMap<String, String>,
    #[rust]
    session_parents: BTreeMap<String, String>,
    #[rust]
    pinned_order: Vec<String>,
    #[rust]
    collapsed_parents: Vec<String>,
    #[rust]
    seen_tutorial: bool,
    #[rust]
    left_handed: bool,
    #[rust]
    undo_close: Option<(usize, SessionItem)>,
    #[rust]
    pending_close_session_idx: Option<usize>,
    #[rust]
    pending_close_dont_ask: bool,
    #[rust]
    pending_rename_session_idx: Option<usize>,
    #[rust]
    rename_hold_timer: Timer,
    #[rust]
    swipe_session_idx: Option<usize>,
    #[rust]
    swipe_start: DVec2,
    #[rust]
    form_key_label: Option<String>,
    #[rust]
    form_jump_key_label: Option<String>,
    #[rust]
    vault_open_panel: u8,
    #[rust]
    editing_qr_idx: Option<usize>,
    #[rust]
    last_ctrl_tap: Option<std::time::Instant>,
    #[rust]
    last_alt_tap: Option<std::time::Instant>,
    #[rust]
    safe_insets: SafeAreaInsets,
    #[rust]
    keyboard_visible: bool,
    #[rust]
    ek_expanded: bool,
    #[rust]
    app_in_foreground: bool,
    #[rust]
    initialized: bool,
    #[cfg(not(target_os = "android"))]
    #[rust]
    capture_step: Option<usize>,
    #[cfg(not(target_os = "android"))]
    #[rust]
    capture_timer: Timer,
}

impl AppMain for App {
    fn script_mod(vm: &mut ScriptVm) -> ScriptValue {
        makepad_widgets::script_mod(vm);
        self::script_mod(vm)
    }

    fn handle_event(&mut self, cx: &mut Cx, event: &Event) {
        if !self.initialized {
            self.init_defaults(cx);
        }
        #[cfg(not(target_os = "android"))]
        if self.capture_timer.is_event(event).is_some() {
            self.advance_screenshot_capture(cx);
        }
        if self.zoom_hide_timer.is_event(event).is_some() {
            self.ui.view(cx, ids!(zoom_hud)).set_visible(cx, false);
        }
        if self.toast_hide_timer.get().is_event(event).is_some() {
            self.ui.view(cx, ids!(toast_bar)).set_visible(cx, false);
            self.ui.button(cx, ids!(toast_undo_btn)).set_visible(cx, false);
        }
        if self.rename_hold_timer.is_event(event).is_some()
            && self.screen == Some(Screen::Home)
            && let Some(idx) = self.swipe_session_idx.take()
            && idx < self.sessions.len()
        {
            self.open_rename_session_card(cx, idx);
        }
        if let Event::BackPressed { handled } = event
            && !handled.get()
            && self.handle_back_pressed(cx)
        {
            handled.set(true);
            return;
        }
        self.match_event(cx, event);
        self.ui.handle_event(cx, event, &mut Scope::empty());
        match event {
            Event::WindowGeomChange(ev) => {
                self.maybe_load_persisted_state(cx);
                self.sync_system_dark(cx);
                if self.safe_insets != ev.new_geom.safe_area_insets {
                    self.safe_insets = ev.new_geom.safe_area_insets;
                    self.apply_safe_insets(cx);
                }
            }
            Event::VirtualKeyboard(vk) => {
                let visible = matches!(
                    vk,
                    VirtualKeyboardEvent::WillShow { height, .. }
                        | VirtualKeyboardEvent::DidShow { height, .. }
                        if *height > 0.0
                );
                if self.keyboard_visible != visible {
                    self.keyboard_visible = visible;
                    self.apply_safe_insets(cx);
                }
            }
            Event::LiveEdit => {
                self.maybe_load_persisted_state(cx);
                self.sync_system_dark(cx);
                self.safe_insets = cx.display_context.safe_area_insets;
                self.apply_theme(cx);
                self.apply_safe_insets(cx);
                self.sync_quick_reply_widgets(cx);
                self.sync_draft_panel(cx);
                self.sync_tofu_card(cx);
                self.sync_harness_picker(cx);
                self.sync_key_vault_ui(cx);
                self.set_screen(cx, self.screen.unwrap_or(Screen::Home));
            }
            Event::Resume | Event::WindowGotFocus(_) => {
                self.app_in_foreground = true;
                if let Some(mut term) = self
                    .ui
                    .widget(cx, ids!(terminal))
                    .borrow_mut::<TerminalView>()
                {
                    if let Some(session) = term.session.as_ref()
                        && session.status() == Status::Reconnecting
                    {
                        session.recover_now();
                    }
                    if self.screen == Some(Screen::Terminal)
                        && !self.harness_picker_open
                        && !self.draft_mode
                    {
                        term.focus_for_ime(cx, false);
                    }
                }
            }
            Event::Pause | Event::WindowLostFocus(_) => {
                self.app_in_foreground = false;
            }
            Event::Signal => {
                self.poll_keygen(cx);
                self.poll_image_upload(cx);
                self.poll_herdr_spawn(cx);
                self.update_session(cx);
            }
            Event::Clipboard(clip)
                if self
                    .clipboard_request
                    .is_some_and(|(req, _)| req == clip.request) =>
            {
                let purpose = self.clipboard_request.take().map(|(_, p)| p);
                match purpose {
                    Some(ClipboardPurpose::ImportProfile) => {
                        self.import_profile(cx, clip.content.text.as_deref());
                    }
                    Some(ClipboardPurpose::ImportPrivateKey) => {
                        let pass = self.take_password(cx, ids!(key_pass_input));
                        let label = self.ui.text_input(cx, ids!(key_name_input)).text();
                        self.load_private_key(
                            cx,
                            clip.content.text.as_deref().unwrap_or_default(),
                            &pass,
                            &label,
                        );
                    }
                    None => {}
                }
            }
            Event::TouchUpdate(e) if self.screen == Some(Screen::Home) => {
                use makepad_widgets::makepad_platform::event::TouchState;
                if let Some(touch) = e.touches.first() {
                    match touch.state {
                        TouchState::Start => {
                            self.begin_session_swipe(cx, touch.abs);
                        }
                        TouchState::Move => {
                            if (touch.abs - self.swipe_start).length() > 14.0 {
                                cx.stop_timer(self.rename_hold_timer);
                            }
                        }
                        TouchState::Stop => {
                            cx.stop_timer(self.rename_hold_timer);
                            self.finish_session_swipe(cx, touch.abs);
                        }
                        _ => {}
                    }
                }
            }
            Event::MouseDown(e) if self.screen == Some(Screen::Home) => {
                self.begin_session_swipe(cx, e.abs);
            }
            Event::MouseMove(e) if self.screen == Some(Screen::Home) && self.swipe_session_idx.is_some() => {
                if (e.abs - self.swipe_start).length() > 14.0 {
                    cx.stop_timer(self.rename_hold_timer);
                }
            }
            Event::MouseUp(e) if self.screen == Some(Screen::Home) => {
                cx.stop_timer(self.rename_hold_timer);
                self.finish_session_swipe(cx, e.abs);
            }
            _ => {}
        }
    }
}

impl MatchEvent for App {
    fn handle_actions(&mut self, cx: &mut Cx, actions: &Actions) {
        for action in actions {
            if let Some(makepad_widgets::makepad_platform::file_dialogs::FileDialogAction::FileSelected {
                id,
                paths,
            }) = action.downcast_ref::<makepad_widgets::makepad_platform::file_dialogs::FileDialogAction>()
                && *id == live_id!(collie_img_upload)
            {
                if let Some(path) = paths.first() {
                    let uri = path.to_string_lossy().into_owned();
                    self.start_image_upload(cx, uri);
                }
                return;
            }
        }
        if self.ui.button(cx, ids!(status_undo_btn)).clicked(actions)
            || self.ui.button(cx, ids!(toast_undo_btn)).clicked(actions)
        {
            if let Some((orig_idx, mut item)) = self.undo_close.take() {
                self.closed_session_ids.remove(&item.id);
                if item.pinned {
                    let key = scoped_pin_key(self.active_host_label(), &item.id);
                    self.manual_pins.insert(key, true);
                } else {
                    item.pinned = false;
                }
                let insert_at = orig_idx.min(self.sessions.len());
                self.sessions.insert(insert_at, item);
                self.ui.button(cx, ids!(status_undo_btn)).set_visible(cx, false);
                self.ui.button(cx, ids!(toast_undo_btn)).set_visible(cx, false);
                self.set_status(cx, Some("Session restored."));
                self.sync_home_and_scrubber(cx);
                self.sync_top_bar(cx);
            }
            return;
        }
        if self.ui.button(cx, ids!(ek_more_btn)).clicked(actions) {
            self.ek_expanded = !self.ek_expanded;
            self.ui
                .view(cx, ids!(ek_extra_wrap))
                .set_visible(cx, self.ek_expanded);
            return;
        }
        if self.ui.button(cx, ids!(ek_copy_btn)).clicked(actions) {
            let (text, latest_link) = self
                .ui
                .widget(cx, ids!(terminal))
                .borrow::<TerminalView>()
                .map(|t| (t.visible_text(), t.latest_link()))
                .unwrap_or_default();
            if text.is_empty() {
                self.set_status(cx, Some("No terminal output to copy yet."));
            } else {
                self.ui
                    .text_input(cx, ids!(copy_text_view))
                    .set_text(cx, &text);
                self.ui
                    .button(cx, ids!(copy_url_btn))
                    .set_visible(cx, latest_link.is_some());
                self.ui.view(cx, ids!(copy_sheet)).set_visible(cx, true);
                cx.hide_text_ime();
            }
            return;
        }
        if self.ui.button(cx, ids!(copy_done_btn)).clicked(actions) {
            self.ui.view(cx, ids!(copy_sheet)).set_visible(cx, false);
            return;
        }
        if self.ui.button(cx, ids!(copy_all_btn)).clicked(actions) {
            let text = self
                .ui
                .text_input(cx, ids!(copy_text_view))
                .text();
            if !text.is_empty() {
                cx.copy_to_clipboard(&text);
                self.set_status(cx, Some("Copied terminal screen to clipboard."));
            }
            self.ui.view(cx, ids!(copy_sheet)).set_visible(cx, false);
            return;
        }
        if self.ui.button(cx, ids!(copy_url_btn)).clicked(actions) {
            let latest_link = self
                .ui
                .widget(cx, ids!(terminal))
                .borrow::<TerminalView>()
                .and_then(|t| t.latest_link());
            if let Some(url) = latest_link {
                cx.copy_to_clipboard(&url);
                self.set_status(cx, Some(&format!("Copied link: {url}")));
            }
            self.ui.view(cx, ids!(copy_sheet)).set_visible(cx, false);
            return;
        }
        if self.ui.button(cx, ids!(ek_img_btn)).clicked(actions) {
            let ready = self
                .ui
                .widget(cx, ids!(terminal))
                .borrow::<TerminalView>()
                .and_then(|term| term.session.as_ref().map(|s| s.status() == Status::Ready))
                .unwrap_or(false);
            if !ready {
                self.set_status(cx, Some("Connect to a PC before uploading an image."));
                return;
            }
            use makepad_widgets::makepad_platform::file_dialogs::FileDialog;
            let dialog = FileDialog::new()
                .set_id(live_id!(collie_img_upload))
                .set_title("Upload image to chat".into())
                .add_filter(
                    "Images".into(),
                    vec![
                        "png".into(),
                        "jpg".into(),
                        "jpeg".into(),
                        "webp".into(),
                        "gif".into(),
                        "bmp".into(),
                        "heic".into(),
                    ],
                );
            cx.open_select_file_dialog(dialog);
            self.set_status(cx, Some("Select an image to upload…"));
            return;
        }
        if self.ui.button(cx, ids!(scroll_bottom_btn)).clicked(actions) {
            if let Some(mut term) = self
                .ui
                .widget(cx, ids!(terminal))
                .borrow_mut::<TerminalView>()
            {
                term.scroll_to_bottom(cx);
            }
            self.ui.view(cx, ids!(scroll_bottom_bar)).set_visible(cx, false);
            return;
        }
        // Persistent top-bar navigation
        if self.ui.button(cx, ids!(collie_home)).clicked(actions) {
            self.go_home(cx);
            return;
        }
        if self.ui.button(cx, ids!(btn_back)).clicked(actions) {
            self.navigate_back(cx);
            return;
        }
        if self.ui.button(cx, ids!(ctx_host)).clicked(actions) {
            self.go_home(cx);
            return;
        }
        if self.ui.button(cx, ids!(ctx_session_btn)).clicked(actions) {
            if self.harness_picker_open && self.browser_tab != 2 {
                self.harness_picker_open = false;
            } else {
                self.browser_tab = if !self.herdr_spaces.is_empty() { 1 } else { 0 };
                self.harness_picker_open = true;
            }
            self.sync_harness_picker(cx);
            return;
        }
        if self.ui.button(cx, ids!(ctx_net_badge)).clicked(actions) {
            if let Some(mut term) = self
                .ui
                .widget(cx, ids!(terminal))
                .borrow_mut::<TerminalView>()
            {
                if let Some(session) = term.session.as_ref() {
                    session.recover_now();
                }
                term.focus_for_ime(cx, false);
            }
            self.set_status(cx, Some("Checking / recovering SSH connection…"));
            return;
        }
        if self.ui.button(cx, ids!(btn_bubble)).clicked(actions)
            || self.ui.button(cx, ids!(harness_bubble_btn)).clicked(actions)
        {
            self.harness_picker_open = false;
            self.sync_harness_picker(cx);
            self.trigger_android_bubble(cx);
            return;
        }
        if self.ui.button(cx, ids!(btn_tunnels)).clicked(actions)
            || self.ui.button(cx, ids!(pc_tunnels_btn)).clicked(actions)
        {
            if self.harness_picker_open && self.browser_tab == 3 {
                self.harness_picker_open = false;
            } else {
                self.browser_tab = 3;
                self.harness_picker_open = true;
                if let Some(term) = self
                    .ui
                    .widget(cx, ids!(terminal))
                    .borrow::<TerminalView>()
                    && let Some(session) = term.session.as_ref()
                {
                    session.refresh_listening_ports();
                }
            }
            self.sync_harness_picker(cx);
            return;
        }
        if self.ui.button(cx, ids!(btn_new_session)).clicked(actions)
            || self.ui.button(cx, ids!(pc_new_session_btn)).clicked(actions)
        {
            if self.harness_picker_open && self.browser_tab == 2 {
                self.harness_picker_open = false;
            } else {
                self.browser_tab = 2;
                self.harness_picker_open = true;
            }
            self.sync_harness_picker(cx);
            return;
        }
        if self.ui.button(cx, ids!(harness_cancel)).clicked(actions) {
            self.harness_picker_open = false;
            self.sync_harness_picker(cx);
            return;
        }
        for (tab_id, tab_idx) in [
            (ids!(browser_tab_pinned), 0u8),
            (ids!(browser_tab_spaces), 1u8),
            (ids!(browser_tab_tunnels), 3u8),
            (ids!(browser_tab_new), 2u8),
        ] {
            if self.ui.button(cx, tab_id).clicked(actions) {
                self.browser_tab = tab_idx;
                if tab_idx == 3
                    && let Some(term) = self
                        .ui
                        .widget(cx, ids!(terminal))
                        .borrow::<TerminalView>()
                    && let Some(session) = term.session.as_ref()
                {
                    session.refresh_listening_ports();
                }
                self.sync_harness_picker(cx);
                return;
            }
        }
        // Tunnels actions: start forward, refresh ports, tap detected port chip, open/close active tunnel
        if self.ui.button(cx, ids!(tunnel_start_btn)).clicked(actions) {
            let raw = self.ui.text_input(cx, ids!(tunnel_input)).text();
            self.start_port_tunnel(cx, &raw);
            return;
        }
        if self.ui.button(cx, ids!(tunnel_refresh_btn)).clicked(actions) {
            if let Some(term) = self
                .ui
                .widget(cx, ids!(terminal))
                .borrow::<TerminalView>()
                && let Some(session) = term.session.as_ref()
            {
                session.refresh_listening_ports();
                self.set_status(cx, Some("Scanning listening ports…"));
            }
            return;
        }
        let tp_ids: [&[LiveId]; 6] = [
            ids!(tp_0),
            ids!(tp_1),
            ids!(tp_2),
            ids!(tp_3),
            ids!(tp_4),
            ids!(tp_5),
        ];
        for (idx, tp_id) in tp_ids.iter().enumerate() {
            if self.ui.button(cx, tp_id).clicked(actions)
                && let Some(port) = self.listening_ports.get(idx).cloned()
            {
                self.start_port_tunnel(cx, &port.target());
                return;
            }
        }
        let tun_btns: [(&[LiveId], &[LiveId]); 6] = [
            (ids!(tun_0.open_btn), ids!(tun_0.close_btn)),
            (ids!(tun_1.open_btn), ids!(tun_1.close_btn)),
            (ids!(tun_2.open_btn), ids!(tun_2.close_btn)),
            (ids!(tun_3.open_btn), ids!(tun_3.close_btn)),
            (ids!(tun_4.open_btn), ids!(tun_4.close_btn)),
            (ids!(tun_5.open_btn), ids!(tun_5.close_btn)),
        ];
        for (idx, (open_id, close_id)) in tun_btns.iter().enumerate() {
            if idx >= self.active_tunnels.len() {
                continue;
            }
            if self.ui.button(cx, open_id).clicked(actions) {
                let url = self.active_tunnels[idx].local_url.clone();
                self.open_external_url(cx, &url);
                return;
            }
            if self.ui.button(cx, close_id).clicked(actions) {
                let id = self.active_tunnels[idx].id.clone();
                if let Some(term) = self
                    .ui
                    .widget(cx, ids!(terminal))
                    .borrow::<TerminalView>()
                    && let Some(session) = term.session.as_ref()
                {
                    session.close_tunnel(id);
                }
                return;
            }
        }
        if self.ui.button(cx, ids!(bs_all)).clicked(actions) {
            self.selected_space_id = None;
            self.sync_harness_picker(cx);
            self.sync_home_and_scrubber(cx);
            return;
        }
        let bs_ids: [&[LiveId]; 6] = [
            ids!(bs_0),
            ids!(bs_1),
            ids!(bs_2),
            ids!(bs_3),
            ids!(bs_4),
            ids!(bs_5),
        ];
        for (idx, bs_id) in bs_ids.iter().enumerate() {
            if self.ui.button(cx, bs_id).clicked(actions)
                && let Some(sp) = self.herdr_spaces.get(idx)
            {
                self.selected_space_id = Some(sp.workspace_id.clone());
                self.sync_harness_picker(cx);
                self.sync_home_and_scrubber(cx);
                return;
            }
        }
        let bw_ids: [&[LiveId]; 8] = [
            ids!(bw_0),
            ids!(bw_1),
            ids!(bw_2),
            ids!(bw_3),
            ids!(bw_4),
            ids!(bw_5),
            ids!(bw_6),
            ids!(bw_7),
        ];
        for (slot, bw_id) in bw_ids.iter().enumerate() {
            if self.ui.button(cx, bw_id).clicked(actions) {
                let filtered = self.browser_filtered_session_indices();
                if let Some(&real_idx) = filtered.get(slot)
                    && real_idx < self.sessions.len()
                {
                    self.active_session_idx = real_idx;
                    self.sessions[real_idx].pinned = true;
                    let sid = self.sessions[real_idx].id.clone();
                    let htid = self.sessions[real_idx].herdr_terminal_id.clone();
                    let key = scoped_pin_key(self.active_host_label(), &sid);
                    self.manual_pins.insert(key, true);
                    self.sync_active_herdr_pin(cx, htid, true);
                    self.persist_state(cx);
                    self.closed_session_ids.remove(&sid);
                    self.harness_picker_open = false;
                    self.activate_selected_shell(cx);
                    self.sync_harness_picker(cx);
                    self.sync_home_and_scrubber(cx);
                    self.sync_top_bar(cx);
                    self.set_screen(cx, Screen::Terminal);
                }
                return;
            }
        }
        // Home live session filter chips (Pinned / All / Herdr Spaces)
        if self.ui.button(cx, ids!(hs_pinned)).clicked(actions) {
            self.home_filter_pinned = true;
            self.selected_space_id = None;
            self.sync_home_and_scrubber(cx);
            return;
        }
        if self.ui.button(cx, ids!(hs_all)).clicked(actions) {
            self.home_filter_pinned = false;
            self.selected_space_id = None;
            self.sync_home_and_scrubber(cx);
            return;
        }
        let hs_ids: [&[LiveId]; 6] = [
            ids!(hs_0),
            ids!(hs_1),
            ids!(hs_2),
            ids!(hs_3),
            ids!(hs_4),
            ids!(hs_5),
        ];
        for (idx, hs_id) in hs_ids.iter().enumerate() {
            if self.ui.button(cx, hs_id).clicked(actions)
                && let Some(sp) = self.herdr_spaces.get(idx)
            {
                self.home_filter_pinned = false;
                self.selected_space_id = Some(sp.workspace_id.clone());
                self.sync_home_and_scrubber(cx);
                return;
            }
        }
        let hr_ids: [&[LiveId]; 6] = [
            ids!(hr_0),
            ids!(hr_1),
            ids!(hr_2),
            ids!(hr_3),
            ids!(hr_4),
            ids!(hr_5),
        ];
        for (idx, hr_id) in hr_ids.iter().enumerate() {
            if self.ui.button(cx, hr_id).clicked(actions) {
                self.launch_selected_harness(cx, idx);
                return;
            }
        }
        if self.ui.button(cx, ids!(zoom_out_btn)).clicked(actions) {
            if let Some(mut term) = self
                .ui
                .widget(cx, ids!(terminal))
                .borrow_mut::<TerminalView>()
            {
                term.zoom_by(cx, -1.0);
                term.focus_for_ime(cx, false);
            }
            return;
        }
        if self.ui.button(cx, ids!(zoom_in_btn)).clicked(actions) {
            if let Some(mut term) = self
                .ui
                .widget(cx, ids!(terminal))
                .borrow_mut::<TerminalView>()
            {
                term.zoom_by(cx, 1.0);
                term.focus_for_ime(cx, false);
            }
            return;
        }
        let term_uid = self.ui.widget(cx, ids!(terminal)).widget_uid();
        if let Some(action) = actions.find_widget_action(term_uid) {
            match action.cast() {
                TerminalViewAction::Zoom {
                    font_size,
                    cols,
                    rows,
                } => {
                    if let Some(item) = self.sessions.get(self.active_session_idx) {
                        self.session_font_sizes
                            .insert(item.id.clone(), font_size as f32);
                    }
                    self.ui
                        .label(cx, ids!(zoom_hud_label))
                        .set_text(cx, &format!("{font_size:.1}pt · {cols}x{rows}"));
                    self.ui.view(cx, ids!(zoom_hud)).set_visible(cx, true);
                    self.zoom_hide_timer = cx.start_timeout(1.6);
                    self.persist_state(cx);
                }
                TerminalViewAction::OpenUrl(url) => {
                    let connected = self
                        .ui
                        .widget(cx, ids!(terminal))
                        .borrow::<TerminalView>()
                        .is_some_and(|t| {
                            t.session
                                .as_ref()
                                .is_some_and(|s| s.status() == Status::Ready)
                        });
                    if connected && is_loopback_remote_url(&url) {
                        self.start_port_tunnel(cx, &url);
                    } else {
                        self.open_external_url(cx, &url);
                    }
                }
                TerminalViewAction::CursorMode(active) => {
                    if active {
                        self.ui
                            .label(cx, ids!(zoom_hud_label))
                            .set_text(cx, "cursor · drag");
                        self.ui.view(cx, ids!(zoom_hud)).set_visible(cx, true);
                    } else {
                        self.ui.view(cx, ids!(zoom_hud)).set_visible(cx, false);
                    }
                }
                TerminalViewAction::None => {}
            }
        }
        let joy_uid = self.ui.widget(cx, ids!(ek_joystick)).widget_uid();
        if let Some(action) = actions.find_widget_action(joy_uid) {
            match action.cast() {
                CursorJoystickAction::Arrow(code) => {
                    if let Some(mut term) = self
                        .ui
                        .widget(cx, ids!(terminal))
                        .borrow_mut::<TerminalView>()
                    {
                        let bytes = term.cursor_key(code).to_vec();
                        term.send_input(bytes);
                        term.reset_ime_buffer(cx);
                    }
                }
                CursorJoystickAction::End => {
                    if let Some(mut term) = self
                        .ui
                        .widget(cx, ids!(terminal))
                        .borrow_mut::<TerminalView>()
                    {
                        term.focus_for_ime(cx, false);
                    }
                }
                CursorJoystickAction::None => {}
            }
        }

        // Scrollable connected-host switcher bar at top of Home
        let hh_btns: [&[LiveId]; 6] = [
            ids!(hh_0),
            ids!(hh_1),
            ids!(hh_2),
            ids!(hh_3),
            ids!(hh_4),
            ids!(hh_5),
        ];
        let live_host_indices = self.live_host_indices();
        for (slot, btn_id) in hh_btns.iter().enumerate() {
            if let Some(&pc_idx) = live_host_indices.get(slot)
                && self.ui.button(cx, btn_id).clicked(actions)
            {
                if self.connected_pc_idx != Some(pc_idx) {
                    self.restore_parked_host(cx, pc_idx);
                }
                self.active_pc_idx = Some(pc_idx);
                self.sync_home_and_scrubber(cx);
                self.sync_top_bar(cx);
                return;
            }
        }

        // Stacked saved PC cards on Home (edit / disconnect / connect / open)
        let pc_card_btns: [(&[LiveId], &[LiveId], &[LiveId]); 6] = [
            (
                ids!(pc_0.head.edit_btn),
                ids!(pc_0.head.disconnect_btn),
                ids!(pc_0.head.connect_btn),
            ),
            (
                ids!(pc_1.head.edit_btn),
                ids!(pc_1.head.disconnect_btn),
                ids!(pc_1.head.connect_btn),
            ),
            (
                ids!(pc_2.head.edit_btn),
                ids!(pc_2.head.disconnect_btn),
                ids!(pc_2.head.connect_btn),
            ),
            (
                ids!(pc_3.head.edit_btn),
                ids!(pc_3.head.disconnect_btn),
                ids!(pc_3.head.connect_btn),
            ),
            (
                ids!(pc_4.head.edit_btn),
                ids!(pc_4.head.disconnect_btn),
                ids!(pc_4.head.connect_btn),
            ),
            (
                ids!(pc_5.head.edit_btn),
                ids!(pc_5.head.disconnect_btn),
                ids!(pc_5.head.connect_btn),
            ),
        ];
        for (idx, (edit_id, disc_id, conn_id)) in pc_card_btns.iter().enumerate() {
            if idx >= self.saved_pcs.len() {
                continue;
            }
            if self.ui.button(cx, edit_id).clicked(actions) {
                let pc = self.saved_pcs[idx].clone();
                self.active_pc_idx = Some(idx);
                self.editing_pc_idx = Some(idx);
                self.populate_form_from_pc(cx, &pc);
                self.ui.button(cx, ids!(add_pc_delete)).set_visible(cx, true);
                self.navigate_to(cx, Screen::AddPc);
                return;
            }
            if self.ui.button(cx, disc_id).clicked(actions) {
                self.disconnect_pc(cx, idx);
                return;
            }
            if self.ui.button(cx, conn_id).clicked(actions) {
                self.connect_or_open_saved_pc(cx, idx);
                return;
            }
        }

        if self.ui.button(cx, ids!(btn_themes)).clicked(actions) {
            self.has_unread_error.set(false);
            let pal = self.current_palette();
            let mut w = self.ui.widget(cx, ids!(btn_themes));
            script_apply_eval!(cx, w, {
                draw_bg +: { color: #(pal.surface), border_color: #(pal.border) }
                draw_text +: { color: #(pal.text), color_hover: #(pal.text), color_down: #(pal.text) }
            });
            self.navigate_to(cx, Screen::Themes);
            return;
        }
        if self.ui.button(cx, ids!(btn_replies)).clicked(actions) {
            self.editing_qr_idx = None;
            self.sync_quick_reply_widgets(cx);
            self.navigate_to(cx, Screen::QuickReplies);
            return;
        }
        if self.ui.button(cx, ids!(btn_keys)).clicked(actions) {
            if self.vault_keys.is_empty() && self.vault_open_panel == 0 {
                self.vault_open_panel = 1;
            }
            self.sync_key_vault_ui(cx);
            self.navigate_to(cx, Screen::Keys);
            return;
        }
        if self.ui.button(cx, ids!(btn_add_pc)).clicked(actions)
            || self.ui.button(cx, ids!(home_add_pc)).clicked(actions)
        {
            self.editing_pc_idx = None;
            self.clear_pc_form(cx);
            self.ui.button(cx, ids!(add_pc_delete)).set_visible(cx, false);
            self.navigate_to(cx, Screen::AddPc);
            return;
        }
        if self.ui.button(cx, ids!(add_pc_save)).clicked(actions) {
            match self.pc_from_form(cx) {
                Ok(pc) => {
                    let name = pc.display_name().to_owned();
                    let idx = self.upsert_pc(pc, self.editing_pc_idx);
                    self.active_pc_idx = Some(idx);
                    self.editing_pc_idx = Some(idx);
                    self.sync_configured_from_active_pc();
                    self.persist_state(cx);
                    self.sync_home_and_scrubber(cx);
                    self.go_home(cx);
                    self.set_status(cx, Some(&format!("Saved PC '{name}'.")));
                }
                Err(err) => self.set_status(cx, Some(err)),
            }
            return;
        }
        if self.ui.button(cx, ids!(add_pc_delete)).clicked(actions) {
            if let Some(idx) = self.editing_pc_idx.take()
                && idx < self.saved_pcs.len()
            {
                let removed = self.saved_pcs.remove(idx);
                if self.connected_pc_idx == Some(idx) {
                    if let Some(mut term) = self
                        .ui
                        .widget(cx, ids!(terminal))
                        .borrow_mut::<TerminalView>()
                    {
                        term.session.take();
                        term.background.redraw(cx);
                    }
                    self.connected_pc_idx = None;
                    self.pending_connect = None;
                    self.sessions.clear();
                    self.active_session_idx = 0;
                } else if let Some(c) = self.connected_pc_idx
                    && c > idx
                {
                    self.connected_pc_idx = Some(c - 1);
                }
                // Re-index parked multi-host sessions after removing `idx`.
                let mut remapped = BTreeMap::new();
                for (k, v) in std::mem::take(&mut self.parked_hosts) {
                    if k < idx {
                        remapped.insert(k, v);
                    } else if k > idx {
                        remapped.insert(k - 1, v);
                    }
                }
                self.parked_hosts = remapped;
                if self.connected_pc_idx.is_none() && self.parked_hosts.is_empty() {
                    android_bubbles::set_keep_alive(false);
                }
                self.active_pc_idx = if self.saved_pcs.is_empty() {
                    None
                } else {
                    Some(idx.min(self.saved_pcs.len() - 1))
                };
                if let Some(next_idx) = self.active_pc_idx {
                    let pc = self.saved_pcs[next_idx].clone();
                    self.populate_form_from_pc(cx, &pc);
                } else {
                    self.clear_pc_form(cx);
                }
                self.sync_configured_from_active_pc();
                self.persist_state(cx);
                self.sync_home_and_scrubber(cx);
                self.go_home(cx);
                self.set_status(cx, Some(&format!("Deleted PC '{}'.", removed.display_name())));
            }
            return;
        }
        if self.ui.button(cx, ids!(add_pc_cancel)).clicked(actions) {
            self.navigate_back(cx);
            return;
        }

        // JSON Import / Export
        if self.ui.button(cx, ids!(home_import_json)).clicked(actions)
            || self.ui.button(cx, ids!(home_import_json_2)).clicked(actions)
        {
            self.request_clipboard(cx, ClipboardPurpose::ImportProfile);
            return;
        }
        if self.ui.button(cx, ids!(export_json)).clicked(actions) {
            self.export_profile(cx);
            return;
        }

        // Add PC inline Vault key pickers (Target & Jump) + Jump to Key Vault
        if self.ui.button(cx, ids!(add_pc_open_vault)).clicked(actions)
            || self.ui.button(cx, ids!(jump_open_vault)).clicked(actions)
        {
            if self.vault_keys.is_empty() {
                self.vault_open_panel = 1;
            }
            self.sync_key_vault_ui(cx);
            self.navigate_to(cx, Screen::Keys);
            return;
        }
        let apk_ids: [&[LiveId]; 6] = [
            ids!(apk_0),
            ids!(apk_1),
            ids!(apk_2),
            ids!(apk_3),
            ids!(apk_4),
            ids!(apk_5),
        ];
        for (idx, apk_id) in apk_ids.iter().enumerate() {
            if self.ui.button(cx, apk_id).clicked(actions) && idx < self.vault_keys.len() {
                self.form_key_label = Some(self.vault_keys[idx].label.clone());
                self.sync_key_vault_ui(cx);
                return;
            }
        }
        let ajk_ids: [&[LiveId]; 6] = [
            ids!(ajk_0),
            ids!(ajk_1),
            ids!(ajk_2),
            ids!(ajk_3),
            ids!(ajk_4),
            ids!(ajk_5),
        ];
        for (idx, ajk_id) in ajk_ids.iter().enumerate() {
            if self.ui.button(cx, ajk_id).clicked(actions) && idx < self.vault_keys.len() {
                self.form_jump_key_label = Some(self.vault_keys[idx].label.clone());
                self.sync_key_vault_ui(cx);
                return;
            }
        }

        // Key Vault actions (tabs, copy pub/install, paste, load, remove, generate)
        if self.ui.button(cx, ids!(vault_tab_gen)).clicked(actions) {
            self.vault_open_panel = if self.vault_open_panel == 1 { 0 } else { 1 };
            self.sync_key_vault_ui(cx);
            return;
        }
        if self.ui.button(cx, ids!(vault_tab_import)).clicked(actions) {
            self.vault_open_panel = if self.vault_open_panel == 2 { 0 } else { 2 };
            self.sync_key_vault_ui(cx);
            return;
        }
        if self.ui.button(cx, ids!(vault_paste_key)).clicked(actions) {
            self.request_clipboard(cx, ClipboardPurpose::ImportPrivateKey);
            return;
        }
        if self.ui.button(cx, ids!(vault_load_key)).clicked(actions) {
            let pem = self.take_password(cx, ids!(key_pem_input));
            let pass = self.take_password(cx, ids!(key_pass_input));
            let label = self.ui.text_input(cx, ids!(key_name_input)).text();
            self.load_private_key(cx, &pem, &pass, &label);
            return;
        }
        if self.ui.button(cx, ids!(vault_clear_key)).clicked(actions) {
            if let Some(idx) = self.active_key_idx
                && idx < self.vault_keys.len()
            {
                let removed = self.vault_keys.remove(idx);
                self.active_key_idx = if self.vault_keys.is_empty() {
                    None
                } else {
                    Some(idx.min(self.vault_keys.len() - 1))
                };
                if self.form_key_label.as_deref() == Some(removed.label.as_str()) {
                    self.form_key_label = self.active_vault_key().map(|k| k.label.clone());
                }
                if self.form_jump_key_label.as_deref() == Some(removed.label.as_str()) {
                    self.form_jump_key_label = self.active_vault_key().map(|k| k.label.clone());
                }
                self.sync_key_vault_ui(cx);
                self.persist_state(cx);
                self.set_status(cx, Some(&format!("Removed '{}' from vault.", removed.label)));
            }
            return;
        }
        if self.ui.button(cx, ids!(vault_copy_key)).clicked(actions) {
            self.copy_active_public_key(cx);
            return;
        }
        if self.ui.button(cx, ids!(vault_copy_install)).clicked(actions) {
            self.copy_active_install_cmd(cx);
            return;
        }

        // Select key from multi-key vault list
        let vk_ids: [&[LiveId]; 6] = [
            ids!(vk_0),
            ids!(vk_1),
            ids!(vk_2),
            ids!(vk_3),
            ids!(vk_4),
            ids!(vk_5),
        ];
        for (idx, vk_id) in vk_ids.iter().enumerate() {
            if self.ui.button(cx, vk_id).clicked(actions) && idx < self.vault_keys.len() {
                self.active_key_idx = Some(idx);
                self.sync_key_vault_ui(cx);
                self.persist_state(cx);
                let label = self.vault_keys[idx].label.clone();
                self.set_status(cx, Some(&format!("Selected key '{label}'.")));
                return;
            }
        }

        // Generate keys across all OpenSSH-supported algorithms (non-blocking for RSA)
        for (btn_id, algo) in [
            (ids!(vault_gen_key), KeyAlgorithm::Ed25519),
            (ids!(gen_ecdsa_256), KeyAlgorithm::EcdsaP256),
            (ids!(gen_ecdsa_384), KeyAlgorithm::EcdsaP384),
            (ids!(gen_rsa_2048), KeyAlgorithm::Rsa2048),
            (ids!(gen_rsa_4096), KeyAlgorithm::Rsa4096),
        ] {
            if self.ui.button(cx, btn_id).clicked(actions) {
                self.start_key_generation(cx, algo);
                return;
            }
        }

        // 1-tap TOFU host key verification actions
        if self.ui.button(cx, ids!(tofu_trust)).clicked(actions) {
            if let Some(prompt) = self.pending_tofu.take() {
                let openssh = prompt.openssh_line();
                self.trusted_hosts
                    .insert((prompt.host.clone(), prompt.port), openssh.clone());
                self.persist_state(cx);
                if let Some(pending) = &self.pending_connect {
                    if pending.target.host.trim() == prompt.host && pending.target.port == prompt.port
                    {
                        self.ui.text_input(cx, ids!(host_key)).set_text(cx, &openssh);
                    } else if let Some(j) = &pending.jump
                        && j.host.trim() == prompt.host
                        && j.port == prompt.port
                    {
                        self.ui.text_input(cx, ids!(jump_key)).set_text(cx, &openssh);
                    }
                }
                self.sync_tofu_card(cx);
                if let Some(pending) = self.pending_connect.clone() {
                    self.connect_with_pending(cx, pending);
                }
            }
            return;
        }
        if self.ui.button(cx, ids!(tofu_cancel)).clicked(actions) {
            self.pending_tofu = None;
            self.pending_connect = None;
            self.sync_tofu_card(cx);
            self.last_ssh_result = Some("Host key verification canceled");
            self.set_status(cx, Some("Host key verification canceled."));
            return;
        }

        // Auth / Pin / Jump / Herdr toggles in Add PC
        if self.ui.button(cx, ids!(use_pin)).clicked(actions) {
            self.form_use_pin = !self.form_use_pin;
            self.sync_form_toggles(cx);
            self.ui
                .view(cx, ids!(pin_fields))
                .set_visible(cx, self.form_use_pin);
        }
        if self.ui.button(cx, ids!(use_key)).clicked(actions) {
            self.form_use_key = !self.form_use_key;
            self.sync_form_toggles(cx);
            self.show_auth_fields(cx, self.form_use_key);
            self.sync_key_vault_ui(cx);
        }
        if self.ui.button(cx, ids!(use_jump)).clicked(actions) {
            self.form_use_jump = !self.form_use_jump;
            self.sync_form_toggles(cx);
            self.ui
                .view(cx, ids!(jump_fields))
                .set_visible(cx, self.form_use_jump);
        }
        if self.ui.button(cx, ids!(use_jump_key)).clicked(actions) {
            self.form_use_jump_key = !self.form_use_jump_key;
            self.sync_form_toggles(cx);
            self.ui
                .view(cx, ids!(jump_password_fields))
                .set_visible(cx, !self.form_use_jump_key);
            self.ui
                .view(cx, ids!(jump_key_fields))
                .set_visible(cx, self.form_use_jump_key);
            self.sync_key_vault_ui(cx);
        }
        if self.ui.button(cx, ids!(use_herdr)).clicked(actions) {
            self.form_use_herdr = !self.form_use_herdr;
            self.sync_form_toggles(cx);
            self.ui
                .view(cx, ids!(herdr_fields))
                .set_visible(cx, self.form_use_herdr);
        }
        if self.ui.button(cx, ids!(qr_new_autosend)).clicked(actions) {
            self.form_qr_autosend = !self.form_qr_autosend;
            self.sync_form_toggles(cx);
        }

        // Themes screen actions
        for (btn_id, mode) in [
            (ids!(mode_sys), AppearanceMode::System),
            (ids!(mode_dark), AppearanceMode::Dark),
            (ids!(mode_light), AppearanceMode::Light),
        ] {
            if self.ui.button(cx, btn_id).clicked(actions) {
                self.appearance = Some(mode);
                self.apply_theme(cx);
                self.persist_state(cx);
                return;
            }
        }
        for (row_id, tid) in [
            (ids!(th_pi.btn), ThemeId::Pi),
            (ids!(th_gruvbox.btn), ThemeId::Gruvbox),
            (ids!(th_catppuccin.btn), ThemeId::Catppuccin),
            (ids!(th_solarized.btn), ThemeId::Solarized),
            (ids!(th_tokyo.btn), ThemeId::Tokyo),
            (ids!(th_amber.btn), ThemeId::Amber),
            (ids!(th_swiss.btn), ThemeId::Swiss),
        ] {
            if self.ui.button(cx, row_id).clicked(actions) {
                self.theme_id = Some(tid);
                self.apply_theme(cx);
                self.persist_state(cx);
                return;
            }
        }

        // Quick replies manager actions (add, edit slot, delete slot, reset defaults)
        if self.ui.button(cx, ids!(qr_add)).clicked(actions) {
            self.editing_qr_idx = None;
            self.sync_quick_reply_widgets(cx);
            self.navigate_to(cx, Screen::QuickReplies);
            return;
        }
        if self.ui.button(cx, ids!(qr_new_mode_btn)).clicked(actions) {
            self.editing_qr_idx = None;
            self.ui.text_input(cx, ids!(qr_new_icon)).set_text(cx, "");
            self.ui.text_input(cx, ids!(qr_new_label)).set_text(cx, "");
            self.ui.text_input(cx, ids!(qr_new_text)).set_text(cx, "");
            self.form_qr_autosend = true;
            self.sync_form_toggles(cx);
            self.sync_quick_reply_widgets(cx);
            return;
        }
        if self.ui.button(cx, ids!(qr_reset_btn)).clicked(actions) {
            self.quick_replies = default_quick_replies();
            self.editing_qr_idx = None;
            self.sync_quick_reply_widgets(cx);
            self.sync_top_bar(cx);
            self.persist_state(cx);
            self.set_status(cx, Some("Restored default quick replies."));
            return;
        }
        let qrow_btns: [(&[LiveId], &[LiveId]); 7] = [
            (ids!(qrow_0.edit_btn), ids!(qrow_0.del_btn)),
            (ids!(qrow_1.edit_btn), ids!(qrow_1.del_btn)),
            (ids!(qrow_2.edit_btn), ids!(qrow_2.del_btn)),
            (ids!(qrow_3.edit_btn), ids!(qrow_3.del_btn)),
            (ids!(qrow_4.edit_btn), ids!(qrow_4.del_btn)),
            (ids!(qrow_5.edit_btn), ids!(qrow_5.del_btn)),
            (ids!(qrow_6.edit_btn), ids!(qrow_6.del_btn)),
        ];
        for (idx, (edit_id, del_id)) in qrow_btns.iter().enumerate() {
            if idx >= self.quick_replies.len() {
                continue;
            }
            if self.ui.button(cx, edit_id).clicked(actions) {
                let qr = self.quick_replies[idx].clone();
                self.editing_qr_idx = Some(idx);
                self.ui.text_input(cx, ids!(qr_new_icon)).set_text(cx, &qr.icon);
                self.ui.text_input(cx, ids!(qr_new_label)).set_text(cx, &qr.label);
                self.ui.text_input(cx, ids!(qr_new_text)).set_text(cx, &qr.text);
                self.form_qr_autosend = qr.auto_send;
                self.sync_form_toggles(cx);
                self.sync_quick_reply_widgets(cx);
                return;
            }
            if self.ui.button(cx, del_id).clicked(actions) {
                let removed = self.quick_replies.remove(idx);
                if self.editing_qr_idx == Some(idx) {
                    self.editing_qr_idx = None;
                } else if let Some(e) = self.editing_qr_idx
                    && e > idx
                {
                    self.editing_qr_idx = Some(e - 1);
                }
                self.sync_quick_reply_widgets(cx);
                self.sync_top_bar(cx);
                self.persist_state(cx);
                self.set_status(cx, Some(&format!("Deleted quick reply '{}'.", removed.chip_text())));
                return;
            }
        }
        if self.ui.button(cx, ids!(qr_save_btn)).clicked(actions) {
            self.save_quick_reply(cx);
            return;
        }

        // Session row clicks on Home (mapped through Pinned / Space filter)
        let row_ids: [(&[LiveId], &[LiveId]); 10] = [
            (ids!(sess_0.inner.info.open_btn), ids!(sess_0.inner.pin_btn)),
            (ids!(sess_1.inner.info.open_btn), ids!(sess_1.inner.pin_btn)),
            (ids!(sess_2.inner.info.open_btn), ids!(sess_2.inner.pin_btn)),
            (ids!(sess_3.inner.info.open_btn), ids!(sess_3.inner.pin_btn)),
            (ids!(sess_4.inner.info.open_btn), ids!(sess_4.inner.pin_btn)),
            (ids!(sess_5.inner.info.open_btn), ids!(sess_5.inner.pin_btn)),
            (ids!(sess_6.inner.info.open_btn), ids!(sess_6.inner.pin_btn)),
            (ids!(sess_7.inner.info.open_btn), ids!(sess_7.inner.pin_btn)),
            (ids!(sess_8.inner.info.open_btn), ids!(sess_8.inner.pin_btn)),
            (ids!(sess_9.inner.info.open_btn), ids!(sess_9.inner.pin_btn)),
        ];
        for (slot, (open_id, pin_id)) in row_ids.iter().enumerate() {
            if self.ui.button(cx, open_id).clicked(actions) {
                let filtered = self.home_filtered_session_indices();
                if let Some(&idx) = filtered.get(slot)
                    && idx < self.sessions.len()
                {
                    self.open_session_at(cx, idx);
                }
                return;
            }
            if self.ui.button(cx, pin_id).clicked(actions) {
                let filtered = self.home_filtered_session_indices();
                if let Some(&idx) = filtered.get(slot)
                    && idx < self.sessions.len()
                {
                    let pinned_count = self.sessions.iter().filter(|s| s.pinned).count();
                    if !(self.sessions[idx].pinned && pinned_count <= 1) {
                        self.sessions[idx].pinned = !self.sessions[idx].pinned;
                        let sid = self.sessions[idx].id.clone();
                        let htid = self.sessions[idx].herdr_terminal_id.clone();
                        let val = self.sessions[idx].pinned;
                        let key = scoped_pin_key(self.active_host_label(), &sid);
                        self.manual_pins.insert(key, val);
                        self.sync_active_herdr_pin(cx, htid, val);
                        self.persist_state(cx);
                        self.sync_home_and_scrubber(cx);
                    }
                }
                return;
            }
        }

        // Rename session card (triggered by long-press on a session row on Home)
        if self.ui.button(cx, ids!(rename_cancel_btn)).clicked(actions) {
            self.pending_rename_session_idx = None;
            self.ui.view(cx, ids!(rename_session_card)).set_visible(cx, false);
            cx.hide_text_ime();
            return;
        }
        if self.ui.button(cx, ids!(rename_reset_btn)).clicked(actions) {
            if let Some(idx) = self.pending_rename_session_idx.take()
                && let Some(item) = self.sessions.get(idx)
            {
                let sid = item.id.clone();
                self.session_aliases.remove(&sid);
                self.persist_state(cx);
                if let Some(term) = self.ui.widget(cx, ids!(terminal)).borrow::<TerminalView>()
                    && let Some(session) = term.session.as_ref()
                {
                    session.recover_now();
                }
                self.set_status(cx, Some("Cleared custom session name."));
            }
            self.ui.view(cx, ids!(rename_session_card)).set_visible(cx, false);
            cx.hide_text_ime();
            self.sync_home_and_scrubber(cx);
            self.sync_top_bar(cx);
            return;
        }
        if self.ui.button(cx, ids!(rename_save_btn)).clicked(actions) {
            if let Some(idx) = self.pending_rename_session_idx.take()
                && let Some(item) = self.sessions.get_mut(idx)
            {
                let raw = self.ui.text_input(cx, ids!(rename_session_input)).text();
                let new_name = raw.trim().to_owned();
                if !new_name.is_empty() {
                    let sid = item.id.clone();
                    item.title = new_name.clone();
                    self.session_aliases.insert(sid, new_name.clone());
                    self.persist_state(cx);
                    self.set_status(cx, Some(&format!("Renamed session to \"{new_name}\".")));
                }
            }
            self.ui.view(cx, ids!(rename_session_card)).set_visible(cx, false);
            cx.hide_text_ime();
            self.sync_home_and_scrubber(cx);
            self.sync_top_bar(cx);
            return;
        }

        // Swipe-to-close confirmation & Settings toggle
        if self.ui.button(cx, ids!(dont_ask_close_toggle)).clicked(actions) {
            self.pending_close_dont_ask = !self.pending_close_dont_ask;
            self.sync_close_confirm_card(cx);
            return;
        }
        if self.ui.button(cx, ids!(close_cancel_btn)).clicked(actions) {
            self.pending_close_session_idx = None;
            self.pending_close_dont_ask = false;
            self.sync_close_confirm_card(cx);
            return;
        }
        if self.ui.button(cx, ids!(close_confirm_btn)).clicked(actions) {
            if let Some(idx) = self.pending_close_session_idx.take() {
                if self.pending_close_dont_ask {
                    self.confirm_close_session = false;
                    self.persist_state(cx);
                    self.sync_settings_toggles(cx);
                }
                self.pending_close_dont_ask = false;
                self.sync_close_confirm_card(cx);
                self.close_session_at(cx, idx);
            }
            return;
        }
        if self
            .ui
            .button(cx, ids!(settings_confirm_close_toggle))
            .clicked(actions)
        {
            self.confirm_close_session = !self.confirm_close_session;
            self.persist_state(cx);
            self.sync_settings_toggles(cx);
            return;
        }
        if self.ui.button(cx, ids!(settings_keys_btn)).clicked(actions) {
            self.sync_key_vault_ui(cx);
            self.navigate_to(cx, Screen::Keys);
            return;
        }
        if self.ui.button(cx, ids!(settings_replies_btn)).clicked(actions) {
            self.editing_qr_idx = None;
            self.sync_quick_reply_widgets(cx);
            self.navigate_to(cx, Screen::QuickReplies);
            return;
        }
        if self
            .ui
            .button(cx, ids!(settings_keep_screen_on_toggle))
            .clicked(actions)
        {
            self.keep_screen_on = !self.keep_screen_on;
            self.persist_state(cx);
            self.sync_settings_toggles(cx);
            return;
        }
        if self.ui.button(cx, ids!(settings_copy_log_btn)).clicked(actions) {
            let lines: Vec<String> = self
                .event_log
                .lock()
                .map(|q| q.iter().cloned().collect())
                .unwrap_or_default();
            let header = format!(
                "Collie debug log · host={} · connected={} · sessions={} · parked={}",
                if self.configured_host.is_empty() {
                    "none"
                } else {
                    self.configured_host.as_str()
                },
                self.live_host_indices().len(),
                self.sessions.len(),
                self.parked_hosts.len()
            );
            let payload = if lines.is_empty() {
                format!("{header}\n(no events recorded yet)")
            } else {
                format!("{header}\n{}", lines.join("\n"))
            };
            cx.copy_to_clipboard(&payload);
            self.set_status(
                cx,
                Some(&format!("Copied {} log lines to clipboard.", lines.len())),
            );
            return;
        }
        if self.ui.button(cx, ids!(battery_opt_btn)).clicked(actions) {
            match android_bubbles::open_battery_settings() {
                Ok(()) => self.set_status(cx, Some("Opening battery settings…")),
                Err(_) => self.set_status(
                    cx,
                    Some("Battery optimization settings are only available on Android."),
                ),
            }
            return;
        }

        // First-run welcome / handedness card actions
        if self.ui.button(cx, ids!(tutorial_left_btn)).clicked(actions) {
            self.left_handed = true;
            self.seen_tutorial = true;
            self.ui.view(cx, ids!(tutorial_card)).set_visible(cx, false);
            self.persist_state(cx);
            self.sync_settings_toggles(cx);
            self.sync_home_and_scrubber(cx);
            self.set_status(cx, Some("Left-handed mode enabled (scrubber on left)."));
            return;
        }
        if self.ui.button(cx, ids!(tutorial_right_btn)).clicked(actions) {
            self.left_handed = false;
            self.seen_tutorial = true;
            self.ui.view(cx, ids!(tutorial_card)).set_visible(cx, false);
            self.persist_state(cx);
            self.sync_settings_toggles(cx);
            self.sync_home_and_scrubber(cx);
            self.set_status(cx, Some("Right-handed mode enabled (scrubber on right)."));
            return;
        }
        if self
            .ui
            .button(cx, ids!(settings_left_handed_toggle))
            .clicked(actions)
        {
            self.left_handed = !self.left_handed;
            self.persist_state(cx);
            self.sync_settings_toggles(cx);
            self.sync_home_and_scrubber(cx);
            self.set_status(
                cx,
                Some(if self.left_handed {
                    "Left-handed mode enabled (scrubber on left)."
                } else {
                    "Right-handed mode enabled (scrubber on right)."
                }),
            );
            return;
        }
        if self
            .ui
            .button(cx, ids!(settings_tutorial_btn))
            .clicked(actions)
        {
            self.seen_tutorial = false;
            self.ui.view(cx, ids!(tutorial_card)).set_visible(cx, true);
            self.go_home(cx);
            return;
        }

        // Edge Scrubber interaction (active on whichever side matches `left_handed`)
        let scrubber_uid = self.ui.widget(cx, ids!(scrubber)).widget_uid();
        let scrubber_left_uid = self.ui.widget(cx, ids!(scrubber_left)).widget_uid();
        if let Some(action) = actions
            .find_widget_action(scrubber_uid)
            .or_else(|| actions.find_widget_action(scrubber_left_uid))
        {
            match action.cast() {
                EdgeScrubberAction::Scrub {
                    index,
                    pct_start,
                    pct_end,
                } => {
                    let entries = self.all_pinned_entries();
                    if let Some((target_pc_idx, real_idx, status, host_label, title)) =
                        entries.get(index).cloned()
                    {
                        if target_pc_idx != self.connected_pc_idx
                            && let Some(pc_idx) = target_pc_idx
                        {
                            self.restore_parked_host(cx, pc_idx);
                        }
                        if real_idx < self.sessions.len() {
                            self.active_session_idx = real_idx;
                            self.activate_selected_shell(cx);
                        }
                        self.ui.label(cx, ids!(scrub_hud_title)).set_text(
                            cx,
                            &format!("{host_label} · {title} · {}", status.label()),
                        );
                        self.ui
                            .label(cx, ids!(scrub_hud_pct))
                            .set_text(cx, &format!("{pct_start}-{pct_end}%"));
                        self.ui.view(cx, ids!(scrub_hud)).set_visible(cx, true);
                        self.sync_top_bar(cx);
                        self.sync_home_and_scrubber(cx);
                    }
                }
                EdgeScrubberAction::Reorder { from, to } => {
                    let mut pinned_indices: Vec<usize> = self
                        .sessions
                        .iter()
                        .enumerate()
                        .filter_map(|(i, s)| s.pinned.then_some(i))
                        .collect();
                    if from < pinned_indices.len() && to < pinned_indices.len() && from != to {
                        let moved_id = self.sessions[pinned_indices[from]].id.clone();
                        let mut ordered_ids: Vec<String> = pinned_indices
                            .iter()
                            .map(|&i| self.sessions[i].id.clone())
                            .collect();
                        let id = ordered_ids.remove(from);
                        ordered_ids.insert(to, id);
                        self.pinned_order = ordered_ids.clone();
                        let pos_map: HashMap<&str, usize> = ordered_ids
                            .iter()
                            .enumerate()
                            .map(|(k, v)| (v.as_str(), k))
                            .collect();
                        pinned_indices.sort_unstable();
                        let mut items: Vec<SessionItem> = pinned_indices
                            .iter()
                            .map(|&i| self.sessions[i].clone())
                            .collect();
                        items.sort_by_key(|s| pos_map.get(s.id.as_str()).copied().unwrap_or(usize::MAX));
                        for (slot, item) in pinned_indices.into_iter().zip(items) {
                            self.sessions[slot] = item;
                        }
                        if let Some(new_idx) = self.sessions.iter().position(|s| s.id == moved_id) {
                            self.active_session_idx = new_idx;
                        }
                        self.sync_home_and_scrubber(cx);
                        self.persist_state(cx);
                    }
                }
                EdgeScrubberAction::Unpin { index } => {
                    let entries = self.all_pinned_entries();
                    if let Some((target_pc_idx, real_idx, _, _, _)) = entries.get(index).cloned() {
                        if target_pc_idx == self.connected_pc_idx {
                            let host_label = self.active_host_label().to_owned();
                            if let Some(item) = self.sessions.get_mut(real_idx) {
                                let sid = item.id.clone();
                                let htid = item.herdr_terminal_id.clone();
                                let title = item.title.clone();
                                item.pinned = false;
                                item.herdr_pinned = false;
                                self.manual_pins
                                    .insert(scoped_pin_key(&host_label, &sid), false);
                                self.pinned_order.retain(|id| id != &sid);
                                self.set_status(cx, Some(&format!("Unpinned \"{title}\".")));
                                self.sync_active_herdr_pin(cx, htid, false);
                            }
                            self.sync_home_and_scrubber(cx);
                            self.sync_top_bar(cx);
                            self.persist_state(cx);
                        } else if let Some(pc_idx) = target_pc_idx
                            && let Some(conn) = self.parked_hosts.get_mut(&pc_idx)
                            && let Some(item) = conn.sessions.get_mut(real_idx)
                        {
                            let sid = item.id.clone();
                            let htid = item.herdr_terminal_id.clone();
                            let title = item.title.clone();
                            item.pinned = false;
                            item.herdr_pinned = false;
                            self.manual_pins
                                .insert(scoped_pin_key(&conn.configured_host, &sid), false);
                            if let Some(tid) = htid {
                                conn.session.set_herdr_pin(tid, false);
                            }
                            self.pinned_order.retain(|id| id != &sid);
                            self.set_status(cx, Some(&format!("Unpinned \"{title}\".")));
                            self.sync_home_and_scrubber(cx);
                            self.sync_top_bar(cx);
                            self.persist_state(cx);
                        }
                    }
                }
                EdgeScrubberAction::End => {
                    self.ui.view(cx, ids!(scrub_hud)).set_visible(cx, false);
                }
                EdgeScrubberAction::None => {}
            }
        }

        // Quick Replies chips in Terminal
        let qr_ids: [&[LiveId]; 7] = [
            ids!(qr_0),
            ids!(qr_1),
            ids!(qr_2),
            ids!(qr_3),
            ids!(qr_4),
            ids!(qr_5),
            ids!(qr_6),
        ];
        for (idx, qr_id) in qr_ids.iter().enumerate() {
            if self.ui.button(cx, qr_id).clicked(actions)
                && let Some(qr) = self.quick_replies.get(idx).cloned()
            {
                if qr.auto_send {
                    if let Some(mut term) = self
                        .ui
                        .widget(cx, ids!(terminal))
                        .borrow_mut::<TerminalView>()
                    {
                        term.send_text_submit(&qr.text);
                        term.focus_for_ime(cx, false);
                    }
                    self.set_status(cx, Some(&format!("sent {}", qr.chip_text())));
                } else {
                    self.draft_mode = true;
                    self.sync_draft_panel(cx);
                    self.ui.text_input(cx, ids!(draft_input)).set_text(cx, &qr.text);
                    self.set_status(cx, Some("inserted into text input"));
                }
                return;
            }
        }

        // Draft panel close & send
        if self.ui.button(cx, ids!(draft_close)).clicked(actions) {
            self.draft_mode = false;
            self.sync_draft_panel(cx);
            if let Some(mut term) = self
                .ui
                .widget(cx, ids!(terminal))
                .borrow_mut::<TerminalView>()
            {
                term.focus_for_ime(cx, false);
            }
            return;
        }
        if self.ui.button(cx, ids!(draft_send)).clicked(actions) {
            let field = self.ui.text_input(cx, ids!(draft_input));
            let text = field.text();
            if !text.trim().is_empty() {
                field.set_text(cx, "");
                if let Some(mut term) = self
                    .ui
                    .widget(cx, ids!(terminal))
                    .borrow_mut::<TerminalView>()
                {
                    term.send_text_submit(&text);
                    term.focus_for_ime(cx, false);
                }
                self.draft_mode = false;
                self.sync_draft_panel(cx);
            }
            return;
        }

        // Termux Extra Keys (swipeable 2-row pages + Ctrl/Alt latch & lock, preserving IME focus)
        if self.ui.button(cx, ids!(ek_ctrl)).clicked(actions) {
            let now = std::time::Instant::now();
            let double = self
                .last_ctrl_tap
                .is_some_and(|t| now.duration_since(t).as_millis() < 350);
            self.last_ctrl_tap = Some(now);
            if let Some(mut term) = self
                .ui
                .widget(cx, ids!(terminal))
                .borrow_mut::<TerminalView>()
            {
                term.modifiers.ctrl = term.modifiers.ctrl.tap(double);
                term.focus_for_ime(cx, false);
            }
            self.sync_modifier_labels(cx);
            return;
        }
        if self.ui.button(cx, ids!(ek_alt)).clicked(actions) {
            let now = std::time::Instant::now();
            let double = self
                .last_alt_tap
                .is_some_and(|t| now.duration_since(t).as_millis() < 350);
            self.last_alt_tap = Some(now);
            if let Some(mut term) = self
                .ui
                .widget(cx, ids!(terminal))
                .borrow_mut::<TerminalView>()
            {
                term.modifiers.alt = term.modifiers.alt.tap(double);
                term.focus_for_ime(cx, false);
            }
            self.sync_modifier_labels(cx);
            return;
        }

        // Borrow TerminalView for key dispatch, disconnect, and connect
        let terminal_widget = self.ui.widget(cx, ids!(terminal));
        let Some(mut terminal) = terminal_widget.borrow_mut::<TerminalView>() else {
            return;
        };

        for (button, bytes) in [
            // Page 1
            (ids!(ek_esc), &b"\x1b"[..]),
            (ids!(ek_slash), &b"/"[..]),
            (ids!(ek_dash), &b"-"[..]),
            (ids!(ek_home), &b"\x1b[H"[..]),
            (ids!(ek_end), &b"\x1b[F"[..]),
            (ids!(ek_pgup), &b"\x1b[5~"[..]),
            (ids!(ek_tab), &b"\t"[..]),
            (ids!(ek_left), terminal.cursor_key(b'D')),
            (ids!(ek_right), terminal.cursor_key(b'C')),
            (ids!(ek_pgdn), &b"\x1b[6~"[..]),
            // Page 2 (swipe left)
            (ids!(ek_del), &b"\x1b[3~"[..]),
            (ids!(ek_ctrl_c), &b"\x03"[..]),
            (ids!(ek_ctrl_d), &b"\x04"[..]),
            (ids!(ek_ctrl_z), &b"\x1a"[..]),
            (ids!(ek_pipe), &b"|"[..]),
            (ids!(ek_tilde), &b"~"[..]),
            (ids!(ek_bslash), &b"\\"[..]),
            (ids!(ek_bksp), &b"\x7f"[..]),
            (ids!(ek_lbrack), &b"["[..]),
            (ids!(ek_rbrack), &b"]"[..]),
            (ids!(ek_lbrace), &b"{"[..]),
            (ids!(ek_rbrace), &b"}"[..]),
        ] {
            if self.ui.button(cx, button).clicked(actions) {
                let mut out = bytes.to_vec();
                if out.len() == 1
                    && (terminal.modifiers.ctrl.is_active() || terminal.modifiers.alt.is_active())
                {
                    out = terminal.modifiers.apply_to_ascii(out[0]);
                    terminal.modifiers_changed = true;
                }
                terminal.send_input(out);
                terminal.reset_ime_buffer(cx);
                // Always restore key focus to TerminalView so Android soft keyboard keeps typing!
                terminal.focus_for_ime(cx, false);
                if terminal.modifiers_changed {
                    terminal.modifiers_changed = false;
                    drop(terminal);
                    self.sync_modifier_labels(cx);
                }
                return;
            }
        }

        // Disconnect
        if self.ui.button(cx, ids!(btn_disconnect)).clicked(actions) {
            terminal.session.take();
            cx.hide_text_ime();
            terminal.background.redraw(cx);
            drop(terminal);
            self.connected_pc_idx = None;
            self.pending_connect = None;
            self.pending_tofu = None;
            self.desired_session_id = None;
            self.pending_restore_tunnels.clear();
            self.sessions.clear();
            self.herdr_spaces.clear();
            self.attached_herdr_panes.clear();
            self.closed_session_ids.clear();
            self.listening_ports.clear();
            self.active_tunnels.clear();
            self.herdr_initial_attached = false;
            self.selected_space_id = None;
            self.home_filter_pinned = false;
            self.active_session_idx = 0;
            self.herdr_summary = "disconnected".into();
            if self.parked_hosts.is_empty() {
                android_bubbles::set_keep_alive(false);
            }
            self.persist_state(cx);
            self.sync_home_and_scrubber(cx);
            self.set_screen(cx, Screen::Home);
            self.set_status(cx, Some("Disconnected"));
            return;
        }

        // Connect from Add PC form
        if !self.ui.button(cx, ids!(connect)).clicked(actions) {
            return;
        }
        drop(terminal);
        self.set_status(cx, Some("Connecting…"));
        self.start_ssh_connection(cx);
    }
}

impl App {
    fn init_defaults(&mut self, cx: &mut Cx) {
        self.initialized = true;
        self.screen = Some(Screen::Home);
        self.theme_id = Some(ThemeId::Pi);
        self.appearance = Some(AppearanceMode::System);
        self.system_dark = true;
        self.quick_replies = default_quick_replies();
        self.detected_harnesses = default_harnesses();
        self.herdr_summary = "plain ssh · herdr off".into();
        self.form_qr_autosend = true;
        self.confirm_close_session = false;
        self.app_in_foreground = true;
        self.safe_insets = cx.display_context.safe_area_insets;
        self.sync_system_dark(cx);
        self.maybe_load_persisted_state(cx);
        self.sync_form_toggles(cx);
        self.sync_settings_toggles(cx);
        self.sync_close_confirm_card(cx);
        self.sync_quick_reply_widgets(cx);
        self.sync_key_vault_ui(cx);
        self.apply_theme(cx);
        self.apply_safe_insets(cx);
        self.set_screen(cx, Screen::Home);

        #[cfg(not(target_os = "android"))]
        if std::env::var_os("COLLIE_CAPTURE_DIR").is_some() {
            self.seed_preview_state_for_capture(cx);
            self.capture_step = Some(0);
            self.capture_timer = cx.start_timeout(0.35);
        }
    }

    fn resolve_storage_dir(&mut self, cx: &Cx) -> Option<PathBuf> {
        #[cfg(not(target_os = "android"))]
        if std::env::var_os("COLLIE_CAPTURE_DIR").is_some() {
            return None;
        }
        if let Some(dir) = &self.storage_dir {
            return Some(dir.clone());
        }
        let dir = cx
            .get_data_dir()
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from)
            .or_else(android_bubbles::android_files_dir)
            .or_else(|| {
                #[cfg(not(target_os = "android"))]
                {
                    std::env::var_os("XDG_DATA_HOME")
                        .filter(|v| !v.is_empty())
                        .map(|v| PathBuf::from(v).join("collie"))
                        .or_else(|| {
                            std::env::var_os("HOME")
                                .filter(|v| !v.is_empty())
                                .map(|v| PathBuf::from(v).join(".local/share/collie"))
                        })
                }
                #[cfg(target_os = "android")]
                {
                    None
                }
            });
        if let Some(ref d) = dir {
            self.storage_dir = Some(d.clone());
        }
        dir
    }

    fn maybe_load_persisted_state(&mut self, cx: &mut Cx) {
        if self.storage_loaded {
            return;
        }
        let Some(dir) = self.resolve_storage_dir(cx) else {
            return;
        };
        self.storage_loaded = true;
        match CollieStore::load_from_dir(&dir) {
            Ok(Some(store)) => {
                if let Some(tid) = store.theme_id.as_deref().and_then(ThemeId::from_key) {
                    self.theme_id = Some(tid);
                }
                if let Some(app) = store.appearance.as_deref().and_then(AppearanceMode::from_key) {
                    self.appearance = Some(app);
                }
                if !store.quick_replies.is_empty() {
                    self.quick_replies = store
                        .quick_replies
                        .into_iter()
                        .take(7)
                        .map(|q| QuickReply {
                            icon: q.icon,
                            label: q.label,
                            text: q.text,
                            auto_send: q.auto_send,
                        })
                        .collect();
                }
                self.vault_keys.clear();
                for sk in store.keys.into_iter().take(6) {
                    if let Ok(key) = LoginKey::from_private_key(&sk.private_key_openssh, None) {
                        self.vault_keys.push(VaultKey {
                            label: sk.label,
                            key,
                        });
                    }
                }
                self.active_key_idx = store
                    .active_key_idx
                    .filter(|i| *i < self.vault_keys.len())
                    .or_else(|| (!self.vault_keys.is_empty()).then_some(0));

                self.trusted_hosts.clear();
                for kh in store.trusted_hosts {
                    if !kh.host.trim().is_empty() && kh.port > 0 && !kh.public_key.trim().is_empty()
                    {
                        self.trusted_hosts
                            .insert((kh.host, kh.port), kh.public_key);
                    }
                }

                self.saved_pcs = store.pcs.into_iter().take(6).collect();
                self.active_pc_idx = store
                    .active_pc_idx
                    .filter(|i| *i < self.saved_pcs.len())
                    .or_else(|| (!self.saved_pcs.is_empty()).then_some(0));

                if let Some(font_pt) = store.terminal_font_size
                    && let Some(mut term) = self
                        .ui
                        .widget(cx, ids!(terminal))
                        .borrow_mut::<TerminalView>()
                {
                    term.set_font_size(cx, f64::from(font_pt));
                }

                let _auto_connect_pc_id = store.auto_connect_pc_id;
                let _last_session_id = store.last_session_id;
                let _restore_tunnels = store.active_tunnel_targets;
                self.confirm_close_session = store.confirm_close_session;
                self.keep_screen_on = store.keep_screen_on;
                self.session_font_sizes = store.session_font_sizes;
                self.session_aliases = store.session_aliases;
                self.manual_pins = store.manual_pins;
                self.session_parents = store.session_parents;
                self.pinned_order = store.pinned_order;
                self.collapsed_parents = store.collapsed_parents;
                self.seen_tutorial = store.seen_tutorial;
                self.left_handed = store.left_handed;

                if let Some(idx) = self.active_pc_idx {
                    let pc = self.saved_pcs[idx].clone();
                    self.editing_pc_idx = Some(idx);
                    self.populate_form_from_pc(cx, &pc);
                }
                self.sync_configured_from_active_pc();
                self.sync_quick_reply_widgets(cx);
                self.sync_key_vault_ui(cx);
                self.apply_theme(cx);
                // Do not auto-connect on launch: wait for the user to tap `connect`.
            }
            Ok(None) => {}
            Err(err) => {
                self.set_status(cx, Some(&err));
            }
        }
    }

    fn persist_state(&mut self, cx: &mut Cx) {
        let Some(dir) = self.resolve_storage_dir(cx) else {
            return;
        };
        let keys: Vec<StoredKey> = self
            .vault_keys
            .iter()
            .filter_map(|vk| {
                vk.key.to_openssh_private_key().ok().map(|pem| StoredKey {
                    label: vk.label.clone(),
                    private_key_openssh: pem,
                })
            })
            .collect();
        let trusted_hosts: Vec<StoredKnownHost> = self
            .trusted_hosts
            .iter()
            .map(|((host, port), public_key)| StoredKnownHost {
                host: host.clone(),
                port: *port,
                public_key: public_key.clone(),
            })
            .collect();
        let quick_replies: Vec<StoredQuickReply> = self
            .quick_replies
            .iter()
            .map(|q| StoredQuickReply {
                icon: q.icon.clone(),
                label: q.label.clone(),
                text: q.text.clone(),
                auto_send: q.auto_send,
            })
            .collect();
        let terminal_font_size = self
            .ui
            .widget(cx, ids!(terminal))
            .borrow::<TerminalView>()
            .map(|t| t.current_font_size() as f32);

        let auto_connect_pc_id = self
            .connected_pc_idx
            .and_then(|i| self.saved_pcs.get(i))
            .filter(|pc| pc.use_key && pc.jump.as_ref().is_none_or(|j| j.use_key))
            .map(|pc| pc.id.clone());
        let last_session_id = if auto_connect_pc_id.is_some() {
            self.sessions
                .get(self.active_session_idx)
                .map(|s| s.id.clone())
                .or_else(|| self.desired_session_id.clone())
        } else {
            None
        };
        let active_tunnel_targets = if auto_connect_pc_id.is_some() {
            if !self.active_tunnels.is_empty() {
                self.active_tunnels
                    .iter()
                    .map(|t| t.remote_url.clone())
                    .collect()
            } else {
                self.pending_restore_tunnels.clone()
            }
        } else {
            Vec::new()
        };

        let store = CollieStore {
            version: STORE_VERSION,
            pcs: self.saved_pcs.clone(),
            active_pc_idx: self.active_pc_idx,
            keys,
            active_key_idx: self.active_key_idx,
            trusted_hosts,
            quick_replies,
            theme_id: self.theme_id.map(|t| t.key().to_owned()),
            appearance: self.appearance.map(|a| a.label().to_owned()),
            terminal_font_size,
            auto_connect_pc_id,
            last_session_id,
            active_tunnel_targets,
            confirm_close_session: self.confirm_close_session,
            keep_screen_on: self.keep_screen_on,
            session_font_sizes: self.session_font_sizes.clone(),
            session_aliases: self.session_aliases.clone(),
            manual_pins: self.manual_pins.clone(),
            session_parents: self.session_parents.clone(),
            pinned_order: self.pinned_order.clone(),
            collapsed_parents: self.collapsed_parents.clone(),
            seen_tutorial: self.seen_tutorial,
            left_handed: self.left_handed,
        };
        if let Err(err) = store.save_to_dir(&dir) {
            self.set_status(cx, Some(&err));
        }
    }

    fn sync_system_dark(&mut self, cx: &mut Cx) {
        if let OsType::Android(params) = cx.os_type()
            && self.system_dark != params.night_mode
        {
            self.system_dark = params.night_mode;
            if self.appearance == Some(AppearanceMode::System) {
                self.apply_theme(cx);
            }
        }
    }

    fn clear_pc_form(&mut self, cx: &mut Cx) {
        for field in [
            ids!(pc_name_input),
            ids!(host),
            ids!(user),
            ids!(host_key),
            ids!(password),
            ids!(jump_host),
            ids!(jump_user),
            ids!(jump_password),
            ids!(jump_key),
            ids!(herdr_session),
        ] {
            self.ui.text_input(cx, field).set_text(cx, "");
        }
        self.ui.text_input(cx, ids!(port)).set_text(cx, "22");
        self.ui.text_input(cx, ids!(jump_port)).set_text(cx, "22");
        self.form_use_pin = false;
        self.form_use_key = !self.vault_keys.is_empty();
        self.form_use_jump = false;
        self.form_use_jump_key = !self.vault_keys.is_empty();
        self.form_use_herdr = true;
        self.form_key_label = self.active_vault_key().map(|k| k.label.clone());
        self.form_jump_key_label = self.active_vault_key().map(|k| k.label.clone());
        self.ui.view(cx, ids!(pin_fields)).set_visible(cx, false);
        self.show_auth_fields(cx, self.form_use_key);
        self.ui.view(cx, ids!(jump_fields)).set_visible(cx, false);
        self.ui
            .view(cx, ids!(jump_password_fields))
            .set_visible(cx, !self.form_use_jump_key);
        self.ui
            .view(cx, ids!(jump_key_fields))
            .set_visible(cx, self.form_use_jump_key);
        self.ui.view(cx, ids!(herdr_fields)).set_visible(cx, true);
        self.sync_form_toggles(cx);
        self.sync_key_vault_ui(cx);
    }

    fn populate_form_from_pc(&mut self, cx: &mut Cx, pc: &SavedPc) {
        self.ui
            .text_input(cx, ids!(pc_name_input))
            .set_text(cx, &pc.name);
        self.ui.text_input(cx, ids!(host)).set_text(cx, &pc.host);
        self.ui
            .text_input(cx, ids!(port))
            .set_text(cx, &pc.port.to_string());
        self.ui
            .text_input(cx, ids!(user))
            .set_text(cx, &pc.username);
        self.ui
            .text_input(cx, ids!(host_key))
            .set_text(cx, &pc.server_key);
        self.ui.text_input(cx, ids!(password)).set_text(cx, "");
        self.ui.text_input(cx, ids!(jump_password)).set_text(cx, "");

        self.form_use_pin = pc.use_pin || !pc.server_key.trim().is_empty();
        self.ui
            .view(cx, ids!(pin_fields))
            .set_visible(cx, self.form_use_pin);

        self.form_use_key = pc.use_key;
        self.show_auth_fields(cx, self.form_use_key);
        self.form_key_label = pc
            .key_label
            .clone()
            .filter(|lbl| self.vault_keys.iter().any(|k| &k.label == lbl))
            .or_else(|| self.active_vault_key().map(|k| k.label.clone()));

        if let Some(j) = &pc.jump {
            self.form_use_jump = true;
            self.form_use_jump_key = j.use_key;
            self.form_jump_key_label = j
                .key_label
                .clone()
                .filter(|lbl| self.vault_keys.iter().any(|k| &k.label == lbl))
                .or_else(|| self.form_key_label.clone())
                .or_else(|| self.active_vault_key().map(|k| k.label.clone()));
            self.ui.text_input(cx, ids!(jump_host)).set_text(cx, &j.host);
            self.ui
                .text_input(cx, ids!(jump_port))
                .set_text(cx, &j.port.to_string());
            self.ui
                .text_input(cx, ids!(jump_user))
                .set_text(cx, &j.username);
            self.ui
                .text_input(cx, ids!(jump_key))
                .set_text(cx, &j.server_key);
        } else {
            self.form_use_jump = false;
            self.form_use_jump_key = !self.vault_keys.is_empty();
            self.form_jump_key_label = self.active_vault_key().map(|k| k.label.clone());
            self.ui.text_input(cx, ids!(jump_host)).set_text(cx, "");
            self.ui.text_input(cx, ids!(jump_port)).set_text(cx, "22");
            self.ui.text_input(cx, ids!(jump_user)).set_text(cx, "");
            self.ui.text_input(cx, ids!(jump_key)).set_text(cx, "");
        }
        self.ui
            .view(cx, ids!(jump_fields))
            .set_visible(cx, self.form_use_jump);
        self.ui
            .view(cx, ids!(jump_password_fields))
            .set_visible(cx, !self.form_use_jump_key);
        self.ui
            .view(cx, ids!(jump_key_fields))
            .set_visible(cx, self.form_use_jump_key);

        self.form_use_herdr = pc.herdr_enabled || pc.herdr_session.is_some();
        self.ui
            .text_input(cx, ids!(herdr_session))
            .set_text(cx, pc.herdr_session.as_deref().unwrap_or_default());
        self.ui
            .view(cx, ids!(herdr_fields))
            .set_visible(cx, self.form_use_herdr);
        self.sync_form_toggles(cx);
        self.sync_key_vault_ui(cx);
    }

    fn pc_from_form(&self, cx: &Cx) -> Result<SavedPc, &'static str> {
        let field = |id: &[LiveId]| self.ui.text_input(cx, id).text();
        let name = field(ids!(pc_name_input)).trim().to_owned();
        let host = field(ids!(host)).trim().to_owned();
        let username = field(ids!(user)).trim().to_owned();
        let Some(port) = ssh_port(&field(ids!(port))) else {
            return Err("Enter a valid SSH port.");
        };
        if host.is_empty() || username.is_empty() {
            return Err("Enter a host and username first.");
        }
        let server_key = field(ids!(host_key)).trim().to_owned();
        let jump = if self.form_use_jump {
            let jhost = field(ids!(jump_host)).trim().to_owned();
            let juser = field(ids!(jump_user)).trim().to_owned();
            let Some(jport) = ssh_port(&field(ids!(jump_port))) else {
                return Err("Enter a valid jump port.");
            };
            if jhost.is_empty() || juser.is_empty() {
                return Err("Enter jump host and jump username.");
            }
            let jkey_label = if self.form_use_jump_key {
                self.form_jump_key_label
                    .clone()
                    .or_else(|| self.active_vault_key().map(|k| k.label.clone()))
            } else {
                None
            };
            Some(SavedJump {
                host: jhost,
                port: jport,
                username: juser,
                server_key: field(ids!(jump_key)).trim().to_owned(),
                use_key: self.form_use_jump_key,
                key_label: jkey_label,
            })
        } else {
            None
        };
        let key_label = if self.form_use_key {
            self.form_key_label
                .clone()
                .or_else(|| self.active_vault_key().map(|k| k.label.clone()))
        } else {
            None
        };
        let herdr_session = self
            .form_use_herdr
            .then(|| field(ids!(herdr_session)).trim().to_owned());
        Ok(SavedPc {
            id: format!("{username}@{host}:{port}"),
            name,
            host,
            port,
            username,
            server_key,
            use_pin: self.form_use_pin,
            use_key: self.form_use_key,
            key_label,
            jump,
            herdr_enabled: self.form_use_herdr,
            herdr_session,
        })
    }

    fn upsert_pc(&mut self, pc: SavedPc, edit_idx: Option<usize>) -> usize {
        if let Some(idx) = edit_idx
            && idx < self.saved_pcs.len()
        {
            self.saved_pcs[idx] = pc;
            return idx;
        }
        if let Some(existing) = self.saved_pcs.iter().position(|p| p.id == pc.id) {
            self.saved_pcs[existing] = pc;
            return existing;
        }
        if self.saved_pcs.len() >= 6 {
            self.saved_pcs[5] = pc;
            5
        } else {
            self.saved_pcs.push(pc);
            self.saved_pcs.len() - 1
        }
    }

    fn sync_configured_from_active_pc(&mut self) {
        if let Some(idx) = self.active_pc_idx
            && let Some(pc) = self.saved_pcs.get(idx)
        {
            self.configured_host = pc.host.clone();
            self.configured_port = pc.port;
            self.configured_user = pc.username.clone();
            self.configured_route = pc.route_label();
            self.configured_auth = if pc.use_key {
                let lbl = pc
                    .key_label
                    .as_deref()
                    .or_else(|| self.active_vault_key().map(|k| k.label.as_str()))
                    .unwrap_or("key");
                format!("{} {}", nf::KEY, lbl)
            } else {
                format!("{} password", nf::LOCK)
            };
            self.herdr_enabled = pc.herdr_enabled || pc.herdr_session.is_some();
            if self.connected_pc_idx != Some(idx) {
                self.herdr_summary = if self.herdr_enabled {
                    "saved · herdr enabled".into()
                } else {
                    "saved · plain ssh".into()
                };
            }
        } else {
            self.configured_host.clear();
            self.configured_port = 22;
            self.configured_user.clear();
            self.configured_route.clear();
            self.configured_auth.clear();
            self.herdr_enabled = false;
            self.herdr_summary = "plain ssh · herdr off".into();
        }
    }

    fn park_active_host(&mut self, cx: &mut Cx) {
        let Some(old_idx) = self.connected_pc_idx else {
            return;
        };
        let Some(pending) = self.pending_connect.clone() else {
            return;
        };
        let (session, terminals, active_shell_id, sent_geometries) = {
            let term_widget = self.ui.widget(cx, ids!(terminal));
            let Some(mut term) = term_widget.borrow_mut::<TerminalView>() else {
                return;
            };
            let Some(session) = term.session.take() else {
                return;
            };
            if !matches!(
                session.status(),
                Status::Ready | Status::Connecting | Status::Reconnecting
            ) {
                return;
            }
            let terminals = std::mem::take(&mut term.terminals);
            let active_shell_id = std::mem::take(&mut term.active_shell_id);
            let sent_geometries = std::mem::take(&mut term.sent_geometries);
            (session, terminals, active_shell_id, sent_geometries)
        };
        let conn = HostConnection {
            session,
            pending_connect: pending,
            configured_host: self.configured_host.clone(),
            configured_port: self.configured_port,
            configured_user: self.configured_user.clone(),
            configured_route: self.configured_route.clone(),
            configured_auth: self.configured_auth.clone(),
            terminals,
            active_shell_id,
            sent_geometries,
            sessions: std::mem::take(&mut self.sessions),
            herdr_spaces: std::mem::take(&mut self.herdr_spaces),
            herdr_summary: std::mem::take(&mut self.herdr_summary),
            herdr_enabled: self.herdr_enabled,
            attached_herdr_panes: std::mem::take(&mut self.attached_herdr_panes),
            herdr_seen_first_snapshot: self.herdr_seen_first_snapshot,
            herdr_initial_attached: self.herdr_initial_attached,
            closed_session_ids: std::mem::take(&mut self.closed_session_ids),
            active_session_idx: self.active_session_idx,
        };
        self.parked_hosts.insert(old_idx, conn);
        self.connected_pc_idx = None;
    }

    fn restore_parked_host(&mut self, cx: &mut Cx, idx: usize) -> bool {
        let Some(conn) = self.parked_hosts.remove(&idx) else {
            return false;
        };
        let restored_status = conn.session.status();
        if !matches!(
            restored_status,
            Status::Ready | Status::Connecting | Status::Reconnecting
        ) {
            return false;
        }
        self.park_active_host(cx);
        if let Some(mut term) = self
            .ui
            .widget(cx, ids!(terminal))
            .borrow_mut::<TerminalView>()
        {
            term.session = Some(conn.session);
            term.terminals = conn.terminals;
            term.active_shell_id = conn.active_shell_id;
            term.sent_geometries = conn.sent_geometries;
            term.background.redraw(cx);
        }
        self.pending_tofu = None;
        self.sync_tofu_card(cx);
        self.last_ssh_result = Some(match restored_status {
            Status::Ready => "Connected",
            Status::Reconnecting => "Reconnecting",
            _ => "Connecting",
        });
        self.pending_connect = Some(conn.pending_connect);
        self.connected_pc_idx = Some(idx);
        self.active_pc_idx = Some(idx);
        self.editing_pc_idx = Some(idx);
        self.configured_host = conn.configured_host;
        self.configured_port = conn.configured_port;
        self.configured_user = conn.configured_user;
        self.configured_route = conn.configured_route;
        self.configured_auth = conn.configured_auth;
        self.sessions = conn.sessions;
        self.herdr_spaces = conn.herdr_spaces;
        self.herdr_summary = conn.herdr_summary;
        self.herdr_enabled = conn.herdr_enabled;
        self.attached_herdr_panes = conn.attached_herdr_panes;
        self.herdr_seen_first_snapshot = conn.herdr_seen_first_snapshot;
        self.herdr_initial_attached = conn.herdr_initial_attached;
        self.closed_session_ids = conn.closed_session_ids;
        self.active_session_idx = conn.active_session_idx;
        self.sync_home_and_scrubber(cx);
        self.sync_top_bar(cx);
        true
    }

    fn sync_active_herdr_pin(&self, cx: &mut Cx, herdr_tid: Option<String>, pinned: bool) {
        let Some(tid) = herdr_tid else {
            return;
        };
        if let Some(term) = self.ui.widget(cx, ids!(terminal)).borrow::<TerminalView>()
            && let Some(session) = term.session.as_ref()
        {
            session.set_herdr_pin(tid, pinned);
        }
    }

    fn active_host_label(&self) -> &str {
        if self.configured_host.is_empty() {
            "host"
        } else {
            self.configured_host.as_str()
        }
    }

    fn poll_parked_hosts(&mut self) -> bool {
        let mut dead = Vec::new();
        let mut changed = false;
        for (&idx, conn) in &mut self.parked_hosts {
            let status = conn.session.status();
            if !matches!(
                status,
                Status::Ready | Status::Connecting | Status::Reconnecting
            ) {
                dead.push(idx);
                changed = true;
                continue;
            }
            for _ in 0..16 {
                let Some(chunk) = conn.session.try_terminal_chunk() else {
                    break;
                };
                if let Some(term) = conn.terminals.get_mut(&chunk.terminal_id) {
                    term.feed(&chunk.bytes);
                }
            }
            if conn.session.take_herdr_change() {
                let (items, spaces, summary) = merge_herdr_snapshot(
                    &conn.configured_host,
                    status,
                    conn.herdr_enabled,
                    conn.session.herdr_state(),
                    &conn.sessions,
                    &self.manual_pins,
                    &conn.closed_session_ids,
                    &self.session_aliases,
                );
                conn.sessions = items;
                conn.herdr_spaces = spaces;
                conn.herdr_summary = summary;
                if conn.active_session_idx >= conn.sessions.len() {
                    conn.active_session_idx = 0;
                }
                changed = true;
            }
            let _ = conn.session.take_tunnel_event();
        }
        for idx in dead {
            self.parked_hosts.remove(&idx);
        }
        changed
    }

    fn connect_or_open_saved_pc(&mut self, cx: &mut Cx, idx: usize) {
        if idx >= self.saved_pcs.len() {
            return;
        }
        let already_active = self.connected_pc_idx == Some(idx)
            && self
                .ui
                .widget(cx, ids!(terminal))
                .borrow::<TerminalView>()
                .and_then(|t| t.session.as_ref().map(Session::status))
                .is_some_and(|st| matches!(st, Status::Ready | Status::Connecting | Status::Reconnecting));
        if already_active {
            self.active_pc_idx = Some(idx);
            self.editing_pc_idx = Some(idx);
            self.set_screen(cx, Screen::Terminal);
            return;
        }
        if self.restore_parked_host(cx, idx) {
            self.set_screen(cx, Screen::Terminal);
            return;
        }
        let pc = self.saved_pcs[idx].clone();
        self.populate_form_from_pc(cx, &pc);
        let needs_target_pw = !pc.use_key;
        let needs_jump_pw = pc.jump.as_ref().is_some_and(|j| !j.use_key);
        if needs_target_pw || needs_jump_pw {
            self.active_pc_idx = Some(idx);
            self.editing_pc_idx = Some(idx);
            self.sync_configured_from_active_pc();
            self.ui.button(cx, ids!(add_pc_delete)).set_visible(cx, true);
            self.navigate_to(cx, Screen::AddPc);
            self.set_status(
                cx,
                Some(&format!(
                    "Enter SSH password for {} (passwords are not stored on disk).",
                    pc.display_name()
                )),
            );
            return;
        }
        // Only park the currently active host once we are actually starting the new connection.
        self.park_active_host(cx);
        self.active_pc_idx = Some(idx);
        self.editing_pc_idx = Some(idx);
        self.persist_state(cx);
        self.set_status(
            cx,
            Some(&format!("Connecting to {}…", pc.display_name())),
        );
        self.start_ssh_connection(cx);
    }

    fn navigate_to(&mut self, cx: &mut Cx, next: Screen) {
        let current = self.screen.unwrap_or(Screen::Home);
        if current != next && self.back_stack.last().copied() != Some(current) {
            self.back_stack.push(current);
        }
        self.set_screen(cx, next);
    }

    fn go_home(&mut self, cx: &mut Cx) {
        self.back_stack.clear();
        self.set_screen(cx, Screen::Home);
    }

    fn navigate_back(&mut self, cx: &mut Cx) {
        if let Some(prev) = self.back_stack.pop() {
            self.set_screen(cx, prev);
        } else {
            self.set_screen(cx, Screen::Home);
        }
    }

    fn handle_back_pressed(&mut self, cx: &mut Cx) -> bool {
        if self.harness_picker_open {
            self.harness_picker_open = false;
            self.sync_harness_picker(cx);
            return true;
        }
        if self.pending_tofu.is_some() {
            self.pending_tofu = None;
            self.pending_connect = None;
            self.sync_tofu_card(cx);
            self.set_status(cx, Some("Host key verification canceled."));
            return true;
        }
        if self.screen.unwrap_or(Screen::Home) != Screen::Home {
            self.navigate_back(cx);
            return true;
        }
        false
    }

    fn current_palette(&self) -> Palette {
        resolve_palette(
            self.theme_id.unwrap_or(ThemeId::Pi),
            self.appearance.unwrap_or(AppearanceMode::System),
            self.system_dark,
        )
    }

    fn apply_safe_insets(&self, cx: &mut Cx) {
        let top = self.safe_insets.top;
        let right = self.safe_insets.right;
        let bottom = if self.keyboard_visible {
            8.0
        } else {
            self.safe_insets.bottom.max(8.0)
        };
        let left = self.safe_insets.left;
        let mut root = self.ui.widget(cx, ids!(root_bg));
        script_apply_eval!(cx, root, {
            padding: mod.turtle.Inset{ top: #(top), right: #(right), bottom: #(bottom), left: #(left) }
        });
        cx.redraw_all();
    }

    fn apply_theme(&mut self, cx: &mut Cx) {
        let pal = self.current_palette();
        let theme_id = self.theme_id.unwrap_or(ThemeId::Pi);
        let mode = self.appearance.unwrap_or(AppearanceMode::System);

        cx.set_system_bar_appearance(if pal.is_dark() {
            SystemBarAppearance::LightIcons
        } else {
            SystemBarAppearance::DarkIcons
        });

        let mut win = self.ui.widget(cx, ids!(main_window));
        script_apply_eval!(cx, win, { pass +: { clear_color: #(pal.bg) } });

        for view_id in [ids!(root_bg), ids!(top_bar)] {
            let mut w = self.ui.widget(cx, view_id);
            script_apply_eval!(cx, w, { draw_bg +: { color: #(pal.bg) } });
        }
        for surf_id in [ids!(status_strip), ids!(termux_draft_panel)] {
            let mut w = self.ui.widget(cx, surf_id);
            script_apply_eval!(cx, w, { draw_bg +: { color: #(pal.surface) } });
        }
        for surf2_id in [ids!(live_head), ids!(scrub_hud), ids!(zoom_hud)] {
            let mut w = self.ui.widget(cx, surf2_id);
            script_apply_eval!(cx, w, { draw_bg +: { color: #(pal.surface2) } });
        }
        let mut divider = self.ui.widget(cx, ids!(top_divider));
        script_apply_eval!(cx, divider, { draw_bg +: { color: #(pal.border) } });

        for card_id in [
            ids!(empty_card),
            ids!(live_sessions_card),
            ids!(pc_0),
            ids!(pc_1),
            ids!(pc_2),
            ids!(pc_3),
            ids!(pc_4),
            ids!(pc_5),
            ids!(tofu_card),
            ids!(harness_card),
            ids!(add_card_host),
            ids!(add_card_auth),
            ids!(add_card_route),
            ids!(keys_pq_card),
            ids!(keys_card),
            ids!(keys_gen_card),
            ids!(keys_import_card),
            ids!(qr_card_list),
            ids!(qr_card_add),
            ids!(th_card_mode),
            ids!(th_card_list),
            ids!(th_card_behavior),
            ids!(close_confirm_card),
        ] {
            let mut w = self.ui.widget(cx, card_id);
            script_apply_eval!(cx, w, {
                draw_bg +: { color: #(pal.surface), border_color: #(pal.border) }
            });
        }
        for box_id in [ids!(key_pub_box), ids!(tofu_fp_box)] {
            let mut w = self.ui.widget(cx, box_id);
            script_apply_eval!(cx, w, {
                draw_bg +: { color: #(pal.bg), border_color: #(pal.border_hi) }
            });
        }
        for input_id in [
            ids!(draft_input),
            ids!(harness_dir_input),
            ids!(tunnel_input),
            ids!(pc_name_input),
            ids!(host),
            ids!(port),
            ids!(user),
            ids!(host_key),
            ids!(password),
            ids!(jump_host),
            ids!(jump_port),
            ids!(jump_user),
            ids!(jump_password),
            ids!(jump_key),
            ids!(herdr_session),
            ids!(key_gen_name_input),
            ids!(key_name_input),
            ids!(key_pass_input),
            ids!(key_pem_input),
            ids!(qr_new_icon),
            ids!(qr_new_label),
            ids!(qr_new_text),
        ] {
            let mut w = self.ui.widget(cx, input_id);
            script_apply_eval!(cx, w, {
                draw_bg +: {
                    color: #(pal.surface2),
                    color_hover: #(pal.surface3),
                    color_focus: #(pal.surface3),
                    border_color: #(pal.border_hi),
                    border_color_focus: #(pal.accent)
                }
                draw_text +: {
                    color: #(pal.text),
                    color_empty: #(pal.muted)
                }
            });
        }
        for lbl_id in [
            ids!(scrub_hud_title),
            ids!(keys_title),
            ids!(tofu_title),
            ids!(tofu_fp_label),
            ids!(harness_title),
        ] {
            let mut w = self.ui.widget(cx, lbl_id);
            script_apply_eval!(cx, w, { draw_text +: { color: #(pal.text) } });
        }
        for muted_id in [
            ids!(status_label),
            ids!(pc_herdr_status),
            ids!(scrub_hud_pct),
            ids!(zoom_hud_label),
            ids!(key_pub_label),
            ids!(keys_algo_label),
            ids!(keys_pq_title),
            ids!(add_pc_key_status),
            ids!(qr_editor_title),
            ids!(theme_mode_label),
            ids!(tofu_host_label),
            ids!(tofu_hint),
            ids!(harness_sub),
        ] {
            let mut w = self.ui.widget(cx, muted_id);
            script_apply_eval!(cx, w, { draw_text +: { color: #(pal.muted) } });
        }

        let mut home_btn = self.ui.widget(cx, ids!(collie_home));
        script_apply_eval!(cx, home_btn, {
            draw_bg +: { color: #(pal.bg), border_color: #(pal.border_hi) }
            draw_text +: { color: #(pal.text) }
        });
        let mut sess_btn = self.ui.widget(cx, ids!(ctx_session_btn));
        script_apply_eval!(cx, sess_btn, {
            draw_text +: { color: #(pal.text), color_hover: #(pal.accent), color_down: #(pal.accent) }
        });

        let themed_btns: &[&[LiveId]] = &[
            ids!(btn_back),
            ids!(btn_new_session),
            ids!(btn_tunnels),
            ids!(btn_bubble),
            ids!(btn_themes),
            ids!(btn_replies),
            ids!(btn_keys),
            ids!(btn_disconnect),
            ids!(ctx_host),
            ids!(pc_tunnels_btn),
            ids!(pc_new_session_btn),
            ids!(harness_bubble_btn),
            ids!(harness_cancel),
            ids!(tunnel_refresh_btn),
            ids!(tun_0.close_btn),
            ids!(tun_1.close_btn),
            ids!(tun_2.close_btn),
            ids!(tun_3.close_btn),
            ids!(tun_4.close_btn),
            ids!(tun_5.close_btn),
            ids!(home_import_json),
            ids!(home_import_json_2),
            ids!(export_json),
            ids!(add_pc_cancel),
            ids!(add_pc_delete),
            ids!(add_pc_save),
            ids!(tofu_cancel),
            ids!(add_pc_open_vault),
            ids!(jump_open_vault),
            ids!(vault_copy_key),
            ids!(vault_copy_install),
            ids!(vault_clear_key),
            ids!(vault_paste_key),
            ids!(gen_ecdsa_256),
            ids!(gen_ecdsa_384),
            ids!(gen_rsa_2048),
            ids!(gen_rsa_4096),
            ids!(qr_reset_btn),
            ids!(qr_new_mode_btn),
            ids!(qrow_0.del_btn),
            ids!(qrow_1.del_btn),
            ids!(qrow_2.del_btn),
            ids!(qrow_3.del_btn),
            ids!(qrow_4.del_btn),
            ids!(qrow_5.del_btn),
            ids!(qrow_6.del_btn),
            ids!(use_pin),
            ids!(use_key),
            ids!(use_jump),
            ids!(use_jump_key),
            ids!(use_herdr),
            ids!(qr_new_autosend),
            ids!(draft_close),
            ids!(zoom_out_btn),
            ids!(zoom_in_btn),
            ids!(ek_esc),
            ids!(ek_slash),
            ids!(ek_dash),
            ids!(ek_home),
            ids!(ek_end),
            ids!(ek_pgup),
            ids!(ek_tab),
            ids!(ek_ctrl),
            ids!(ek_alt),
            ids!(ek_left),
            ids!(ek_right),
            ids!(ek_pgdn),
            ids!(ek_del),
            ids!(ek_ctrl_c),
            ids!(ek_ctrl_d),
            ids!(ek_ctrl_z),
            ids!(ek_pipe),
            ids!(ek_tilde),
            ids!(ek_bslash),
            ids!(ek_bksp),
            ids!(ek_lbrack),
            ids!(ek_rbrack),
            ids!(ek_lbrace),
            ids!(ek_rbrace),
            ids!(ek_copy_btn),
            ids!(ek_img_btn),
            ids!(qr_0),
            ids!(qr_1),
            ids!(qr_2),
            ids!(qr_3),
            ids!(qr_4),
            ids!(qr_5),
            ids!(qr_6),
            ids!(qr_add),
        ];
        for &btn_id in themed_btns {
            let mut w = self.ui.widget(cx, btn_id);
            script_apply_eval!(cx, w, {
                draw_bg +: {
                    color: #(pal.surface),
                    color_hover: #(pal.surface2),
                    color_down: #(pal.surface3),
                    border_color: #(pal.border)
                }
                draw_text +: { color: #(pal.text), color_hover: #(pal.text), color_down: #(pal.text) }
            });
        }
        for pbtn_id in [
            ids!(btn_add_pc),
            ids!(home_add_pc),
            ids!(tofu_trust),
            ids!(connect),
            ids!(draft_send),
            ids!(tunnel_start_btn),
            ids!(vault_gen_key),
            ids!(vault_load_key),
            ids!(qr_save_btn),
        ] {
            let mut w = self.ui.widget(cx, pbtn_id);
            script_apply_eval!(cx, w, {
                draw_bg +: {
                    color: #(pal.accent),
                    color_hover: #(pal.accent),
                    color_down: #(pal.border_hi),
                    border_color: #(pal.accent)
                }
                draw_text +: {
                    color: #(pal.accent_fg),
                    color_hover: #(pal.accent_fg),
                    color_down: #(pal.accent_fg)
                }
            });
        }

        // Highlight active appearance mode & theme row
        let mode_text = match mode {
            AppearanceMode::System => {
                if self.system_dark {
                    "system (dark)"
                } else {
                    "system (light)"
                }
            }
            AppearanceMode::Dark => "dark",
            AppearanceMode::Light => {
                if theme_id.has_light() {
                    "light"
                } else {
                    "light (dark-only theme)"
                }
            }
        };
        self.ui
            .label(cx, ids!(theme_mode_label))
            .set_text(cx, mode_text);
        for (btn_id, m) in [
            (ids!(mode_sys), AppearanceMode::System),
            (ids!(mode_dark), AppearanceMode::Dark),
            (ids!(mode_light), AppearanceMode::Light),
        ] {
            let active = m == mode;
            let mut w = self.ui.widget(cx, btn_id);
            let bg = if active { pal.accent } else { pal.surface };
            let fg = if active { pal.accent_fg } else { pal.text };
            let bc = if active { pal.accent } else { pal.border };
            script_apply_eval!(cx, w, {
                draw_bg +: { color: #(bg), border_color: #(bc) }
                draw_text +: { color: #(fg) }
            });
        }
        for (card_id, btn_id, sw0_id, sw1_id, sw2_id, tid) in [
            (
                ids!(th_pi),
                ids!(th_pi.btn),
                ids!(th_pi.sw0),
                ids!(th_pi.sw1),
                ids!(th_pi.sw2),
                ThemeId::Pi,
            ),
            (
                ids!(th_gruvbox),
                ids!(th_gruvbox.btn),
                ids!(th_gruvbox.sw0),
                ids!(th_gruvbox.sw1),
                ids!(th_gruvbox.sw2),
                ThemeId::Gruvbox,
            ),
            (
                ids!(th_catppuccin),
                ids!(th_catppuccin.btn),
                ids!(th_catppuccin.sw0),
                ids!(th_catppuccin.sw1),
                ids!(th_catppuccin.sw2),
                ThemeId::Catppuccin,
            ),
            (
                ids!(th_solarized),
                ids!(th_solarized.btn),
                ids!(th_solarized.sw0),
                ids!(th_solarized.sw1),
                ids!(th_solarized.sw2),
                ThemeId::Solarized,
            ),
            (
                ids!(th_tokyo),
                ids!(th_tokyo.btn),
                ids!(th_tokyo.sw0),
                ids!(th_tokyo.sw1),
                ids!(th_tokyo.sw2),
                ThemeId::Tokyo,
            ),
            (
                ids!(th_amber),
                ids!(th_amber.btn),
                ids!(th_amber.sw0),
                ids!(th_amber.sw1),
                ids!(th_amber.sw2),
                ThemeId::Amber,
            ),
            (
                ids!(th_swiss),
                ids!(th_swiss.btn),
                ids!(th_swiss.sw0),
                ids!(th_swiss.sw1),
                ids!(th_swiss.sw2),
                ThemeId::Swiss,
            ),
        ] {
            let active = tid == theme_id;
            let preview = resolve_palette(tid, mode, self.system_dark);
            let mut card_w = self.ui.widget(cx, card_id);
            let bg = if active { pal.surface3 } else { pal.bg };
            let bc = if active { pal.accent } else { pal.border };
            script_apply_eval!(cx, card_w, {
                draw_bg +: { color: #(bg), border_color: #(bc) }
            });
            let mut btn_w = self.ui.widget(cx, btn_id);
            script_apply_eval!(cx, btn_w, {
                draw_text +: { color: #(pal.text), color_hover: #(pal.text), color_down: #(pal.text) }
            });
            for (sw_id, sw_col) in [
                (sw0_id, preview.bg),
                (sw1_id, preview.accent),
                (sw2_id, preview.done),
            ] {
                let mut sw_w = self.ui.widget(cx, sw_id);
                script_apply_eval!(cx, sw_w, {
                    draw_bg +: { color: #(sw_col), border_color: #(pal.border_hi) }
                });
            }
        }

        if let Some(mut term) = self
            .ui
            .widget(cx, ids!(terminal))
            .borrow_mut::<TerminalView>()
        {
            term.set_palette(cx, pal);
        }
        self.sync_form_toggles(cx);
        self.sync_quick_reply_widgets(cx);
        self.sync_harness_picker(cx);
        self.sync_key_vault_ui(cx);
        self.sync_home_and_scrubber(cx);
        self.sync_modifier_labels(cx);
        cx.redraw_all();
    }

    fn session_row_ids() -> [&'static [LiveId]; 10] {
        [
            ids!(sess_0),
            ids!(sess_1),
            ids!(sess_2),
            ids!(sess_3),
            ids!(sess_4),
            ids!(sess_5),
            ids!(sess_6),
            ids!(sess_7),
            ids!(sess_8),
            ids!(sess_9),
        ]
    }

    fn open_rename_session_card(&mut self, cx: &mut Cx, idx: usize) {
        let Some(item) = self.sessions.get(idx) else {
            return;
        };
        let cur = item.title.clone();
        let has_alias = self.session_aliases.contains_key(&item.id);
        self.pending_rename_session_idx = Some(idx);
        self.ui
            .label(cx, ids!(rename_session_title))
            .set_text(cx, &format!("Rename \"{cur}\""));
        let input = self.ui.text_input(cx, ids!(rename_session_input));
        input.set_text(cx, &cur);
        self.ui
            .button(cx, ids!(rename_reset_btn))
            .set_visible(cx, has_alias);
        self.ui
            .view(cx, ids!(rename_session_card))
            .set_visible(cx, true);
        input.set_key_focus(cx);
    }

    fn begin_session_swipe(&mut self, cx: &mut Cx, abs: DVec2) {
        self.swipe_session_idx = None;
        cx.stop_timer(self.rename_hold_timer);
        if self.pending_close_session_idx.is_some()
            || self.pending_rename_session_idx.is_some()
            || self.harness_picker_open
        {
            return;
        }
        let filtered = self.home_filtered_session_indices();
        let row_ids = Self::session_row_ids();
        let pin_ids: [&[LiveId]; 10] = [
            ids!(sess_0.inner.pin_btn),
            ids!(sess_1.inner.pin_btn),
            ids!(sess_2.inner.pin_btn),
            ids!(sess_3.inner.pin_btn),
            ids!(sess_4.inner.pin_btn),
            ids!(sess_5.inner.pin_btn),
            ids!(sess_6.inner.pin_btn),
            ids!(sess_7.inner.pin_btn),
            ids!(sess_8.inner.pin_btn),
            ids!(sess_9.inner.pin_btn),
        ];
        for (slot, row_id) in row_ids.iter().enumerate() {
            let Some(&idx) = filtered.get(slot) else {
                break;
            };
            let rect = self.ui.view(cx, row_id).area().rect(cx);
            if rect.contains(abs) {
                if self.ui.button(cx, pin_ids[slot]).area().rect(cx).contains(abs) {
                    return;
                }
                self.swipe_session_idx = Some(idx);
                self.swipe_start = abs;
                self.rename_hold_timer = cx.start_timeout(0.50);
                break;
            }
        }
    }

    fn finish_session_swipe(&mut self, cx: &mut Cx, abs: DVec2) {
        let Some(idx) = self.swipe_session_idx.take() else {
            return;
        };
        let dx = abs.x - self.swipe_start.x;
        let dy = abs.y - self.swipe_start.y;
        if dx < -64.0 && dx.abs() > dy.abs() * 1.4 {
            self.request_close_session(cx, idx);
        } else if dx > 64.0 && dx.abs() > dy.abs() * 1.4 && idx < self.sessions.len() {
            // Swipe right to toggle pin / unpin.
            self.sessions[idx].pinned = !self.sessions[idx].pinned;
            let sid = self.sessions[idx].id.clone();
            let htid = self.sessions[idx].herdr_terminal_id.clone();
            let val = self.sessions[idx].pinned;
            let key = scoped_pin_key(self.active_host_label(), &sid);
            self.manual_pins.insert(key, val);
            self.sync_active_herdr_pin(cx, htid, val);
            self.persist_state(cx);
            self.set_status(
                cx,
                Some(if val { "Pinned." } else { "Unpinned." }),
            );
            self.sync_home_and_scrubber(cx);
        } else if dx.abs() < 12.0 && dy.abs() < 12.0 && idx < self.sessions.len() {
            // Single-tap anywhere on a session row (outside pin_btn) opens it immediately.
            self.open_session_at(cx, idx);
        }
    }

    fn open_session_at(&mut self, cx: &mut Cx, idx: usize) {
        if idx >= self.sessions.len() {
            return;
        }
        self.active_session_idx = idx;
        self.sessions[idx].pinned = true;
        let sid = self.sessions[idx].id.clone();
        let key = scoped_pin_key(self.active_host_label(), &sid);
        self.manual_pins.insert(key, true);
        self.persist_state(cx);
        self.closed_session_ids.remove(&sid);
        self.harness_picker_open = false;
        self.activate_selected_shell(cx);
        self.sync_harness_picker(cx);
        self.sync_home_and_scrubber(cx);
        self.sync_top_bar(cx);
        self.set_screen(cx, Screen::Terminal);
    }

    fn request_close_session(&mut self, cx: &mut Cx, idx: usize) {
        if idx >= self.sessions.len() {
            return;
        }
        if self.confirm_close_session {
            self.pending_close_session_idx = Some(idx);
            self.pending_close_dont_ask = false;
            self.sync_close_confirm_card(cx);
        } else {
            self.close_session_at(cx, idx);
        }
    }

    fn close_session_at(&mut self, cx: &mut Cx, idx: usize) {
        if idx >= self.sessions.len() {
            return;
        }
        let was_active = idx == self.active_session_idx;
        let item = self.sessions.remove(idx);
        self.undo_close = Some((idx, item.clone()));
        let key = scoped_pin_key(self.active_host_label(), &item.id);
        self.manual_pins.insert(key, false);
        if item.id != DEFAULT_SHELL_ID || !self.sessions.is_empty() {
            self.closed_session_ids.insert(item.id.clone());
        }
        self.pinned_order.retain(|id| id != &item.id);
        // Promote any child sub-sessions to top-level when closing a parent.
        self.session_parents.retain(|_, parent| parent != &item.id);
        if let Some(mut term) = self
            .ui
            .widget(cx, ids!(terminal))
            .borrow_mut::<TerminalView>()
        {
            if let Some(session) = term.session.as_ref() {
                session.close_shell(&item.id);
            }
            term.terminals.remove(&item.id);
            term.sent_geometries.remove(&item.id);
        }
        if self.active_session_idx >= self.sessions.len() {
            self.active_session_idx = self.sessions.len().saturating_sub(1);
        }
        self.ui.button(cx, ids!(status_undo_btn)).set_visible(cx, true);
        self.ui.button(cx, ids!(toast_undo_btn)).set_visible(cx, true);
        self.set_status(cx, Some(&format!("Closed \"{}\".", item.title)));
        self.sync_home_and_scrubber(cx);
        self.sync_top_bar(cx);
        self.persist_state(cx);
        if was_active && self.screen == Some(Screen::Terminal) {
            if !self.sessions.is_empty() {
                self.activate_selected_shell(cx);
                self.sync_top_bar(cx);
            } else if let Some(&next_pc) = self.parked_hosts.keys().next()
                && self.restore_parked_host(cx, next_pc)
                && !self.sessions.is_empty()
            {
                self.activate_selected_shell(cx);
                self.sync_top_bar(cx);
            } else {
                cx.hide_text_ime();
                self.set_screen(cx, Screen::Home);
            }
        }
    }

    fn sync_close_confirm_card(&self, cx: &mut Cx) {
        let card = self.ui.view(cx, ids!(close_confirm_card));
        let Some(idx) = self
            .pending_close_session_idx
            .filter(|&i| i < self.sessions.len())
        else {
            card.set_visible(cx, false);
            return;
        };
        card.set_visible(cx, true);
        let item = &self.sessions[idx];
        self.ui.label(cx, ids!(close_confirm_title)).set_text(
            cx,
            &format!("Close \"{} [{}]\"?", item.title, item.harness),
        );
        let icon = if self.pending_close_dont_ask {
            "\u{f205}"
        } else {
            "\u{f204}"
        };
        self.ui
            .button(cx, ids!(dont_ask_close_toggle))
            .set_text(cx, &format!("{icon}  Don't ask again"));
    }

    fn sync_settings_toggles(&self, cx: &mut Cx) {
        let icon = if self.confirm_close_session {
            "\u{f205}"
        } else {
            "\u{f204}"
        };
        self.ui
            .button(cx, ids!(settings_confirm_close_toggle))
            .set_text(cx, &format!("{icon}  Confirm before closing sessions"));
        let keep_icon = if self.keep_screen_on {
            "\u{f205}"
        } else {
            "\u{f204}"
        };
        self.ui
            .button(cx, ids!(settings_keep_screen_on_toggle))
            .set_text(cx, &format!("{keep_icon}  Keep screen on in terminal"));
        let lh_icon = if self.left_handed {
            "\u{f205}"
        } else {
            "\u{f204}"
        };
        self.ui
            .button(cx, ids!(settings_left_handed_toggle))
            .set_text(cx, &format!("{lh_icon}  Left-handed mode (left scrubber)"));
    }

    fn sync_form_toggles(&self, cx: &mut Cx) {
        let pal = self.current_palette();
        for (btn_id, active, text) in [
            (
                ids!(use_pin),
                self.form_use_pin,
                "Pin server key manually (optional)",
            ),
            (
                ids!(use_key),
                self.form_use_key,
                "Use SSH key from Key Vault",
            ),
            (ids!(use_jump), self.form_use_jump, "Route via SSH jump host"),
            (
                ids!(use_jump_key),
                self.form_use_jump_key,
                "Use SSH key from Key Vault for jump",
            ),
            (
                ids!(use_herdr),
                self.form_use_herdr,
                "Discover Herdr workspaces & panes",
            ),
            (
                ids!(qr_new_autosend),
                self.form_qr_autosend,
                "Send immediately on tap",
            ),
        ] {
            let icon = if active { "\u{f205}" } else { "\u{f204}" };
            self.ui
                .button(cx, btn_id)
                .set_text(cx, &format!("{icon}  {text}"));
            let mut w = self.ui.widget(cx, btn_id);
            let (bg, bc) = if active {
                (pal.surface2, pal.accent)
            } else {
                (pal.bg, pal.border_hi)
            };
            script_apply_eval!(cx, w, {
                draw_bg +: { color: #(bg), border_color: #(bc) }
                draw_text +: { color: #(pal.text) }
            });
        }
    }

    fn set_screen(&mut self, cx: &mut Cx, next: Screen) {
        if next != Screen::Terminal {
            cx.hide_text_ime();
        }
        self.screen = Some(next);
        self.ui
            .view(cx, ids!(screen_home))
            .set_visible(cx, next == Screen::Home);
        self.ui
            .view(cx, ids!(screen_terminal))
            .set_visible(cx, next == Screen::Terminal);
        self.ui
            .view(cx, ids!(screen_add_pc))
            .set_visible(cx, next == Screen::AddPc);
        self.ui
            .view(cx, ids!(screen_keys))
            .set_visible(cx, next == Screen::Keys);
        self.ui
            .view(cx, ids!(screen_quick))
            .set_visible(cx, next == Screen::QuickReplies);
        self.ui
            .view(cx, ids!(screen_themes))
            .set_visible(cx, next == Screen::Themes);
        self.sync_top_bar(cx);
        self.sync_home_and_scrubber(cx);
    }

    fn sync_top_bar(&self, cx: &mut Cx) {
        let screen = self.screen.unwrap_or(Screen::Home);
        let pal = self.current_palette();
        let (connected, ssh_status, latency_ms, reconnect_attempt) = self
            .ui
            .widget(cx, ids!(terminal))
            .borrow::<TerminalView>()
            .and_then(|t| {
                t.session.as_ref().map(|s| {
                    (
                        true,
                        Some(s.status()),
                        s.latency_ms(),
                        s.reconnect_attempt(),
                    )
                })
            })
            .unwrap_or((false, None, None, 0));

        self.ui
            .button(cx, ids!(collie_home))
            .set_text(cx, "");
        let is_home = screen == Screen::Home;
        let is_term = screen == Screen::Terminal;
        let show_back = !is_home && !is_term && !self.back_stack.is_empty();

        let mut home_btn = self.ui.widget(cx, ids!(collie_home));
        let border = if is_home { pal.accent } else { pal.border };
        script_apply_eval!(cx, home_btn, { draw_bg +: { border_color: #(border) } });

        self.ui.button(cx, ids!(btn_back)).set_visible(cx, show_back);
        self.ui.view(cx, ids!(ctx_dot)).set_visible(cx, is_term);
        self.ui
            .button(cx, ids!(ctx_host))
            .set_visible(cx, is_term && self.saved_pcs.len() > 1);
        self.ui
            .button(cx, ids!(ctx_session_btn))
            .set_visible(cx, is_term);
        self.ui.label(cx, ids!(ctx_title)).set_visible(cx, !is_term);

        // Latency / reconnecting indicator in Terminal top bar (only shown when noticeable!)
        let net_badge_info = if is_term && connected {
            if ssh_status == Some(Status::Reconnecting) {
                let txt = if reconnect_attempt > 0 {
                    format!("\u{f021} #{reconnect_attempt}")
                } else {
                    "\u{f021}".into()
                };
                Some((txt, pal.working))
            } else if let Some(ms) = latency_ms {
                if ms >= 300 {
                    Some((format!("\u{f071} {ms}ms"), pal.danger))
                } else if ms >= 120 {
                    Some((format!("\u{f012} {ms}ms"), pal.working))
                } else {
                    None
                }
            } else {
                None
            }
        } else {
            None
        };
        let net_btn = self.ui.button(cx, ids!(ctx_net_badge));
        if let Some((txt, col)) = net_badge_info {
            net_btn.set_text(cx, &txt);
            net_btn.set_visible(cx, true);
            let mut w = self.ui.widget(cx, ids!(ctx_net_badge));
            script_apply_eval!(cx, w, {
                draw_bg +: { color: #(pal.surface), border_color: #(col) }
                draw_text +: { color: #(col), color_hover: #(col), color_down: #(col) }
            });
        } else {
            net_btn.set_visible(cx, false);
        }
        self.ui
            .button(cx, ids!(btn_new_session))
            .set_visible(cx, is_term && connected);
        self.ui
            .button(cx, ids!(btn_tunnels))
            .set_visible(cx, false);
        self.ui
            .button(cx, ids!(btn_bubble))
            .set_visible(cx, false);
        self.ui
            .button(cx, ids!(btn_themes))
            .set_visible(cx, is_home);
        self.ui
            .button(cx, ids!(btn_replies))
            .set_visible(cx, false);
        self.ui.button(cx, ids!(btn_keys)).set_visible(cx, false);
        self.ui
            .button(cx, ids!(btn_add_pc))
            .set_visible(cx, is_home);
        self.ui
            .button(cx, ids!(btn_disconnect))
            .set_visible(cx, false);

        let title = self.ui.label(cx, ids!(ctx_title));
        match screen {
            Screen::Home => {
                let parked_ready = self
                    .parked_hosts
                    .values()
                    .filter(|c| c.session.status() == Status::Ready)
                    .count();
                let count = usize::from(connected) + parked_ready;
                let total = self.saved_pcs.len();
                if total > 0 {
                    title.set_text(cx, &format!("{count}/{total} up"));
                } else {
                    title.set_text(cx, &format!("{count} up"));
                }
            }
            Screen::Terminal => {
                if let Some(item) = self.sessions.get(self.active_session_idx) {
                    self.ui
                        .button(cx, ids!(ctx_host))
                        .set_text(cx, &item.host_label);
                    self.ui
                        .button(cx, ids!(ctx_session_btn))
                        .set_text(cx, &format!("{} [{}]", item.title, item.harness));
                    let mut dot = self.ui.widget(cx, ids!(ctx_dot));
                    let dot_color = status_color(item.status, pal);
                    script_apply_eval!(cx, dot, { draw_bg +: { color: #(dot_color) } });
                } else {
                    self.ui.button(cx, ids!(ctx_host)).set_text(cx, "ssh");
                    self.ui
                        .button(cx, ids!(ctx_session_btn))
                        .set_text(cx, "terminal");
                }
            }
            Screen::AddPc => title.set_text(
                cx,
                if self.editing_pc_idx.is_some() {
                    "\u{f233} edit pc"
                } else {
                    "\u{f233} add pc"
                },
            ),
            Screen::Keys => title.set_text(cx, &format!("{} key vault", nf::KEY)),
            Screen::QuickReplies => title.set_text(
                cx,
                &format!("{} quick replies ({})", nf::BOLT, self.quick_replies.len()),
            ),
            Screen::Themes => title.set_text(cx, &format!("{} themes", nf::PAINT)),
        }
    }

    fn set_status(&self, cx: &mut Cx, msg: Option<&str>) {
        let strip = self.ui.view(cx, ids!(status_strip));
        strip.set_visible(cx, false);
        let toast_bar = self.ui.view(cx, ids!(toast_bar));
        match msg {
            Some(text) if !text.is_empty() => {
                if let Ok(mut log) = self.event_log.lock() {
                    let is_dup = log
                        .back()
                        .and_then(|last| last.split_once("] ").map(|(_, body)| body))
                        .is_some_and(|body| body == text);
                    if !is_dup {
                        let secs = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map(|d| d.as_secs())
                            .unwrap_or(0);
                        let hh = (secs / 3600) % 24;
                        let mm = (secs / 60) % 60;
                        let ss = secs % 60;
                        log.push_back(format!("[{hh:02}:{mm:02}:{ss:02}Z] {text}"));
                        while log.len() > 200 {
                            log.pop_front();
                        }
                    }
                }
                let lower = text.to_ascii_lowercase();
                let is_err = lower.contains("failed")
                    || lower.contains("error")
                    || lower.contains("dropped")
                    || lower.contains("unreachable")
                    || lower.contains("timed out")
                    || lower.contains("could not")
                    || lower.contains("refused")
                    || lower.contains("denied")
                    || lower.contains("invalid");
                if is_err {
                    self.has_unread_error.set(true);
                    let pal = self.current_palette();
                    let mut w = self.ui.widget(cx, ids!(btn_themes));
                    script_apply_eval!(cx, w, {
                        draw_bg +: { border_color: #(pal.blocked) }
                        draw_text +: { color: #(pal.blocked), color_hover: #(pal.blocked), color_down: #(pal.blocked) }
                    });
                }
                self.ui.label(cx, ids!(status_label)).set_text(cx, text);
                self.ui.label(cx, ids!(toast_label)).set_text(cx, text);
                toast_bar.set_visible(cx, true);
                let prev = self.toast_hide_timer.get();
                cx.stop_timer(prev);
                let timeout = if self.undo_close.is_some() { 4.0 } else { 2.2 };
                self.toast_hide_timer.set(cx.start_timeout(timeout));
            }
            _ => {
                toast_bar.set_visible(cx, false);
                self.ui.button(cx, ids!(toast_undo_btn)).set_visible(cx, false);
            }
        }
    }

    fn sync_draft_panel(&self, cx: &mut Cx) {
        self.ui
            .view(cx, ids!(termux_keys_panel))
            .set_visible(cx, !self.draft_mode);
        self.ui
            .view(cx, ids!(termux_draft_panel))
            .set_visible(cx, self.draft_mode);
    }

    fn sync_modifier_labels(&self, cx: &mut Cx) {
        let pal = self.current_palette();
        let mods = self
            .ui
            .widget(cx, ids!(terminal))
            .borrow::<TerminalView>()
            .map(|t| t.modifiers)
            .unwrap_or_default();
        for (btn_id, base, st) in [
            (ids!(ek_ctrl), "CTRL", mods.ctrl),
            (ids!(ek_alt), "ALT", mods.alt),
        ] {
            let label = match st {
                ModifierState::Off => base.to_owned(),
                ModifierState::Latched => format!("{base}*"),
                ModifierState::Locked => format!("{base}!"),
            };
            self.ui.button(cx, btn_id).set_text(cx, &label);
            let mut w = self.ui.widget(cx, btn_id);
            let (bg, fg, bc) = match st {
                ModifierState::Off => (pal.surface, pal.text, pal.border),
                ModifierState::Latched => (pal.surface3, pal.accent, pal.accent),
                ModifierState::Locked => (pal.accent, pal.accent_fg, pal.accent),
            };
            script_apply_eval!(cx, w, {
                draw_bg +: { color: #(bg), border_color: #(bc) }
                draw_text +: { color: #(fg) }
            });
        }
    }

    fn sync_quick_reply_widgets(&self, cx: &mut Cx) {
        let pal = self.current_palette();
        let qr_ids: [&[LiveId]; 7] = [
            ids!(qr_0),
            ids!(qr_1),
            ids!(qr_2),
            ids!(qr_3),
            ids!(qr_4),
            ids!(qr_5),
            ids!(qr_6),
        ];
        for (idx, qr_id) in qr_ids.iter().enumerate() {
            let btn = self.ui.button(cx, qr_id);
            if let Some(qr) = self.quick_replies.get(idx) {
                btn.set_text(cx, &qr.icon);
                btn.set_visible(cx, true);
            } else {
                btn.set_visible(cx, false);
            }
        }
        let qrows: [(&[LiveId], &[LiveId]); 7] = [
            (ids!(qrow_0), ids!(qrow_0.edit_btn)),
            (ids!(qrow_1), ids!(qrow_1.edit_btn)),
            (ids!(qrow_2), ids!(qrow_2.edit_btn)),
            (ids!(qrow_3), ids!(qrow_3.edit_btn)),
            (ids!(qrow_4), ids!(qrow_4.edit_btn)),
            (ids!(qrow_5), ids!(qrow_5.edit_btn)),
            (ids!(qrow_6), ids!(qrow_6.edit_btn)),
        ];
        for (idx, (row_id, edit_id)) in qrows.iter().enumerate() {
            if let Some(qr) = self.quick_replies.get(idx) {
                self.ui.view(cx, row_id).set_visible(cx, true);
                let mode = if qr.auto_send { "send" } else { "draft" };
                let preview: String = if qr.text.chars().count() > 28 {
                    let cut: String = qr.text.chars().take(27).collect();
                    format!("{}…", cut.trim_end())
                } else {
                    qr.text.clone()
                };
                let is_editing = self.editing_qr_idx == Some(idx);
                self.ui.button(cx, edit_id).set_text(
                    cx,
                    &format!("{}  [{mode}]  {preview}", qr.chip_text()),
                );
                let mut w = self.ui.widget(cx, edit_id);
                let (bg, bc) = if is_editing {
                    (pal.surface2, pal.accent)
                } else {
                    (pal.bg, pal.border)
                };
                script_apply_eval!(cx, w, {
                    draw_bg +: { color: #(bg), border_color: #(bc) }
                    draw_text +: { color: #(pal.text) }
                });
            } else {
                self.ui.view(cx, row_id).set_visible(cx, false);
            }
        }
        if let Some(idx) = self.editing_qr_idx {
            self.ui
                .label(cx, ids!(qr_editor_title))
                .set_text(cx, &format!("EDITING SLOT #{}", idx + 1));
            self.ui
                .button(cx, ids!(qr_save_btn))
                .set_text(cx, "\u{f0c7} update reply");
            self.ui
                .button(cx, ids!(qr_new_mode_btn))
                .set_visible(cx, true);
        } else {
            self.ui
                .label(cx, ids!(qr_editor_title))
                .set_text(cx, "ADD NEW QUICK REPLY (7 MAX)");
            self.ui
                .button(cx, ids!(qr_save_btn))
                .set_text(cx, "\u{f067} save quick reply");
            self.ui
                .button(cx, ids!(qr_new_mode_btn))
                .set_visible(cx, false);
        }
    }

    fn save_quick_reply(&mut self, cx: &mut Cx) {
        let icon = self.ui.text_input(cx, ids!(qr_new_icon)).text();
        let label = self.ui.text_input(cx, ids!(qr_new_label)).text();
        let text = self.ui.text_input(cx, ids!(qr_new_text)).text();
        let auto_send = self.form_qr_autosend;
        let text = text.trim().to_owned();
        if text.is_empty() {
            self.set_status(cx, Some("Enter prompt text for the quick reply."));
            return;
        }
        let icon = if icon.trim().is_empty() {
            nf::BOLT.to_owned()
        } else {
            icon.trim().chars().take(2).collect()
        };
        let qr = QuickReply {
            icon,
            label: label.trim().chars().take(12).collect(),
            text,
            auto_send,
        };
        let msg = if let Some(idx) = self.editing_qr_idx.take()
            && idx < self.quick_replies.len()
        {
            self.quick_replies[idx] = qr;
            "Quick reply updated."
        } else if self.quick_replies.len() >= 7 {
            self.quick_replies[6] = qr;
            "Replaced slot #7 quick reply."
        } else {
            self.quick_replies.push(qr);
            "Quick reply added to terminal bar."
        };
        self.ui.text_input(cx, ids!(qr_new_icon)).set_text(cx, "");
        self.ui.text_input(cx, ids!(qr_new_label)).set_text(cx, "");
        self.ui.text_input(cx, ids!(qr_new_text)).set_text(cx, "");
        self.sync_quick_reply_widgets(cx);
        self.sync_top_bar(cx);
        self.persist_state(cx);
        self.set_status(cx, Some(msg));
    }

    fn home_filtered_session_indices(&self) -> Vec<usize> {
        let filtered: Vec<usize> = self
            .sessions
            .iter()
            .enumerate()
            .filter_map(|(idx, s)| {
                if self.home_filter_pinned {
                    (s.herdr_pinned || s.pinned).then_some(idx)
                } else if let Some(ref ws_id) = self.selected_space_id {
                    (s.workspace_id.as_deref() == Some(ws_id.as_str())).then_some(idx)
                } else {
                    Some(idx)
                }
            })
            .collect();
        // Never hide all sessions behind a stale pin/space filter.
        if filtered.is_empty() && !self.sessions.is_empty() {
            (0..self.sessions.len()).collect()
        } else {
            filtered
        }
    }

    fn browser_filtered_session_indices(&self) -> Vec<usize> {
        match self.browser_tab {
            0 => self
                .sessions
                .iter()
                .enumerate()
                .filter_map(|(idx, s)| (s.herdr_pinned || s.pinned).then_some(idx))
                .collect(),
            1 => self
                .sessions
                .iter()
                .enumerate()
                .filter_map(|(idx, s)| {
                    if let Some(ref ws_id) = self.selected_space_id {
                        (s.workspace_id.as_deref() == Some(ws_id.as_str())).then_some(idx)
                    } else {
                        Some(idx)
                    }
                })
                .collect(),
            _ => Vec::new(),
        }
    }

    fn live_host_indices(&self) -> Vec<usize> {
        let mut set = std::collections::BTreeSet::new();
        if let Some(idx) = self.connected_pc_idx {
            set.insert(idx);
        }
        for &idx in self.parked_hosts.keys() {
            set.insert(idx);
        }
        set.into_iter().collect()
    }

    fn disconnect_pc(&mut self, cx: &mut Cx, idx: usize) {
        let name = self
            .saved_pcs
            .get(idx)
            .map(|p| p.display_name().to_owned())
            .unwrap_or_else(|| "host".into());
        if self.connected_pc_idx == Some(idx) {
            if let Some(mut term) = self
                .ui
                .widget(cx, ids!(terminal))
                .borrow_mut::<TerminalView>()
            {
                term.session.take();
                term.background.redraw(cx);
            }
            cx.hide_text_ime();
            self.connected_pc_idx = None;
            self.pending_connect = None;
            self.pending_tofu = None;
            self.desired_session_id = None;
            self.pending_restore_tunnels.clear();
            self.sessions.clear();
            self.herdr_spaces.clear();
            self.attached_herdr_panes.clear();
            self.closed_session_ids.clear();
            self.listening_ports.clear();
            self.active_tunnels.clear();
            self.herdr_initial_attached = false;
            self.selected_space_id = None;
            self.home_filter_pinned = false;
            self.active_session_idx = 0;
            // Promote the next live parked host so Home stays populated seamlessly.
            if let Some(&next_idx) = self.parked_hosts.keys().next() {
                self.restore_parked_host(cx, next_idx);
            } else {
                self.herdr_summary = "disconnected".into();
                android_bubbles::set_keep_alive(false);
            }
        } else {
            self.parked_hosts.remove(&idx);
            if self.connected_pc_idx.is_none() && self.parked_hosts.is_empty() {
                android_bubbles::set_keep_alive(false);
            }
        }
        self.sync_home_and_scrubber(cx);
        self.sync_top_bar(cx);
        self.set_status(cx, Some(&format!("Disconnected {name}")));
    }

    fn all_pinned_entries(&self) -> Vec<PinnedEntry> {
        let mut by_host: BTreeMap<Option<usize>, Vec<PinnedEntry>> = BTreeMap::new();
        if self.connected_pc_idx.is_some() || !self.sessions.is_empty() {
            let active_list: Vec<PinnedEntry> = self
                .sessions
                .iter()
                .enumerate()
                .filter_map(|(i, s)| {
                    s.pinned.then_some((
                        self.connected_pc_idx,
                        i,
                        s.status,
                        s.host_label.clone(),
                        s.title.clone(),
                    ))
                })
                .collect();
            if !active_list.is_empty() {
                by_host.insert(self.connected_pc_idx, active_list);
            }
        }
        for (&pc_idx, conn) in &self.parked_hosts {
            let parked_list: Vec<PinnedEntry> = conn
                .sessions
                .iter()
                .enumerate()
                .filter_map(|(i, s)| {
                    s.pinned.then_some((
                        Some(pc_idx),
                        i,
                        s.status,
                        s.host_label.clone(),
                        s.title.clone(),
                    ))
                })
                .collect();
            if !parked_list.is_empty() {
                by_host.insert(Some(pc_idx), parked_list);
            }
        }
        by_host.into_values().flatten().collect()
    }

    fn sync_home_and_scrubber(&mut self, cx: &mut Cx) {
        let pal = self.current_palette();
        let has_pcs = !self.saved_pcs.is_empty();
        self.ui.view(cx, ids!(empty_card)).set_visible(cx, !has_pcs);
        // Show "import json" on Home only when 0 PCs; otherwise it lives inside "+ pc".
        self.ui.view(cx, ids!(home_footer)).set_visible(cx, false);

        let ssh_status = self
            .ui
            .widget(cx, ids!(terminal))
            .borrow::<TerminalView>()
            .and_then(|t| t.session.as_ref().map(Session::status));
        let show_live = !self.sessions.is_empty();
        self.ui
            .view(cx, ids!(live_sessions_card))
            .set_visible(cx, show_live);
        if show_live {
            let conn_name = self
                .connected_pc_idx
                .and_then(|i| self.saved_pcs.get(i))
                .map(SavedPc::display_name)
                .unwrap_or(self.configured_host.as_str());
            let header_text = if self.herdr_summary.contains("unavailable")
                || self.herdr_summary.contains("no herdr")
            {
                format!("{} · no herdr (plain ssh)", conn_name.to_uppercase())
            } else {
                format!("{} · {}", conn_name.to_uppercase(), self.sessions.len())
            };
            self.ui
                .label(cx, ids!(pc_herdr_status))
                .set_text(cx, &header_text);
            self.ui
                .button(cx, ids!(pc_tunnels_btn))
                .set_visible(cx, ssh_status == Some(Status::Ready));
            self.ui
                .button(cx, ids!(pc_new_session_btn))
                .set_visible(cx, ssh_status == Some(Status::Ready));

            let show_filters = self.sessions.len() > 2;
            self.ui
                .view(cx, ids!(home_space_bar))
                .set_visible(cx, show_filters);
            if show_filters {
                let pinned_n = self
                    .sessions
                    .iter()
                    .filter(|s| s.herdr_pinned || s.pinned)
                    .count();
                self.ui
                    .button(cx, ids!(hs_pinned))
                    .set_text(cx, &format!("{} pinned ({pinned_n})", nf::PIN));
                self.ui
                    .button(cx, ids!(hs_all))
                    .set_text(cx, &format!("all ({})", self.sessions.len()));

                let style_chip = |cx: &mut Cx, id: &[LiveId], active: bool| {
                    let mut w = self.ui.widget(cx, id);
                    let (bg, fg, bc) = if active {
                        (pal.accent, pal.accent_fg, pal.accent)
                    } else {
                        (pal.surface, pal.text, pal.border)
                    };
                    script_apply_eval!(cx, w, {
                        draw_bg +: { color: #(bg), border_color: #(bc) }
                        draw_text +: { color: #(fg), color_hover: #(fg), color_down: #(fg) }
                    });
                };
                style_chip(cx, ids!(hs_pinned), self.home_filter_pinned);
                style_chip(
                    cx,
                    ids!(hs_all),
                    !self.home_filter_pinned && self.selected_space_id.is_none(),
                );
                let hs_ids: [&[LiveId]; 6] = [
                    ids!(hs_0),
                    ids!(hs_1),
                    ids!(hs_2),
                    ids!(hs_3),
                    ids!(hs_4),
                    ids!(hs_5),
                ];
                let show_spaces = self.herdr_spaces.len() > 1;
                for (i, hs_id) in hs_ids.iter().enumerate() {
                    let btn = self.ui.button(cx, hs_id);
                    if show_spaces && let Some(sp) = self.herdr_spaces.get(i) {
                        btn.set_text(cx, &format!("{} ({})", sp.label, sp.pane_count));
                        btn.set_visible(cx, true);
                        let active = !self.home_filter_pinned
                            && self.selected_space_id.as_deref()
                                == Some(sp.workspace_id.as_str());
                        style_chip(cx, hs_id, active);
                    } else {
                        btn.set_visible(cx, false);
                    }
                }
            }
        }

        // Stacked saved PC cards (all saved PCs visible at once)
        let pc_cards: [PcCardIds; 6] = [
            (
                ids!(pc_0),
                ids!(pc_0.head),
                ids!(pc_0.head.dot),
                ids!(pc_0.head.info.name_row.name),
                ids!(pc_0.head.info.name_row.route),
                ids!(pc_0.head.info.sub),
                ids!(pc_0.head.edit_btn),
                ids!(pc_0.head.connect_btn),
            ),
            (
                ids!(pc_1),
                ids!(pc_1.head),
                ids!(pc_1.head.dot),
                ids!(pc_1.head.info.name_row.name),
                ids!(pc_1.head.info.name_row.route),
                ids!(pc_1.head.info.sub),
                ids!(pc_1.head.edit_btn),
                ids!(pc_1.head.connect_btn),
            ),
            (
                ids!(pc_2),
                ids!(pc_2.head),
                ids!(pc_2.head.dot),
                ids!(pc_2.head.info.name_row.name),
                ids!(pc_2.head.info.name_row.route),
                ids!(pc_2.head.info.sub),
                ids!(pc_2.head.edit_btn),
                ids!(pc_2.head.connect_btn),
            ),
            (
                ids!(pc_3),
                ids!(pc_3.head),
                ids!(pc_3.head.dot),
                ids!(pc_3.head.info.name_row.name),
                ids!(pc_3.head.info.name_row.route),
                ids!(pc_3.head.info.sub),
                ids!(pc_3.head.edit_btn),
                ids!(pc_3.head.connect_btn),
            ),
            (
                ids!(pc_4),
                ids!(pc_4.head),
                ids!(pc_4.head.dot),
                ids!(pc_4.head.info.name_row.name),
                ids!(pc_4.head.info.name_row.route),
                ids!(pc_4.head.info.sub),
                ids!(pc_4.head.edit_btn),
                ids!(pc_4.head.connect_btn),
            ),
            (
                ids!(pc_5),
                ids!(pc_5.head),
                ids!(pc_5.head.dot),
                ids!(pc_5.head.info.name_row.name),
                ids!(pc_5.head.info.name_row.route),
                ids!(pc_5.head.info.sub),
                ids!(pc_5.head.edit_btn),
                ids!(pc_5.head.connect_btn),
            ),
        ];

        let disc_btns: [IdPath; 6] = [
            ids!(pc_0.head.disconnect_btn),
            ids!(pc_1.head.disconnect_btn),
            ids!(pc_2.head.disconnect_btn),
            ids!(pc_3.head.disconnect_btn),
            ids!(pc_4.head.disconnect_btn),
            ids!(pc_5.head.disconnect_btn),
        ];
        for (idx, (card_id, head_id, dot_id, name_id, route_id, sub_id, edit_id, conn_id)) in
            pc_cards.iter().enumerate()
        {
            if let Some(pc) = self.saved_pcs.get(idx) {
                self.ui.view(cx, card_id).set_visible(cx, true);
                let is_conn = self.connected_pc_idx == Some(idx);
                let pc_status = if is_conn {
                    ssh_status
                } else {
                    self.parked_hosts.get(&idx).map(|c| c.session.status())
                };
                let is_live = matches!(
                    pc_status,
                    Some(Status::Ready | Status::Connecting | Status::Reconnecting)
                );
                let disc_btn = self.ui.button(cx, disc_btns[idx]);
                disc_btn.set_visible(cx, is_live);
                if is_live {
                    let mut disc_w = self.ui.widget(cx, disc_btns[idx]);
                    let clear = vec4(0.0, 0.0, 0.0, 0.0);
                    script_apply_eval!(cx, disc_w, {
                        draw_bg +: { color: #(clear), border_color: #(clear) }
                        draw_text +: { color: #(pal.muted), color_hover: #(pal.danger), color_down: #(pal.danger) }
                    });
                }
                let (dot_color, conn_text) = match pc_status {
                    Some(Status::Ready) => (pal.done, "\u{f120} open"),
                    Some(Status::Reconnecting) => (pal.blocked, "\u{f021} dropped"),
                    Some(Status::Connecting) => (pal.working, "…"),
                    _ => (pal.idle, "\u{f120} connect"),
                };
                let mut head_w = self.ui.widget(cx, head_id);
                script_apply_eval!(cx, head_w, { draw_bg +: { color: #(pal.surface2) } });
                let mut dot_w = self.ui.widget(cx, dot_id);
                script_apply_eval!(cx, dot_w, { draw_bg +: { color: #(dot_color) } });

                self.ui.label(cx, name_id).set_text(cx, pc.display_name());
                let mut name_w = self.ui.widget(cx, name_id);
                script_apply_eval!(cx, name_w, { draw_text +: { color: #(pal.text) } });

                self.ui
                    .label(cx, route_id)
                    .set_text(cx, &format!("[{}]", pc.route_label()));
                let mut route_w = self.ui.widget(cx, route_id);
                script_apply_eval!(cx, route_w, { draw_text +: { color: #(pal.muted) } });

                let auth_text = if pc.use_key {
                    format!("{} {}", nf::KEY, pc.key_label.as_deref().unwrap_or("key"))
                } else {
                    format!("{} password", nf::LOCK)
                };
                self.ui.label(cx, sub_id).set_text(
                    cx,
                    &format!("{}@{}:{} · {}", pc.username, pc.host, pc.port, auth_text),
                );
                let mut sub_w = self.ui.widget(cx, sub_id);
                script_apply_eval!(cx, sub_w, { draw_text +: { color: #(pal.muted) } });

                let mut edit_w = self.ui.widget(cx, edit_id);
                let clear = vec4(0.0, 0.0, 0.0, 0.0);
                script_apply_eval!(cx, edit_w, {
                    draw_bg +: { color: #(clear), border_color: #(clear) }
                    draw_text +: { color: #(pal.muted), color_hover: #(pal.text), color_down: #(pal.text) }
                });
                self.ui.button(cx, conn_id).set_text(cx, conn_text);
                let mut conn_w = self.ui.widget(cx, conn_id);
                script_apply_eval!(cx, conn_w, {
                    draw_bg +: { color: #(pal.accent), color_hover: #(pal.accent), color_down: #(pal.border_hi), border_color: #(pal.accent) }
                    draw_text +: { color: #(pal.accent_fg), color_hover: #(pal.accent_fg), color_down: #(pal.accent_fg) }
                });
            } else {
                self.ui.view(cx, card_id).set_visible(cx, false);
            }
        }

        // Sync scrollable connected-host switcher bar at top of Home live sessions card.
        let live_hosts = self.live_host_indices();
        let show_host_bar = live_hosts.len() > 1;
        self.ui.view(cx, ids!(home_host_bar)).set_visible(cx, show_host_bar);
        let hh_btns: [&[LiveId]; 6] = [
            ids!(hh_0),
            ids!(hh_1),
            ids!(hh_2),
            ids!(hh_3),
            ids!(hh_4),
            ids!(hh_5),
        ];
        for (slot, btn_id) in hh_btns.iter().enumerate() {
            let btn = self.ui.button(cx, btn_id);
            if show_host_bar && let Some(&pc_idx) = live_hosts.get(slot) {
                btn.set_visible(cx, true);
                let host_name = self
                    .saved_pcs
                    .get(pc_idx)
                    .map(|p| p.display_name())
                    .unwrap_or("host");
                let count = if self.connected_pc_idx == Some(pc_idx) {
                    self.sessions.len()
                } else {
                    self.parked_hosts
                        .get(&pc_idx)
                        .map(|c| c.sessions.len())
                        .unwrap_or(0)
                };
                btn.set_text(cx, &format!("{host_name} · {count}"));
                let selected = self.connected_pc_idx == Some(pc_idx);
                let mut w = self.ui.widget(cx, btn_id);
                if selected {
                    script_apply_eval!(cx, w, {
                        draw_bg +: { color: #(pal.accent), border_color: #(pal.accent) }
                        draw_text +: { color: #(pal.accent_fg) }
                    });
                } else {
                    script_apply_eval!(cx, w, {
                        draw_bg +: { color: #(pal.surface2), border_color: #(pal.border) }
                        draw_text +: { color: #(pal.text) }
                    });
                }
            } else {
                btn.set_visible(cx, false);
            }
        }

        let rows: [SessionRowIds; 10] = [
            (
                ids!(sess_0),
                ids!(sess_0.inner.dot),
                ids!(sess_0.inner.info.open_btn),
                ids!(sess_0.inner.info.meta),
                ids!(sess_0.inner.pin_btn),
            ),
            (
                ids!(sess_1),
                ids!(sess_1.inner.dot),
                ids!(sess_1.inner.info.open_btn),
                ids!(sess_1.inner.info.meta),
                ids!(sess_1.inner.pin_btn),
            ),
            (
                ids!(sess_2),
                ids!(sess_2.inner.dot),
                ids!(sess_2.inner.info.open_btn),
                ids!(sess_2.inner.info.meta),
                ids!(sess_2.inner.pin_btn),
            ),
            (
                ids!(sess_3),
                ids!(sess_3.inner.dot),
                ids!(sess_3.inner.info.open_btn),
                ids!(sess_3.inner.info.meta),
                ids!(sess_3.inner.pin_btn),
            ),
            (
                ids!(sess_4),
                ids!(sess_4.inner.dot),
                ids!(sess_4.inner.info.open_btn),
                ids!(sess_4.inner.info.meta),
                ids!(sess_4.inner.pin_btn),
            ),
            (
                ids!(sess_5),
                ids!(sess_5.inner.dot),
                ids!(sess_5.inner.info.open_btn),
                ids!(sess_5.inner.info.meta),
                ids!(sess_5.inner.pin_btn),
            ),
            (
                ids!(sess_6),
                ids!(sess_6.inner.dot),
                ids!(sess_6.inner.info.open_btn),
                ids!(sess_6.inner.info.meta),
                ids!(sess_6.inner.pin_btn),
            ),
            (
                ids!(sess_7),
                ids!(sess_7.inner.dot),
                ids!(sess_7.inner.info.open_btn),
                ids!(sess_7.inner.info.meta),
                ids!(sess_7.inner.pin_btn),
            ),
            (
                ids!(sess_8),
                ids!(sess_8.inner.dot),
                ids!(sess_8.inner.info.open_btn),
                ids!(sess_8.inner.info.meta),
                ids!(sess_8.inner.pin_btn),
            ),
            (
                ids!(sess_9),
                ids!(sess_9.inner.dot),
                ids!(sess_9.inner.info.open_btn),
                ids!(sess_9.inner.info.meta),
                ids!(sess_9.inner.pin_btn),
            ),
        ];

        let filtered_indices = self.home_filtered_session_indices();
        for (slot, (row_id, dot_id, open_id, meta_id, pin_id)) in rows.iter().enumerate() {
            if let Some(&real_idx) = filtered_indices.get(slot)
                && let Some(item) = self.sessions.get(real_idx)
            {
                self.ui.view(cx, row_id).set_visible(cx, true);
                let dc = status_color(item.status, pal);
                let mut dot_w = self.ui.widget(cx, dot_id);
                script_apply_eval!(cx, dot_w, { draw_bg +: { color: #(dc) } });

                self.ui
                    .button(cx, open_id)
                    .set_text(cx, &item.title);
                let mut open_w = self.ui.widget(cx, open_id);
                script_apply_eval!(cx, open_w, { draw_text +: { color: #(pal.text) } });

                let meta_text = if item.herdr_terminal_id.is_some() {
                    format!("{} · {}", item.workspace, item.status.label())
                } else {
                    item.workspace.clone()
                };
                self.ui.label(cx, meta_id).set_text(cx, &meta_text);
                let mut meta_w = self.ui.widget(cx, meta_id);
                script_apply_eval!(cx, meta_w, { draw_text +: { color: #(pal.muted) } });

                let pin_btn = self.ui.button(cx, pin_id);
                pin_btn.set_text(cx, nf::PIN);
                let mut pin_w = self.ui.widget(cx, pin_id);
                let clear = vec4(0.0, 0.0, 0.0, 0.0);
                let fg = if item.pinned { pal.text } else { pal.muted };
                script_apply_eval!(cx, pin_w, {
                    draw_bg +: { color: #(clear), border_color: #(clear) }
                    draw_text +: { color: #(fg) }
                });
            } else {
                self.ui.view(cx, row_id).set_visible(cx, false);
            }
        }

        // Update EdgeScrubber state with pinned sessions from ALL live hosts (active + parked).
        let pinned_all = self.all_pinned_entries();
        let active_pinned = pinned_all
            .iter()
            .position(|(pc_idx, i, _, _, _)| {
                *pc_idx == self.connected_pc_idx && *i == self.active_session_idx
            })
            .unwrap_or(0);
        let statuses: Vec<SessionStatus> =
            pinned_all.iter().map(|(_, _, st, _, _)| *st).collect();
        let labels: Vec<String> = pinned_all
            .iter()
            .map(|(_, _, _, host, title)| short_scrubber_label(title, host))
            .collect();
        self.ui
            .view(cx, ids!(tutorial_card))
            .set_visible(cx, !self.seen_tutorial);
        let scrubber_w = self.ui.widget(cx, ids!(scrubber));
        let scrubber_left_w = self.ui.widget(cx, ids!(scrubber_left));
        let show_scrubber = !statuses.is_empty();
        self.ui
            .view(cx, ids!(scrubber_wrap))
            .set_visible(cx, show_scrubber && !self.left_handed);
        self.ui
            .view(cx, ids!(scrubber_left_wrap))
            .set_visible(cx, show_scrubber && self.left_handed);
        if let Some(mut scrubber) = scrubber_w.borrow_mut::<EdgeScrubber>() {
            scrubber.set_state(cx, statuses.clone(), labels.clone(), active_pinned, pal);
        }
        if let Some(mut scrubber_l) = scrubber_left_w.borrow_mut::<EdgeScrubber>() {
            scrubber_l.set_state(cx, statuses, labels, active_pinned, pal);
        }
        if let Some(mut joy) = self
            .ui
            .widget(cx, ids!(ek_joystick))
            .borrow_mut::<CursorJoystick>()
        {
            joy.set_palette(cx, pal);
        }
    }

    fn sync_tofu_card(&self, cx: &mut Cx) {
        let wrap = self.ui.view(cx, ids!(tofu_wrap));
        if let Some(prompt) = &self.pending_tofu {
            self.ui
                .label(cx, ids!(tofu_host_label))
                .set_text(cx, &format!("{}:{} · {}", prompt.host, prompt.port, prompt.key_type));
            self.ui
                .label(cx, ids!(tofu_fp_label))
                .set_text(cx, &prompt.fingerprint);
            wrap.set_visible(cx, true);
        } else {
            wrap.set_visible(cx, false);
        }
    }

    fn resolve_hop_pin(&self, hop: &PendingHop) -> String {
        let explicit = hop.explicit_pin.trim();
        if !explicit.is_empty() {
            return explicit.to_owned();
        }
        self.trusted_hosts
            .get(&(hop.host.trim().to_owned(), hop.port))
            .cloned()
            .unwrap_or_default()
    }

    fn start_ssh_connection(&mut self, cx: &mut Cx) {
        let field = |cx: &mut Cx, id: &[LiveId]| self.ui.text_input(cx, id).text();
        let host = field(cx, ids!(host));
        let user = field(cx, ids!(user));
        let Some(port) = ssh_port(&field(cx, ids!(port))) else {
            self.last_ssh_result = Some("Invalid SSH port");
            self.set_status(cx, Some("Enter a valid SSH port."));
            return;
        };
        let use_jump = self.form_use_jump;
        let jump_port = if use_jump {
            let Some(p) = ssh_port(&field(cx, ids!(jump_port))) else {
                self.last_ssh_result = Some("Invalid SSH jump port");
                self.set_status(cx, Some("Enter a valid jump port."));
                return;
            };
            p
        } else {
            22
        };
        let use_key = self.form_use_key;
        let use_jump_key = use_jump && self.form_use_jump_key;
        if (use_key || use_jump_key) && self.vault_keys.is_empty() {
            self.last_ssh_result = Some("No SSH key in Key Vault");
            self.set_status(
                cx,
                Some("Create or import a key in Key Vault first."),
            );
            return;
        }
        let target_key_label = use_key.then(|| {
            self.form_key_label
                .clone()
                .or_else(|| self.active_vault_key().map(|k| k.label.clone()))
        }).flatten();
        let jump_key_label = use_jump_key.then(|| {
            self.form_jump_key_label
                .clone()
                .or_else(|| self.active_vault_key().map(|k| k.label.clone()))
        }).flatten();
        let target = PendingHop {
            host,
            port,
            username: user,
            explicit_pin: field(cx, ids!(host_key)),
            password: (!use_key).then(|| self.take_password(cx, ids!(password))),
            use_key,
            key_label: target_key_label,
        };
        let jump = use_jump.then(|| PendingHop {
            host: field(cx, ids!(jump_host)),
            port: jump_port,
            username: field(cx, ids!(jump_user)),
            explicit_pin: field(cx, ids!(jump_key)),
            password: (!use_jump_key).then(|| self.take_password(cx, ids!(jump_password))),
            use_key: use_jump_key,
            key_label: jump_key_label,
        });
        let herdr_session = self.form_use_herdr.then(|| field(cx, ids!(herdr_session)));
        if let Ok(saved_pc) = self.pc_from_form(cx) {
            let idx = self.upsert_pc(saved_pc, self.editing_pc_idx);
            self.active_pc_idx = Some(idx);
            self.editing_pc_idx = Some(idx);
            self.persist_state(cx);
        }
        self.pending_tofu = None;
        self.sync_tofu_card(cx);
        let pending = PendingConnect {
            target,
            jump,
            herdr_session,
        };
        self.connect_with_pending(cx, pending);
    }

    fn connect_with_pending(&mut self, cx: &mut Cx, pending: PendingConnect) {
        // Avoid tearing down and churning duplicate SSH logins to the SAME live endpoint.
        // Compare against `pending_connect` (the actual active session endpoint), not
        // display/UI fields like `configured_host`, which may already reflect a newly clicked PC.
        let same_target = self.pending_connect.as_ref().is_some_and(|cur| {
            cur.target.host.trim() == pending.target.host.trim()
                && cur.target.port == pending.target.port
                && cur.target.username.trim() == pending.target.username.trim()
                && cur
                    .jump
                    .as_ref()
                    .map(|j| (j.host.trim(), j.port, j.username.trim()))
                    == pending
                        .jump
                        .as_ref()
                        .map(|j| (j.host.trim(), j.port, j.username.trim()))
        });
        let active_status = self
            .ui
            .widget(cx, ids!(terminal))
            .borrow::<TerminalView>()
            .and_then(|t| t.session.as_ref().map(Session::status));
        if same_target
            && matches!(
                active_status,
                Some(Status::Connecting | Status::Ready | Status::Reconnecting)
            )
        {
            if active_status == Some(Status::Reconnecting) {
                if let Some(term) = self
                    .ui
                    .widget(cx, ids!(terminal))
                    .borrow::<TerminalView>()
                    && let Some(session) = term.session.as_ref()
                {
                    session.recover_now();
                }
                self.set_status(cx, Some("Reconnecting…"));
            } else if active_status == Some(Status::Connecting) {
                self.set_status(
                    cx,
                    Some(&format!("Connecting to {}…", pending.target.host.trim())),
                );
            }
            self.set_screen(cx, Screen::Terminal);
            return;
        }
        let build_endpoint = |hop: &PendingHop| -> Result<Endpoint, &'static str> {
            let authentication = if hop.use_key {
                let Some(entry) = self.vault_key_for_label(hop.key_label.as_deref()) else {
                    return Err("No SSH key in Key Vault");
                };
                Authentication::GeneratedKey(entry.key.clone())
            } else {
                Authentication::Password(hop.password.clone().unwrap_or_default())
            };
            Ok(Endpoint {
                host: hop.host.clone(),
                port: hop.port,
                username: hop.username.clone(),
                server_key: self.resolve_hop_pin(hop),
                authentication,
            })
        };
        let endpoint = match build_endpoint(&pending.target) {
            Ok(ep) => ep,
            Err(error) => {
                self.pending_connect = None;
                self.last_ssh_result = Some(error);
                self.set_status(cx, Some(error));
                return;
            }
        };
        let jumps: Vec<Endpoint> = match &pending.jump {
            Some(j) => match build_endpoint(j) {
                Ok(ep) => vec![ep],
                Err(error) => {
                    self.pending_connect = None;
                    self.last_ssh_result = Some(error);
                    self.set_status(cx, Some(error));
                    return;
                }
            },
            None => vec![],
        };
        let herdr = pending.herdr_session.is_some();

        if !same_target
            && self.connected_pc_idx.is_some()
            && self.connected_pc_idx != self.active_pc_idx
        {
            self.park_active_host(cx);
        }

        let geometry = self
            .ui
            .widget(cx, ids!(terminal))
            .borrow::<TerminalView>()
            .map(|t| t.geometry)
            .unwrap_or_default();

        match Session::start(
            endpoint,
            jumps,
            pending.herdr_session.clone(),
            geometry,
            SignalToUI::set_ui_signal,
        ) {
            Ok(session) => {
                self.pending_connect = Some(pending.clone());
                self.connected_pc_idx = self.active_pc_idx;
                self.configured_host = self
                    .connected_pc_idx
                    .and_then(|i| self.saved_pcs.get(i))
                    .map(|p| p.display_name().to_owned())
                    .unwrap_or_else(|| pending.target.host.trim().to_owned());
                self.configured_port = pending.target.port;
                self.configured_user = pending.target.username.trim().to_owned();
                self.configured_route = match &pending.jump {
                    Some(j) => format!("jump: {}", j.host.trim()),
                    None => "direct".into(),
                };
                self.configured_auth = if pending.target.use_key {
                    let lbl = self
                        .vault_key_for_label(pending.target.key_label.as_deref())
                        .map(|k| k.label.as_str())
                        .unwrap_or("key");
                    format!("{} {}", nf::KEY, lbl)
                } else {
                    format!("{} password", nf::LOCK)
                };
                self.herdr_enabled = herdr;
                let (items, spaces, summary) =
                    build_session_items(&self.configured_host, Status::Connecting, herdr, None);
                self.sessions = items;
                self.herdr_spaces = spaces;
                self.attached_herdr_panes.clear();
            self.closed_session_ids.clear();
                self.prev_session_statuses.clear();
                self.herdr_seen_first_snapshot = false;
                self.herdr_initial_attached = false;
                self.selected_space_id = None;
                self.home_filter_pinned = false;
                self.active_session_idx = 0;
                self.herdr_summary = summary;

                if let Some(mut terminal) = self
                    .ui
                    .widget(cx, ids!(terminal))
                    .borrow_mut::<TerminalView>()
                {
                    terminal.reset_shells(cx, geometry);
                    terminal.session = Some(session);
                    terminal.ime = ImeBuffer::default();
                    terminal.background.redraw(cx);
                }
                self.listening_ports.clear();
                self.active_tunnels.clear();
                self.detected_harnesses = default_harnesses();
                self.harness_picker_open = false;
                self.sync_harness_picker(cx);
                self.clipboard_request = None;
                self.last_ssh_result = Some("Connecting");
                self.set_status(cx, Some("Connecting…"));
        android_bubbles::set_keep_alive(true);
                self.back_stack.clear();
                self.sync_home_and_scrubber(cx);
                self.sync_top_bar(cx);
                self.set_screen(cx, Screen::Home);
            }
            Err(error) => {
                self.pending_connect = None;
                self.last_ssh_result = Some(error);
                self.set_status(cx, Some(error));
            }
        }
    }

    fn show_auth_fields(&self, cx: &mut Cx, use_key: bool) {
        self.ui
            .view(cx, ids!(password_fields))
            .set_visible(cx, !use_key);
        self.ui
            .view(cx, ids!(login_key_fields))
            .set_visible(cx, use_key);
        if use_key {
            self.ui.text_input(cx, ids!(password)).set_text(cx, "");
        }
    }

    fn import_profile(&mut self, cx: &mut Cx, text: Option<&str>) {
        let parsed = text
            .ok_or_else(|| "Copy a Collie JSON profile before importing.".to_owned())
            .and_then(Profile::from_json);
        let profile = match parsed {
            Ok(profile) => profile,
            Err(error) => {
                self.set_status(cx, Some(&error));
                return;
            }
        };
        let target = profile.target;
        self.ui
            .text_input(cx, ids!(host))
            .set_text(cx, &target.host);
        self.ui
            .text_input(cx, ids!(port))
            .set_text(cx, &target.port.to_string());
        self.ui
            .text_input(cx, ids!(user))
            .set_text(cx, &target.username);
        self.ui
            .text_input(cx, ids!(host_key))
            .set_text(cx, &target.server_key);
        let has_pin = !target.server_key.is_empty();
        self.form_use_pin = has_pin;
        self.ui.view(cx, ids!(pin_fields)).set_visible(cx, has_pin);
        self.ui.text_input(cx, ids!(password)).set_text(cx, "");
        self.ui.text_input(cx, ids!(jump_password)).set_text(cx, "");
        let use_key = profile.login == LoginMode::Key;
        self.form_use_key = use_key;
        self.show_auth_fields(cx, use_key);

        let use_jump = profile.jump.is_some();
        let jump = profile.jump;
        let jump_port = jump
            .as_ref()
            .map(|j| j.port.to_string())
            .unwrap_or_default();
        for (field, text) in [
            (
                ids!(jump_host),
                jump.as_ref().map(|j| j.host.as_str()).unwrap_or_default(),
            ),
            (ids!(jump_port), jump_port.as_str()),
            (
                ids!(jump_user),
                jump.as_ref()
                    .map(|j| j.username.as_str())
                    .unwrap_or_default(),
            ),
            (
                ids!(jump_key),
                jump.as_ref()
                    .map(|j| j.server_key.as_str())
                    .unwrap_or_default(),
            ),
        ] {
            self.ui.text_input(cx, field).set_text(cx, text);
        }
        self.form_use_jump = use_jump;
        self.ui
            .view(cx, ids!(jump_fields))
            .set_visible(cx, use_jump);

        let herdr = profile.herdr_session.is_some();
        self.ui
            .text_input(cx, ids!(herdr_session))
            .set_text(cx, profile.herdr_session.as_deref().unwrap_or_default());
        self.form_use_herdr = herdr;
        self.ui.view(cx, ids!(herdr_fields)).set_visible(cx, herdr);
        self.sync_form_toggles(cx);

        // Save & reflect imported PC on Home card right away
        if let Ok(pc) = self.pc_from_form(cx) {
            let idx = self.upsert_pc(pc, None);
            self.active_pc_idx = Some(idx);
            self.editing_pc_idx = Some(idx);
            self.sync_configured_from_active_pc();
            self.persist_state(cx);
        }
        self.herdr_summary = if herdr {
            "ready · herdr enabled".into()
        } else {
            "ready · plain ssh".into()
        };
        self.last_ssh_result = None;
        self.ui.button(cx, ids!(add_pc_delete)).set_visible(cx, true);
        self.set_screen(cx, Screen::AddPc);
        self.set_status(
            cx,
            Some("JSON loaded & saved. Review settings, then tap connect."),
        );
    }

    fn export_profile(&self, cx: &mut Cx) {
        let address = |cx: &mut Cx, fields: [&[LiveId]; 4]| {
            let [host, port, user, key] = fields.map(|id| self.ui.text_input(cx, id).text());
            Ok::<_, &str>(Address {
                host,
                port: ssh_port(&port).ok_or("Enter a valid port before exporting.")?,
                username: user,
                server_key: key,
            })
        };
        let result = (|| {
            let target = address(cx, [ids!(host), ids!(port), ids!(user), ids!(host_key)])?;
            let jump = self
                .form_use_jump
                .then(|| {
                    address(
                        cx,
                        [
                            ids!(jump_host),
                            ids!(jump_port),
                            ids!(jump_user),
                            ids!(jump_key),
                        ],
                    )
                })
                .transpose()?;
            let use_key = self.form_use_key;
            Profile {
                version: PROFILE_VERSION,
                target,
                jump,
                login: if use_key {
                    LoginMode::Key
                } else {
                    LoginMode::Password
                },
                herdr_session: self
                    .form_use_herdr
                    .then(|| self.ui.text_input(cx, ids!(herdr_session)).text()),
                diagnostics: Some(Diagnostics {
                    login_public_key: self
                        .active_vault_key()
                        .filter(|_| use_key)
                        .and_then(|entry| entry.key.public_key().ok()),
                    last_ssh_result: self.last_ssh_result.map(str::to_owned),
                }),
            }
            .to_json()
        })();
        match result {
            Ok(text) => {
                cx.hide_text_ime();
                cx.copy_to_clipboard(&text);
                self.set_status(
                    cx,
                    Some("JSON copied. No passwords or private keys included."),
                );
            }
            Err(error) => self.set_status(cx, Some(&error)),
        }
    }

    fn request_clipboard(&mut self, cx: &mut Cx, purpose: ClipboardPurpose) {
        cx.hide_text_ime();
        let request = cx.read_clipboard();
        self.clipboard_request = (request != 0).then_some((request, purpose));
        if request == 0 {
            self.set_status(cx, Some("Clipboard access is unavailable."));
        }
    }

    fn active_vault_key(&self) -> Option<&VaultKey> {
        self.active_key_idx
            .and_then(|idx| self.vault_keys.get(idx))
            .or_else(|| self.vault_keys.first())
    }

    fn vault_key_for_label(&self, label: Option<&str>) -> Option<&VaultKey> {
        label
            .and_then(|lbl| self.vault_keys.iter().find(|k| k.label == lbl))
            .or_else(|| self.active_vault_key())
    }

    fn add_vault_key(&mut self, entry: VaultKey) {
        let label = entry.label.clone();
        if self.vault_keys.len() >= 6 {
            self.vault_keys[5] = entry;
            self.active_key_idx = Some(5);
        } else {
            self.vault_keys.push(entry);
            self.active_key_idx = Some(self.vault_keys.len() - 1);
        }
        if self.back_stack.contains(&Screen::AddPc) || self.form_key_label.is_none() {
            self.form_key_label = Some(label.clone());
        }
        if self.form_jump_key_label.is_none() {
            self.form_jump_key_label = Some(label);
        }
    }

    fn start_key_generation(&mut self, cx: &mut Cx, algo: KeyAlgorithm) {
        if self.pending_keygen.is_some() {
            self.set_status(cx, Some("Already generating a key…"));
            return;
        }
        let custom_label = self.ui.text_input(cx, ids!(key_gen_name_input)).text();
        let clean = custom_label.trim().to_owned();
        let next_num = self.vault_keys.len() + 1;
        let label = if clean.is_empty() {
            format!("{}-{next_num}", algo.label())
        } else {
            clean.chars().take(24).collect()
        };
        let slot: KeyGenSlot = Arc::new(Mutex::new(None));
        let worker_slot = slot.clone();
        self.pending_keygen = Some(slot);
        self.set_status(cx, Some(&format!("Generating {} key…", algo.label())));
        std::thread::spawn(move || {
            let result = LoginKey::generate_with(algo).map(|key| VaultKey { label, key });
            *worker_slot.lock().unwrap() = Some(result);
            SignalToUI::set_ui_signal();
        });
    }

    fn start_image_upload(&mut self, cx: &mut Cx, uri_or_path: String) {
        let Some((terminal_id, session_ready)) = self
            .ui
            .widget(cx, ids!(terminal))
            .borrow::<TerminalView>()
            .map(|term| {
                (
                    term.active_shell_id.clone(),
                    term.session.as_ref().is_some_and(|s| s.status() == Status::Ready),
                )
            })
        else {
            self.set_status(cx, Some("No active terminal to paste image path into."));
            return;
        };
        if !session_ready {
            self.set_status(cx, Some("Connect to a PC before uploading an image."));
            return;
        }
        let (ext, bytes) = match android_bubbles::read_picked_image_uri(
            &uri_or_path,
            collie_core::MAX_IMAGE_UPLOAD_BYTES,
        ) {
            Ok(data) => data,
            Err(err) => {
                self.set_status(cx, Some(&err));
                return;
            }
        };
        let slot = Arc::new(Mutex::new(None));
        self.pending_image_upload = Some(slot.clone());
        let sent = self
            .ui
            .widget(cx, ids!(terminal))
            .borrow::<TerminalView>()
            .and_then(|term| {
                let session = term.session.as_ref()?;
                let tid = if terminal_id.is_empty() {
                    collie_core::DEFAULT_SHELL_ID.to_owned()
                } else {
                    terminal_id.clone()
                };
                Some(session.upload_image_and_insert(tid, &ext, bytes, move |res| {
                    *slot.lock().unwrap() = Some(res);
                }))
            });
        match sent {
            Some(Ok(())) => {
                self.set_status(cx, Some("Uploading image…"));
            }
            Some(Err(err)) => {
                self.pending_image_upload = None;
                self.set_status(cx, Some(err));
            }
            None => {
                self.pending_image_upload = None;
                self.set_status(cx, Some("SSH is not connected."));
            }
        }
    }

    fn poll_image_upload(&mut self, cx: &mut Cx) {
        let finished = self
            .pending_image_upload
            .as_ref()
            .and_then(|slot| slot.lock().unwrap().take());
        let Some(result) = finished else {
            return;
        };
        self.pending_image_upload = None;
        match result {
            Ok(remote_path) => {
                self.set_status(cx, Some(&format!("Uploaded → {remote_path}")));
            }
            Err(err) => {
                self.set_status(cx, Some(&err));
            }
        }
    }

    fn poll_keygen(&mut self, cx: &mut Cx) {
        let finished = self
            .pending_keygen
            .as_ref()
            .and_then(|slot| slot.lock().unwrap().take());
        let Some(result) = finished else {
            return;
        };
        self.pending_keygen = None;
        match result {
            Ok(entry) => {
                let pub_key = entry.key.public_key().ok();
                let label = entry.label.clone();
                let fp = entry.key.fingerprint();
                self.add_vault_key(entry);
                self.vault_open_panel = 0;
                self.ui
                    .text_input(cx, ids!(key_gen_name_input))
                    .set_text(cx, "");
                if let Some(pk) = &pub_key {
                    cx.hide_text_ime();
                    cx.copy_to_clipboard(pk);
                }
                self.sync_key_vault_ui(cx);
                self.persist_state(cx);
                let hint = if self.back_stack.contains(&Screen::AddPc) {
                    " Tap ← to return to Add PC."
                } else {
                    ""
                };
                self.set_status(
                    cx,
                    Some(&format!(
                        "Saved '{label}' ({fp}) & copied pubkey.{hint}"
                    )),
                );
            }
            Err(error) => self.set_status(cx, Some(error)),
        }
    }

    fn load_private_key(&mut self, cx: &mut Cx, pem: &str, passphrase: &str, label: &str) {
        match LoginKey::from_private_key(pem, Some(passphrase)) {
            Ok(key) => {
                let fp = key.fingerprint();
                let algo = key.algorithm_name();
                let clean_label = label.trim();
                let key_label = if clean_label.is_empty() {
                    format!("imported-{}-{}", algo, self.vault_keys.len() + 1)
                } else {
                    clean_label.chars().take(24).collect()
                };
                self.add_vault_key(VaultKey {
                    label: key_label.clone(),
                    key,
                });
                self.vault_open_panel = 0;
                self.ui.text_input(cx, ids!(key_name_input)).set_text(cx, "");
                self.sync_key_vault_ui(cx);
                self.persist_state(cx);
                let hint = if self.back_stack.contains(&Screen::AddPc) {
                    " Tap ← to return to Add PC."
                } else {
                    ""
                };
                self.set_status(
                    cx,
                    Some(&format!("Saved '{key_label}' ({fp}) to vault.{hint}")),
                );
            }
            Err(error) => self.set_status(cx, Some(error)),
        }
    }

    fn copy_active_public_key(&mut self, cx: &mut Cx) {
        let Some(entry) = self.active_vault_key() else {
            self.set_status(cx, Some("Generate or import a key first."));
            return;
        };
        match entry.key.public_key() {
            Ok(public_key) => {
                cx.hide_text_ime();
                cx.copy_to_clipboard(&public_key);
                let label = entry.label.clone();
                self.set_status(cx, Some(&format!("Copied public key for '{label}'.")));
            }
            Err(error) => self.set_status(cx, Some(error)),
        }
    }

    fn copy_active_install_cmd(&mut self, cx: &mut Cx) {
        let Some(entry) = self.active_vault_key() else {
            self.set_status(cx, Some("Generate or import a key first."));
            return;
        };
        match entry.key.public_key() {
            Ok(public_key) => {
                let clean = public_key.trim().replace('\'', "");
                let cmd = format!(
                    "mkdir -p ~/.ssh && chmod 700 ~/.ssh && echo '{clean}' >> ~/.ssh/authorized_keys && chmod 600 ~/.ssh/authorized_keys"
                );
                cx.hide_text_ime();
                cx.copy_to_clipboard(&cmd);
                let label = entry.label.clone();
                self.set_status(
                    cx,
                    Some(&format!("Copied authorized_keys install cmd for '{label}'.")),
                );
            }
            Err(error) => self.set_status(cx, Some(error)),
        }
    }

    fn sync_key_vault_ui(&self, cx: &mut Cx) {
        let pal = self.current_palette();
        self.ui.label(cx, ids!(keys_pq_title)).set_text(
            cx,
            &format!(
                "{} pq hybrid kex · {} · saved locally (0600)",
                nf::LOCK,
                PQ_KEX_ALGORITHM
            ),
        );
        let active_idx = self
            .active_key_idx
            .filter(|i| *i < self.vault_keys.len())
            .or_else(|| (!self.vault_keys.is_empty()).then_some(0));

        // 1. Key Vault main saved keys list
        let vk_ids: [&[LiveId]; 6] = [
            ids!(vk_0),
            ids!(vk_1),
            ids!(vk_2),
            ids!(vk_3),
            ids!(vk_4),
            ids!(vk_5),
        ];
        for (idx, vk_id) in vk_ids.iter().enumerate() {
            let btn = self.ui.button(cx, vk_id);
            if let Some(entry) = self.vault_keys.get(idx) {
                let is_active = active_idx == Some(idx);
                let icon = if is_active { "\u{f205}" } else { "\u{f204}" };
                btn.set_text(
                    cx,
                    &format!("{}  {} [{}]", icon, entry.label, entry.key.algorithm_name()),
                );
                btn.set_visible(cx, true);
                let mut w = self.ui.widget(cx, vk_id);
                let (bg, bc) = if is_active {
                    (pal.surface2, pal.accent)
                } else {
                    (pal.bg, pal.border)
                };
                script_apply_eval!(cx, w, {
                    draw_bg +: { color: #(bg), border_color: #(bc) }
                    draw_text +: { color: #(pal.text) }
                });
            } else {
                btn.set_visible(cx, false);
            }
        }

        // 2. Collapsible Generate / Import panels on Key Vault
        let gen_open = self.vault_open_panel == 1;
        let imp_open = self.vault_open_panel == 2;
        self.ui
            .view(cx, ids!(keys_gen_card))
            .set_visible(cx, gen_open);
        self.ui
            .view(cx, ids!(keys_import_card))
            .set_visible(cx, imp_open);
        for (tab_id, open) in [(ids!(vault_tab_gen), gen_open), (ids!(vault_tab_import), imp_open)]
        {
            let mut w = self.ui.widget(cx, tab_id);
            let (bg, fg, bc) = if open {
                (pal.accent, pal.accent_fg, pal.accent)
            } else {
                (pal.surface, pal.text, pal.border)
            };
            script_apply_eval!(cx, w, {
                draw_bg +: { color: #(bg), border_color: #(bc) }
                draw_text +: { color: #(fg), color_hover: #(fg), color_down: #(fg) }
            });
        }

        // 3. Inline Vault key pickers on Add / Edit PC (Target + Jump)
        let target_sel = self
            .form_key_label
            .as_deref()
            .filter(|lbl| self.vault_keys.iter().any(|k| k.label == *lbl))
            .or_else(|| self.active_vault_key().map(|k| k.label.as_str()));
        let jump_sel = self
            .form_jump_key_label
            .as_deref()
            .filter(|lbl| self.vault_keys.iter().any(|k| k.label == *lbl))
            .or(target_sel);

        let apk_ids: [&[LiveId]; 6] = [
            ids!(apk_0),
            ids!(apk_1),
            ids!(apk_2),
            ids!(apk_3),
            ids!(apk_4),
            ids!(apk_5),
        ];
        let ajk_ids: [&[LiveId]; 6] = [
            ids!(ajk_0),
            ids!(ajk_1),
            ids!(ajk_2),
            ids!(ajk_3),
            ids!(ajk_4),
            ids!(ajk_5),
        ];
        for (picker_ids, selected_lbl) in [(&apk_ids, target_sel), (&ajk_ids, jump_sel)] {
            for (idx, btn_id) in picker_ids.iter().enumerate() {
                let btn = self.ui.button(cx, btn_id);
                if let Some(entry) = self.vault_keys.get(idx) {
                    let is_sel = selected_lbl == Some(entry.label.as_str());
                    let icon = if is_sel { "\u{f205}" } else { "\u{f204}" };
                    btn.set_text(
                        cx,
                        &format!("{}  {} [{}]", icon, entry.label, entry.key.algorithm_name()),
                    );
                    btn.set_visible(cx, true);
                    let mut w = self.ui.widget(cx, btn_id);
                    let (bg, bc) = if is_sel {
                        (pal.surface2, pal.accent)
                    } else {
                        (pal.bg, pal.border)
                    };
                    script_apply_eval!(cx, w, {
                        draw_bg +: { color: #(bg), border_color: #(bc) }
                        draw_text +: { color: #(pal.text) }
                    });
                } else {
                    btn.set_visible(cx, false);
                }
            }
        }
        self.ui
            .button(cx, ids!(jump_open_vault))
            .set_visible(cx, self.vault_keys.is_empty());

        if let Some(entry) = self.active_vault_key() {
            let algo = entry.key.algorithm_name();
            let fp = entry.key.fingerprint();
            let pub_line = entry.key.public_key().unwrap_or_default();
            self.ui
                .label(cx, ids!(keys_title))
                .set_text(cx, &format!("{} {}", nf::KEY, entry.label));
            self.ui.label(cx, ids!(keys_algo_label)).set_text(
                cx,
                &format!("{algo} · {}/6", self.vault_keys.len()),
            );
            self.ui
                .label(cx, ids!(key_pub_label))
                .set_text(cx, &format!("{fp}\n{pub_line}"));
            self.ui
                .label(cx, ids!(add_pc_key_status))
                .set_text(cx, "Select a saved key from Key Vault:");
            self.ui
                .button(cx, ids!(add_pc_open_vault))
                .set_text(cx, "\u{f084} manage keys in vault");
        } else {
            self.ui
                .label(cx, ids!(keys_title))
                .set_text(cx, &format!("{} no keys yet", nf::KEY));
            self.ui
                .label(cx, ids!(keys_algo_label))
                .set_text(cx, "0/6");
            self.ui.label(cx, ids!(key_pub_label)).set_text(
                cx,
                "Tap + generate key or + import key below to add your first SSH key.",
            );
            self.ui.label(cx, ids!(add_pc_key_status)).set_text(
                cx,
                "No SSH keys in Key Vault yet. Create or import one first:",
            );
            self.ui
                .button(cx, ids!(add_pc_open_vault))
                .set_text(cx, "\u{f084} create / import key in vault");
        }
    }

    fn activate_selected_shell(&mut self, cx: &mut Cx) {
        let Some(item) = self.sessions.get(self.active_session_idx).cloned() else {
            return;
        };
        let (shell_id, need_herdr_attach) = if let Some(herdr_tid) = item.herdr_terminal_id.clone()
        {
            let needs_attach = !self.attached_herdr_panes.contains(&herdr_tid);
            (item.id.clone(), needs_attach.then_some(herdr_tid))
        } else if item.is_live_ssh {
            (item.id.clone(), None)
        } else {
            (DEFAULT_SHELL_ID.to_owned(), None)
        };
        let per_session_font = self
            .session_font_sizes
            .get(&item.id)
            .copied()
            .map(f64::from);
        let mut attached_tid = None;
        if let Some(mut term) = self
            .ui
            .widget(cx, ids!(terminal))
            .borrow_mut::<TerminalView>()
        {
            if let Some(font_pt) = per_session_font {
                term.set_font_size(cx, font_pt);
            }
            let geom = term.geometry;
            if let Some(herdr_tid) = need_herdr_attach
                && let Some(session) = term.session.as_ref()
                && session.open_herdr_pane(herdr_tid.clone(), geom).is_ok()
            {
                attached_tid = Some(herdr_tid);
            }
            term.set_active_shell(cx, &shell_id);
        }
        if let Some(tid) = attached_tid {
            self.attached_herdr_panes.insert(tid);
        }
        if self.desired_session_id.as_deref() != Some(item.id.as_str()) {
            self.desired_session_id = Some(item.id);
            self.persist_state(cx);
        }
    }

    fn open_external_url(&mut self, cx: &mut Cx, url: &str) {
        #[cfg(target_os = "android")]
        {
            match android_bubbles::open_url_in_browser(url) {
                Ok(()) => self.set_status(cx, Some(&format!("Opening in browser: {url}"))),
                Err(err) => self.set_status(cx, Some(&format!("Could not open browser: {err}"))),
            }
        }
        #[cfg(not(target_os = "android"))]
        {
            if !android_bubbles::is_safe_browser_url(url) {
                self.set_status(cx, Some("Could not open browser: only http:// and https:// URLs are allowed."));
                return;
            }
            cx.open_url(url, OpenUrlInPlace::No);
            self.set_status(cx, Some(&format!("Opening in browser: {url}")));
        }
    }

    fn start_port_tunnel(&mut self, cx: &mut Cx, raw: &str) {
        let res = self
            .ui
            .widget(cx, ids!(terminal))
            .borrow::<TerminalView>()
            .and_then(|t| t.session.as_ref().map(|s| s.open_tunnel(raw)));
        match res {
            Some(Ok(remote)) => {
                self.ui.text_input(cx, ids!(tunnel_input)).set_text(cx, "");
                self.set_status(cx, Some(&format!("Forwarding {remote}…")));
            }
            Some(Err(err)) => self.set_status(cx, Some(err)),
            None => self.set_status(cx, Some("Connect to a PC over SSH first.")),
        }
    }

    fn sync_harness_picker(&self, cx: &mut Cx) {
        let pal = self.current_palette();
        self.ui
            .view(cx, ids!(harness_wrap))
            .set_visible(cx, self.harness_picker_open);
        if !self.harness_picker_open {
            return;
        }
        let host = if self.configured_host.is_empty() {
            "remote pc"
        } else {
            &self.configured_host
        };
        let pinned_n = self
            .sessions
            .iter()
            .filter(|s| s.herdr_pinned || s.pinned)
            .count();
        let spaces_n = self.herdr_spaces.len();
        let tunnels_n = self.active_tunnels.len();

        self.ui
            .button(cx, ids!(browser_tab_pinned))
            .set_text(cx, &format!("{} {pinned_n}", nf::PIN));
        self.ui
            .button(cx, ids!(browser_tab_spaces))
            .set_text(cx, &format!("\u{f0e8} {spaces_n}"));
        self.ui
            .button(cx, ids!(browser_tab_tunnels))
            .set_text(cx, &format!("\u{f0ac} {tunnels_n}"));
        self.ui
            .button(cx, ids!(browser_tab_new))
            .set_text(cx, &format!("{} new", nf::PLUS));

        let style_tab = |cx: &mut Cx, id: &[LiveId], active: bool| {
            let mut w = self.ui.widget(cx, id);
            let (bg, fg, bc) = if active {
                (pal.accent, pal.accent_fg, pal.accent)
            } else {
                (pal.surface, pal.text, pal.border)
            };
            script_apply_eval!(cx, w, {
                draw_bg +: { color: #(bg), border_color: #(bc) }
                draw_text +: { color: #(fg), color_hover: #(fg), color_down: #(fg) }
            });
        };
        style_tab(cx, ids!(browser_tab_pinned), self.browser_tab == 0);
        style_tab(cx, ids!(browser_tab_spaces), self.browser_tab == 1);
        style_tab(cx, ids!(browser_tab_tunnels), self.browser_tab == 3);
        style_tab(cx, ids!(browser_tab_new), self.browser_tab == 2);

        let is_new = self.browser_tab == 2;
        let is_spaces = self.browser_tab == 1;
        let is_tunnels = self.browser_tab == 3;
        self.ui
            .view(cx, ids!(browser_new_panel))
            .set_visible(cx, is_new);
        self.ui
            .view(cx, ids!(browser_tunnels_panel))
            .set_visible(cx, is_tunnels);
        self.ui
            .view(cx, ids!(browser_windows_panel))
            .set_visible(cx, !is_new && !is_tunnels);
        self.ui
            .view(cx, ids!(browser_space_bar))
            .set_visible(cx, is_spaces && self.herdr_spaces.len() > 1);

        if is_tunnels {
            self.ui
                .label(cx, ids!(harness_title))
                .set_text(cx, "\u{f0ac} ssh port tunnels & browser");
            self.ui.label(cx, ids!(harness_sub)).set_text(
                cx,
                &format!(
                    "{host} · {} listening port(s) · {} active tunnel(s)",
                    self.listening_ports.len(),
                    self.active_tunnels.len()
                ),
            );
            let show_ports = !self.listening_ports.is_empty();
            self.ui
                .view(cx, ids!(tunnel_ports_bar))
                .set_visible(cx, show_ports);
            let tp_ids: [&[LiveId]; 6] = [
                ids!(tp_0),
                ids!(tp_1),
                ids!(tp_2),
                ids!(tp_3),
                ids!(tp_4),
                ids!(tp_5),
            ];
            for (idx, tp_id) in tp_ids.iter().enumerate() {
                let btn = self.ui.button(cx, tp_id);
                if let Some(port) = self.listening_ports.get(idx) {
                    btn.set_text(cx, &format!("\u{f0c1} {}", port.label()));
                    btn.set_visible(cx, true);
                    style_tab(cx, tp_id, false);
                } else {
                    btn.set_visible(cx, false);
                }
            }
            let tun_rows: [(&[LiveId], &[LiveId]); 6] = [
                (ids!(tun_0), ids!(tun_0.open_btn)),
                (ids!(tun_1), ids!(tun_1.open_btn)),
                (ids!(tun_2), ids!(tun_2.open_btn)),
                (ids!(tun_3), ids!(tun_3.open_btn)),
                (ids!(tun_4), ids!(tun_4.open_btn)),
                (ids!(tun_5), ids!(tun_5.open_btn)),
            ];
            for (idx, (row_id, open_id)) in tun_rows.iter().enumerate() {
                if let Some(tun) = self.active_tunnels.get(idx) {
                    self.ui.view(cx, row_id).set_visible(cx, true);
                    let short_remote = tun
                        .remote_url
                        .strip_prefix("http://")
                        .or_else(|| tun.remote_url.strip_prefix("https://"))
                        .unwrap_or(&tun.remote_url);
                    let short_local = tun
                        .local_url
                        .strip_prefix("http://")
                        .unwrap_or(&tun.local_url);
                    self.ui.button(cx, open_id).set_text(
                        cx,
                        &format!("\u{f08e}  {short_remote} → {short_local}"),
                    );
                    let mut w = self.ui.widget(cx, open_id);
                    script_apply_eval!(cx, w, {
                        draw_bg +: { color: #(pal.surface2), border_color: #(pal.accent) }
                        draw_text +: { color: #(pal.text) }
                    });
                } else {
                    self.ui.view(cx, row_id).set_visible(cx, false);
                }
            }
            return;
        }

        if is_new {
            self.ui.label(cx, ids!(harness_title)).set_text(
                cx,
                &format!("{} new session", nf::TERMINAL),
            );
            self.ui
                .label(cx, ids!(harness_sub))
                .set_text(cx, host);
            let hr_ids: [&[LiveId]; 6] = [
                ids!(hr_0),
                ids!(hr_1),
                ids!(hr_2),
                ids!(hr_3),
                ids!(hr_4),
                ids!(hr_5),
            ];
            for (idx, hr_id) in hr_ids.iter().enumerate() {
                let btn = self.ui.button(cx, hr_id);
                if let Some(h) = self.detected_harnesses.get(idx)
                    && h.installed
                {
                    btn.set_text(cx, &format!("{}  {}", nf::TERMINAL, h.name));
                    btn.set_visible(cx, true);
                    let mut w = self.ui.widget(cx, hr_id);
                    script_apply_eval!(cx, w, {
                        draw_bg +: { color: #(pal.surface2), border_color: #(pal.border_hi) }
                        draw_text +: { color: #(pal.text) }
                    });
                } else {
                    btn.set_visible(cx, false);
                }
            }
            return;
        }

        // Active Windows / Herdr Spaces / Pinned Sessions list
        self.ui.label(cx, ids!(harness_title)).set_text(
            cx,
            if is_spaces {
                "\u{f0e8} herdr spaces & sessions"
            } else {
                "\u{f08d} pinned sessions"
            },
        );
        self.ui
            .label(cx, ids!(harness_sub))
            .set_text(cx, &format!("{host} · {}", self.herdr_summary));

        if is_spaces && !self.herdr_spaces.is_empty() {
            self.ui
                .button(cx, ids!(bs_all))
                .set_text(cx, &format!("all ({})", self.sessions.len()));
            style_tab(cx, ids!(bs_all), self.selected_space_id.is_none());
            let bs_ids: [&[LiveId]; 6] = [
                ids!(bs_0),
                ids!(bs_1),
                ids!(bs_2),
                ids!(bs_3),
                ids!(bs_4),
                ids!(bs_5),
            ];
            for (i, bs_id) in bs_ids.iter().enumerate() {
                let btn = self.ui.button(cx, bs_id);
                if let Some(sp) = self.herdr_spaces.get(i) {
                    btn.set_text(cx, &format!("{} ({})", sp.label, sp.pane_count));
                    btn.set_visible(cx, true);
                    let active =
                        self.selected_space_id.as_deref() == Some(sp.workspace_id.as_str());
                    style_tab(cx, bs_id, active);
                } else {
                    btn.set_visible(cx, false);
                }
            }
        }

        let filtered = self.browser_filtered_session_indices();
        let bw_ids: [&[LiveId]; 8] = [
            ids!(bw_0),
            ids!(bw_1),
            ids!(bw_2),
            ids!(bw_3),
            ids!(bw_4),
            ids!(bw_5),
            ids!(bw_6),
            ids!(bw_7),
        ];
        for (slot, bw_id) in bw_ids.iter().enumerate() {
            let btn = self.ui.button(cx, bw_id);
            if let Some(&real_idx) = filtered.get(slot)
                && let Some(item) = self.sessions.get(real_idx)
            {
                let active = real_idx == self.active_session_idx;
                let pin_mark = if item.herdr_pinned {
                    "\u{f08d} "
                } else if active {
                    "\u{f00c} "
                } else {
                    ""
                };
                btn.set_text(
                    cx,
                    &format!(
                        "{pin_mark}{} [{}] · {} · {}",
                        item.title,
                        item.harness,
                        item.workspace,
                        item.status.label()
                    ),
                );
                btn.set_visible(cx, true);
                let mut w = self.ui.widget(cx, bw_id);
                let (bg, bc) = if active {
                    (pal.surface2, pal.accent)
                } else {
                    (pal.bg, pal.border)
                };
                script_apply_eval!(cx, w, {
                    draw_bg +: { color: #(bg), border_color: #(bc) }
                    draw_text +: { color: #(pal.text) }
                });
            } else {
                btn.set_visible(cx, false);
            }
        }
    }

    fn poll_herdr_spawn(&mut self, cx: &mut Cx) {
        let finished = self
            .pending_herdr_spawn
            .as_ref()
            .and_then(|slot| slot.lock().unwrap().take());
        let Some((harness, workdir_clean, result)) = finished else {
            return;
        };
        self.pending_herdr_spawn = None;
        match result {
            Ok(addr) => {
                let shell_id = format!("{}{addr}", collie_core::HERDR_TERMINAL_PREFIX);
                if let Some(mut term) = self
                    .ui
                    .widget(cx, ids!(terminal))
                    .borrow_mut::<TerminalView>()
                {
                    term.set_active_shell(cx, &shell_id);
                }
                let title = if workdir_clean.is_empty() {
                    format!("{}-{}", harness.id, self.next_harness_seq)
                } else {
                    workdir_clean
                        .trim_end_matches('/')
                        .rsplit('/')
                        .next()
                        .unwrap_or(harness.id)
                        .to_string()
                };
                let host_label = if self.configured_host.is_empty() {
                    "ssh".into()
                } else {
                    self.configured_host.clone()
                };
                let (workspace, workspace_id) = if workdir_clean.is_empty() {
                    if let Some(cur) = self.sessions.get(self.active_session_idx) {
                        (cur.workspace.clone(), cur.workspace_id.clone())
                    } else {
                        ("default".into(), None)
                    }
                } else {
                    (workdir_clean, None)
                };
                self.sessions.push(SessionItem {
                    id: shell_id.clone(),
                    host_label,
                    title,
                    harness: harness.id.into(),
                    workspace,
                    workspace_id,
                    herdr_terminal_id: Some(addr.clone()),
                    status: SessionStatus::Working,
                    is_live_ssh: false,
                    herdr_pinned: false,
                    focused: true,
                    pinned: true,
                });
                self.attached_herdr_panes.insert(addr.clone());
                self.active_session_idx = self.sessions.len() - 1;
                self.harness_picker_open = false;
                self.sync_harness_picker(cx);
                self.sync_home_and_scrubber(cx);
                self.sync_top_bar(cx);
                self.set_screen(cx, Screen::Terminal);
                self.set_status(
                    cx,
                    Some(&format!("Started Herdr {} session ({addr}).", harness.name)),
                );
            }
            Err(err) => {
                // Fall back gracefully to a plain SSH shell if herdr-core cannot spawn it.
                self.set_status(
                    cx,
                    Some(&format!(
                        "Herdr spawn failed ({err}) — opening plain SSH shell."
                    )),
                );
                self.launch_plain_harness_shell(cx, harness, workdir_clean);
            }
        }
    }

    fn launch_selected_harness(&mut self, cx: &mut Cx, idx: usize) {
        let Some(harness) = self.detected_harnesses.get(idx).cloned() else {
            return;
        };
        let workdir = self.ui.text_input(cx, ids!(harness_dir_input)).text();
        let workdir_clean = workdir.trim().to_owned();
        let workdir_opt = (!workdir_clean.is_empty()).then_some(workdir_clean.clone());
        self.next_harness_seq += 1;

        if self.herdr_enabled {
            let spawn_name = format!("{}-{}", harness.id, self.next_harness_seq)
                .to_ascii_lowercase()
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
                .take(32)
                .collect::<String>();
            let slot: HerdrSpawnSlot = Arc::new(Mutex::new(None));
            self.pending_herdr_spawn = Some(slot.clone());
            let h_clone = harness.clone();
            let wd_clone = workdir_clean.clone();
            let res = self
                .ui
                .widget(cx, ids!(terminal))
                .borrow::<TerminalView>()
                .and_then(|term| {
                    let session = term.session.as_ref()?;
                    let bin = (harness.binary != "sh").then(|| harness.binary.to_owned());
                    Some(session.spawn_herdr_harness(
                        bin,
                        workdir_opt,
                        (!spawn_name.is_empty()).then_some(spawn_name),
                        term.geometry,
                        move |outcome| {
                            *slot.lock().unwrap() = Some((h_clone, wd_clone, outcome));
                        },
                    ))
                });
            match res {
                Some(Ok(())) => {
                    self.harness_picker_open = false;
                    self.sync_harness_picker(cx);
                    self.set_status(
                        cx,
                        Some(&format!("Starting Herdr {} session…", harness.name)),
                    );
                    return;
                }
                Some(Err(err)) => {
                    self.pending_herdr_spawn = None;
                    self.set_status(cx, Some(err));
                    return;
                }
                None => {
                    self.pending_herdr_spawn = None;
                    self.set_status(cx, Some("Connect to a PC over SSH first."));
                    return;
                }
            }
        }
        self.launch_plain_harness_shell(cx, harness, workdir_clean);
    }

    fn launch_plain_harness_shell(
        &mut self,
        cx: &mut Cx,
        harness: HarnessInfo,
        workdir_clean: String,
    ) {
        let workdir_opt = (!workdir_clean.is_empty()).then_some(workdir_clean.clone());
        let terminal_id = format!("harness-{}", self.next_harness_seq);

        let opened = if let Some(mut term) = self
            .ui
            .widget(cx, ids!(terminal))
            .borrow_mut::<TerminalView>()
        {
            let geom = term.geometry;
            if let Some(session) = term.session.as_ref() {
                let res = session.open_harness_shell(
                    terminal_id.clone(),
                    Some(harness.binary.to_owned()),
                    workdir_opt.clone(),
                    geom,
                );
                if res.is_ok() {
                    term.set_active_shell(cx, &terminal_id);
                }
                res
            } else {
                Err("Connect to a PC over SSH first.")
            }
        } else {
            Err("Terminal unavailable.")
        };

        match opened {
            Ok(()) => {
                let title = if workdir_clean.is_empty() {
                    format!("{}-{}", harness.id, self.next_harness_seq)
                } else {
                    let leaf = workdir_clean
                        .trim_end_matches('/')
                        .rsplit('/')
                        .next()
                        .unwrap_or(harness.id);
                    leaf.to_string()
                };
                let host_label = if self.configured_host.is_empty() {
                    "ssh".into()
                } else {
                    self.configured_host.clone()
                };
                let (workspace, workspace_id) = if workdir_clean.is_empty() {
                    if let Some(cur) = self.sessions.get(self.active_session_idx) {
                        (cur.workspace.clone(), cur.workspace_id.clone())
                    } else {
                        ("~".into(), None)
                    }
                } else {
                    (workdir_clean, None)
                };
                self.sessions.push(SessionItem {
                    id: terminal_id,
                    host_label,
                    title,
                    harness: harness.id.into(),
                    workspace,
                    workspace_id,
                    herdr_terminal_id: None,
                    status: SessionStatus::Working,
                    is_live_ssh: true,
                    herdr_pinned: false,
                    focused: false,
                    pinned: true,
                });
                self.active_session_idx = self.sessions.len() - 1;
                self.harness_picker_open = false;
                self.sync_harness_picker(cx);
                self.sync_home_and_scrubber(cx);
                self.set_screen(cx, Screen::Terminal);
                self.set_status(cx, Some(&format!("Launched {} session.", harness.name)));
            }
            Err(error) => {
                self.set_status(cx, Some(error));
            }
        }
    }

    fn trigger_android_bubble(&self, cx: &mut Cx) {
        let pal = self.current_palette();
        let (shortcut_id, title, body, ring_color) =
            if let Some(item) = self.sessions.get(self.active_session_idx) {
                let c = status_color(item.status, pal);
                (
                    format!("collie_{}", item.id.replace(':', "_")),
                    format!("{} · {} [{}]", item.host_label, item.title, item.harness),
                    format!("{} · tap to expand floating Collie terminal", item.workspace),
                    vec4_to_argb(c),
                )
            } else {
                (
                    "collie_main".into(),
                    "Collie SSH".into(),
                    "Tap to expand floating Collie session".into(),
                    vec4_to_argb(pal.working),
                )
            };
        match android_bubbles::post_session_bubble(&shortcut_id, &title, &body, ring_color, true) {
            Ok(BubbleResult::Posted) => {
                self.set_status(
                    cx,
                    Some("Android Bubble posted (enable Bubbles in notification settings if collapsed)."),
                );
            }
            Ok(BubbleResult::PermissionRequested) => {
                self.set_status(
                    cx,
                    Some("Allow Notifications when prompted, then tap the Bubble icon again."),
                );
            }
            Ok(BubbleResult::UnsupportedPlatform) => {
                self.set_status(cx, Some("Android Bubbles are available on Android 11+ devices."));
            }
            Err(err) => self.set_status(cx, Some(&err)),
        }
    }

    fn take_password(&self, cx: &mut Cx, id: &[LiveId]) -> String {
        let field = self.ui.text_input(cx, id);
        let password = field.text();
        field.set_text(cx, "");
        password
    }

    fn update_session(&mut self, cx: &mut Cx) {
        let parked_changed = self.poll_parked_hosts();
        if parked_changed {
            self.sync_home_and_scrubber(cx);
            self.sync_top_bar(cx);
        }
        let mut status_now = None;
        let mut tofu_prompt = None;
        let mut herdr_snap = None;
        let mut harnesses_now = None;
        let mut ports_now = None;
        let mut tunnels_now = None;
        let mut tunnel_event = None;
        let mut terminal_alert = None;
        let mut closed_shell_ids = Vec::new();
        let mut input_err = None;
        let mut more_output = false;
        let mut mods_changed = false;

        if let Some(mut terminal) = self
            .ui
            .widget(cx, ids!(terminal))
            .borrow_mut::<TerminalView>()
        {
            terminal.consume_output(cx);
            more_output = terminal.more_output;
            input_err = terminal.input_error.take();
            if terminal.modifiers_changed {
                terminal.modifiers_changed = false;
                mods_changed = true;
            }
            if let Some(session) = terminal.session.as_ref() {
                status_now = Some(session.status());
                if status_now == Some(Status::VerifyHostKey) {
                    tofu_prompt = session.host_key_prompt();
                }
                if let Some(detected) = session.detected_harnesses() {
                    harnesses_now = Some(detected);
                }
                let p = session.listening_ports();
                if p != self.listening_ports {
                    ports_now = Some(p);
                }
                let t = session.active_tunnels();
                if t != self.active_tunnels {
                    tunnels_now = Some(t);
                }
                tunnel_event = session.take_tunnel_event();
                terminal_alert = session.take_terminal_alert();
                while let Some(tid) = session.take_closed_shell() {
                    closed_shell_ids.push(tid);
                }
                if session.take_herdr_change() {
                    herdr_snap = Some(session.herdr_state());
                }
            }
        }

        if mods_changed {
            self.sync_modifier_labels(cx);
        }
        let scrolled_up = self.screen == Some(Screen::Terminal)
            && self
                .ui
                .widget(cx, ids!(terminal))
                .borrow::<TerminalView>()
                .is_some_and(|t| t.is_scrolled_up());
        self.ui
            .view(cx, ids!(scroll_bottom_bar))
            .set_visible(cx, scrolled_up);

        // Auto-close any shell that exited cleanly while SSH stayed Ready (e.g. `exit` / Ctrl+D).
        for tid in closed_shell_ids {
            if let Some(idx) = self.sessions.iter().position(|s| s.id == tid) {
                self.close_session_at(cx, idx);
            }
        }

        let mut browser_dirty = false;
        if let Some(detected) = harnesses_now
            && detected != self.detected_harnesses
        {
            self.detected_harnesses = detected;
            browser_dirty = true;
        }
        if let Some(ports) = ports_now {
            self.listening_ports = ports;
            browser_dirty = true;
        }
        if let Some(tunnels) = tunnels_now {
            self.active_tunnels = tunnels;
            browser_dirty = true;
        }
        if browser_dirty {
            self.sync_harness_picker(cx);
        }
        if let Some(ev) = tunnel_event {
            match ev {
                TunnelEvent::Opened(info) => {
                    android_bubbles::set_keep_alive(true);
                    self.persist_state(cx);
                    self.open_external_url(cx, &info.local_url);
                }
                TunnelEvent::Closed(_) => {
                    self.persist_state(cx);
                    self.set_status(cx, Some("Tunnel closed."));
                }
                TunnelEvent::Error(err) => {
                    self.set_status(cx, Some(&err));
                }
            }
        }

        if let Some(alert) = terminal_alert {
            let pal = self.current_palette();
            let title = if alert.title.trim().is_empty() {
                format!("{} · agent alert", self.configured_host)
            } else {
                format!("{} · {}", self.configured_host, alert.title.trim())
            };
            let body = if alert.body.trim().is_empty() {
                "Attention requested in Collie session".to_owned()
            } else {
                alert.body.trim().to_owned()
            };
            let nid = notif_id_for(&alert.terminal_id);
            let _ = android_bubbles::post_agent_notification(
                nid,
                &title,
                &body,
                vec4_to_argb(pal.blocked),
            );
        }

        if let Some(snap) = herdr_snap {
            let herdr_unavailable = snap.freshness == collie_core::HostFreshness::Unavailable;
            let prev_active_id = self
                .sessions
                .get(self.active_session_idx)
                .map(|s| s.id.clone());
            let (items, spaces, summary) = merge_herdr_snapshot(
                &self.configured_host,
                status_now.unwrap_or(Status::Ready),
                self.herdr_enabled,
                snap,
                &self.sessions,
                &self.manual_pins,
                &self.closed_session_ids,
                &self.session_aliases,
            );

            // Fire real Android notifications on Blocked / Done transitions only in background.
            if self.herdr_seen_first_snapshot && !self.app_in_foreground {
                let pal = self.current_palette();
                for item in &items {
                    if item.herdr_terminal_id.is_none() {
                        continue;
                    }
                    let prev = self.prev_session_statuses.get(&item.id).copied();
                    if item.status == SessionStatus::Blocked && prev != Some(SessionStatus::Blocked)
                    {
                        let title = format!("{} · {} [{}]", item.host_label, item.title, item.harness);
                        let body = format!("{} · waiting for your input", item.workspace);
                        let _ = android_bubbles::post_agent_notification(
                            notif_id_for(&item.id),
                            &title,
                            &body,
                            vec4_to_argb(pal.blocked),
                        );
                    } else if item.status == SessionStatus::Done
                        && prev == Some(SessionStatus::Working)
                    {
                        let title = format!("{} · {} [{}]", item.host_label, item.title, item.harness);
                        let body = format!("{} · finished task", item.workspace);
                        let _ = android_bubbles::post_agent_notification(
                            notif_id_for(&item.id),
                            &title,
                            &body,
                            vec4_to_argb(pal.done),
                        );
                    }
                }
            }
            self.prev_session_statuses.clear();
            for item in &items {
                self.prev_session_statuses.insert(item.id.clone(), item.status);
            }
            self.herdr_seen_first_snapshot = true;
            self.herdr_spaces = spaces;
            if let Some(ref sel_ws) = self.selected_space_id
                && !self
                    .herdr_spaces
                    .iter()
                    .any(|sp| sp.workspace_id == *sel_ws)
            {
                self.selected_space_id = None;
            }
            self.sessions = items;
            self.herdr_summary = summary;

            let first_herdr_idx = self
                .desired_session_id
                .as_deref()
                .and_then(|wanted| self.sessions.iter().position(|s| s.id == wanted))
                .or_else(|| {
                    self.sessions
                        .iter()
                        .position(|s| s.herdr_terminal_id.is_some() && s.focused)
                })
                .or_else(|| {
                    self.sessions
                        .iter()
                        .position(|s| s.herdr_terminal_id.is_some())
                });

            if !self.herdr_initial_attached
                && let Some(idx) = first_herdr_idx
            {
                self.herdr_initial_attached = true;
                self.active_session_idx = idx;
                self.activate_selected_shell(cx);
            } else if !self.herdr_initial_attached && herdr_unavailable {
                self.herdr_initial_attached = true;
                self.active_session_idx = 0;
                self.activate_selected_shell(cx);
                self.set_status(
                    cx,
                    Some("No Herdr available — plain SSH shell ready."),
                );
            } else if let Some(prev_id) = prev_active_id
                && let Some(pos) = self.sessions.iter().position(|s| s.id == prev_id)
            {
                self.active_session_idx = pos;
            } else if self.active_session_idx >= self.sessions.len() {
                self.active_session_idx = 0;
            }
            self.sync_home_and_scrubber(cx);
            self.sync_harness_picker(cx);
            self.sync_top_bar(cx);
        }

        match status_now {
            Some(Status::Connecting) => {}
            Some(Status::Reconnecting) => {
                let first_reconnecting = self.last_ssh_result != Some("Reconnecting");
                self.last_ssh_result = Some("Reconnecting");
                let (attempt, err_detail) = self
                    .ui
                    .widget(cx, ids!(terminal))
                    .borrow::<TerminalView>()
                    .and_then(|t| {
                        t.session
                            .as_ref()
                            .map(|s| (s.reconnect_attempt(), s.last_error()))
                    })
                    .unwrap_or((1, None));
                if first_reconnecting {
                    self.sync_home_and_scrubber(cx);
                }
                self.sync_top_bar(cx);
                let host = self.active_host_label();
                let msg = match err_detail {
                    Some(err) if !err.is_empty() => {
                        format!("Connection dropped ({host}) — {err} · retry {attempt}")
                    }
                    _ => format!("Connection dropped ({host}) — reconnecting… (retry {attempt})"),
                };
                self.set_status(cx, Some(&msg));
            }
            Some(Status::Ready) => {
                let was_reconnecting = self.last_ssh_result == Some("Reconnecting");
                // Wipe transient passwords in RAM as soon as the session is up, while
                // keeping the non-secret endpoint metadata so multi-host parking works.
                if let Some(pending) = &mut self.pending_connect {
                    pending.target.password = None;
                    if let Some(jump) = &mut pending.jump {
                        jump.password = None;
                    }
                }
                self.pending_tofu = None;
                self.sync_tofu_card(cx);
                let first_ready = self.last_ssh_result != Some("Connected");
                self.last_ssh_result = Some("Connected");
                if !self.notif_permission_checked {
                    self.notif_permission_checked = true;
                    let _ = android_bubbles::ensure_notification_permission();
                }
                if first_ready {
                    let host = self.active_host_label();
                    if was_reconnecting {
                        self.set_status(cx, Some(&format!("Reconnected to {host}.")));
                    } else {
                        self.set_status(cx, Some(&format!("Connected to {host}.")));
                    }
                    if let Some(first) = self.sessions.first_mut() {
                        first.status = SessionStatus::Done;
                    }
                    if !self.pending_restore_tunnels.is_empty() {
                        let targets = std::mem::take(&mut self.pending_restore_tunnels);
                        if let Some(term) = self
                            .ui
                            .widget(cx, ids!(terminal))
                            .borrow::<TerminalView>()
                            && let Some(session) = term.session.as_ref()
                        {
                            session.restore_tunnels(targets);
                        }
                    }
                    self.persist_state(cx);
                    self.sync_home_and_scrubber(cx);
                }
                self.sync_top_bar(cx);
                self.set_status(cx, input_err);
            }
            Some(Status::VerifyHostKey) => {
                if let Some(mut terminal) = self
                    .ui
                    .widget(cx, ids!(terminal))
                    .borrow_mut::<TerminalView>()
                {
                    terminal.session.take();
                }
                cx.hide_text_ime();
                self.connected_pc_idx = None;
                self.pending_tofu = tofu_prompt;
                self.sync_tofu_card(cx);
                self.last_ssh_result = Some("Verify SSH host key");
                self.set_screen(cx, Screen::AddPc);
                self.set_status(cx, None);
            }
            Some(Status::Closed(reason)) if !more_output => {
                self.pending_connect = None;
                self.pending_tofu = None;
                self.sync_tofu_card(cx);
                self.last_ssh_result = Some(reason);
                if let Some(mut terminal) = self
                    .ui
                    .widget(cx, ids!(terminal))
                    .borrow_mut::<TerminalView>()
                {
                    terminal.session.take();
                }
                cx.hide_text_ime();
                self.connected_pc_idx = None;
                self.sessions.clear();
                self.herdr_spaces.clear();
                self.attached_herdr_panes.clear();
                self.herdr_initial_attached = false;
                self.herdr_summary = reason.into();
                if self.parked_hosts.is_empty() {
                    android_bubbles::set_keep_alive(false);
                }
                self.sync_home_and_scrubber(cx);
                self.set_screen(cx, Screen::Home);
                self.set_status(cx, Some(reason));
            }
            _ => {}
        }
    }

    #[cfg(not(target_os = "android"))]
    fn seed_preview_state_for_capture(&mut self, cx: &mut Cx) {
        self.saved_pcs = vec![
            SavedPc {
                id: "johtok@workstation:22".into(),
                name: "lappy".into(),
                host: "192.168.50.209".into(),
                port: 22,
                username: "johtok".into(),
                server_key: String::new(),
                use_pin: false,
                use_key: true,
                key_label: Some("ed25519-1".into()),
                jump: None,
                herdr_enabled: true,
                herdr_session: Some(String::new()),
            },
            SavedPc {
                id: "dev@gpu-box.tailnet:22".into(),
                name: "gpu-box".into(),
                host: "100.64.0.42".into(),
                port: 22,
                username: "dev".into(),
                server_key: String::new(),
                use_pin: false,
                use_key: true,
                key_label: Some("ed25519-1".into()),
                jump: Some(SavedJump {
                    host: "bastion.corp".into(),
                    port: 2222,
                    username: "jump".into(),
                    server_key: String::new(),
                    use_key: true,
                    key_label: Some("ed25519-1".into()),
                }),
                herdr_enabled: true,
                herdr_session: None,
            },
        ];
        self.active_pc_idx = Some(0);
        self.connected_pc_idx = Some(0);
        self.configured_host = "lappy".into();
        self.configured_port = 22;
        self.configured_user = "johtok".into();
        self.configured_route = "direct".into();
        self.configured_auth = format!("{} ed25519", nf::KEY);
        self.herdr_enabled = true;
        self.herdr_summary = "herdr live · 2 spaces · 3 sessions (2 pinned)".into();
        self.herdr_spaces = vec![
            HerdrSpaceItem {
                workspace_id: "ws-api".into(),
                label: "api".into(),
                pane_count: 2,
                focused: true,
                status: SessionStatus::Working,
            },
            HerdrSpaceItem {
                workspace_id: "ws-ml".into(),
                label: "ml".into(),
                pane_count: 1,
                focused: false,
                status: SessionStatus::Blocked,
            },
        ];
        self.sessions = vec![
            SessionItem {
                id: "herdr:p0".into(),
                host_label: "lappy".into(),
                title: "refactor-auth".into(),
                harness: "pi".into(),
                workspace: "api".into(),
                workspace_id: Some("ws-api".into()),
                herdr_terminal_id: Some("p0".into()),
                status: SessionStatus::Working,
                is_live_ssh: false,
                herdr_pinned: true,
                focused: true,
                pinned: true,
            },
            SessionItem {
                id: "herdr:p1".into(),
                host_label: "lappy".into(),
                title: "train-eval".into(),
                harness: "claude".into(),
                workspace: "ml".into(),
                workspace_id: Some("ws-ml".into()),
                herdr_terminal_id: Some("p1".into()),
                status: SessionStatus::Blocked,
                is_live_ssh: false,
                herdr_pinned: true,
                focused: false,
                pinned: true,
            },
            SessionItem {
                id: "herdr:p2".into(),
                host_label: "lappy".into(),
                title: "collie-grid".into(),
                harness: "codex".into(),
                workspace: "api".into(),
                workspace_id: Some("ws-api".into()),
                herdr_terminal_id: Some("p2".into()),
                status: SessionStatus::Done,
                is_live_ssh: false,
                herdr_pinned: false,
                focused: false,
                pinned: true,
            },
            SessionItem {
                id: DEFAULT_SHELL_ID.into(),
                host_label: "lappy".into(),
                title: "ssh-shell".into(),
                harness: "sh".into(),
                workspace: "~".into(),
                workspace_id: None,
                herdr_terminal_id: None,
                status: SessionStatus::Idle,
                is_live_ssh: true,
                herdr_pinned: false,
                focused: false,
                pinned: false,
            },
        ];
        self.active_session_idx = 1;
        if let Some(mut term) = self
            .ui
            .widget(cx, ids!(terminal))
            .borrow_mut::<TerminalView>()
        {
            term.active_terminal_mut().resize(48, 28);
            term.active_terminal_mut().feed(
                b"\x1b[36m\xcf\x80 pi\x1b[0m \x1b[90m~/git/api (feat/oauth)\x1b[0m\r\n\r\n\x1b[34m> edit\x1b[0m src/auth/refresh.rs (+12 -3)\r\n\x1b[32m  + let _guard = self.refresh_lock.lock().await;\x1b[0m\r\n\x1b[34m> bash\x1b[0m cargo test auth::refresh\r\n  \x1b[32mtest auth::refresh::single_flight ... ok\x1b[0m\r\n  \x1b[32mtest auth::refresh::retry_on_401 ... ok\x1b[0m\r\n\r\n\x1b[33m! Waiting for approval:\x1b[0m\r\n  Run: pytest tests/test_metrics.py -q\r\n  \x1b[32m[y] Allow once\x1b[0m   [n] Deny\r\n> ",
            );
            term.background.redraw(cx);
        }
        self.sync_home_and_scrubber(cx);
        self.sync_top_bar(cx);
    }

    #[cfg(not(target_os = "android"))]
    fn advance_screenshot_capture(&mut self, cx: &mut Cx) {
        let Some(dir) = std::env::var_os("COLLIE_CAPTURE_DIR") else {
            return;
        };
        let dir = std::path::PathBuf::from(dir);
        let Some(step) = self.capture_step else {
            return;
        };
        match step {
            0 => {
                self.set_screen(cx, Screen::Home);
                cx.capture_next_frame_to_file(dir.join("01-home-dark.png"));
            }
            1 => {
                self.set_screen(cx, Screen::Terminal);
                cx.capture_next_frame_to_file(dir.join("02-terminal-dark.png"));
            }
            2 => {
                self.set_screen(cx, Screen::Themes);
                cx.capture_next_frame_to_file(dir.join("03-themes-dark.png"));
            }
            3 => {
                self.theme_id = Some(ThemeId::Gruvbox);
                self.appearance = Some(AppearanceMode::Light);
                self.apply_theme(cx);
                self.set_screen(cx, Screen::Terminal);
                cx.capture_next_frame_to_file(dir.join("04-terminal-gruvbox-light.png"));
            }
            4 => {
                self.theme_id = Some(ThemeId::Pi);
                self.appearance = Some(AppearanceMode::Dark);
                self.apply_theme(cx);
                self.set_screen(cx, Screen::AddPc);
                cx.capture_next_frame_to_file(dir.join("05-add-pc.png"));
            }
            5 => {
                self.set_screen(cx, Screen::Keys);
                cx.capture_next_frame_to_file(dir.join("06-keys.png"));
            }
            6 => {
                self.set_screen(cx, Screen::QuickReplies);
                cx.capture_next_frame_to_file(dir.join("07-quick-replies.png"));
            }
            7 => {
                self.theme_id = Some(ThemeId::Gruvbox);
                self.appearance = Some(AppearanceMode::Light);
                self.apply_theme(cx);
                self.set_screen(cx, Screen::AddPc);
                cx.capture_next_frame_to_file(dir.join("08-add-pc-light.png"));
            }
            8 => {
                self.theme_id = Some(ThemeId::Pi);
                self.appearance = Some(AppearanceMode::Dark);
                self.apply_theme(cx);
                self.pending_tofu = Some(HostKeyPrompt {
                    host: "192.168.50.209".into(),
                    port: 22,
                    key_type: "ssh-ed25519".into(),
                    fingerprint: "SHA256:9xK2pL4mV8qR1tW7zB3nF5cH0jD6yA2eU4sI8oP1rQ0".into(),
                    public_key: "AAAAC3NzaC1lZDI1NTE5AAAAIExample".into(),
                });
                self.sync_tofu_card(cx);
                self.set_screen(cx, Screen::AddPc);
                cx.capture_next_frame_to_file(dir.join("09-tofu-prompt.png"));
            }
            9 => {
                self.pending_tofu = None;
                self.sync_tofu_card(cx);
                self.detected_harnesses = default_harnesses()
                    .into_iter()
                    .map(|mut h| {
                        if matches!(h.id, "pi" | "claude" | "codex") {
                            h.installed = true;
                        }
                        h
                    })
                    .collect();
                self.harness_picker_open = true;
                self.sync_harness_picker(cx);
                self.set_screen(cx, Screen::Home);
                cx.capture_next_frame_to_file(dir.join("10-harness-picker.png"));
            }
            10 => {
                self.harness_picker_open = false;
                self.sync_harness_picker(cx);
                self.pending_close_session_idx = Some(0);
                self.pending_close_dont_ask = false;
                self.sync_close_confirm_card(cx);
                self.set_screen(cx, Screen::Home);
                cx.capture_next_frame_to_file(dir.join("11-close-confirm.png"));
            }
            _ => {
                std::process::exit(0);
            }
        }
        self.capture_step = Some(step + 1);
        self.capture_timer = cx.start_timeout(0.45);
    }
}

fn notif_id_for(key: &str) -> i32 {
    let mut hash: u32 = 2166136261;
    for b in key.bytes() {
        hash ^= u32::from(b);
        hash = hash.wrapping_mul(16777619);
    }
    7100 + (hash % 50) as i32
}

fn vec4_to_argb(c: Vec4f) -> i32 {
    let r = (c.x.clamp(0.0, 1.0) * 255.0).round() as u32;
    let g = (c.y.clamp(0.0, 1.0) * 255.0).round() as u32;
    let b = (c.z.clamp(0.0, 1.0) * 255.0).round() as u32;
    (0xff00_0000u32 | (r << 16) | (g << 8) | b) as i32
}

fn status_color(status: SessionStatus, pal: Palette) -> Vec4f {
    match status {
        SessionStatus::Working => pal.working,
        SessionStatus::Blocked => pal.blocked,
        SessionStatus::Done => pal.done,
        SessionStatus::Idle => pal.idle,
    }
}

fn ssh_port(value: &str) -> Option<u16> {
    match value.trim() {
        "" => Some(22),
        value => value.parse().ok().filter(|port| *port != 0),
    }
}
