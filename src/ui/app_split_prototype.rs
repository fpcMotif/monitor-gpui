//! PROTOTYPE, throwaway. Three ways to show an app split, answering
//! "How should the app split look?" (fpcMotif/monitor-gpui#5).
//!
//! Open an app (⌘2, then click a row) and press ← or → to switch variants.
//! `MONITOR_SPLIT_VARIANT=B` starts on variant B. This file lives only on the
//! `prototype/app-split` branch; the chosen shape gets rewritten properly.

use super::{
    BORDER, CELL, MONO, MUTED, Monitor, PANEL, PLOT, RAISED, SUBTLE, TEXT, WASH, bytes, observed,
    segment,
};
use crate::{
    chart::sparkline,
    metrics::{Process, Snapshot},
};
use gpui_kit::{prelude::*, *};
use std::collections::VecDeque;

actions!(app_split_prototype, [PreviousVariant, NextVariant]);

/// Members drawn in their own color before the rest merge into Other.
const SHOWN: usize = 5;
/// Dark categorical slots 1–5, validated on the plot surface (worst adjacent CVD ΔE 8.4).
const SLOTS: [u32; SHOWN] = [0x3987e5, 0xd95926, 0x199e70, 0xc98500, 0xd55181];
const OTHER: u32 = 0x5e5e68;
const SAMPLES: usize = 60;
const WIDTH: f32 = 380.;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Variant {
    StackedHistory,
    ShareNow,
    SmallMultiples,
}

impl Variant {
    const ALL: [Self; 3] = [Self::StackedHistory, Self::ShareNow, Self::SmallMultiples];

    pub(super) fn from_env() -> Self {
        match std::env::var("MONITOR_SPLIT_VARIANT").ok().as_deref() {
            Some("B" | "b") => Self::ShareNow,
            Some("C" | "c") => Self::SmallMultiples,
            _ => Self::StackedHistory,
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::StackedHistory => "A",
            Self::ShareNow => "B",
            Self::SmallMultiples => "C",
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::StackedHistory => "Stacked history",
            Self::ShareNow => "Share now",
            Self::SmallMultiples => "Small multiples",
        }
    }

