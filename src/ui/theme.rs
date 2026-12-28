//! Colours and widget styles.
//!
//! Every surface draws from the [`Palette`] tokens below, so the two themes
//! differ only in these values.

use iced::widget::{button, container, scrollable, text_input, toggler};
use iced::{Background, Border, Color, Shadow, Vector, border, gradient};
use serde::{Serialize, Deserialize};

pub const TOOLBAR_HEIGHT: f32 = 44.0;
pub const TITLE_HEIGHT:f32 = if cfg!(windows){34.0}else{0.0};
pub const TITLE_BUTTON_WIDTH:f32=46.0;
pub const TAB_BAR_HEIGHT: f32 = 38.0;
pub const SIDEBAR_WIDTH: f32 = 264.0;
pub const CONTROL: f32 = 28.0;
pub const RADIUS: f32 = 6.0;
pub const TEXT: f32 = 13.0;
pub const TEXT_SMALL: f32 = 12.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Appearance { Dark, Light, Glass, Sepia }

/// Accent is independent from the base surface theme. Theme keeps the legacy colors.
#[derive(Debug,Clone,Copy,PartialEq,Eq,Serialize,Deserialize,Default)]
#[serde(rename_all="lowercase")]
pub enum Accent { #[default] Theme, Windows, Preset(u32), Custom(u32) }

impl Accent {
    pub const PRESETS: [(&'static str,u32);8]=[
        ("Violet",0x9364df),("Blue",0x4285ed),("Cyan",0x15a6d5),("Teal",0x0da99b),
        ("Green",0x4baa64),("Amber",0xe5a328),("Pink",0xd965a4),("Red",0xe65b5b),
    ];
    pub fn color(self,system:Option<u32>)->Option<u32>{
        match self{Self::Theme=>None,Self::Windows=>system,Self::Preset(n)|Self::Custom(n)=>Some(n&0xffffff)}
    }
    pub fn hex(value:u32)->String {format!("#{:06X}",value&0xffffff)}
    pub fn parse_hex(value:&str)->Option<u32>{
        let t=value.trim();let t=t.strip_prefix('#').unwrap_or(t);
        (t.len()==6 && t.bytes().all(|b|b.is_ascii_hexdigit())).then(||u32::from_str_radix(t,16).ok()).flatten()
    }
}

/// Read the Windows accent without changing OS settings. UISettings returns the
/// actual personalization color; DWM provides a fallback for older systems.
pub fn windows_accent()->Option<u32>{
    #[cfg(windows)] {
        use windows::UI::ViewManagement::{UISettings,UIColorType};
        use windows::Win32::System::WinRT::{RoInitialize,RO_INIT_MULTITHREADED};
        use std::sync::{OnceLock,mpsc};
        // One process-lifetime MTA worker owns the WinRT object. No UI-thread
        // COM changes, cross-thread object usage, or repeated COM teardown.
        type Reply=mpsc::Sender<Option<u32>>;
        static WORKER:OnceLock<mpsc::Sender<Reply>>=OnceLock::new();
        let worker=WORKER.get_or_init(||{
            let(tx,rx)=mpsc::channel::<Reply>();
            std::thread::spawn(move||{
                let _=unsafe{RoInitialize(RO_INIT_MULTITHREADED)};
                let settings=UISettings::new().ok();
                for reply in rx{
                    let value=settings.as_ref().and_then(|s|s.GetColorValue(UIColorType::Accent).ok())
                        .map(|c|(u32::from(c.R)<<16)|(u32::from(c.G)<<8)|u32::from(c.B));
                    let _=reply.send(value);
                }
            });
            tx
        });
        let(tx,rx)=mpsc::channel();
        let result=if worker.send(tx).is_ok(){rx.recv_timeout(std::time::Duration::from_millis(350)).ok().flatten()}else{None};
        if result.is_some(){return result;}
        let(mut color,mut opaque)=(0u32,windows::core::BOOL(0));
        if unsafe{windows::Win32::Graphics::Dwm::DwmGetColorizationColor(&mut color,&mut opaque)}.is_ok(){return Some(color&0xffffff);}
    }
    None
}
pub fn luminance(c:Color)->f32{
    fn linear(v:f32)->f32 {if v<=0.04045{v/12.92}else{((v+0.055)/1.055).powf(2.4)}}
    0.2126*linear(c.r)+0.7152*linear(c.g)+0.0722*linear(c.b)
}
pub fn contrast(a:Color,b:Color)->f32 {
    let(a,b)=(luminance(a),luminance(b));(a.max(b)+0.05)/(a.min(b)+0.05)
}
fn mix(a:Color,b:Color,t:f32)->Color{Color{r:a.r+(b.r-a.r)*t,g:a.g+(b.g-a.g)*t,b:a.b+(b.b-a.b)*t,a:1.0}}
fn ink(bg:Color)->Color{if contrast(Color::BLACK,bg)>=contrast(Color::WHITE,bg){Color::BLACK}else{Color::WHITE}}
fn alpha(c:Color,a:f32)->Color{Color{a,..c}}

impl Appearance {
    pub const ALL: [Self;4] = [Self::Dark, Self::Light, Self::Glass, Self::Sepia];
    pub fn label(self) -> &'static str {
        match self { Self::Dark=>"Dark", Self::Light=>"Light", Self::Glass=>"Glass", Self::Sepia=>"Sepia" }
    }
    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|theme| theme.label().eq_ignore_ascii_case(value))
    }
    pub fn next(self) -> Self {
        let i = Self::ALL.iter().position(|v| *v == self).unwrap_or(0);
        Self::ALL[(i+1)%Self::ALL.len()]
    }
    pub fn palette(self)->Palette{
        match self { Self::Dark=>Palette::DARK, Self::Light=>Palette::LIGHT, Self::Glass=>Palette::GLASS, Self::Sepia=>Palette::SEPIA }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    pub appearance: Appearance,
    pub native_glass: bool,
    pub is_dark: bool,
    /// Behind the pages.
    pub canvas: Color,
    /// Toolbar and sidebar.
    pub surface: Color,
    /// Inputs and popovers sitting on a surface.
    pub raised: Color,
    pub hover: Color,
    pub pressed: Color,
    pub border: Color,
    pub text: Color,
    pub muted: Color,
    pub faint: Color,
    pub accent: Color,
    pub accent_ink: Color,
    pub customized: bool,
    pub on_accent: Color,
    /// Selected rows and toggled buttons.
    pub accent_soft: Color,
    pub selection: Color,
    /// Search matches, and the one the reader is on. Both sit on the paper,
    /// which is white in either theme.
    pub found: Color,
    pub found_current: Color,
    pub danger: Color,
    pub shadow: Color,
    pub scrollbar: Color,
}

