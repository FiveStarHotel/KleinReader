//! What one frame of glass costs the GPU, and pictures to compare two builds with. Ignored by default: they measure, they do not judge.
//! `cargo test --release -p rf-glass cost_ -- --ignored --nocapture`; `GLASS_DUMP=<dir>` also writes the pictures as raw BGRA.

use super::capture::Dirty;
use super::geom::Rc;
use super::gpu::{self, Geometry, LensDraw, LensList, Look, Plan, Region, Renderer, Source, region_pad};
use super::tests::{can_draw, picture, with_renderer};
use super::*;
use windows::Win32::Graphics::Direct3D11::*;

/// The desktop the glass lies over: hard stripes, fine detail and a gradient, so a blur that differs shows.
fn desktop(w: u32, h: u32) -> Vec<u8> {
    picture(w, h, |x, y| {
        let s = if (x / 55) % 2 == 0 { 210 } else { 40 };
        let t = if (x * 7 + y * 13) % 29 < 6 { 230 } else { (y * 255 / h) as u8 };
        [s, t, if (y / 40) % 3 == 0 { 220 } else { (x * 255 / w) as u8 }]
    })
}

/// The reader's own look and window: 1180 x 840 CSS px.
fn window(scale: f32) -> (Geometry, Look) {
    let (w, h) = ((1180.0 * scale) as u32, (840.0 * scale) as u32);
    let geo = Geometry { w, h, origin: (300, 150), scale, radius_px: 8.0 * scale, cut_corners: false, shape: None, shadow: None, notch_ear: None };
    (geo, Look::regular(true, &LookParams { frost: 54.0, tint: 83.0, refraction: 60.0, saturation: 28.0 }))
}

unsafe fn query(r: &Renderer, kind: D3D11_QUERY) -> ID3D11Query {
    let mut q = None;
    r.g.dev.CreateQuery(&D3D11_QUERY_DESC { Query: kind, MiscFlags: 0 }, Some(&mut q)).unwrap();
    q.unwrap()
}

unsafe fn result<T: Default>(r: &Renderer, q: &ID3D11Query) -> T {
    let mut v = T::default();
    // S_FALSE (not ready) is a success code: the value stays untouched, so ask until the call says S_OK
    while (Interface::vtable(&r.g.ctx).GetData)(Interface::as_raw(&r.g.ctx), Interface::as_raw(q), &mut v as *mut T as *mut _, size_of::<T>() as u32, 0).0 != 0 {
        std::hint::spin_loop();
    }
    v
}