    fn rule(self) -> &'static str {
        match self {
            Self::StackedHistory => "Last 60 samples, stacked · top 5 by CPU, rest in Other",
            Self::ShareNow => "Current sample only · top 5 by the chosen resource · all members listed",
            Self::SmallMultiples => "One row per member, shared scale · top 5 by CPU, rest in Other",
        }
    }

    fn step(self, delta: isize) -> Self {
        let index = Self::ALL.iter().position(|v| *v == self).unwrap_or(0) as isize;
        Self::ALL[(index + delta).rem_euclid(Self::ALL.len() as isize) as usize]
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Resource {
    Cpu,
    Memory,
}

/// One drawn series: a member in its own color, or several members merged.
struct Band {
    label: SharedString,
    color: u32,
    cpu: f32,
    memory: u64,
    /// `SAMPLES` long, zero before the member started.
    cpu_history: Vec<f32>,
    memory_history: Vec<f32>,
    /// How many recent samples are real, for charts that should not draw the zero padding.
    samples: usize,
    members: usize,
}

impl Monitor {
    pub(super) fn step_split_variant(&mut self, delta: isize, cx: &mut Context<Self>) {
        self.split_variant = self.split_variant.step(delta);
        cx.notify();
    }

    /// The top members by `rank`, each keeping the color slot it already holds, and the rest.
    fn split_bands(&mut self, name: &str, rank: Resource) -> (Vec<Band>, Vec<Band>) {
        let mut members: Vec<&Process> = self
            .snapshot
            .processes
            .iter()
            .filter(|p| p.app.as_deref() == Some(name))
            .collect();
        match rank {
            Resource::Cpu => members.sort_by(|a, b| b.cpu.total_cmp(&a.cpu).then(a.pid.cmp(&b.pid))),
            Resource::Memory => members.sort_by(|a, b| b.memory.cmp(&a.memory).then(a.pid.cmp(&b.pid))),
        }
        let shown: Vec<(u32, u64)> = members
            .iter()
            .take(SHOWN)
            .map(|p| (p.pid, p.start_time))
            .collect();
        // Color follows the process: shown members keep their slot, newcomers take a free one.
        self.split_slots.retain(|key, _| shown.contains(key));
        for key in &shown {
            if !self.split_slots.contains_key(key) {
                let free = (0..SHOWN)
                    .find(|slot| !self.split_slots.values().any(|used| used == slot))
                    .unwrap_or(0);
                self.split_slots.insert(*key, free);
            }
        }
        let mut top = Vec::new();
        let mut rest = Vec::new();
        for p in members {
            let key = (p.pid, p.start_time);
            let history = self.histories.get(&key);
            let band = Band {
                label: format!("{}  {}", p.pid, p.name).into(),
                color: self.split_slots.get(&key).map_or(OTHER, |slot| SLOTS[*slot]),
                cpu: p.cpu,
                memory: p.memory,
                cpu_history: padded(history.map(|h| &h.cpu)),
                memory_history: padded(history.map(|h| &h.memory)),
                samples: history.map_or(0, |h| h.cpu.len().min(SAMPLES)),
                members: 1,
            };
            if self.split_slots.contains_key(&key) {
                top.push(band);
            } else {
                rest.push(band);
            }
        }
        (top, rest)
    }

    /// The prototype inspector for an app, plus the variant switcher.
    pub(super) fn app_split_panel(&mut self, name: &str, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let rank = match self.split_variant {
            Variant::ShareNow => self.split_resource,
            _ => Resource::Cpu,
        };
        let (top, rest) = self.split_bands(name, rank);
        let count = top.len() + rest.len();
        if count == 0 {
            return Vec::new();
        }
        let cpu: f32 = top.iter().chain(&rest).map(|b| b.cpu).sum();
        let memory: u64 = top.iter().chain(&rest).map(|b| b.memory).sum();
        let body = match self.split_variant {
            Variant::StackedHistory => stacked_history(merged(top, &rest)).into_any_element(),
            Variant::ShareNow => share_now(top, rest, self.split_resource, cx).into_any_element(),
            Variant::SmallMultiples => small_multiples(merged(top, &rest)).into_any_element(),
        };
        let name: SharedString = name.to_owned().into();
        let panel = observed(div().id("split-panel"))
            .aria_label(name.clone())
            .absolute()
            .top(px(38.))
            .bottom(px(30.))
            .right(px(0.))
            .w(px(WIDTH))
            .flex()
            .flex_col()
            .bg(rgb(PANEL))
            .border_l_1()
            .border_color(rgb(BORDER))
            .shadow_lg()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .h(px(28.))
                    .flex_shrink_0()
                    .px(px(12.))
                    .border_b_1()
                    .border_color(rgb(SUBTLE))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(div().text_size(px(12.)).child(name))
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(rgb(MUTED))
                                    .child(format!("{count} processes")),
                            ),
                    )
                    .child(
                        observed(div().id("split-close"))
                            .role(Role::Button)
                            .aria_label("Close app")
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(20.))
                            .rounded(px(4.))
                            .cursor_pointer()
                            .text_color(rgb(MUTED))
                            .hover(|d| d.text_color(rgb(TEXT)).bg(rgb(RAISED)))
                            .child("×")
                            .on_click(cx.listener(|s, _, _, cx| {
                                s.detail = None;
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap(px(16.))
                    .px(px(12.))
                    .py(px(8.))
                    .text_size(px(11.))
                    .child(fact("CPU", format!("{cpu:.1}%")))
                    .child(fact("Memory", bytes(memory))),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .px(px(12.))
                    .pb(px(12.))
                    .child(body),
            )
            .into_any_element();
        let mut elements = vec![panel];
        if cfg!(debug_assertions) {
            elements.push(self.split_switcher(cx).into_any_element());
        }
        elements
    }

    fn split_switcher(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let variant = self.split_variant;
        let arrow = |id: &'static str, glyph: &'static str, delta: isize, cx: &mut Context<Self>| {
            observed(div().id(id))
                .role(Role::Button)
                .aria_label(if delta < 0 { "Previous variant" } else { "Next variant" })
                .flex()
                .items_center()
                .justify_center()
                .size(px(22.))
                .rounded(px(11.))
                .cursor_pointer()
                .text_size(px(14.))
                .hover(|d| d.bg(rgb(0xd5d6e0)))
                .child(glyph)
                .on_click(cx.listener(move |s, _, _, cx| s.step_split_variant(delta, cx)))
        };
        div()
            .absolute()
            .left(px(0.))
            .right(px(WIDTH))
            .bottom(px(44.))
            .flex()
            .justify_center()
            .child(
                observed(div().id("split-switcher"))
                    .aria_label(format!("Variant {}", variant.key()))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(2.))
                    .px(px(8.))
                    .py(px(5.))
                    .rounded(px(12.))
                    .bg(rgb(0xeceef4))
                    .text_color(rgb(0x1c1c20))
                    .shadow_lg()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(arrow("split-previous", "‹", -1, cx))
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .child(format!("PROTOTYPE  {} · {}", variant.key(), variant.name())),
                            )
                            .child(arrow("split-next", "›", 1, cx)),
                    )
                    .child(
                        div()
                            .text_size(px(10.))
                            .text_color(rgb(0x55565f))
                            .child(format!("{} · color follows the process · ← →", variant.rule())),
                    ),
            )
    }
}