const fn rgb(hex: u32) -> Color {
    rgba(hex, 1.0)
}

const fn rgba(hex: u32, a: f32) -> Color {
    Color {
        r: ((hex >> 16) & 0xff) as f32 / 255.0,
        g: ((hex >> 8) & 0xff) as f32 / 255.0,
        b: (hex & 0xff) as f32 / 255.0,
        a,
    }
}

impl Palette {
    pub const DARK: Self = Self {
        appearance: Appearance::Dark, native_glass:false,
        is_dark: true,
        canvas: rgb(0x15171b),
        surface: rgb(0x1e2126),
        raised: rgb(0x282c33),
        hover: rgba(0xffffff, 0.07),
        pressed: rgba(0xffffff, 0.11),
        border: rgb(0x30343c),
        text: rgb(0xdfe2e7),
        muted: rgb(0x9aa1ac),
        faint: rgb(0x666d79),
        accent: rgb(0x6ea8f7), accent_ink: rgb(0x6ea8f7), customized:false,
        on_accent: rgb(0x0e1626),
        accent_soft: rgba(0x6ea8f7, 0.16),
        selection: rgba(0x4d8ef5, 0.36),
        found: rgba(0xffc400, 0.40),
        found_current: rgba(0xff7a00, 0.58),
        danger: rgb(0xf0736c),
        shadow: rgba(0x000000, 0.55),
        scrollbar: rgba(0xffffff, 0.22),
    };

