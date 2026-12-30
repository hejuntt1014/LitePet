//! A single GPUI tree for the control window. The Win32 actor owns durable
//! state, simulation and model work; local drafts stay with their inputs.
mod artwork;
#[cfg(test)]
pub(crate) mod benchmark;
mod chat;
mod choices;
mod dialogs;
mod evolution;
mod fields;
mod files;
mod gallery;
mod games;
mod home;
mod host;
mod household;
mod liquid;
#[cfg(debug_assertions)]
mod probe;
pub(crate) mod scenes;
mod settings;
mod shell;
mod studio;
mod themes;
mod wallpaper;
mod widgets;
use crate::native::control::{Commands, Reply, Update};
use gpui::{
    AnyElement, App, Context, Div, Entity, FontWeight, Hsla, RenderImage, ScrollHandle, SharedString, Window,
    div, point, prelude::*, px, relative, rgb, rgba, size, svg,
};
pub(crate) use host::{Placement, run};
use serde_json::{Value, json};
use std::{sync::Arc, time::Duration};
use widgets::*;

struct House {
    commands: Commands,
    state: Value,
    page: String,
    target: Option<String>,
    focus: gpui::FocusHandle,
    lens: Option<Entity<liquid::Lens>>,
    bands: liquid::Bands,
    theme: Palette,
    colors: Value,
    atmosphere: Value,
    effects: bool,
    suspended: bool,
    compact: bool,
    closing: bool,
    scroll: ScrollHandle,
    picked_name: String,
    picking: bool,
    overlays: dialogs::Overlays,
    artwork: artwork::Artwork,
    fields: fields::Fields,
    choices: choices::Choices,
    home: home::State,
    themes: themes::State,
    wallpaper: wallpaper::State,
    chat: chat::State,
    studio: studio::State,
    household: household::State,
    evolution: evolution::State,
    games: games::State,
    gallery: gallery::State,
    settings: settings::State,
}

impl House {
    fn new(commands: Commands, focus: gpui::FocusHandle) -> Self {
        Self {
            commands,
            focus,
            target: None,
            lens: None,
            bands: Default::default(),
            state: Value::Null,
            page: String::new(),
            theme: Palette::default(),
            colors: crate::themes::palette("pink"),
            atmosphere: Value::Null,
            effects: true,
            compact: false,
            suspended: false,
            closing: false,
            scroll: ScrollHandle::new(),
            picked_name: String::new(),
            picking: false,
            overlays: Default::default(),
            artwork: Default::default(),
            fields: Default::default(),
            choices: Default::default(),
            home: Default::default(),
            themes: Default::default(),
            wallpaper: Default::default(),
            chat: Default::default(),
            studio: Default::default(),
            household: Default::default(),
            evolution: Default::default(),
            games: Default::default(),
            gallery: Default::default(),
            settings: Default::default(),
        }
    }

    fn send(&self, action: &str, mut params: Value) {
        params["action"] = json!(action);
        if !self.state["id"].is_null() && params["petId"].is_null() {
            params["petId"] = self.state["id"].clone();
        }
        self.commands.post(Reply::Command(params));
    }

    fn go(&mut self, page: &str, cx: &mut Context<Self>) {
        if self.page == page && self.target.is_none() {
            self.scroll_top(cx);
            return;
        }
        self.target = Some(page.to_owned());
        cx.notify();
        self.send("page", json!({"page":page}));
    }

    fn scroll_top(&self, cx: &mut Context<Self>) {
        self.scroll.set_offset(point(px(0.), px(0.)));
        cx.notify();
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.closing {
            return;
        }
        self.closing = true;
        self.dispatch("closing", &Value::Null, window, cx);
        self.commands.post(Reply::Command(json!({"action":"hidePanel"})));
    }

    fn release(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.clear_artwork(window, cx);
        for preview in [false, true] {
            Self::clear_scene(preview, cx);
        }
    }