/// Top members plus one Other band for the rest.
fn merged(mut top: Vec<Band>, rest: &[Band]) -> Vec<Band> {
    if rest.is_empty() {
        return top;
    }
    let mut other = Band {
        label: format!("Other ({})", rest.len()).into(),
        color: OTHER,
        cpu: 0.,
        memory: 0,
        cpu_history: vec![0.; SAMPLES],
        memory_history: vec![0.; SAMPLES],
        samples: 0,
        members: 0,
    };
    for band in rest {
        other.cpu += band.cpu;
        other.memory += band.memory;
        for i in 0..SAMPLES {
            other.cpu_history[i] += band.cpu_history[i];
            other.memory_history[i] += band.memory_history[i];
        }
        other.samples = other.samples.max(band.samples);
        other.members += band.members;
    }
    top.push(other);
    top
}

fn padded(values: Option<&VecDeque<f32>>) -> Vec<f32> {
    let mut out = vec![0.; SAMPLES];
    if let Some(values) = values {
        let kept = values.len().min(SAMPLES);
        for (i, value) in values.iter().skip(values.len() - kept).enumerate() {
            out[SAMPLES - kept + i] = *value;
        }
    }
    out
}

fn fact(label: &'static str, value: String) -> Div {
    div()
        .flex()
        .gap(px(6.))
        .child(div().text_color(rgb(MUTED)).child(label))
        .child(div().font_family(MONO).child(value))
}

fn percent(value: f32) -> String {
    format!("{value:.1}%")
}

fn memory(value: f32) -> String {
    bytes(value as u64)
}

fn swatch(color: u32) -> Div {
    div().size(px(8.)).flex_shrink_0().rounded(px(2.)).bg(rgb(color))
}

// Variant A: each resource as a stack of member histories over the last 60 samples.
fn stacked_history(bands: Vec<Band>) -> Div {
    let cpu: Vec<(u32, Vec<f32>)> = bands.iter().map(|b| (b.color, b.cpu_history.clone())).collect();
    let mem: Vec<(u32, Vec<f32>)> = bands
        .iter()
        .map(|b| (b.color, b.memory_history.clone()))
        .collect();
    div()
        .flex()
        .flex_col()
        .gap(px(10.))
        .child(stack_chart("CPU", cpu, percent))
        .child(stack_chart("Memory", mem, memory))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .flex()
                        .text_size(px(10.))
                        .text_color(rgb(MUTED))
                        .child(div().flex_1().child("Process"))
                        .child(div().w(px(56.)).text_right().child("CPU"))
                        .child(div().w(px(72.)).text_right().child("Memory")),
                )
                .children(bands.iter().map(|b| {
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .h(px(20.))
                        .text_size(px(11.))
                        .child(swatch(b.color))
                        .child(div().flex_1().min_w_0().truncate().child(b.label.clone()))
                        .child(
                            div()
                                .w(px(56.))
                                .text_right()
                                .font_family(MONO)
                                .text_color(rgb(MUTED))
                                .child(percent(b.cpu)),
                        )
                        .child(
                            div()
                                .w(px(72.))
                                .text_right()
                                .font_family(MONO)
                                .text_color(rgb(MUTED))
                                .child(bytes(b.memory)),
                        )
                })),
        )
}

fn stack_chart(title: &'static str, series: Vec<(u32, Vec<f32>)>, format: fn(f32) -> String) -> Div {
    let peak = (0..SAMPLES)
        .map(|i| series.iter().map(|(_, values)| values[i]).sum::<f32>())
        .fold(0., f32::max);
    let scale = peak.max(1.) * 1.1;
    div()
        .flex()
        .flex_col()
        .gap(px(4.))
        .child(
            div()
                .flex()
                .justify_between()
                .text_size(px(10.))
                .text_color(rgb(MUTED))
                .child(title)
                .child(format!("peak {}", format(peak))),
        )
        .child(
            div()
                .h(px(120.))
                .w_full()
                .bg(rgb(PLOT))
                .child(stacked_area(series, scale)),
        )
}