    pub const LIGHT: Self = Self {
        appearance: Appearance::Light, native_glass:false,
        is_dark: false,
        canvas: rgb(0xe9ebef),
        surface: rgb(0xf9fafb),
        raised: rgb(0xffffff),
        hover: rgba(0x0f1728, 0.06),
        pressed: rgba(0x0f1728, 0.10),
        border: rgb(0xdcdfe5),
        text: rgb(0x1d2129),
        muted: rgb(0x5d6572),
        faint: rgb(0x98a0ad),
        accent: rgb(0x2f6fe4), accent_ink: rgb(0x2f6fe4), customized:false,
        on_accent: rgb(0xffffff),
        accent_soft: rgba(0x2f6fe4, 0.12),
        selection: rgba(0x2f6fe4, 0.30),
        found: rgba(0xffc400, 0.40),
        found_current: rgba(0xff7a00, 0.58),
        danger: rgb(0xd1423b),
        shadow: rgba(0x1a2233, 0.22),
        scrollbar: rgba(0x0f1728, 0.26),
    };

    // Frosted-glass inspired chrome. The content paper remains white, and
    // there is no dependency on desktop blur, DWM settings or transparency.
    pub const GLASS: Self = Self {
        appearance: Appearance::Glass, native_glass:false, is_dark: true,
        canvas: rgb(0x172c40), surface: rgb(0x2a4053), raised: rgb(0x354f64),
        hover: rgba(0xd8f5ff, 0.12), pressed: rgba(0xd8f5ff, 0.20),
        border: rgba(0x9ec7da, 0.32), text: rgb(0xedf7ff), muted: rgb(0xb6d1e0),
        faint: rgb(0x8aabbd), accent: rgb(0x8cdedc), accent_ink:rgb(0x8cdedc), customized:false, on_accent: rgb(0x102c35),
        accent_soft: rgba(0x9ce4e5, 0.23), selection: rgba(0x2ea8d2, 0.34),
        found: rgba(0xffc400, 0.40), found_current: rgba(0xff7a00, 0.58),
        danger: rgb(0xff918b), shadow: rgba(0x050c16, 0.56), scrollbar: rgba(0xc4e5ee, 0.35),
    };
    pub const SEPIA: Self = Self {
        appearance: Appearance::Sepia, native_glass:false, is_dark: false,
        canvas: rgb(0xd5c6ae), surface: rgb(0xefe6d5), raised: rgb(0xfff6e5),
        hover: rgba(0x61482d, 0.10), pressed: rgba(0x61482d, 0.17),
        border: rgb(0xcbbca5), text: rgb(0x42362a), muted: rgb(0x715c45),
        faint: rgb(0x9b856e), accent: rgb(0x885b3b), accent_ink:rgb(0x885b3b), customized:false, on_accent: rgb(0xfff8ef),
        accent_soft: rgba(0x885b3b, 0.18), selection: rgba(0x885b3b, 0.25),
        found: rgba(0xffc400, 0.40), found_current: rgba(0xff7a00, 0.58),
        danger: rgb(0xa64536), shadow: rgba(0x403024, 0.30), scrollbar: rgba(0x6e5437, 0.30),
    };

    fn glass(self) -> bool { self.appearance == Appearance::Glass }

    pub fn native(mut self, verified:bool)->Self {
        self.native_glass = verified && self.glass();
        if self.native_glass{
            // Cool, neutral readable tint over the *real* blurred desktop.
            self.text=rgb(0xf3f7fc); self.muted=rgb(0xd5e2eb); self.faint=rgb(0xa8b9c6);
            self.surface=rgba(0x111f2f,0.33);self.canvas=rgba(0x101b27,0.16);
            self.raised=rgba(0x253c50,0.94);self.border=rgba(0xc2d9e8,0.32);
            self.hover=rgba(0xe4f4ff,0.12);self.pressed=rgba(0xe4f4ff,0.20);
        }
        self
    }

    /// Keep the selected hue for filled controls and derive a readable shade for
    /// text/icons and outlines. A small neutralized tint never changes paper.
    pub fn with_accent(mut self,choice:Accent,system:Option<u32>)->Self {
        let Some(value)=choice.color(system) else{return self;};
        let raw=rgb(value);
        // Guarantee at least 3:1 for graphical marks on normal surfaces,
        // 4.5:1 for visible accent text, even on the glass panel.
        let reference=if self.glass(){rgb(0x596d7b)}else if self.is_dark{rgb(0x282c33)}
            else if self.appearance==Appearance::Sepia{rgb(0xefe6d5)}else{rgb(0xe9ebef)};
        let end=if self.is_dark{Color::WHITE}else{Color::BLACK};
        let mut fill=raw;
        for n in 0..=100{fill=mix(raw,end,n as f32/100.);if contrast(fill,reference)>=3.0{break;}}
        let mut soft=0.12;
        while soft>0.0 && contrast(end,mix(reference,fill,soft))<4.55{soft=(soft-0.01).max(0.0);}
        let mut tint=fill;
        for n in 0..=100{tint=mix(fill,end,n as f32/100.);if contrast(tint,mix(reference,fill,soft))>=4.5{break;}}
        self.customized=true;
        self.accent=fill;self.accent_ink=tint;self.on_accent=ink(fill);
        self.accent_soft=alpha(fill,soft);
        // Keep selected text foreground readable, even for maximum RGB.
        let selection_base=if self.native_glass{rgb(0x253c50)}else{self.raised};
        let mut a=0.22;
        while a>0.0 && contrast(self.text,mix(selection_base,fill,a))<4.5{a-=0.01;}
        self.selection=alpha(fill,a.max(0.0));
        self
    }