/// The median GPU time of `f`, microseconds.
unsafe fn gpu_us(r: &Renderer, mut f: impl FnMut()) -> f64 {
    let (dis, a, b) = (query(r, D3D11_QUERY_TIMESTAMP_DISJOINT), query(r, D3D11_QUERY_TIMESTAMP), query(r, D3D11_QUERY_TIMESTAMP));
    let mut v: Vec<f64> = (0..120)
        .filter_map(|_| {
            r.g.ctx.Begin(&dis);
            r.g.ctx.End(&a);
            f();
            r.g.ctx.End(&b);
            r.g.ctx.End(&dis);
            let d: D3D11_QUERY_DATA_TIMESTAMP_DISJOINT = result(r, &dis);
            let (t0, t1): (u64, u64) = (result(r, &a), result(r, &b));
            (!d.Disjoint.as_bool()).then(|| (t1 - t0) as f64 * 1e6 / d.Frequency as f64)
        })
        .collect();
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

use windows::core::Interface;

#[test]
#[ignore = "measures the GPU"]
fn cost_of_a_frame() {
    let (sw, sh) = (2560, 1600);
    let src = desktop(sw, sh);
    with_renderer(false, |r| unsafe {
        for scale in [1.0f32, 1.5] {
            let (geo, look) = window(scale);
            let s = Source::new(&r.g, sw, sh, Some(&src)).unwrap();
            let copy = Source::new(&r.g, sw, sh, None).unwrap();
            let region = Region::new(&r.g, geo.w, geo.h, region_pad(scale)).unwrap();
            let rtv = gpu::offscreen_target(&r.g, geo.w, geo.h).unwrap();
            let paper = Rc::new((30.0 * scale) as i32, (115.0 * scale) as i32, geo.w as i32 - (30.0 * scale) as i32, geo.h as i32);
            let none = LensList::default();
            for (name, plan) in [
                ("whole", Plan::WHOLE),
                ("parts", Plan::new(&geo, &look, &none, &GlassEffects::default(), &[])),
                ("under a page", Plan::new(&geo, &look, &none, &GlassEffects::default(), &[paper])),
            ] {
                let p = gpu::prep_with(r, &region, &s, &[], &geo, &look, &plan, false);
                let prep = gpu_us(r, || {
                    gpu::prep_with(r, &region, &s, &[], &geo, &look, &plan, false);
                });
                let glass = gpu_us(r, || gpu::glass_pass(r, &region, &p, &geo, &plan, &rtv));
                println!("{}x{} @{scale} {name}: backdrop {prep:.0} us, glass {glass:.0} us", geo.w, geo.h);
            }
            let mirror = gpu_us(r, || r.g.ctx.CopyResource(&copy.tex, &s.tex));
            println!("copy of the screen: {mirror:.0} us");
        }
    });
}

#[test]
#[ignore = "writes pictures"]
fn cost_pictures() {
    let Some(dir) = std::env::var_os("GLASS_DUMP").map(std::path::PathBuf::from) else { return };
    let (sw, sh) = (2560, 1600);
    let src = desktop(sw, sh);
    with_renderer(false, |r| unsafe {
        for scale in [1.0f32, 1.25, 1.5, 2.0] {
            let (mut geo, look) = window(scale);
            geo.w = geo.w.min(1900);
            geo.h = geo.h.min(1300);
            for (name, origin) in [("mid", (300, 150)), ("edge", (-200, 700))] {
                geo.origin = origin;
                let rect = [geo.w as f32 * 0.6, 60.0 * scale, 360.0 * scale, 300.0 * scale];
                let lens = LensList::from_draws([LensDraw { rect, clip: rect, radius: 8.0 * scale, opacity: 1.0 }]);
                let v = gpu::render_on_frames(r, &src, sw, sh, &geo, &look, &[LensList::default(), lens]).unwrap();
                for (i, p) in v.iter().enumerate() {
                    std::fs::write(dir.join(format!("{name}_{scale}_{i}_{}x{}.bgra", geo.w, geo.h)), p).unwrap();
                }
            }
        }
    });
}

/// A window drawn in parts is the window the whole shader draws, with and without a lens, at every scale and at the monitor's edges;
/// and what the app hides is left alone while what it shows does not change by it.
#[test]
fn the_parts_make_the_picture_of_the_whole_shader() {
    if !can_draw() {
        return;
    }
    let (sw, sh) = (2560, 1600);
    let src = desktop(sw, sh);
    with_renderer(false, |r| unsafe {
        let s = Source::new(&r.g, sw, sh, Some(&src)).unwrap();
        for scale in [1.0f32, 1.25, 1.5, 2.0] {
            let (mut geo, look) = window(scale);
            (geo.w, geo.h) = (geo.w.min(1900), geo.h.min(1300));
            let rect = [geo.w as f32 * 0.6, 60.0 * scale, 360.0 * scale, 300.0 * scale];
            let lens = LensList::from_draws([LensDraw { rect, clip: rect, radius: 8.0 * scale, opacity: 1.0 }]);
            let paper = Rc::new((30.0 * scale) as i32, (115.0 * scale) as i32, geo.w as i32 - (30.0 * scale) as i32, geo.h as i32);
            for (origin, lenses, hidden) in [((300, 150), LensList::default(), &[][..]), ((-200, 700), lens, &[]), ((300, 150), LensList::default(), &[paper]), ((300, 150), lens, &[]), ((300, 150), lens, &[paper])] {
                geo.origin = origin;
                let draw = |plan: &Plan| {
                    let region = Region::new(&r.g, geo.w, geo.h, region_pad(scale)).unwrap();
                    let mut p = gpu::prep_with(r, &region, &s, &[], &geo, &look, plan, false);
                    p.set_lenses(&look, &lenses);
                    let (tex, rtv) = gpu::readable_target(&r.g, geo.w, geo.h).unwrap();
                    r.g.ctx.ClearRenderTargetView(&rtv, &[0.0; 4]);
                    gpu::glass_pass(r, &region, &p, &geo, plan, &rtv);
                    gpu::readback(&r.g, &tex, geo.w, geo.h, 4).unwrap()
                };
                let whole = draw(&Plan::WHOLE);
                let parts = draw(&Plan::new(&geo, &look, &lenses, &GlassEffects::default(), hidden));
                let (mut worst, mut sum, mut n) = (0u8, 0u64, 0u64);
                for (i, (a, b)) in whole.iter().zip(&parts).enumerate() {
                    let (x, y) = ((i / 4) as i32 % geo.w as i32, (i / 4) as i32 / geo.w as i32);
                    // (the shadow of the lens reaches out of it)
                    let under_lens = lenses.n > 0 && x as f32 > rect[0] && (x as f32) < rect[0] + rect[2] && y as f32 > rect[1] && (y as f32) < rect[1] + rect[3];
                    if !under_lens && hidden.iter().any(|h| x >= h.l && x < h.r && y >= h.t && y < h.b) {
                        assert!(*b == 0 || lenses.n > 0, "hidden glass was drawn at {x},{y}");
                        continue;
                    }
                    worst = worst.max(a.abs_diff(*b));
                    sum += a.abs_diff(*b) as u64;
                    n += 1;
                }
                println!("@{scale} {origin:?} lenses {} hidden {}: worst {worst}, mean {:.4}", lenses.n, hidden.len(), sum as f64 / n as f64);
                assert!(worst <= 3, "a pixel differs by {worst} of 255 (scale {scale}, origin {origin:?})");
            }
        }
    });
}

/// A change behind the middle of a page is not looked at; one near its edge is, and so is every one once a lens needs what is under it.
#[test]
fn a_change_that_only_hidden_glass_reads_is_told_apart() {
    if !can_draw() {
        return;
    }
    with_renderer(false, |r| unsafe {
        let s = Source::new(&r.g, 2560, 1600, None).unwrap();
        let (geo, look) = window(1.0);
        let page = [Rc::new(30, 115, 1150, 840)];
        let none = GlassEffects::default();
        let rect = [700.0, 60.0, 360.0, 300.0];
        let lens = LensList::from_draws([LensDraw { rect, clip: rect, radius: 8.0, opacity: 1.0 }]);
        let region = Region::new(&r.g, geo.w, geo.h, region_pad(1.0)).unwrap();
        let prep = |plan: &Plan| gpu::prep_with(r, &region, &s, &[], &geo, &look, plan, false);
        let at = (geo.origin.0 - region_pad(1.0) as i32, geo.origin.1 - region_pad(1.0) as i32);
        let change = |x: i32, y: i32| {
            let (left, top) = (geo.origin.0 + x, geo.origin.1 + y);
            Dirty::Rects(vec![windows::Win32::Foundation::RECT { left, top, right: left + 20, bottom: top + 20 }])
        };
        let holes = Plan::new(&geo, &look, &LensList::default(), &none, &page);
        prep(&holes);
        assert!(region.misses(&change(500, 400), at));
        assert!(!region.misses(&change(40, 400), at) && !region.misses(&change(500, 60), at) && !region.misses(&Dirty::All, at));
        assert!(region.serves(&holes));
        assert!(!region.serves(&Plan::new(&geo, &look, &lens, &none, &page)), "the lens reads what was left out");
        prep(&Plan::new(&geo, &look, &lens, &none, &page));
        assert!(!region.misses(&change(500, 400), at));
    });
}