fn stacked_area(series: Vec<(u32, Vec<f32>)>, scale: f32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            let width = bounds.size.width;
            let height = bounds.size.height;
            if width <= px(0.) || height <= px(0.) {
                return;
            }
            let slot = width / SAMPLES as f32;
            let x = |i: usize| bounds.origin.x + slot * (i as f32 + 0.5);
            let y = |v: f32| bounds.origin.y + height * (1. - (v / scale).clamp(0., 1.));
            let mut floor = vec![0f32; SAMPLES];
            let mut tops = Vec::new();
            for (color, values) in &series {
                let top: Vec<f32> = floor.iter().zip(values).map(|(f, v)| f + v).collect();
                let mut area = PathBuilder::fill();
                area.move_to(point(x(0), y(top[0])));
                for i in 1..SAMPLES {
                    area.line_to(point(x(i), y(top[i])));
                }
                for i in (0..SAMPLES).rev() {
                    area.line_to(point(x(i), y(floor[i])));
                }
                area.close();
                if let Ok(path) = area.build() {
                    window.paint_path(path, rgb(*color));
                }
                tops.push(top.clone());
                floor = top;
            }
            // Surface-colored edges, drawn after every fill, keep adjacent bands apart.
            for top in tops.iter().take(tops.len().saturating_sub(1)) {
                let mut edge = PathBuilder::stroke(px(2.));
                edge.move_to(point(x(0), y(top[0])));
                for i in 1..SAMPLES {
                    edge.line_to(point(x(i), y(top[i])));
                }
                if let Ok(path) = edge.build() {
                    window.paint_path(path, rgb(PLOT));
                }
            }
        },
    )
    .size_full()
}

// Variant B: where the load is right now, one bar plus every member ranked.
fn share_now(top: Vec<Band>, rest: Vec<Band>, resource: Resource, cx: &mut Context<Monitor>) -> Div {
    let value = |b: &Band| match resource {
        Resource::Cpu => b.cpu,
        Resource::Memory => b.memory as f32,
    };
    let text = |b: &Band| match resource {
        Resource::Cpu => percent(b.cpu),
        Resource::Memory => bytes(b.memory),
    };
    let everyone: Vec<&Band> = top.iter().chain(&rest).collect();
    let total: f32 = everyone.iter().map(|b| value(b)).sum::<f32>().max(f32::EPSILON);
    let rest_value: f32 = rest.iter().map(value).sum();
    let mut bar: Vec<(u32, f32)> = top.iter().map(|b| (b.color, value(b) / total)).collect();
    if !rest.is_empty() {
        bar.push((OTHER, rest_value / total));
    }
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(
            div()
                .flex()
                .p(px(1.))
                .rounded(px(5.))
                .border_1()
                .border_color(rgb(SUBTLE))
                .w(px(140.))
                .child(
                    segment("split-resource-cpu", "Rank by CPU", resource == Resource::Cpu)
                        .flex_1()
                        .child("CPU")
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.split_resource = Resource::Cpu;
                            cx.notify();
                        })),
                )
                .child(
                    segment(
                        "split-resource-memory",
                        "Rank by memory",
                        resource == Resource::Memory,
                    )
                    .flex_1()
                    .child("Memory")
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.split_resource = Resource::Memory;
                        cx.notify();
                    })),
                ),
        )
        .child(
            div()
                .flex()
                .gap(px(2.))
                .h(px(18.))
                .w_full()
                .overflow_hidden()
                .children(bar.into_iter().map(|(color, share)| {
                    div()
                        .h_full()
                        .w(relative(share))
                        .min_w(px(2.))
                        .rounded(px(2.))
                        .bg(rgb(color))
                })),
        )
        .child(
            div()
                .flex()
                .text_size(px(10.))
                .text_color(rgb(MUTED))
                .child(div().flex_1().child("Process"))
                .child(div().w(px(96.)).child("Share"))
                .child(div().w(px(64.)).text_right().child(match resource {
                    Resource::Cpu => "CPU",
                    Resource::Memory => "Memory",
                })),
        )
        .children(everyone.into_iter().map(|b| {
            let share = value(b) / total;
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .h(px(20.))
                .text_size(px(11.))
                .child(swatch(b.color))
                .child(div().flex_1().min_w_0().truncate().child(b.label.clone()))
                .child(
                    div()
                        .w(px(96.))
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .child(
                            div()
                                .w(px(60.))
                                .h(px(6.))
                                .bg(rgb(CELL))
                                .child(div().h_full().w(relative(share)).bg(rgb(b.color))),
                        )
                        .child(
                            div()
                                .font_family(MONO)
                                .text_color(rgb(MUTED))
                                .child(format!("{:.0}%", share * 100.)),
                        ),
                )
                .child(
                    div()
                        .w(px(64.))
                        .text_right()
                        .font_family(MONO)
                        .text_color(rgb(MUTED))
                        .child(text(b)),
                )
        }))
}