    pub fn base_style(self)->iced::theme::Style{
        iced::theme::Style {
            background_color: if self.native_glass {Color::TRANSPARENT} else {self.canvas},
            text_color:self.text
        }
    }

    pub fn iced(&self) -> iced::Theme {
        iced::Theme::custom(
            format!("Klein {}", self.appearance.label()),
            iced::theme::Palette {
                background: if self.native_glass {Color::TRANSPARENT} else {self.canvas},
                text: self.text,
                primary: self.accent,
                success: self.accent,
                warning: self.danger,
                danger: self.danger,
            },
        )
    }
}

pub fn surface(palette: Palette) -> container::Style {
    container::Style {
        background: Some(if palette.native_glass {
            palette.surface.into()
        } else if palette.glass() {
            iced::Gradient::from(gradient::Linear::new(iced::Degrees(90.0))
                .add_stop(0.0, rgb(0x344e62)).add_stop(0.52, rgb(0x2a4053))
                .add_stop(1.0, rgb(0x26384d))).into()
        } else { palette.surface.into() }),
        text_color: Some(palette.text),
        ..container::Style::default()
    }
}

pub fn canvas(palette: Palette) -> container::Style {
    container::Style {
        background: Some(if palette.native_glass {
            palette.canvas.into()
        } else if palette.glass() {
            iced::Gradient::from(gradient::Linear::new(iced::Degrees(130.0))
                .add_stop(0.0, rgb(0x324e68)).add_stop(0.43, rgb(0x1d3549))
                .add_stop(0.78, rgb(0x253d4b)).add_stop(1.0, rgb(0x1b253e))).into()
        } else { palette.canvas.into() }),
        text_color: Some(palette.text),
        ..container::Style::default()
    }
}

/// Behind a slide, whatever the theme.
pub fn blackout() -> container::Style {
    container::Style {
        background: Some(Color::BLACK.into()),
        ..container::Style::default()
    }
}

/// A one pixel rule.
pub fn rule(palette: Palette) -> container::Style {
    container::Style {
        background: Some(palette.border.into()),
        ..container::Style::default()
    }
}

/// Tooltips, toasts and other floating surfaces.
pub fn popover(palette: Palette) -> container::Style {
    // Unknown overlay geometry: choose a readable surface on white paper.
    popover_over(palette,true)
}
/// True HyperGlass remains visible over empty canvas. Over PDF paper, a high
/// opacity dark tint prevents the document from bleeding through text/controls.
pub fn popover_over(palette: Palette, paper:bool) -> container::Style {popover_optical(palette,paper,false)}
pub fn popover_optical(palette:Palette,paper:bool,optical:bool)->container::Style {
    container::Style {
        background: Some(if palette.native_glass {
            rgba(0x122030,if optical {if paper{0.68}else{0.33}}else if paper{0.94}else{0.47}).into()
        } else if palette.glass() {
            iced::Gradient::from(gradient::Linear::new(iced::Degrees(180.0))
                .add_stop(0.0, rgba(0x476378,0.98)).add_stop(1.0, rgba(0x30485c,0.96))).into()
        } else { palette.raised.into() }),
        text_color: Some(palette.text),
        border: Border {
            color: palette.border,
            width: 1.0,
            radius: border::radius(RADIUS),
        },
        shadow: Shadow {
            color: palette.shadow,
            offset: Vector::new(0.0, 4.0),
            blur_radius: 16.0,
        },
        ..container::Style::default()
    }
}

