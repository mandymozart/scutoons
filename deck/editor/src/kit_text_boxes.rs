//! Native kit specimens, using stored Dialog values rather than another renderer.
use deck_kit::{base::{draw::DrawList,tokens::Tokens},editor::{controls::Rect,text_box}};
use serde_json::{json,Value};
const FIRST: u64 = 0x7D00_0000_0000_0000;
const SLICE: (u32,u32) = (390,200);

fn samples() -> Vec<(String,Value)> {
    let mut rows = Vec::new();
    let mut add = |name: &str,look: Value,text: &str| {
        let mut d = json!({"rect":{"x":10,"y":20,"width":80,"height":40},"text":text});
        d.as_object_mut().unwrap().extend(look.as_object().unwrap().clone());
        rows.push((name.to_string(),d));
    };
    add("Narration",json!({"variant":"narration","font":"mono","align":"left","size":4}),"A new day");
    for kind in ["speech","thought"] {
        add(kind,json!({"variant":"bubble","frame":true,"font":"mono","align":"left","size":4,"tail":{"kind":kind,"base":{"side":"bottom","at":0.3},"tip":{"x":29,"y":85}}}),"Hello there");
    }
    add("Onomatopoeia",json!({"variant":"bubble","font":"lettering","size":15,"color":"#fff","stroke":"#000","strokeWidth":0.1,"rotation":-7}),"BAM!");
    add("Story",json!({"variant":"caption","frame":false,"font":"mono","align":"left","valign":"top","size":4}),"A new day");
    add("Scene",json!({"variant":"narration","font":"mono","align":"left","size":4,"uppercase":true}),"19 Ext. Pool");
    add("Lyrics",json!({"variant":"lyrics","font":"mono","align":"left","size":4}),"Sing with me");
    for variant in ["bubble","caption","narration","lyrics"] { add(variant,json!({"variant":variant}),"Text box"); }
    for shape in ["box","wobbly","oval"] { add(shape,json!({"variant":"bubble","frame":true,"shape":shape,"tail":"none","font":"mono"}),"Text box"); }
    for frame in [true,false] { add(if frame { "Frame on" } else { "Frame off" },json!({"variant":"narration","frame":frame}),"Text box"); }
    for tail in ["none","bottom-left","bottom","bottom-right","top-left","top","top-right"] { add(tail,json!({"variant":"bubble","frame":true,"tail":tail,"font":"mono"}),"Text box"); }
    for font in ["lettering","mono"] { add(font,json!({"variant":"caption","font":font}),"Text box"); }
    add("Outline",json!({"font":"lettering","size":9,"color":"#fff","stroke":"#000","strokeWidth":0.1}),"BAM!");
    add("Fill gradient",json!({"font":"lettering","size":9,"color":{"type":"linear","angle":180,"stops":[{"at":0,"color":"#ffd400"},{"at":100,"color":"#ff3b6b"}]},"stroke":"#000","strokeWidth":0.1}),"WHOOSH");
    add("Outline gradient",json!({"font":"lettering","size":9,"color":"#fff","stroke":{"type":"radial","center":{"x":50,"y":50},"radius":70,"stops":[{"at":0,"color":"#3b6bff"},{"at":100,"color":"#000"}]},"strokeWidth":0.14}),"ZAP");
    add("Rotation",json!({"variant":"bubble","frame":true,"font":"mono","tail":"none","rotation":12}),"Text box");
    add("Scale",json!({"variant":"bubble","frame":true,"font":"mono","tail":"none","scale":1.3}),"Text box");
    for fit in ["width","height","fixed"] { add(fit,json!({"variant":"bubble","frame":true,"font":"mono","tail":"none","fit":fit}),"Hey!"); }
    for (name,text) in [("German","Die Donaudampfschifffahrtsgesellschaftskapitänsmütze liegt seit gestern Abend unter der Kirchenbank."),("Korean","어디 가는 거야? 오늘 밤 대성당 앞에서 기다릴게."),("Mixed","Catpope sagt: „Komm mit!“ – 같이 가자 ♪ 3 Uhr")] { add(name,json!({"variant":"bubble","frame":true,"font":"mono","tail":"none","fit":"height"}),text); }
    rows
}

pub fn pictures() -> Vec<(u64,[u32;2],Vec<u8>)> {
    let mut lettering = deck_story::lettering::Lettering::new();
    samples().iter().enumerate().filter_map(|(i,(_,d))| deck_story::text_box::render(&mut lettering,d,SLICE,None).map(|p| (FIRST+i as u64,[SLICE.0,SLICE.1],p))).collect()
}

pub fn draw(d: &mut DrawList,t: &Tokens,area: Rect) {
    let rows = samples();
    let cols = 5;
    let count = rows.len().div_ceil(cols);
    let cw = area.w/cols as f32;
    let ch = area.h/count as f32;
    for (i,(name,_)) in rows.iter().enumerate() {
        let x = area.x+(i%cols) as f32*cw;
        let y = area.y+(i/cols) as f32*ch;
        d.sans(x,y,t.size.small,name,t.color.muted);
        let h = (ch-t.size.row).max(1.0);
        let w = (h*SLICE.0 as f32/SLICE.1 as f32).min(cw-t.size.pad);
        text_box::draw(d,Rect { x,y:y+t.size.small*1.3,w,h:w*SLICE.1 as f32/SLICE.0 as f32 },FIRST+i as u64);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_specimen_renders() {
        let rows = super::samples();
        assert_eq!(rows.len(),36);
        assert_eq!(super::pictures().len(),rows.len());
    }
}
