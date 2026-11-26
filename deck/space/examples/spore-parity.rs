//! Native results for the WASM host parity check, run against the same core rig.
use deck_space::rig::Bundle;
use protocol::spore_network::End;

fn main() {
    let rig = Bundle::core("character.catpope").unwrap().unwrap();
    let ctx = "drone";
    let from = End { spore: "fifth".into(), port: "out".into() };
    let to = End { spore: "mix".into(), port: "in1".into() };
    let add = rig.connect_spore_wire(ctx, &from, &to).unwrap();
    let connected = add.spores(ctx).unwrap();
    let wire = connected.threads.iter().find(|t| t.from == from && t.to == to).unwrap();
    let cut = add.cut_spore_wire(ctx, wire).unwrap();
    let set = rig.set_spore_control("", "voice", "voice.index", 4.0).unwrap();
    let group = rig.group_spores(ctx, &["drone".into(), "fifth".into()]).unwrap();
    println!("{}", serde_json::json!([connected, cut.spores(ctx).unwrap(), set.spores("").unwrap(), group.spores(ctx).unwrap()]));
}