    fn receive(&mut self, event: &str, mut data: Value, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            #[cfg(debug_assertions)]
            "qa" => self.probe(data, window, cx),
            "go" => self.target = data.as_str().map(str::to_owned),
            "state" => {
                let pet_change = self.state["id"] != data["id"];
                let next = data["page"].as_str().unwrap_or("home").to_string();
                if !pet_change && self.target.as_ref().is_some_and(|wanted| wanted != &next) {
                    for key in ["portrait", "idle"] {
                        if !data[key].is_null() {
                            self.state[key] = data[key].take();
                        }
                    }
                    return;
                }
                self.target = None;
                let change = pet_change || self.page != next;
                if change {
                    if !self.page.is_empty() && !pet_change {
                        self.dispatch("leave", &Value::Null, window, cx);
                    }
                    self.scroll = ScrollHandle::new();
                    self.choices = Default::default();
                    self.overlays.reset();
                    self.clear_fields("shell.");
                    window.focus(&self.focus, cx);
                    self.clear_fields("chat.paste");
                    Self::clear_scene(true, cx);
                    if pet_change {
                        self.reset_pet(window, cx);
                    }
                    self.page = next;
                }
                if !pet_change {
                    for name in ["portrait", "idle", "stickers"] {
                        if data[name].is_null() && !self.state[name].is_null() {
                            data[name] = self.state[name].take();
                        }
                    }
                }
                self.state = data;
                if change {
                    self.dispatch("enter", &Value::Null, window, cx);
                }
                self.dispatch("state", &Value::Null, window, cx);
            }
            "theme" => {
                if data["assets"]["id"] != self.colors["id"] {
                    Self::clear_scene(false, cx);
                }
                self.colors = data["assets"].clone();
                self.atmosphere = data["atmosphere"].clone();
                self.effects = data["effects"].as_bool().unwrap_or(true);
                self.tint(data["transparency"].as_u64().unwrap_or(34) as u32, cx);
                self.dispatch(event, &data, window, cx);
            }
            "transparency" => {
                if let Some(n) = data.as_u64() {
                    self.tint(n as u32, cx);
                }
                self.dispatch(event, &data, window, cx);
            }
            "atmosphere" => {
                self.atmosphere = data.clone();
                self.dispatch(event, &data, window, cx);
            }
            "frame" => self.compact = data["compact"] == true,
            "suspended" => {
                self.suspended = data == true;
                self.dispatch(event, &data, window, cx);
            }
            "licenses" => self.licenses(data.as_str().unwrap_or_default().to_owned(), cx),
            "error" | "toast" => {
                if event == "error" {
                    self.target = None;
                }
                if let Some(msg) = data.as_str() {
                    self.notice(msg.to_string(), event == "error", cx);
                }
                self.dispatch(event, &data, window, cx);
            }
            _ => self.dispatch(event, &data, window, cx),
        }
        cx.notify();
    }

    fn reset_pet(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.clear_artwork(window, cx);
        self.fields = Default::default();
        self.home = Default::default();
        self.themes = Default::default();
        self.wallpaper = Default::default();
        self.chat = Default::default();
        self.studio = Default::default();
        self.household = Default::default();
        self.evolution = Default::default();
        self.games = Default::default();
        self.gallery = Default::default();
        self.settings = Default::default();
    }

    fn dispatch(&mut self, event: &str, payload: &Value, window: &mut Window, cx: &mut Context<Self>) {
        self.dispatch_overlay(event, payload, cx);
        self.receive_home(event, payload, window, cx);
        self.receive_themes(event, payload, window, cx);
        self.receive_wallpaper(event, payload, window, cx);
        self.receive_chat(event, payload, window, cx);
        self.receive_studio(event, payload, window, cx);
        self.receive_household(event, payload, window, cx);
        self.receive_evolution(event, payload, window, cx);
        self.receive_games(event, payload, window, cx);
        self.receive_gallery(event, payload, window, cx);
        self.receive_settings(event, payload, window, cx);
    }

    fn tint(&mut self, n: u32, cx: &mut Context<Self>) {
        use gpui_component::{Theme, ThemeMode};
        self.theme = Palette::from_assets(&self.colors, n);
        let p = self.theme;
        let mode = if p.dark { ThemeMode::Dark } else { ThemeMode::Light };
        if Theme::global(cx).mode != mode {
            Theme::change(mode, None, cx);
        }
        let theme = Theme::global_mut(cx);
        theme.font_family = "Microsoft YaHei UI".into();
        theme.font_size = px(13.);
        theme.radius = px(6.);
        theme.radius_lg = px(10.);
        let colors = &mut theme.colors;
        colors.background = p.surface;
        colors.foreground = p.ink;
        colors.border = p.line;
        colors.input = p.soft_line();
        colors.ring = p.accent;
        colors.link = p.link;
        colors.caret = p.primary;
        colors.selection = p.accent.opacity(0.30);
        colors.accent = p.selection;
        colors.accent_foreground = p.ink;
        colors.primary = p.primary;
        colors.primary_hover = p.primary.blend(p.ink.opacity(0.08));
        colors.primary_active = p.primary.blend(p.ink.opacity(0.15));
        colors.primary_foreground = p.on_primary;
        colors.muted = p.chrome;
        colors.muted_foreground = p.muted;
        colors.list = p.surface;
        colors.list_active = p.selection;
        colors.list_hover = p.selection.opacity(0.64);
        colors.popover = p.surface;
        colors.popover_foreground = p.ink;
        colors.danger = p.red;
        cx.notify();
    }
}