// Variant C: every member's own history, side by side, on one shared scale per resource.
fn small_multiples(bands: Vec<Band>) -> Div {
    let recent = |values: &[f32], samples: usize| values[SAMPLES - samples.max(1)..].to_vec();
    let cpu_scale = bands
        .iter()
        .flat_map(|b| b.cpu_history.iter().copied())
        .fold(1., f32::max)
        * 1.1;
    let memory_scale = bands
        .iter()
        .flat_map(|b| b.memory_history.iter().copied())
        .fold(1., f32::max)
        * 1.1;
    div()
        .flex()
        .flex_col()
        .gap(px(4.))
        .child(
            div()
                .flex()
                .gap(px(8.))
                .text_size(px(10.))
                .text_color(rgb(MUTED))
                .child(div().flex_1().child("Process"))
                .child(div().w(px(104.)).child(format!("CPU, max {}", percent(cpu_scale / 1.1))))
                .child(div().w(px(104.)).child(format!("Memory, max {}", memory(memory_scale / 1.1)))),
        )
        .children(bands.iter().map(|b| {
            let cell = |values: Vec<f32>, scale: f32, value: String| {
                div()
                    .w(px(104.))
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .child(
                        div()
                            .h(px(22.))
                            .w_full()
                            .bg(rgb(PLOT))
                            .child(sparkline(values, b.color, WASH, scale)),
                    )
                    .child(
                        div()
                            .text_size(px(10.))
                            .font_family(MONO)
                            .text_color(rgb(MUTED))
                            .child(value),
                    )
            };
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .py(px(3.))
                .text_size(px(11.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(swatch(b.color))
                        .child(div().min_w_0().truncate().child(b.label.clone())),
                )
                .child(cell(recent(&b.cpu_history, b.samples), cpu_scale, percent(b.cpu)))
                .child(cell(
                    recent(&b.memory_history, b.samples),
                    memory_scale,
                    bytes(b.memory),
                ))
        }))
}

/// A synthetic browser with many helpers, so the fixture exercises Other and color changes.
/// Helper 311 is a tab opened partway through the 60 samples.
pub(super) fn add_fixture_browser(sample: &mut Snapshot, tick: usize) {
    const MEMBERS: [(u32, &str, f32, u64); 12] = [
        (300, "Browser", 9., 420_000_000),
        (301, "Browser Helper (GPU)", 18., 310_000_000),
        (302, "Browser Helper (Renderer)", 26., 520_000_000),
        (303, "Browser Helper (Renderer)", 4., 260_000_000),
        (304, "Browser Helper (Renderer)", 2., 610_000_000),
        (305, "Browser Helper (Network)", 1.5, 45_000_000),
        (306, "Browser Helper (Renderer)", 0.8, 180_000_000),
        (307, "Browser Helper (Storage)", 0.4, 30_000_000),
        (308, "Browser Helper (Plugin)", 0.3, 95_000_000),
        (309, "Browser Helper (Renderer)", 0.2, 140_000_000),
        (310, "Browser Helper (Audio)", 0.6, 25_000_000),
        (311, "Browser Helper (Renderer)", 14., 230_000_000),
    ];
    for (index, (pid, name, cpu, memory)) in MEMBERS.into_iter().enumerate() {
        if pid == 311 && tick < 35 {
            continue;
        }
        let phase = tick as f32 * 0.31 + index as f32 * 1.7;
        sample.processes.push(Process {
            pid,
            parent: (pid != 300).then_some(300),
            start_time: if pid == 311 { 3_500 } else { 3_000 + index as u64 },
            name: name.to_owned(),
            app: Some("Browser".to_owned()),
            cpu: cpu * (0.45 + 0.55 * (phase.sin() * 0.5 + 0.5)),
            memory: (memory as f32 * (0.96 + 0.04 * phase.cos())) as u64,
            threads: Some(8 + index as u32),
            user: "demo".to_owned(),
        });
    }
}