/// A flat button that only shows a background on interaction, or when
/// `active` (a toggled state).
pub fn ghost_button(palette: Palette, status: button::Status, active: bool) -> button::Style {
    let background = match status {
        button::Status::Pressed if palette.customized => Some(alpha(palette.accent,0.23)),
        button::Status::Pressed => Some(palette.pressed),
        button::Status::Hovered if active => Some(palette.accent_soft),
        button::Status::Hovered if palette.customized => Some(palette.accent_soft),
        button::Status::Hovered => Some(palette.hover),
        _ if active => Some(palette.accent_soft),
        _ => None,
    };

    button::Style {
        background: background.map(Background::Color),
        text_color: match status {
            button::Status::Disabled => palette.faint,
            _ if active => palette.accent_ink,
            _ => palette.text,
        },
        border: border::rounded(RADIUS),
        ..button::Style::default()
    }
}

pub fn primary_button(palette: Palette, status: button::Status) -> button::Style {
    let background = match status {
        button::Status::Hovered if palette.customized => mix(palette.accent,palette.text,0.12),
        button::Status::Hovered => iced::theme::palette::mix(palette.accent, palette.text, 0.12),
        button::Status::Pressed if palette.customized => mix(palette.accent,palette.canvas,0.15),
        button::Status::Pressed => iced::theme::palette::mix(palette.accent, palette.canvas, 0.15),
        button::Status::Disabled => palette.hover,
        button::Status::Active => palette.accent,
    };

    button::Style {
        background: Some(background.into()),
        text_color: if status == button::Status::Disabled {
            palette.faint
        } else {
            if palette.customized {ink(background)}else{palette.on_accent}
        },
        border: border::rounded(RADIUS),
        ..button::Style::default()
    }
}

/// A button that is always seen to be one, next to a primary one or text.
pub fn quiet_button(palette: Palette, status: button::Status) -> button::Style {
    button::Style {
        background: Some(
            match status {
                button::Status::Hovered | button::Status::Pressed if palette.customized => palette.accent_soft,
                button::Status::Hovered | button::Status::Pressed => palette.pressed,
                _ => palette.hover,
            }
            .into(),
        ),
        ..ghost_button(palette, status, false)
    }
}

pub fn switch(palette: Palette, status: toggler::Status) -> toggler::Style {
    let (on, hovered) = match status {
        toggler::Status::Active { is_toggled } => (is_toggled, false),
        toggler::Status::Hovered { is_toggled } => (is_toggled, true),
        toggler::Status::Disabled { is_toggled } => (is_toggled, false),
    };

    toggler::Style {
        background: match (on, hovered) {
            (true, _) => palette.accent,
            (false, true) => palette.muted,
            (false, false) => palette.faint,
        }
        .into(),
        background_border_width: 0.0,
        background_border_color: Color::TRANSPARENT,
        foreground: if on {
            palette.on_accent
        } else {
            palette.raised
        }
        .into(),
        foreground_border_width: 0.0,
        foreground_border_color: Color::TRANSPARENT,
        text_color: Some(palette.text),
        border_radius: None,
        padding_ratio: 0.15,
    }
}

/// A full-width row in a list.
pub fn row_button(palette: Palette, status: button::Status, active: bool) -> button::Style {
    button::Style {
        text_color: if active && palette.customized {palette.accent_ink} else if active { palette.text } else { palette.muted },
        border: border::rounded(RADIUS - 1.0),
        ..ghost_button(palette, status, active)
    }
}

pub fn input(palette: Palette, status: text_input::Status) -> text_input::Style {
    let focused = matches!(status, text_input::Status::Focused { .. });

    text_input::Style {
        background: if focused {
            palette.raised.into()
        } else {
            palette.hover.into()
        },
        border: Border {
            color: if focused {
                palette.accent
            } else {
                Color::TRANSPARENT
            },
            width: 1.0,
            radius: border::radius(RADIUS - 1.0),
        },
        icon: palette.muted,
        placeholder: palette.faint,
        value: palette.text,
        selection: palette.selection,
    }
}

