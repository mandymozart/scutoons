//! Slice text boxes: one CPU renderer for the stage, outlet and kit. Layout stays in `lettering`.
use crate::lettering::{self, Lettering};
use serde_json::Value;
use tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, PixmapPaint, Stroke, Transform};

pub fn move_dialog(
    slices: &mut [Value], id: &str, from: usize, to: usize,
    next: (f32, f32), ratio: (f32, f32), offset: (f32, f32),
) -> Option<()> {
    if ![next.0, next.1, ratio.0, ratio.1, offset.0, offset.1].iter().all(|n| n.is_finite())
        || ratio.0 <= 0.0 || ratio.1 <= 0.0
    {
        return None;
    }
    let rows = |slice: &Value| slice.get("dialog").and_then(Value::as_array)
        .map_or(0, |boxes| boxes.iter().filter(|box_| box_["id"] == id).count());
    if slices.iter().map(rows).sum::<usize>() != 1 { return None; }
    let source = slices.get(from)?;
    let index = source["dialog"].as_array()?.iter().position(|box_| box_["id"] == id)?;
    let mut dialog = source["dialog"][index].clone();
    let target = slices.get(to)?;
    if !target.is_object() { return None; }
    if from != to && (target.get("dialog").is_some_and(|v| !v.is_array())
        || source["events"].as_array().into_iter().flatten().any(|e| e["type"] == "showTextBox" && e["params"]["dialog"] == id))
    {
        return None;
    }
    let rect = dialog.get_mut("rect")?.as_object_mut()?;
    rect.insert("x".into(), serde_json::json!(next.0));
    rect.insert("y".into(), serde_json::json!(next.1));
    for (key, scale) in [("width", ratio.0), ("height", ratio.1)] {
        if let Some(value) = rect.get_mut(key).filter(|_| scale != 1.0) {
            *value = serde_json::json!(value.as_f64()? * scale as f64);
        }
    }
    if from != to {
        if let Some(tip) = dialog.get_mut("tail").and_then(|tail| tail.get_mut("tip")).and_then(Value::as_object_mut) {
            for (key, delta, scale) in [("x", offset.0, ratio.0), ("y", offset.1, ratio.1)] {
                let coord = tip.get_mut(key)?;
                *coord = serde_json::json!(delta as f64 + coord.as_f64()? * scale as f64);
            }
        }
        slices[from]["dialog"].as_array_mut()?.remove(index);
        let boxes = slices[to].as_object_mut()?.entry("dialog").or_insert_with(|| serde_json::json!([])).as_array_mut()?;
        boxes.insert(index.min(boxes.len()), dialog);
    } else {
        slices[from]["dialog"][index] = dialog;
    }
    Some(())
}

fn number(v: &Value, key: &str, default: f32) -> f32 {
    v[key].as_f64().filter(|v| v.is_finite()).map_or(default, |v| v as f32)
}

fn path(points: &[(f32, f32)], close: bool) -> tiny_skia::Path {
    let mut p = PathBuilder::new();
    p.move_to(points[0].0, points[0].1);
    for &(x, y) in &points[1..] { p.line_to(x, y); }
    if close { p.close(); }
    p.finish().unwrap()
}

fn draw(pix: &mut Pixmap, p: &tiny_skia::Path, fill: bool, width: f32, transform: Transform) {
    let mut paint = Paint::default();
    paint.set_color_rgba8(255, 255, 255, 255);
    if fill { pix.fill_path(p, &paint, FillRule::Winding, transform, None); }
    paint.set_color_rgba8(0, 0, 0, 255);
    pix.stroke_path(p, &paint, &Stroke { width, ..Stroke::default() }, transform, None);
}

