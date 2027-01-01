use crate::app::App;
use makepad_widgets::*;
use zt_ui::tokens;

script_mod! {
    use mod.prelude.widgets.*
    use mod.widgets.*

    let Metric = View{
        width: Fit height: Fit flow: Right spacing: 6
        align: Align{x: 0.0 y: 0.5}
        name := ZtLabel{ width: Fit size: 10 tone: Tone.Muted }
        value := ZtLabel{ width: Fit size: 11 weight: Weight.Medium }
        unit := ZtLabel{ width: Fit size: 9 tone: Tone.Muted }
    }
    let QuickTradeBar = ZtPanel {
        visible: false
        width: Fill height: 34
        flow: Right spacing: 4
        padding: Inset{top: 4 bottom: 4 left: 4 right: 4}
        align: Align{x: 0.0 y: 0.5}
        surface: Surface.Card
        edges: Inset{bottom: 1}
        // Drag here to dock the bar elsewhere, or to move it while it floats.
        qt_grip := View {
            width: 18 height: 26
            align: Align{x: 0.5 y: 0.5}
            ZtIcon { width: 14 height: 14 icon: IconName.Grip tone: Tone.Muted }
        }
        qt_sell := ZtButton { width: Fill height: 26 radius: 4 padding_x: 6 size: 11 weight: Weight.Semibold variant: ButtonVariant.Primary touch_margin: Inset{top: 4 bottom: 4} }
        // The list hangs off the whole lot field, so its left edge lines up with it.
        qt_lot_pop := ZtPopover {
            trigger: Manual
            width: 78 height: 26
            ZtPanel {
                width: 78 height: 26
                flow: Right spacing: 0
                padding: Inset{left: 6 right: 2}
                align: Align{x: 0.0 y: 0.5}
                surface: Surface.Field
                edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                radius: 4
                qt_lots := ZtInput { width: Fill height: Fit }
                qt_lot_btn := ZtIconButton { width: 22 height: 22 icon: IconName.ChevronDown icon_size: 11 radius: 3 variant: ButtonVariant.Ghost tone: Tone.Muted touch_margin: Inset{top: 6 bottom: 6 left: 2 right: 4} }
            }
            content := ZtPanel {
                    width: 224
                    flow: Down spacing: 6
                    padding: Inset{top: 8 bottom: 4 left: 8 right: 8}
                    surface: Surface.Card
                    edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                    radius: 6
                    qt_lot_slider := LotSlider {}
                    qt_lot_menu := ZtMenu { row_height: 26 padding_x: 8 reserve: 180 }
            }
        }
        qt_buy := ZtButton { width: Fill height: 26 radius: 4 padding_x: 6 size: 11 weight: Weight.Semibold variant: ButtonVariant.Primary touch_margin: Inset{top: 4 bottom: 4} }
        // Pinned to an edge, or floating over the charts like the drawing toolbar.
        qt_float := ZtIconButton { width: 26 height: 26 icon: IconName.PopOut icon_size: 14 icon_stroke: 1.7 radius: 4 tone: Tone.Muted touch_margin: Inset{top: 4 bottom: 4 left: 2 right: 4} }
    }
    let QuickTradeGhost = ZtPanel {
                                        visible: false width: 300 height: 34
                                        flow: Right spacing: 4 padding: Inset{top: 4 right: 4 bottom: 4 left: 4}
                                        surface: Surface.DropTarget radius: 6 edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                                        ZtPanel { width: Fill height: 26 surface: Surface.Error radius: 4 align: Align{x: 0.5 y: 0.5}
                                            quick_ghost_sell := ZtLabel { size: 11 weight: Weight.Semibold tone: Tone.Error }
                                        }
                                        ZtPanel { width: 78 height: 26 surface: Surface.Field radius: 4 edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                                            flow: Right spacing: 4 padding: Inset{left: 6 right: 6} align: Align{x: 0.5 y: 0.5}
                                            quick_ghost_lots := ZtLabel { width: Fill size: 11 tone: Tone.Muted }
                                            ZtIcon { width: 11 height: 11 icon: IconName.ChevronDown tone: Tone.Muted }
                                        }
                                        ZtPanel { width: Fill height: 26 surface: Surface.Chosen radius: 4 align: Align{x: 0.5 y: 0.5}
                                            quick_ghost_buy := ZtLabel { size: 11 weight: Weight.Semibold tone: Tone.Positive }
                                        }
                                    }
    let Interval = ZtButton{ width: 30 height: 26 padding_x: 0 size: 10 radius: 4 tone: Tone.Muted touch_margin: Inset{top: 8 bottom: 8} }

    startup() do #(App::script_component(vm)) {
        ui: Root {
            main_window := Window {
                window.title: "ZoneTrading"
                window.inner_size: vec2(1280, 800)
                // The top bar carries the window buttons on Windows.
                chrome: WindowChrome.Custom
                body +: {
                    flow: Overlay
                    // Pan focused inputs above the keyboard without shrinking the whole window
                    // (shrinking leaves an empty black strip below the layout on tablets).
                    keyboard_resize: false
                    // Shows behind the phone's status and navigation bars.
                    ZtPanel { height: mod.widgets.SAFE_INSET_PAD_TOP surface: Surface.Bar }
                    View {
                        width: Fill height: Fill
                        align: Align{x: 0.0 y: 1.0}
                        ZtPanel { height: mod.widgets.SAFE_INSET_PAD_BOTTOM surface: Surface.Bar }
                    }
                    safe_area := View {
                        width: Fill height: Fill
                        flow: Overlay
                        padding: Inset {
                            top: mod.widgets.SAFE_INSET_PAD_TOP
                            right: mod.widgets.SAFE_INSET_PAD_RIGHT
                            bottom: mod.widgets.SAFE_INSET_PAD_BOTTOM
                            left: mod.widgets.SAFE_INSET_PAD_LEFT
                        }
                        surface := ZtPanel {
                            width: Fill height: Fill
                            flow: Down
                            surface: Surface.Page
                            ground: true
                            navbar := Navbar {}
                            chart_page := View {
                                width: Fill height: Fill
                                flow: Overlay
                                View {
                                    width: Fill height: Fill
                                    flow: Down
                                    // Its own row below the workspaces, for one chart and for several.
                                    toolbar := ZtPanel {
                                    width: Fill height: 33
                                    flow: Right spacing: 3
                                    padding: Inset{left: 7 right: 7 bottom: 1}
                                    align: Align{x: 0.0 y: 0.5}
                                    surface: Surface.Card
                                    edges: Inset{bottom: 1}
                                    intervals := ScrollXView {
                                        width: Fill height: Fill
                                        flow: Right spacing: 2
                                        align: Align{x: 0.0 y: 0.5}
                                        interval_0 := Interval {}
                                        interval_1 := Interval {}
                                        interval_2 := Interval {}
                                        interval_3 := Interval {}
                                        interval_4 := Interval {}
                                        interval_5 := Interval {}
                                        interval_6 := Interval {}
                                        interval_7 := Interval {}
                                        interval_8 := Interval {}
                                        interval_9 := Interval {}
                                        interval_10 := Interval {}
                                        interval_11 := Interval {}
                                        interval_12 := Interval {}
                                        interval_13 := Interval {}
                                        interval_14 := Interval {}
                                        interval_15 := Interval {}
                                        interval_16 := Interval {}
                                        interval_17 := Interval {}
                                        interval_18 := Interval {}
                                        interval_19 := Interval {}
                                        interval_20 := Interval {}
                                        interval_21 := Interval {}
                                        interval_22 := Interval {}
                                        interval_23 := Interval {}
                                        interval_pick := MenuPicker { visible: false popup.button.width: 40 popup.button.size: 11 popup.button.tone: Tone.Foreground popup.content.width: 116 }
                                        bar_line := ZtPanel { width: 1 height: 16 margin: Inset{left: 4 right: 4} edges: Inset{left: 1} }
                                        kind_pick := MenuPicker {}
                                        indicator_menu := IndicatorMenu {}
                                        tools_line := ZtPanel { width: 1 height: 16 margin: Inset{left: 4 right: 4} edges: Inset{left: 1} }
                                        drawing_tools := DrawingTools {}
                                        replay_line := ZtPanel { width: 1 height: 16 margin: Inset{left: 6 right: 6} edges: Inset{left: 1} }
                                        replay_open := ZtButton{ height: 24 radius: 5 padding_x: 7 size: 11 icon: IconName.StepBack icon_size: 16 icon_stroke: 1.6 tone: Tone.Muted }
                                    }
                                    arrangement := ArrangementPicker {}
                                    quick_trade_cycle := ZtIconButton { width: 28 height: 24 radius: 5 icon: IconName.ArrowUpDown icon_size: 14 icon_stroke: 1.7 tone: Tone.Muted touch_margin: Inset{top: 8 bottom: 8 left: 6 right: 6} }
                                    tree_open := ZtIconButton{ width: 28 height: 24 icon: IconName.ListTree icon_size: 14 icon_stroke: 1.7 radius: 5 tone: Tone.Muted }
                                    pine_open := ZtIconButton{ width: 28 height: 24 icon: IconName.Code icon_size: 14 icon_stroke: 1.7 radius: 5 tone: Tone.Muted }
                                    fullscreen_open := ZtIconButton{ visible: false width: 28 height: 24 icon: IconName.Fullscreen icon_size: 14 icon_stroke: 1.7 radius: 5 tone: Tone.Muted }
                                    trade_open := ZtIconButton{ width: 28 height: 24 icon: IconName.PanelRight icon_size: 14 icon_stroke: 1.7 radius: 5 tone: Tone.Muted }
                                }
                                // On a wide window the bar stops where the right panel begins.
                                View {
                                    width: Fill height: Fit
                                    flow: Right
                                    quick_trade_top := QuickTradeBar {}
                                    quick_top_spacer := View { visible: false width: 272 height: 0 }
                                }
                                quick_preview_top_space := QuickTradeGhost { width: Fill }
                                View {
                                width: Fill height: Fill
                                flow: Right
                                View {
                                    width: Fill height: Fill
                                    flow: Overlay
                                    charts := ChartGrid {}
                                    drawing_rail := DrawingRail {}
                                    drawing_notice := DrawingNotice {}
                                    quick_dock_host := View { visible: false width: 300 height: 34 flow: Down quick_trade_pane := QuickTradeBar {} }
                                    quick_drop_host := QuickTradeGhost {}

                                    checks_page := View {
                                        visible: false
                                        width: Fill height: Fill
                                        flow: Down spacing: 12 padding: Inset{top: 14 left: 14 right: 14 bottom: 14}
                                        input_hint := ZtLabel { width: Fill size: 12 }
                                        field := ZtField {
                                            height: #(tokens::CONTROL_HEIGHT)
                                            icon.icon: IconName.Pencil
                                        }
                                        View {
                                            width: Fill height: Fit
                                            flow: Right spacing: 8
                                            run_checks := ZtButton { height: #(tokens::CONTROL_HEIGHT) padding_x: 14 size: 12 variant: ButtonVariant.Primary }
                                            reset := ZtButton { height: #(tokens::CONTROL_HEIGHT) padding_x: 14 size: 12 variant: ButtonVariant.Outline }
                                        }
                                        report := Label {
                                            width: Fill height: Fit
                                            text: ""
                                            draw_text.text_style.font_size: 10
                                        }
                                    }
                                    View {
                                        width: Fill height: Fill
                                        flow: Down
                                        align: Align{x: 0.0 y: 1.0}
                                level_sheet_row := View {
                                    visible: false
                                    width: Fill height: Fit
                                    flow: Right
                                    level_sheet := ZtPanel {
                                        width: Fill height: Fit
                                        flow: Down spacing: 6
                                        padding: Inset{top: 7 bottom: 8 left: 10 right: 10}
                                        surface: Surface.Card
                                        edges: Inset{top: 1}
                                        View {
                                            width: Fill height: 24
                                            flow: Right spacing: 6
                                            align: Align{x: 0.0 y: 0.5}
                                            ls_title := ZtLabel { width: Fill size: 11 weight: Weight.Semibold }
                                            ls_close := ZtIconButton { width: 24 height: 24 icon: IconName.Close icon_size: 13 radius: 4 tone: Tone.Muted touch_margin: Inset{top: 6 bottom: 6 left: 6 right: 6} }
                                        }
                                        ls_cluster_row := View {
                                            visible: false
                                            width: Fill height: Fit
                                            flow: Down spacing: 6
                                            View {
                                                width: Fill height: Fit flow: Right spacing: 12
                                                align: Align{x: 0.0 y: 0.5}
                                                cs_pnl := ZtLabel { width: Fit size: 11 weight: Weight.Semibold }
                                                cs_be_info := ZtLabel { width: Fill size: 10 tone: Tone.Muted }
                                            }
                                            View {
                                                width: Fill height: 28
                                                flow: Right spacing: 4
                                                align: Align{x: 0.0 y: 0.5}
                                                cs_be_each := ZtButton { width: Fill height: 26 radius: 4 padding_x: 4 size: 11 variant: ButtonVariant.Outline touch_margin: Inset{top: 4 bottom: 4} }
                                                cs_be := ZtButton { width: Fill height: 26 radius: 4 padding_x: 4 size: 11 variant: ButtonVariant.Outline touch_margin: Inset{top: 4 bottom: 4} }
                                                cs_basket := ZtButton { width: Fill height: 26 radius: 4 padding_x: 4 size: 11 variant: ButtonVariant.Outline touch_margin: Inset{top: 4 bottom: 4} }
                                            }
                                            View {
                                                width: Fill height: 28
                                                flow: Right spacing: 4
                                                align: Align{x: 0.0 y: 0.5}
                                                cs_price := ZtField { width: Fill height: 26 radius: 4 surface: Surface.Field spacing: 0 padding: Inset{left: 6 right: 6} icon.visible: false }
                                                cs_sl := ZtButton { width: Fit height: 26 radius: 4 padding_x: 10 size: 11 variant: ButtonVariant.Outline tone: Tone.Error touch_margin: Inset{top: 4 bottom: 4} }
                                                cs_tp := ZtButton { width: Fit height: 26 radius: 4 padding_x: 10 size: 11 variant: ButtonVariant.Outline tone: Tone.Positive touch_margin: Inset{top: 4 bottom: 4} }
                                            }
                                            View {
                                                width: Fill height: 30
                                                flow: Right spacing: 6
                                                align: Align{x: 0.0 y: 0.5}
                                                cs_slider := LotSlider {}
                                                cs_close_part := ZtButton { height: 26 radius: 4 padding_x: 10 size: 11 variant: ButtonVariant.Outline touch_margin: Inset{top: 4 bottom: 4} }
                                                cs_close_all := ZtButton { height: 26 radius: 4 padding_x: 10 size: 11 variant: ButtonVariant.Outline tone: Tone.Error touch_margin: Inset{top: 4 bottom: 4} }
                                            }
                                            cs_note := ZtLabel { width: Fill size: 10 tone: Tone.Muted }
                                        }
                                        // One row; on a phone two, so no label is cut.
                                        ls_buttons := View {
                                            width: Fill height: Fit
                                            flow: Right spacing: 4
                                            ls_buttons_levels := View {
                                                width: Fill height: 28
                                                flow: Right spacing: 4
                                                align: Align{x: 0.0 y: 0.5}
                                                ls_sl := ZtButton { width: Fill height: 26 radius: 4 padding_x: 4 size: 11 variant: ButtonVariant.Outline touch_margin: Inset{top: 4 bottom: 4} }
                                                ls_tp := ZtButton { width: Fill height: 26 radius: 4 padding_x: 4 size: 11 variant: ButtonVariant.Outline touch_margin: Inset{top: 4 bottom: 4} }
                                                ls_be := ZtButton { width: Fill height: 26 radius: 4 padding_x: 4 size: 11 variant: ButtonVariant.Outline touch_margin: Inset{top: 4 bottom: 4} }
                                            }
                                            ls_buttons_more := View {
                                                width: Fill height: 28
                                                flow: Right spacing: 4
                                                align: Align{x: 0.0 y: 0.5}
                                                ls_tp1 := ZtButton { width: Fill height: 26 radius: 4 padding_x: 4 size: 11 variant: ButtonVariant.Outline touch_margin: Inset{top: 4 bottom: 4} }
                                                ls_be_now := ZtButton { width: Fill height: 26 radius: 4 padding_x: 4 size: 11 variant: ButtonVariant.Outline touch_margin: Inset{top: 4 bottom: 4} }
                                                ls_cancel_order := ZtButton { visible: false width: Fill height: 26 radius: 4 padding_x: 4 size: 11 variant: ButtonVariant.Outline tone: Tone.Error touch_margin: Inset{top: 4 bottom: 4} }
                                            }
                                        }
                                        ls_draft_row := ZtPanel {
                                            draw_bg: mod.widgets.PanelGround{}
                                            visible: false
                                            width: Fill height: Fit
                                            flow: Down spacing: 5
                                            surface: Surface.Field radius: 6
                                            padding: Inset{top: 10 bottom: 10 left: 10 right: 10}
                                            edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                                            ls_draft_label := ZtLabel { width: Fill size: 11 weight: Weight.Semibold }
                                            View {
                                                width: Fill height: 28 flow: Right spacing: 5
                                                align: Align{x: 0.0 y: 0.5}
                                                ls_draft_price := ZtField { width: Fill height: 26 radius: 4 surface: Surface.Field spacing: 0 padding: Inset{left: 6 right: 6} icon.visible: false }
                                                ls_draft_lots := ZtField { visible: false width: 60 height: 26 radius: 4 surface: Surface.Field spacing: 0 padding: Inset{left: 5 right: 5} icon.visible: false }
                                            }
                                            View {
                                                width: Fill height: 28 flow: Right spacing: 6
                                                align: Align{x: 0.0 y: 0.5}
                                                ls_remove := ZtButton { width: Fill visible: false height: 28 radius: 4 padding_x: 6 size: 11 variant: ButtonVariant.Outline tone: Tone.Error }
                                                ls_cancel := ZtButton { width: Fill height: 28 radius: 4 padding_x: 6 size: 11 variant: ButtonVariant.Outline }
                                                ls_confirm := ZtButton { width: Fill height: 28 radius: 4 padding_x: 14 size: 11 weight: Weight.Semibold variant: ButtonVariant.Primary }
                                            }
                                        }
                                        ls_cut_row := View {
                                            visible: false
                                            width: Fill height: 30
                                            flow: Right spacing: 6
                                            align: Align{x: 0.0 y: 0.5}
                                            ls_slider := LotSlider {}
                                            ls_cut_lots := ZtField { width: 54 height: 26 radius: 4 surface: Surface.Field spacing: 0 padding: Inset{left: 5 right: 5} icon.visible: false }
                                            ls_cut := ZtButton { height: 26 radius: 4 padding_x: 10 size: 11 variant: ButtonVariant.Primary touch_margin: Inset{top: 4 bottom: 4} }
                                        }
                                    }
                                    ls_right_spacer := View { visible: false width: 272 height: 1 }
                                }
                                    }
                                }
                                trade_spacer := View { visible: false width: 272 height: Fill }
                                }
                                quick_preview_bottom_space := QuickTradeGhost { width: Fill }
                                View {
                                    width: Fill height: Fit
                                    flow: Right
                                    quick_trade_bottom := QuickTradeBar { edges: Inset{top: 1} }
                                    quick_bottom_spacer := View { visible: false width: 272 height: 0 }
                                }
                                bottom_panel := ZtPanel {
                                    width: Fill height: Fit
                                    flow: Down
                                    surface: Surface.Card
                                    bottom_splitter := ZtPanel {
                                        width: Fill height: 1
                                        edges: Inset{top: 1}
                                    }
                                    ZtPanel {
                                        width: Fill height: 34
                                        flow: Right spacing: 4
                                        padding: Inset{left: 5 right: 5 bottom: 1}
                                        align: Align{x: 0.0 y: 0.5}
                                        edges: Inset{bottom: 1}
                                        ScrollXView {
                                            width: Fill height: Fill
                                            flow: Right spacing: 2
                                            align: Align{x: 0.0 y: 0.5}
                                            ZtSlideTabs{
                                                spacing: 2
                                                bottom_positions := ZtButton{ height: 26 radius: 4 padding_x: 8 size: 11 gap: 5 icon_size: 14 icon_stroke: 1.7 tone: Tone.Muted slid: true icon: IconName.TrendingUp }
                                                bottom_orders := ZtButton{ height: 26 radius: 4 padding_x: 8 size: 11 gap: 5 icon_size: 14 icon_stroke: 1.7 tone: Tone.Muted slid: true icon: IconName.Clock }
                                                bottom_history := ZtButton{ height: 26 radius: 4 padding_x: 8 size: 11 gap: 5 icon_size: 14 icon_stroke: 1.7 tone: Tone.Muted slid: true icon: IconName.History }
                                                bottom_journal := ZtButton{ height: 26 radius: 4 padding_x: 8 size: 11 gap: 5 icon_size: 14 icon_stroke: 1.7 tone: Tone.Muted slid: true icon: IconName.BookOpen }
                                                bottom_replay := ZtButton{ height: 26 radius: 4 padding_x: 8 size: 11 gap: 5 icon_size: 14 icon_stroke: 1.7 tone: Tone.Muted slid: true icon: IconName.History }
                                                bottom_stats := ZtButton{ height: 26 radius: 4 padding_x: 8 size: 11 gap: 5 icon_size: 14 icon_stroke: 1.7 tone: Tone.Muted slid: true icon: IconName.BarChart }
                                            }
                                        }
                                        ZtPanel { width: 1 height: 16 margin: Inset{left: 2 right: 2} edges: Inset{left: 1} }
                                        bottom_pnl := ZtLabel{ visible: false width: Fit height: 26 align: Align{x: 0.0 y: 0.5} size: 11 weight: Weight.Medium margin: Inset{right: 4} }
                                        bottom_show_history := ZtButton{ visible: false height: 26 radius: 4 padding_x: 8 size: 11 gap: 4 icon: IconName.Eye icon_size: 13 tone: Tone.Muted margin: Inset{right: 4} }
                                        bottom_fast := ZtButton{ visible: false height: 26 radius: 4 padding_x: 6 size: 10 gap: 4 icon: IconName.TriangleAlert icon_size: 12 icon_stroke: 1.7 variant: ButtonVariant.Ghost tone: Tone.Warning margin: Inset{right: 2} }
                                        bottom_sweep := ZtSelect{
                                            visible: false
                                            height: 26
                                            align: Align{x: 0.0 y: 0.5}
                                            margin: Inset{right: 2}
                                            trigger_button +: { width: Fit height: 26 radius: 4 padding_x: 8 size: 11 gap: 5 variant: ButtonVariant.Outline tone: Tone.Muted icon: IconName.List icon_size: 13 icon_stroke: 1.7 icon_end: IconName.ChevronDown }
                                            content +: { width: 230 }
                                        }
                                        bottom_close_all := ZtButton{ visible: false height: 26 radius: 4 padding_x: 8 size: 11 tone: Tone.Error margin: Inset{right: 2} }
                                        bottom_mode := ZtSelect{
                                            height: 26
                                            align: Align{x: 0.0 y: 0.5}
                                            trigger_button +: { width: Fit height: 26 radius: 4 padding_x: 6 size: 11 variant: ButtonVariant.Ghost tone: Tone.Muted }
                                            content +: { width: 260 }
                                        }
                                        bottom_toggle := ZtIconButton{ width: 26 height: 26 icon: IconName.ChevronUp icon_size: 14 icon_stroke: 1.7 radius: 4 tone: Tone.Muted }
                                    }
                                    bottom_account := ZtPanel {
                                        visible: false
                                        width: Fill height: 30
                                        flow: Right spacing: 20
                                        padding: Inset{left: 10 right: 8}
                                        align: Align{x: 0.0 y: 0.5}
                                        edges: Inset{bottom: 1}
                                        acc_balance := Metric{}
                                        acc_equity := Metric{}
                                        acc_free := Metric{}
                                        View{ width: Fill height: 1 }
                                        View{
                                            width: Fit height: Fit flow: Right spacing: 5
                                            align: Align{x: 0.0 y: 0.5}
                                            acc_dot := ZtLabel{ width: Fit size: 8 text: "●" }
                                            acc_state := ZtLabel{ width: Fit size: 10 tone: Tone.Muted }
                                            acc_refresh := ZtIconButton{ width: 22 height: 22 icon: IconName.Reload icon_size: 12 icon_stroke: 1.7 radius: 4 tone: Tone.Muted }
                                        }
                                    }
                                    replay_bar := ReplayBar {}
                                    bottom_body := ZtPanel {
                                        visible: false
                                        width: Fill height: 200
                                        flow: Down
                                        // Wraps on a phone so every control stays reachable.
                                        history_filter := ZtPanel {
                                            visible: false
                                            width: Fill height: Fit
                                            flow: Right{wrap: true} spacing: 4 wrap_spacing: 4
                                            padding: Inset{left: 8 right: 8 top: 4 bottom: 4}
                                            align: Align{x: 0.0 y: 0.5}
                                            edges: Inset{bottom: 1}
                                            hf_calendar := ZtButton{ height: 24 radius: 4 padding_x: 9 size: 10.5 icon: IconName.CalendarDays icon_size: 12 variant: ButtonVariant.Outline }
                                            ZtPanel { width: 1 height: 14 margin: Inset{left: 4 right: 4 top: 5 bottom: 5} edges: Inset{left: 1} }
                                            hf_today := ZtButton{ height: 24 radius: 4 padding_x: 8 size: 10.5 tone: Tone.Muted }
                                            hf_week := ZtButton{ height: 24 radius: 4 padding_x: 8 size: 10.5 tone: Tone.Muted }
                                            hf_month := ZtButton{ height: 24 radius: 4 padding_x: 8 size: 10.5 tone: Tone.Muted }
                                            hf_all := ZtButton{ height: 24 radius: 4 padding_x: 8 size: 10.5 tone: Tone.Muted }
                                            ZtPanel { width: 1 height: 14 margin: Inset{left: 4 right: 4 top: 5 bottom: 5} edges: Inset{left: 1} }
                                            // A label wraps with its button.
                                            View{
                                                width: Fit height: Fit
                                                flow: Right spacing: 4
                                                align: Align{y: 0.5}
                                                hf_from_label := ZtLabel{ width: Fit margin: Inset{top: 4 bottom: 4} size: 10.5 tone: Tone.Muted }
                                                hf_from := ZtPopover{
                                                    placement: TopStart
                                                    hf_from_button := ZtButton{ height: 24 radius: 4 padding_x: 8 size: 10.5 weight: Weight.Regular icon: IconName.CalendarDays icon_size: 12 variant: ButtonVariant.Outline }
                                                    content := ZtPanel{
                                                        width: 276
                                                        padding: 10
                                                        surface: Surface.Card
                                                        edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                                                        radius: 8
                                                        hf_from_picker := ZtDateTime{}
                                                    }
                                                }
                                            }
                                            // A label wraps with its button.
                                            View{
                                                width: Fit height: Fit
                                                flow: Right spacing: 4
                                                align: Align{y: 0.5}
                                                hf_to_label := ZtLabel{ width: Fit size: 10.5 tone: Tone.Muted margin: Inset{left: 4 top: 4 bottom: 4} }
                                                hf_to := ZtPopover{
                                                    placement: TopStart
                                                    hf_to_button := ZtButton{ height: 24 radius: 4 padding_x: 8 size: 10.5 weight: Weight.Regular icon: IconName.CalendarDays icon_size: 12 variant: ButtonVariant.Outline }
                                                    content := ZtPanel{
                                                        width: 276
                                                        padding: 10
                                                        surface: Surface.Card
                                                        edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                                                        radius: 8
                                                        hf_to_picker := ZtDateTime{}
                                                    }
                                                }
                                            }
                                            hf_count := ZtLabel{ width: Fit size: 10.5 tone: Tone.Muted margin: Inset{left: 6 top: 4 bottom: 4} }
                                        }
                                        trade_lists := ScrollYView {
                                            width: Fill height: Fill
                                            trade_table := TradeTable {}
                                        }
                                    }
                                }
                                }
                                trade_overlay := View {
                                    visible: false
                                    width: Fill height: Fill
                                    flow: Right
                                    align: Align{x: 1.0 y: 0.0}
                                    padding: Inset{top: 33}
                                    trade_backdrop := View {
                                        visible: false
                                        width: Fill height: Fill
                                        show_bg: true
                                        draw_bg.color: #00000066
                                    }
                                    View {
                                        width: Fit height: Fill
                                        flow: Down
                                        trade_ticket := TradeTicket {}
                                        trade_bottom_gap := ZtPanel {
                                            visible: false
                                            width: 272 height: 34
                                        }
                                    }
                                }
                            }
                            other_page := HubPage { visible: false }
                            market_map_page := MarketMapPage { visible: false }
                            news_page := NewsPage { visible: false }
                            // A guest with no data source signs in instead of watching empty charts.
                            gate_page := View {
                                visible: false
                                width: Fill height: Fill
                                flow: Down spacing: 10
                                padding: 24
                                align: Align{x: 0.5 y: 0.4}
                                gate_title := ZtLabel{ width: Fit size: 16 weight: Weight.Semibold }
                                gate_text := ZtLabel{ width: Fit tone: Tone.Muted }
                                gate_sign_in := ZtButton{ height: 34 radius: 6 padding_x: 18 margin: Inset{top: 6} variant: ButtonVariant.Primary weight: Weight.Medium }
                            }
                        }
                        // The app's notifications, in the corner as the old app's.
                        notice := View {
                            width: Fill height: Fill
                            padding: 12
                            align: Align{x: 1.0 y: 1.0}
                            notices := ZtNotices {}
                        }
                        market_closed := View {
                            visible: false
                            width: Fill height: Fit
                            padding: Inset{top: #(tokens::NAVBAR_HEIGHT + 44.0) left: 12 right: 12}
                            align: Align{x: 0.5 y: 0.0}
                            ZtPanel {
                                width: Fit height: 32
                                flow: Right spacing: 8
                                padding: Inset{left: 12 right: 6}
                                align: Align{x: 0.0 y: 0.5}
                                surface: Surface.Card
                                edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                                radius: 6
                                ZtIcon { icon: IconName.Clock width: 13 height: 13 tone: Tone.Warning }
                                market_closed_text := ZtLabel { width: Fit size: 11 weight: Weight.Medium }
                                market_closed_close := ZtIconButton { width: 22 height: 22 icon: IconName.Close icon_size: 11 icon_stroke: 1.7 radius: 4 tone: Tone.Muted }
                            }
                        }
                    }
                    chart_settings := ChartSettingsDialog {}
                    thing_settings := SettingsDialog {}
                    interval_prompt := IntervalPrompt {}
                    pine_editor := PineEditor {}
                    trade_form := FormDialog {}
                    shortcuts := ShortcutsDialog {}
                    // The phone's notification history, from the account menu.
                    notice_dialog := ZtModal{
                        bg_view.draw_bg.color: #00000066
                        content := ZtDialog{
                            wide: 380 tall: 560
                            flow: Down
                            View{
                                width: Fill height: 42
                                flow: Right spacing: 6
                                padding: Inset{left: 14 right: 8}
                                align: Align{x: 0.0 y: 0.5}
                                notice_dialog_title := ZtLabel{ width: Fill size: 13 weight: Weight.Medium }
                                notice_dialog_clear := ZtButton{ height: 24 radius: 4 padding_x: 8 size: 10.5 variant: ButtonVariant.Ghost tone: Tone.Muted icon: IconName.Trash icon_size: 12 }
                                notice_dialog_close := ZtIconButton{ icon: IconName.Close radius: 5 tone: Tone.Muted }
                            }
                            ZtPanel{
                                width: Fill height: Fill
                                edges: Inset{top: 1}
                                ScrollYView{
                                    width: Fill height: Fill
                                    padding: 8
                                    notice_dialog_list := ZtNotices{ list: true width: Fill }
                                }
                            }
                        }
                    }
                    // The profit of the history by day, month or the filter's range.
                    profit_dialog := ZtModal{
                        bg_view.draw_bg.color: #00000066
                        content := ZtDialog{
                            wide: 840 tall: 640
                            flow: Down
                            View{
                                width: Fill height: 42
                                flow: Right spacing: 8
                                padding: Inset{left: 14 right: 8}
                                align: Align{x: 0.0 y: 0.5}
                                ZtIcon{ icon: IconName.CalendarDays width: 15 height: 15 tone: Tone.Muted }
                                profit_title := ZtLabel{ width: Fill size: 13 weight: Weight.Medium }
                                profit_close := ZtIconButton{ icon: IconName.Close radius: 5 tone: Tone.Muted }
                            }
                            ZtPanel{
                                width: Fill height: Fill
                                edges: Inset{top: 1}
                                profit_calendar := ProfitCalendar {}
                            }
                        }
                    }
                    quick_ring := QuickRingDialog {}
                    main_tour := ZtGuide {}
                    plugin_overlay := HostPluginOverlay {}
                    trade_review := ReviewDialog {}
                    trade_risk := RiskDialog {}
                    symbol_search := SymbolSearch {}
                    library := WorkspaceLibrary {}
                    save_template := SaveTemplateDialog {}
                    connections := ConnectionsDialog {}
                    login := LoginDialog {}
                    // Zoni AI floats over everything but the tips, and its pointer over that.
                    assistant := AssistantPanel {}
                    zoni_cursor := ZoniCursor {}
                    TipLayer {}
                    loader := ZtLoader {}
                }
            }
        }
    }
}