pub fn scroller(palette: Palette, status: scrollable::Status) -> scrollable::Style {
    let engaged = matches!(
        status,
        scrollable::Status::Hovered {
            is_vertical_scrollbar_hovered: true,
            ..
        } | scrollable::Status::Dragged { .. }
    );

    let rail = scrollable::Rail {
        background: None,
        border: Border::default(),
        scroller: scrollable::Scroller {
            background: if engaged {
                Color {
                    a: palette.scrollbar.a * 1.6,
                    ..palette.scrollbar
                }
            } else {
                palette.scrollbar
            }
            .into(),
            border: border::rounded(4.0),
        },
    };

    scrollable::Style {
        container: container::Style::default(),
        vertical_rail: rail,
        horizontal_rail: rail,
        gap: None,
        auto_scroll: scrollable::AutoScroll {
            background: palette.raised.into(),
            border: border::rounded(RADIUS).color(palette.border).width(1.0),
            shadow: Shadow::default(),
            icon: palette.muted,
        },
    }
}

/// One unified tab: the label and close button share the same chrome.
pub fn tab(palette: Palette, active: bool) -> container::Style {
    let bg = if active { palette.accent_soft } else { palette.hover };
    container::Style {
        background: Some(if palette.glass() && active {
            iced::Gradient::from(gradient::Linear::new(iced::Degrees(180.0))
                .add_stop(0.0, if palette.customized {palette.accent_soft}else{rgba(0xbbe9ef,0.29)}).add_stop(1.0, bg)).into()
        } else { bg.into() }),
        border: Border { color: if active { palette.accent } else { palette.border },
            width: if active { 1.0 } else { 0.0 }, radius: border::radius(7.0) },
        text_color: Some(palette.text),
        ..container::Style::default()
    }
}

#[cfg(test)]
mod native_tests {
    use super::*;
    #[test]
    fn customized_accents_are_readable_and_preserve_document_colors() {
        let mut colors=Accent::PRESETS.iter().map(|(_,v)|*v).collect::<Vec<_>>();
        colors.extend([0,0xffffff,0xff0000,0x00ff00,0x0000ff,0x808080]);
        for appearance in Appearance::ALL {
            for native in [false,true] {
                let base=appearance.palette().native(native);
                for color in colors.iter().copied() {
                    let p=base.with_accent(Accent::Custom(color),None);
                    let reference=if p.glass(){rgb(0x596d7b)}else if p.is_dark{rgb(0x282c33)}
                        else if p.appearance==Appearance::Sepia{rgb(0xefe6d5)}else{rgb(0xe9ebef)};
                    assert!(contrast(p.accent,reference)>=3.0, "graphic {appearance:?} {color:06x}");
                    assert!(contrast(p.accent_ink,mix(reference,p.accent,p.accent_soft.a))>=4.5,"ink {appearance:?} {color:06x}");
                    for state in [button::Status::Active,button::Status::Hovered,button::Status::Pressed] {
                        let st=primary_button(p,state);
                        let Background::Color(bg)=st.background.unwrap() else{panic!("button must be solid")};
                        assert!(contrast(bg,st.text_color)>=4.5, "button {appearance:?} {color:06x} {state:?}");
                        assert_eq!(bg.a,1.);
                    }
                    assert_eq!((p.found,p.found_current,p.danger,p.text,p.canvas,p.surface),
                               (base.found,base.found_current,base.danger,base.text,base.canvas,base.surface));
                    let bg=if native&&p.glass(){rgb(0x253c50)}else{p.raised};
                    assert!(contrast(p.text,mix(bg,p.accent,p.selection.a))>=4.5);
                }
            }
        }
        assert_eq!(Accent::parse_hex("#12aBcD"),Some(0x12abcd));
        assert_eq!(Accent::parse_hex("000000"),Some(0));
        for bad in ["","##123456","123","FFFFFF00","xyz123","-000ff"]{assert_eq!(Accent::parse_hex(bad),None);}
    }

    #[test]
    fn only_verified_glass_exposes_transparent_canvas() {
        for appearance in Appearance::ALL {
            let palette=appearance.palette().native(true);
            if appearance==Appearance::Glass {
                assert_eq!(palette.base_style().background_color.a,0.0);
                assert!(palette.canvas.a>0.0 && palette.canvas.a<1.0);
                assert!(palette.surface.a>0.0 && palette.surface.a<1.0);
                assert_eq!(palette.text.a,1.0);
            } else {
                assert!(!palette.native_glass);
                assert_eq!(palette.base_style().background_color.a,1.0);
            }
            let fallback=appearance.palette().native(false);
            assert!(!fallback.native_glass);
            assert_eq!(fallback.base_style().background_color.a,1.0);
        }
    }
}