fn wobble(w: f32, h: f32, key: &str) -> tiny_skia::Path {
    let mut seed = 2166136261u32;
    for ch in key.encode_utf16() { seed = (seed ^ ch as u32).wrapping_mul(16777619); }
    let mut rand = || {
        seed = seed.wrapping_add(0x6d2b79f5);
        let mut t = (seed ^ (seed >> 15)).wrapping_mul(1 | seed);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        (t ^ (t >> 14)) as f64 as f32 / 4294967296.0
    };
    let a = (w.min(h) * 0.035).clamp(1.5, 4.0);
    let step = (w.min(h) / 3.0).clamp(7.0, 16.0);
    let mut points = Vec::new();
    for (x1,y1,x2,y2,nx,ny) in [(a,a,w-a,a,0.0,-1.0),(w-a,a,w-a,h-a,1.0,0.0),(w-a,h-a,a,h-a,0.0,1.0),(a,h-a,a,a,-1.0,0.0)] {
        let n = (((x2-x1).hypot(y2-y1) / step).round() as usize).max(3);
        for i in 0..n {
            let off = (rand()*2.0-1.0)*a;
            let slip = (rand()-0.5)*0.35/n as f32;
            let g = (i as f32/n as f32 + if i == 0 { 0.0 } else { slip }).clamp(0.0,1.0);
            points.push((x1+(x2-x1)*g+nx*off,y1+(y2-y1)*g+ny*off));
        }
    }
    let round = |v: f32| (v*10.0).round()/10.0;
    let mid = |a: (f32,f32), b: (f32,f32)| (round((a.0+b.0)/2.0),round((a.1+b.1)/2.0));
    let mut p = PathBuilder::new();
    let start = mid(points[0],points[1]);
    p.move_to(start.0,start.1);
    for i in 1..=points.len() {
        let a = points[i%points.len()]; let b = mid(a,points[(i+1)%points.len()]);
        p.quad_to(round(a.0),round(a.1),b.0,b.1);
    }
    p.close(); p.finish().unwrap()
}

fn thought(length: f32, em: f32, lead: f32) -> Vec<(f32,f32)> {
    let t = ((length/em-4.0)/20.0).clamp(0.0,1.0);
    let r0 = (0.6+0.3*t)*em;
    let rn = (0.2+0.05*t)*em;
    let radii = |n: usize| (0..n).map(|i| r0*(rn/r0).powf(i as f32/(n-1) as f32)).collect::<Vec<_>>();
    let pitch = |r: &[f32]| (length-r0*1.3*lead)/r.windows(2).map(|p| p[0]+p[1]).sum::<f32>();
    let mut best = radii(3);
    let mut spacing = pitch(&best);
    for n in 4..=24 {
        if length <= r0*1.3*lead { break; }
        let r = radii(n); let p = pitch(&r);
        if (p-1.4).abs() < (spacing-1.4).abs() { best = r; spacing = p; }
    }
    if spacing < 1.4 && best.len() == 3 {
        let scale = length/(r0*1.3*lead+1.4*best.windows(2).map(|p| p[0]+p[1]).sum::<f32>());
        for r in &mut best { *r *= scale; } spacing = 1.4;
    }
    let mut d = best[0]*1.3*lead;
    let mut result = Vec::new();
    for i in 0..best.len() {
        if i > 0 { d += spacing*(best[i-1]+best[i]); }
        result.push((best[i],if i+1 == best.len() { length } else { d }));
    }
    result
}

fn color(v: &Value, x: f32, y: f32, w: f32, h: f32, fallback: [u8;4]) -> [u8;4] {
    if let Some(s) = v.as_str() { return lettering::parse_color(s).unwrap_or(fallback); }
    let Some(stops) = v["stops"].as_array() else { return fallback };
    let t = if v["type"] == "radial" {
        let (cx,cy) = (number(&v["center"],"x",50.0)*w/100.0,number(&v["center"],"y",50.0)*h/100.0);
        let radius = cx.max(w-cx).hypot(cy.max(h-cy))*number(v,"radius",100.0)/100.0;
        (x-cx).hypot(y-cy)/radius.max(0.01)
    } else {
        let a = number(v,"angle",180.0).to_radians();
        let (dx,dy) = (a.sin(),-a.cos());
        0.5+((x-w/2.0)*dx+(y-h/2.0)*dy)/(w*dx.abs()+h*dy.abs()).max(0.01)
    }.clamp(0.0,1.0)*100.0;
    let mut ordered: Vec<_> = stops.iter().collect();
    ordered.sort_by(|a,b| number(a,"at",0.0).total_cmp(&number(b,"at",0.0)));
    let Some(first) = ordered.first() else { return fallback };
    let mut prev = *first;
    for stop in &ordered {
        if t <= number(stop,"at",100.0) {
            let a = lettering::parse_color(prev["color"].as_str().unwrap_or("")).unwrap_or(fallback);
            let b = lettering::parse_color(stop["color"].as_str().unwrap_or("")).unwrap_or(fallback);
            let mix = ((t-number(prev,"at",0.0))/(number(stop,"at",100.0)-number(prev,"at",0.0)).max(0.0001)).clamp(0.0,1.0);
            return std::array::from_fn(|i| (a[i] as f32+(b[i] as f32-a[i] as f32)*mix).round() as u8);
        }
        prev = stop;
    }
    lettering::parse_color(prev["color"].as_str().unwrap_or("")).unwrap_or(fallback)
}

/// Straight-alpha RGBA at slice resolution, clipped to the slice. The layout engine is retained by the caller.
pub fn render(engine: &mut Lettering, dialog: &Value, slice: (u32,u32), locale: Option<&str>) -> Option<Vec<u8>> {
    let spec = lettering::spec(dialog,locale)?;
    let (sw,sh) = (slice.0 as f32,slice.1 as f32);
    let set = engine.set(&spec,(sw,sh));
    let w = set.content.0;
    let h = if spec.fit == "fixed" { spec.rect.3.unwrap_or(0.0)*sh/100.0 } else { set.content.1 };
    if w <= 0.0 || h <= 0.0 { return None; }
    let anchor = dialog["anchor"].as_str().unwrap_or("tl");
    let ax = match anchor { "t"|"c"|"b" => 0.5, "tr"|"r"|"br" => 1.0, _ => 0.0 };
    let ay = match anchor { "l"|"c"|"r" => 0.5, "bl"|"bc"|"br" => 1.0, _ => 0.0 };
    let (x,y) = (spec.rect.0*sw/100.0-w*ax,spec.rect.1*sh/100.0-h*ay);
    let scale = number(dialog,"scale",1.0).max(0.001);
    let (s,c) = number(dialog,"rotation",0.0).to_radians().sin_cos();
    let (cx,cy) = (x+w/2.0,y+h/2.0);
    let transform = Transform::from_row(c*scale,s*scale,-s*scale,c*scale,cx-scale*(c*w-s*h)/2.0,cy-scale*(s*w+c*h)/2.0);
    let mut pix = Pixmap::new(slice.0,slice.1)?;
    let bubble = dialog["variant"].as_str().unwrap_or("bubble") == "bubble";
    let wobbly = bubble && dialog["shape"] == "wobbly";
    let border = if wobbly { 2.5 } else { 2.0 }*sw/390.0;
    if spec.pad.is_some() {
        let outline = if wobbly { wobble(w,h,dialog["id"].as_str().unwrap_or(&spec.text)) } else { path(&[(0.0,0.0),(w,0.0),(w,h),(0.0,h)],true) };
        draw(&mut pix,&outline,true,border,transform);
        if bubble {
            let tail = &dialog["tail"];
            if tail.is_object() {
                let (tx,ty) = (number(&tail["tip"],"x",0.0)*sw/100.0,number(&tail["tip"],"y",0.0)*sh/100.0);
                let (dx,dy) = ((tx-cx)/scale,(ty-cy)/scale);
                let tip = (w/2.0+c*dx+s*dy,h/2.0-s*dx+c*dy);
                let mut side = tail["base"]["side"].as_str().unwrap_or("bottom");
                let past = |s| match s { "top" => -tip.1, "bottom" => tip.1-h, "left" => -tip.0, _ => tip.0-w };
                if past(side) <= 0.5 {
                    let (dx,dy) = (tip.0-w/2.0,tip.1-h/2.0);
                    let score = |s| match s { "top" => -dy, "bottom" => dy, "left" => -dx, _ => dx };
                    if let Some(facing) = ["top","right","bottom","left"].into_iter().filter(|s| past(s) > 0.5).max_by(|a,b| score(a).total_cmp(&score(b))) { side = facing; }
                }
                let at = number(&tail["base"],"at",0.5).clamp(0.0,1.0);
                let horizontal = matches!(side,"top"|"bottom");
                let len = if horizontal { w } else { h };
                let inset = 16.0*sw/390.0;
                let along = if len <= 2.0*inset { len/2.0 } else { (at*len).clamp(inset,len-inset) };
                let (base,tangent,normal) = match side {
                    "top" => ((along,0.0),(1.0,0.0),(0.0,-1.0)),
                    "left" => ((0.0,along),(0.0,1.0),(-1.0,0.0)),
                    "right" => ((w,along),(0.0,1.0),(1.0,0.0)),
                    _ => ((along,h),(1.0,0.0),(0.0,1.0)),
                };
                if (tip.0-base.0)*normal.0+(tip.1-base.1)*normal.1 > 0.5 {
                    if tail["kind"] == "thought" {
                        let distance = (tip.0-base.0).hypot(tip.1-base.1);
                        let out = ((tip.0-base.0)*normal.0+(tip.1-base.1)*normal.1)/distance;
                        for (r,d) in thought(distance,set.px,1.0/out.max(0.2)) {
                            let t = d/distance;
                            let mut p = PathBuilder::new(); p.push_circle(base.0+(tip.0-base.0)*t,base.1+(tip.1-base.1)*t,r);
                            draw(&mut pix,&p.finish()?,true,border,transform);
                        }
                    } else {
                        let half = (0.75*set.px).min(inset*0.9).min(len/2.0-1.0).max(1.0);
                        let a = (base.0-tangent.0*half-normal.0*border,base.1-tangent.1*half-normal.1*border);
                        let b = (base.0+tangent.0*half-normal.0*border,base.1+tangent.1*half-normal.1*border);
                        draw(&mut pix,&path(&[a,tip,b],false),true,border,transform);
                    }
                }
            } else {
                let fixed = tail.as_str().unwrap_or(if wobbly { "none" } else { "bottom-left" });
                if fixed != "none" {
                    let top = fixed.starts_with("top");
                    let em = set.px;
                    let left = if fixed.ends_with("left") { w*0.22 } else if fixed.ends_with("right") { w*0.78-1.1*em } else { w/2.0-0.55*em };
                    let y = if top { border } else { h-border };
                    let sign = if top { -1.0 } else { 1.0 };
                    let tx = if fixed.ends_with("left") { left } else if fixed.ends_with("right") { left+1.1*em } else { left+0.55*em };
                    draw(&mut pix,&path(&[(left+0.2*em,y),(tx,y+sign*em),(left+0.9*em,y)],false),true,border,transform);
                }
            }
        }
    }
    if dialog["variant"] == "lyrics" {
        for pair in [false,true] {
            let mut p = PathBuilder::new();
            if pair {
                p.push_oval(tiny_skia::Rect::from_xywh(1.2,22.5,11.2,8.0)?);
                p.push_oval(tiny_skia::Rect::from_xywh(20.0,19.5,11.2,8.0)?);
                p.push_rect(tiny_skia::Rect::from_xywh(10.5,5.6,2.1,21.0)?);
                p.push_rect(tiny_skia::Rect::from_xywh(29.3,2.4,2.1,21.0)?);
                p.move_to(10.5,5.0); p.line_to(31.4,1.3); p.line_to(31.4,5.9); p.line_to(10.5,9.6); p.close();
            } else {
                p.push_oval(tiny_skia::Rect::from_xywh(0.8,21.6,13.2,9.6)?);
                p.push_rect(tiny_skia::Rect::from_xywh(11.8,1.6,2.3,24.8)?);
                p.move_to(14.1,1.6); p.cubic_to(14.4,6.8,20.0,8.4,18.9,16.6); p.cubic_to(18.0,12.6,16.4,10.8,14.1,10.2); p.close();
            }
            let (nx,ny) = if pair { (w-1.15*set.px,-0.8*set.px) } else { (-0.65*set.px,-1.3*set.px) };
            let tr = Transform::from_scale(2.1*set.px/32.0,2.1*set.px/32.0).post_translate(nx,ny).post_concat(transform);
            let mut paint = Paint::default(); paint.set_color_rgba8(0,0,0,255);
            pix.fill_path(&p.finish()?,&paint,FillRule::Winding,tr,None);
        }
    }
    // Paint the stroke and fill separately so both may carry a gradient without changing layout.
    for stroke in [true,false] {
        if stroke && spec.stroke.is_none() { continue; }
        let mut mask_spec = spec.clone();
        mask_spec.color = if stroke { [255,255,255,0] } else { [255;4] };
        mask_spec.stroke = if stroke { spec.stroke.map(|(_,em)| ([255;4],em)) } else { None };
        let (iw,ih,mask) = lettering::raster(&set,&mask_spec);
        let grow = mask_spec.stroke.map_or(0.0,|(_,em)| em*set.px).ceil()+2.0;
        let mut layer = Pixmap::new(iw,ih)?;
        for (i,p) in layer.data_mut().chunks_exact_mut(4).enumerate() {
            let rgba = color(&dialog[if stroke { "stroke" } else { "color" }],(i%iw as usize) as f32-grow,(i/iw as usize) as f32-grow,w,h,[0,0,0,255]);
            let a = mask[i*4+3] as u32*rgba[3] as u32/255;
            for k in 0..3 { p[k] = (rgba[k] as u32*a/255) as u8; } p[3] = a as u8;
        }
        pix.draw_pixmap(0,0,layer.as_ref(),&PixmapPaint::default(),Transform::from_translate(-grow,-grow).post_concat(transform),None);
    }
    let mut rgba = pix.take();
    for p in rgba.chunks_exact_mut(4) { if p[3] > 0 { for k in 0..3 { p[k] = (p[k] as u32*255/p[3] as u32).min(255) as u8; } } }
    Some(rgba)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn paints_use_percentage_stops_and_thought_chains_clear_the_outline() {
        let gradient = json!({"type":"linear","angle":90,"stops":[{"at":0,"color":"#ff0000"},{"at":100,"color":"#0000ff"}]});
        assert_eq!(color(&gradient,0.0,0.0,100.0,50.0,[0;4]),[255,0,0,255]);
        assert_eq!(color(&gradient,50.0,0.0,100.0,50.0,[0;4]),[128,0,128,255]);
        assert_eq!(color(&gradient,100.0,0.0,100.0,50.0,[0;4]),[0,0,255,255]);
        for len in [1.0,20.0,100.0,500.0] {
            let chain = thought(len,16.0,1.0);
            assert!((3..=24).contains(&chain.len()));
            assert_eq!(chain.last().unwrap().1,len);
            assert!(chain[0].1 > chain[0].0);
            assert!(chain.windows(2).all(|p| p[0].0 >= p[1].0 && p[0].1 < p[1].1));
        }
    }
    #[test]
    fn variations_reach_the_same_renderer() {
        let mut e = Lettering::new();
        let base = json!({"rect":{"x":10,"y":20,"width":70,"height":25},"text":"Hello","variant":"bubble","frame":true,"tail":"none"});
        let plain = render(&mut e,&base,(195,312),None).unwrap();
        for (field,value) in [("shape",json!("wobbly")),("frame",json!(false)),("tail",json!("top-right")),("tail",json!({"kind":"thought","base":{"side":"bottom","at":0.3},"tip":{"x":20,"y":70}})),("scale",json!(1.3)),("rotation",json!(12)),("fit",json!("width")),("color",json!({"type":"linear","angle":90,"stops":[{"at":0,"color":"#ff0000"},{"at":100,"color":"#0000ff"}]}))] {
            let mut d = base.clone(); d[field] = value;
            assert!(plain != render(&mut e,&d,(195,312),None).unwrap(),"{field}");
        }
        let mut oval = base.clone(); oval["shape"] = json!("oval");
        assert_eq!(plain,render(&mut e,&oval,(195,312),None).unwrap());
    }
}
